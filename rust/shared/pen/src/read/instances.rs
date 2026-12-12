//! `populateInstances` (`packages/pen/src/instances.ts`) for instances whose overrides set fields:
//! an override that replaces a layer or its children (which swaps a component or detaches the
//! instances holding it, both missing from the Rust graph) fails with `Unported: ...`.

use js_value::JsValue;
use scene_graph::instance_fields::INSTANCE_OVERRIDE_FIELDS;
use scene_graph::scene::Graph;
use scene_graph::scene::instances::CloneMode;
use scene_graph::types::JsString;

use super::js::{entries, get, given, obj, s, text_at};
use super::props::fields_set_by;
use super::vars::theme_of;
use super::{Build, apply_properties, layout_mode_of, load, store};

fn js(id: &str) -> JsString {
    crate::read::js::key(id)
}

fn children_of(g: &Graph, id: &str) -> Vec<String> {
    g.get_children(&js(id))
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn component_id(g: &Graph, id: &str) -> Result<Option<String>, String> {
    if g.node(&js(id)).is_none() {
        return Ok(None);
    }
    Ok(text_at(&load(g, id)?, "componentId"))
}

/// `sources(graph, node)`: the layers a copy was made from, nearest first.
fn sources(g: &Graph, id: &str) -> Result<Vec<String>, String> {
    let mut found: Vec<String> = Vec::new();
    let mut next = component_id(g, id)?;
    while let Some(current) = next {
        if found.contains(&current) {
            break;
        }
        next = component_id(g, &current)?;
        found.push(current);
    }
    Ok(found)
}

fn effective_of<'a>(build: &'a Build, id: &str) -> Option<&'a JsValue> {
    build
        .effective
        .iter()
        .find(|(k, _)| k == id)
        .map(|(_, v)| v)
}

fn find_copy(g: &Graph, build: &Build, root: &str, source: &str) -> Result<Option<String>, String> {
    let mut queue = children_of(g, root);
    let mut index = 0;
    while index < queue.len() {
        let node = queue[index].clone();
        let pen_id = effective_of(build, &node)
            .and_then(|p| get(p, "id"))
            .map(super::js::js_string);
        if pen_id.as_deref() == Some(source) || sources(g, &node)?.iter().any(|s| s == source) {
            return Ok(Some(node));
        }
        queue.extend(children_of(g, &node));
        index += 1;
    }
    Ok(None)
}

fn resolve_path(
    g: &Graph,
    build: &Build,
    instance: &str,
    path: &str,
) -> Result<Option<String>, String> {
    let mut current = Some(instance.to_owned());
    for id in path.split('/') {
        current = match current {
            Some(c) => find_copy(g, build, &c, id)?,
            None => None,
        };
    }
    Ok(current)
}

/// The value of each of `INSTANCE_OVERRIDE_FIELDS` on a layer, for `isEqual`.
fn override_values(node: &JsValue) -> Vec<Option<JsValue>> {
    INSTANCE_OVERRIDE_FIELDS
        .iter()
        .map(|f| get(node, f).cloned())
        .collect()
}

fn record(g: &mut Graph, id: &str, fields: Vec<String>) -> Result<(), String> {
    let list: Vec<JsString> = fields.iter().map(|f| js(f)).collect();
    g.record_instance_override(&js(id), &list)
}

/// `recordOwnFields(graph, instance, ref)`.
fn record_own_fields(g: &mut Graph, instance: &str, reference: &JsValue) -> Result<(), String> {
    let Some(component) = component_id(g, instance)? else {
        return Ok(());
    };
    if g.node(&js(&component)).is_none() {
        return Ok(());
    }
    let node = load(g, instance)?;
    let source = load(g, &component)?;
    let has = |key: &str| matches!(reference, JsValue::Object(o) if o.contains_key(key));
    let mut changed: Vec<String> = INSTANCE_OVERRIDE_FIELDS
        .iter()
        .filter(|f| (**f != "width" || has("width")) && (**f != "height" || has("height")))
        .filter(|f| get(&node, f) != get(&source, f))
        .map(|f| (*f).to_owned())
        .collect();
    changed.extend(fields_set_by(reference));
    record(g, instance, changed)
}

/// `inheritCopyFields(build, root)`.
fn inherit_copy_fields(g: &Graph, build: &mut Build, root: &str) -> Result<(), String> {
    let mut copies = children_of(g, root);
    let mut index = 0;
    while index < copies.len() {
        let copy = copies[index].clone();
        if let Some(source) = component_id(g, &copy)? {
            if let Some(fields) = effective_of(build, &source).cloned() {
                super::set_entry(&mut build.effective, &copy, fields);
            }
            if let Some((_, placement)) = build.placements.iter().find(|(k, _)| *k == source) {
                let placement = *placement;
                super::set_entry(&mut build.placements, &copy, placement);
            }
            if build.group_ids.contains(&source) && !build.group_ids.contains(&copy) {
                build.group_ids.push(copy.clone());
            }
        }
        copies.extend(children_of(g, &copy));
        index += 1;
    }
    Ok(())
}

/// `inAncestorThemes(build, node, apply)`: enters the themes of the layer's ancestors, outermost
/// first, and returns what to leave, innermost first.
fn enter_ancestor_themes(
    g: &Graph,
    build: &mut Build,
    target: &str,
) -> Result<Vec<super::vars::Theme>, String> {
    let mut chain = Vec::new();
    let mut parent = text_at(&load(g, target)?, "parentId");
    while let Some(id) = parent {
        if let Some(theme) = effective_of(build, &id).and_then(|p| get(p, "theme"))
            && js_value::ops::truthy(theme)
        {
            chain.insert(0, theme_of(theme));
        }
        parent = if g.node(&js(&id)).is_some() {
            text_at(&load(g, &id)?, "parentId")
        } else {
            None
        };
    }
    Ok(chain
        .iter()
        .map(|theme| build.ctx.enter_theme(theme))
        .collect())
}

fn leave_themes(build: &mut Build, leave: Vec<super::vars::Theme>) {
    for outer in leave.into_iter().rev() {
        build.ctx.leave_theme(outer);
    }
}

fn parent_layout_of(g: &Graph, node: &JsValue) -> Result<String, String> {
    Ok(match text_at(node, "parentId") {
        // The original guards with `node.parentId &&`, so an empty id names no parent.
        Some(p) if !p.is_empty() && g.node(&js(&p)).is_some() => layout_mode_of(g, &p)?,
        _ => "NONE".to_owned(),
    })
}

/// `claimSlot(build, instance, target)`: whether `target` is a slot of that very instance, whose
/// content the instance then owns.
fn claim_slot(g: &mut Graph, instance: &str, target: &str) -> Result<bool, String> {
    let scope = g.slot_scope(&js(target));
    let scene_graph::scene::slots::SlotScope::Slot {
        frame,
        instance: owner,
        property_id,
    } = scope
    else {
        return Ok(false);
    };
    if frame.0 != js(target).0 || owner.0 != js(instance).0 {
        return Ok(false);
    }
    g.claim_slot_content(&frame, &owner, &property_id)?;
    Ok(true)
}

/// `overrideLayer(build, target, override, instance)`.
fn override_layer(
    g: &mut Graph,
    build: &mut Build,
    target: &str,
    override_: &JsValue,
    instance: Option<&str>,
) -> Result<(), String> {
    let base = effective_of(build, target)
        .cloned()
        .unwrap_or_else(|| obj(vec![("type", s("frame")), ("id", s(target))]));
    let children = get(override_, "children").cloned();
    let mut fields = obj(vec![]);
    for (key, value) in entries(override_) {
        if key != "descendants" && key != "children" {
            super::js::set(&mut fields, &key, value.clone());
        }
    }
    let mut merged = base.clone();
    for (key, value) in entries(&fields) {
        super::js::set(&mut merged, &key, value.clone());
    }
    super::js::set(
        &mut merged,
        "type",
        get(&base, "type").cloned().unwrap_or(JsValue::Undefined),
    );
    super::js::set(
        &mut merged,
        "id",
        get(&base, "id").cloned().unwrap_or(JsValue::Undefined),
    );
    let before = override_values(&load(g, target)?);

    let leave = enter_ancestor_themes(g, build, target)?;
    let own = get(&merged, "theme")
        .filter(|t| js_value::ops::truthy(t))
        .map(|theme| build.ctx.enter_theme(&theme_of(theme)));
    let result = (|| {
        if children.is_some() {
            for child in g.get_children(&js(target)) {
                g.delete_node(&child)?;
            }
        }
        let applied = match &children {
            Some(list) => {
                let mut with = merged.clone();
                super::js::set(&mut with, "children", list.clone());
                with
            }
            None => merged.clone(),
        };
        let mut node = load(g, target)?;
        let parent_layout = parent_layout_of(g, &node)?;
        apply_properties(g, &mut node, &applied, &parent_layout, build)?;
        store(g, &node)?;
        let after = override_values(&load(g, target)?);
        let mut changed: Vec<String> = INSTANCE_OVERRIDE_FIELDS
            .iter()
            .zip(before.iter().zip(&after))
            .filter(|(_, (b, a))| b != a)
            .map(|(f, _)| (*f).to_owned())
            .collect();
        changed.extend(fields_set_by(&fields));
        record(g, target, changed)?;
        if let Some(JsValue::Array(list)) = &children {
            let fills_slot = match instance {
                Some(instance) => claim_slot(g, instance, target)?,
                None => false,
            };
            for child in list {
                super::create_scene_node(g, child, target, build)?;
            }
            if !fills_slot && !build.replaced.iter().any(|r| r == target) {
                build.replaced.push(target.to_owned());
            }
        }
        Ok(())
    })();
    if let Some(outer) = own {
        build.ctx.leave_theme(outer);
    }
    leave_themes(build, leave);
    result
}

/// `swapLayer(build, target, replacement, populate)`.
fn swap_layer(
    g: &mut Graph,
    build: &mut Build,
    done: &mut Vec<String>,
    target: &str,
    replacement: &JsValue,
) -> Result<bool, String> {
    let component = match get(replacement, "ref") {
        Some(JsValue::String(r)) => {
            let r = crate::read::js::units_text(r);
            build
                .components
                .iter()
                .find(|(k, _)| *k == r)
                .map(|(_, v)| v.clone())
        }
        _ => None,
    };
    let node = load(g, target)?;
    let Some(component) = component.filter(|c| text_at(c, "type").as_deref() == Some("frame"))
    else {
        return Ok(false);
    };
    if text_at(&node, "type").as_deref() != Some("INSTANCE")
        || text_at(replacement, "type").as_deref() != Some("ref")
    {
        return Ok(false);
    }
    let component_id = get(&component, "id")
        .map(super::js::js_string)
        .unwrap_or_default();
    let mut index = 0;
    while index < build.instances.len() {
        let nested = build.instances[index].0.clone();
        if g.is_descendant(&js(&nested), &js(&component_id)) {
            populate(g, build, done, &nested)?;
        }
        index += 1;
    }
    g.swap_instance_component(&js(target), &js(&component_id), false, true)?;
    if self::component_id(g, target)?.as_deref() != Some(component_id.as_str()) {
        return Ok(false);
    }
    let mut fields = obj(vec![]);
    for (key, value) in entries(&component) {
        if !matches!(key.as_str(), "children" | "reusable" | "descendants") {
            super::js::set(&mut fields, &key, value.clone());
        }
    }
    super::js::set(&mut fields, "id", s(target));
    super::set_entry(&mut build.effective, target, fields);
    inherit_copy_fields(g, build, target)?;
    let mut own = obj(vec![]);
    for (key, value) in entries(replacement) {
        if !matches!(key.as_str(), "ref" | "type" | "id" | "descendants") {
            super::js::set(&mut own, &key, value.clone());
        }
    }
    override_layer(g, build, target, &own, None)?;
    apply_descendants(g, build, done, target, get(replacement, "descendants"))?;
    Ok(true)
}

/// `replaceLayer(build, target, replacement, populate)`.
fn replace_layer(
    g: &mut Graph,
    build: &mut Build,
    done: &mut Vec<String>,
    target: &str,
    replacement: &JsValue,
) -> Result<(), String> {
    let node = load(g, target)?;
    let Some(parent_id) = text_at(&node, "parentId").filter(|p| !p.is_empty()) else {
        return Ok(());
    };
    if swap_layer(g, build, done, target, replacement)? {
        return Ok(());
    }
    let index = if g.node(&js(&parent_id)).is_some() {
        children_of(g, &parent_id)
            .iter()
            .position(|c| c == target)
            .map_or(-1.0, |i| i as f64)
    } else {
        -1.0
    };
    let mut pen = replacement.clone();
    let kind = given(replacement, "type")
        .cloned()
        .unwrap_or_else(|| s("frame"));
    super::js::set(&mut pen, "type", kind);
    let id = match given(replacement, "id") {
        Some(id) => id.clone(),
        None => s(&super::ids::generate_id()),
    };
    super::js::set(&mut pen, "id", id);
    let leave = enter_ancestor_themes(g, build, target)?;
    let result = (|| {
        g.delete_node(&js(target))?;
        let id = super::create_scene_node(g, &pen, &parent_id, build)?;
        if !id.is_empty() && index >= 0.0 {
            g.insert_child_at(&js(&id), &js(&parent_id), index)?;
        }
        if !id.is_empty() && !build.replaced.contains(&parent_id) {
            build.replaced.push(parent_id.clone());
        }
        Ok(())
    })();
    leave_themes(build, leave);
    result
}

/// `detachReplacingInstances(build)`.
fn detach_replacing_instances(g: &mut Graph, build: &mut Build) -> Result<(), String> {
    for id in std::mem::take(&mut build.replaced) {
        let mut current = Some(id);
        while let Some(node_id) = current {
            if g.node(&js(&node_id)).is_none() {
                break;
            }
            let node = load(g, &node_id)?;
            if text_at(&node, "type").as_deref() == Some("INSTANCE") {
                g.detach_instance(&js(&node_id))?;
            }
            let node = load(g, &node_id)?;
            current = text_at(&node, "parentId");
        }
    }
    Ok(())
}

fn apply_descendants(
    g: &mut Graph,
    build: &mut Build,
    done: &mut Vec<String>,
    instance: &str,
    descendants: Option<&JsValue>,
) -> Result<(), String> {
    let Some(descendants) = descendants else {
        return Ok(());
    };
    for (path, override_) in entries(descendants) {
        let Some(target) = resolve_path(g, build, instance, &path)? else {
            continue;
        };
        if get(override_, "type").is_some_and(js_value::ops::truthy) {
            replace_layer(g, build, done, &target, override_)?;
        } else {
            override_layer(g, build, &target, override_, Some(instance))?;
        }
    }
    Ok(())
}

fn populate(
    g: &mut Graph,
    build: &mut Build,
    done: &mut Vec<String>,
    id: &str,
) -> Result<(), String> {
    if done.iter().any(|d| d == id) {
        return Ok(());
    }
    done.push(id.to_owned());
    let Some(reference) = build
        .instances
        .iter()
        .find(|(k, _)| k == id)
        .map(|(_, v)| v.clone())
    else {
        return Ok(());
    };
    let Some(component) = component_id(g, id)? else {
        return Ok(());
    };
    if g.node(&js(&component)).is_none() {
        return Ok(());
    }
    let mut index = 0;
    while index < build.instances.len() {
        let nested = build.instances[index].0.clone();
        if g.is_descendant(&js(&nested), &js(&component)) {
            populate(g, build, done, &nested)?;
        }
        index += 1;
    }
    g.populate_instance_children(&js(id), &js(&component), CloneMode::Deep)?;
    record_own_fields(g, id, &reference)?;
    inherit_copy_fields(g, build, id)?;
    apply_descendants(g, build, done, id, get(&reference, "descendants"))?;
    if let Some(children) = get(&reference, "children") {
        override_layer(
            g,
            build,
            id,
            &obj(vec![("children", children.clone())]),
            None,
        )?;
    }
    detach_replacing_instances(g, build)
}

/// The themes of `node_id`'s ancestors, outermost first.
fn ancestor_theme_chain(
    g: &Graph,
    build: &Build,
    node_id: &str,
) -> Result<Vec<super::vars::Theme>, String> {
    let mut chain = Vec::new();
    let mut current = text_at(&load(g, node_id)?, "parentId");
    while let Some(id) = current {
        if let Some(theme) = effective_of(build, &id)
            .and_then(|pen| get(pen, "theme"))
            .filter(|t| js_value::ops::truthy(t))
        {
            chain.push(theme_of(theme));
        }
        current = if g.node(&js(&id)).is_some() {
            text_at(&load(g, &id)?, "parentId")
        } else {
            None
        };
    }
    chain.reverse();
    Ok(chain)
}

/// `inAncestorThemes(build, node, apply)` (`instances.ts:62`).
pub fn in_ancestor_themes<T, F>(
    g: &Graph,
    build: &mut Build,
    node_id: &str,
    apply: F,
) -> Result<T, String>
where
    F: FnOnce(&mut Build) -> Result<T, String>,
{
    let chain = ancestor_theme_chain(g, build, node_id)?;
    let mut entered = Vec::with_capacity(chain.len());
    for theme in &chain {
        entered.push(build.ctx.enter_theme(theme));
    }
    let result = apply(build);
    for outer in entered.into_iter().rev() {
        build.ctx.leave_theme(outer);
    }
    result
}

/// `inAncestorThemes(build, node, apply)` where `apply` also writes the graph.
pub fn in_ancestor_themes_mut<T, F>(
    g: &mut Graph,
    build: &mut Build,
    node_id: &str,
    apply: F,
) -> Result<T, String>
where
    F: FnOnce(&mut Graph, &mut Build) -> Result<T, String>,
{
    let chain = ancestor_theme_chain(g, build, node_id)?;
    let mut entered = Vec::with_capacity(chain.len());
    for theme in &chain {
        entered.push(build.ctx.enter_theme(theme));
    }
    let result = apply(g, build);
    for outer in entered.into_iter().rev() {
        build.ctx.leave_theme(outer);
    }
    result
}

/// `populateInstances(build)`.
pub fn populate_instances(g: &mut Graph, build: &mut Build) -> Result<(), String> {
    let mut done = Vec::new();
    let mut index = 0;
    while index < build.instances.len() {
        let id = build.instances[index].0.clone();
        populate(g, build, &mut done, &id)?;
        index += 1;
    }
    Ok(())
}
