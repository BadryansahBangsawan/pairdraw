//! The lint tools (`tools/analyze/lint.ts`): `lint` and `lint_fix`, on slice E7's linter
//! (`crate::e7::lint`) and its `editorApplyLintFixes` operation.

use js_json::Json;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::fields::PatchExt;
use scene_graph::types::{JsString, NodeField, NodePatch, NodeType, Slot};
use sg_script::read::{field, node_fields};

use super::args;
use super::host::Host;
use crate::R;
use crate::e7::fixes::{can_bind, can_restructure};
use crate::e7::lint::{LintOptions, lint as run_linter};
use crate::e8::value::{V, decode, node_object, obj, s, units};

/// `Object.keys(allRules)` (`lint/rules/index.ts`), as the schema's picklist reads it.
pub const ALL_RULES: [&str; 23] = [
    "no-hardcoded-colors",
    "no-unbound-token-values",
    "no-default-names",
    "prefer-auto-layout",
    "consistent-spacing",
    "consistent-radius",
    "color-contrast",
    "touch-target-size",
    "text-style-required",
    "min-text-size",
    "no-hidden-layers",
    "no-deeply-nested",
    "no-empty-frames",
    "pixel-perfect",
    "no-groups",
    "effect-style-required",
    "no-mixed-styles",
    "no-detached-instances",
    "design-memory-colors",
    "design-memory-fonts",
    "design-memory-font-sizes",
    "design-memory-spacing",
    "design-memory-radius",
];

/// `Object.keys(presets)` (`lint/presets.ts`).
pub const PRESETS: [&str; 3] = ["recommended", "strict", "accessibility"];

fn member<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    match value {
        Json::Obj(entries) => field(entries, key),
        _ => None,
    }
}

fn json_text(value: Option<&Json>) -> String {
    match value {
        Some(Json::Str(units_of)) => String::from_utf16_lossy(units_of),
        _ => String::new(),
    }
}

/// `runLint(figma, scope)`: the linter's messages, as `runLinter` encodes them.
fn messages(host: &mut Host<'_>, input: &JsValue) -> R<Vec<Json>> {
    host.fresh()?;
    let ids = args::texts(input, "ids").unwrap_or_default();
    let roots = if ids.is_empty() {
        vec![host.current_page()?]
    } else {
        ids.iter()
            .map(|id| JsString::from(String::from_utf16_lossy(id).as_str()))
            .collect()
    };
    let options = LintOptions {
        preset: Some(
            args::text(input, "preset")
                .map(|preset| String::from_utf16_lossy(&preset))
                .unwrap_or_else(|| "recommended".to_owned()),
        ),
        rules: args::texts(input, "rules").map(|rules| {
            rules
                .iter()
                .map(|rule| String::from_utf16_lossy(rule))
                .collect()
        }),
        root_ids: roots,
        ..LintOptions::default()
    };
    let encoded: Vec<u16> = run_linter(host.g, &options)?.encode_utf16().collect();
    let parsed =
        js_json::parse(&encoded).ok_or_else(|| "InvalidOp: unreadable lint result".to_owned())?;
    match member(&parsed, "messages") {
        Some(Json::Arr(items)) => Ok(items.clone()),
        _ => Ok(Vec::new()),
    }
}

fn count(messages: &[Json], severity: &str) -> f64 {
    messages
        .iter()
        .filter(|message| json_text(member(message, "severity")) == severity)
        .count() as f64
}

/// `safeFixes(messages).length`: the findings whose `fix` applies as they are.
fn fixable(messages: &[Json]) -> f64 {
    messages
        .iter()
        .filter(|message| member(message, "fix").is_some())
        .count() as f64
}

fn severity_rank(message: &Json) -> u8 {
    match json_text(member(message, "severity")).as_str() {
        "error" => 0,
        "warning" => 1,
        _ => 2,
    }
}

/// `array.slice(0, limit)`: `limit` through `ToIntegerOrInfinity`, as `slice` reads it.
pub(super) fn head<T: Clone>(items: &[T], limit: f64) -> Vec<T> {
    let end = if limit.is_nan() {
        0.0
    } else {
        let n = limit.trunc();
        if n >= 0.0 {
            n.min(items.len() as f64)
        } else {
            (items.len() as f64 + n).max(0.0)
        }
    };
    items[..end as usize].to_vec()
}

/// `describeMessage(message)`.
fn describe(message: &Json) -> V {
    let path = match member(message, "nodePath") {
        Some(Json::Arr(items)) => items
            .iter()
            .map(|item| json_text(Some(item)))
            .collect::<Vec<_>>()
            .join(" / "),
        _ => String::new(),
    };
    let value = |key: &str| member(message, key).map_or(V::Undef, |json| decode(json, true));
    obj(vec![
        ("rule", value("ruleId")),
        ("severity", value("severity")),
        ("message", value("message")),
        ("node_id", value("nodeId")),
        ("node_name", value("nodeName")),
        ("path", V::Str(units(&path))),
        ("suggest", value("suggest")),
        ("fix", value("fix")),
        ("suggestions", value("suggestions")),
    ])
}

fn summary(messages: &[Json]) -> V {
    obj(vec![
        ("errors", V::Num(count(messages, "error"))),
        ("warnings", V::Num(count(messages, "warning"))),
        ("info", V::Num(count(messages, "info"))),
    ])
}

/// `lint`: the findings, sorted by severity, the first `limit` of them.
pub fn lint(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let mut messages = messages(host, input)?;
    let limit = args::num(input, "limit").unwrap_or(30.0);
    messages.sort_by_key(severity_rank);
    let mut fields = vec![
        ("errors", V::Num(count(&messages, "error"))),
        ("warnings", V::Num(count(&messages, "warning"))),
        ("info", V::Num(count(&messages, "info"))),
        ("fixable", V::Num(fixable(&messages))),
        (
            "issues",
            V::Arr(head(&messages, limit).iter().map(describe).collect()),
        ),
    ];
    if messages.len() as f64 > limit {
        fields.push(("truncated", V::Num(messages.len() as f64 - limit)));
    }
    Ok(obj(fields))
}

/// `lintFixRequests`: one `{nodeId, fix}` per finding, its own fix or (with `suggestions`) its
/// first suggestion.
fn lint_fix_requests(messages: &[Json], suggestions: bool) -> Vec<(JsString, Json)> {
    let mut requests = Vec::new();
    for message in messages {
        let fix = member(message, "fix").or_else(|| {
            suggestions
                .then(|| member(message, "suggestions"))
                .flatten()
                .and_then(|list| match list {
                    Json::Arr(items) => items.first(),
                    _ => None,
                })
        });
        let (Some(Json::Str(node_id)), Some(fix)) = (member(message, "nodeId"), fix) else {
            continue;
        };
        requests.push((JsString(node_id.clone()), fix.clone()));
    }
    requests
}

/// `Reflect.get(node, key) !== value`, over the raw layer's fields.
fn same_value(value: &V, expected: &Json) -> bool {
    match (value, expected) {
        (V::Num(a), Json::Num(b)) => a == b,
        (V::Str(a), Json::Str(b)) => a == b,
        (V::Bool(a), Json::Bool(b)) => a == b,
        (V::Null, Json::Null) => true,
        _ => false,
    }
}

fn ancestors(g: &Graph, id: &JsString) -> Vec<JsString> {
    let mut out = Vec::new();
    let mut current = g.node(id).and_then(|n| crate::truthy_parent(n).cloned());
    while let Some(parent) = current {
        current = g
            .node(&parent)
            .and_then(|n| crate::truthy_parent(n).cloned());
        out.push(parent);
    }
    out
}

/// `applyLintFixes(graphFixTarget(graph), requests)` (`lint/fixes.ts:107`): the graph written
/// directly, without the app's layout pass, as the headless tool writes it.
fn apply_fixes(g: &mut Graph, requests: &[(JsString, Json)]) -> R<(f64, Vec<JsString>)> {
    let mut updates: Vec<(JsString, NodePatch)> = Vec::new();
    let mut conversions: Vec<JsString> = Vec::new();
    let mut deletions: Vec<JsString> = Vec::new();
    let mut components: Vec<JsString> = Vec::new();
    let mut changed: Vec<JsString> = Vec::new();
    let mut applied = 0.0;
    for (id, fix) in requests {
        let Json::Obj(entries) = fix else { continue };
        let Some(node) = g.node(id) else {
            continue;
        };
        let raw = node_object(node);
        match json_text(field(entries, "kind")).as_str() {
            "bind-variable" => {
                let path = json_text(field(entries, "path"));
                let Some(Json::Str(variable_id)) = field(entries, "variableId") else {
                    continue;
                };
                let variable_id = JsString(variable_id.clone());
                if !can_bind(g, node, &path, &variable_id)? {
                    continue;
                }
                g.bind_variable(id, &path, &variable_id)?;
                // As `editDocument`'s `syncEditedComponents`: a bound field changed inside a
                // component syncs its instances and lays their pages out like a set fix.
                if let Some(component) =
                    g.closest(id, &mut |_, node| Ok(crate::kind(node) == "COMPONENT"))?
                    && !components.contains(&component)
                {
                    components.push(component);
                }
            }
            "set" => {
                let Some(Json::Obj(changes)) = field(entries, "changes") else {
                    continue;
                };
                let kept: Vec<(Vec<u16>, Json)> = changes
                    .iter()
                    .filter(|(key, value)| {
                        !same_value(&raw.get(&String::from_utf16_lossy(key)), value)
                    })
                    .cloned()
                    .collect();
                if kept.is_empty() {
                    continue;
                }
                let op: Vec<(Vec<u16>, Json)> = vec![(units("changes"), Json::Obj(kept))];
                let patch = node_fields(&op, "changes")?;
                // The graph's own component sync follows an edit: the instance that inherits the
                // changed field takes it, as `editDocument`'s drain does.
                if let Some(component) =
                    g.closest(id, &mut |_, node| Ok(crate::kind(node) == "COMPONENT"))?
                    && !components.contains(&component)
                {
                    components.push(component);
                }
                match updates.iter_mut().find(|(u, _)| u == id) {
                    Some(entry) => entry.1 = entry.1.spread(&patch),
                    None => updates.push((id.clone(), patch)),
                }
            }
            "convert-to-frame" => {
                if !raw.get("type").same(&s("GROUP"))
                    || conversions.contains(id)
                    || !can_restructure(g, node)
                {
                    continue;
                }
                conversions.push(id.clone());
            }
            "delete" => {
                if raw.get("visible").truthy()
                    || deletions.contains(id)
                    || !can_restructure(g, node)
                {
                    continue;
                }
                deletions.push(id.clone());
                if let Some(parent) = g
                    .node(id)
                    .and_then(|node| node.parent_id.value().cloned().flatten())
                    && !changed.contains(&parent)
                {
                    changed.push(parent);
                }
            }
            _ => continue,
        }
        if !changed.contains(id) {
            changed.push(id.clone());
        }
        applied += 1.0;
    }
    for (id, patch) in updates {
        g.update_node(&id, patch)?;
    }
    for id in conversions {
        // `graph.updateNode(nodeId, { type: 'FRAME' })`, the only change `convertToFrame` makes.
        g.update_node(
            &id,
            NodePatch(vec![NodeField::Type(Slot::Value(NodeType::Frame))]),
        )?;
    }
    let roots: Vec<JsString> = deletions
        .iter()
        .filter(|id| g_ancestors_clear(g, id, &deletions))
        .cloned()
        .collect();
    for id in roots {
        g.delete_node(&id)?;
    }
    if !components.is_empty() {
        components.sort_by_key(|id| ancestors(g, id).len());
        g.sync_instances_together(&components)?;
        // `syncEditedComponents`: sync the instances, then lay out the pages that changed (the
        // edited subtrees, their components and those components' instances).
        let mut pages: Vec<JsString> = Vec::new();
        let add_page = |id: &JsString, pages: &mut Vec<JsString>| {
            if let Some(page) = g.page_of(id)
                && !pages.contains(&page)
            {
                pages.push(page);
            }
        };
        for id in &changed {
            add_page(id, &mut pages);
        }
        for component in &components {
            add_page(component, &mut pages);
            for instance in g.get_instances(component) {
                add_page(&instance, &mut pages);
            }
        }
        let mut state = crate::layout::State::default();
        if pages.is_empty() {
            crate::layout::compute_all_layouts(&mut state, g, None)?;
        } else {
            for page in &pages {
                crate::layout::compute_all_layouts(&mut state, g, Some(page))?;
            }
        }
    }
    Ok((applied, changed))
}

fn g_ancestors_clear(g: &Graph, id: &JsString, deletions: &[JsString]) -> bool {
    !ancestors(g, id)
        .iter()
        .any(|parent| deletions.contains(parent))
}

/// `lint_fix`: apply each finding's fix, then report what remains.
pub fn lint_fix(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let found = messages(host, input)?;
    let requests = lint_fix_requests(&found, args::boolean(input, "suggestions").unwrap_or(false));
    let (applied, changed) = apply_fixes(host.g, &requests)?;
    // `lint_fix` reads `figma.graph` again for what remains, which flushes the layout its direct
    // graph edits queued (`applyLintFixes` writes the graph without the editor's API).
    host.layout_after_direct_edits(&changed)?;
    let remaining = summary(&messages(host, input)?);
    Ok(obj(vec![
        ("applied", V::Num(applied)),
        ("remaining", remaining),
    ]))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use scene_graph::scene::Graph;
    use scene_graph::scene::variables::{VarType, VarValue};
    use scene_graph::types::{JsString, NodePatch};

    use super::apply_fixes;

    #[test]
    fn a_bind_variable_fix_in_a_component_syncs_its_instance() {
        let next_id = Rc::new(RefCell::new(0u32));
        let id_gen: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            let mut next = next_id.borrow_mut();
            let id = format!("0:{}", *next);
            *next += 1;
            id
        }));
        let mut g = Graph::new(id_gen).expect("graph");
        let page = g.get_pages(false)[0].clone();
        let component = g
            .create_node(
                "COMPONENT",
                &page,
                &scene_graph::types::decode_node_patch(
                    r#"{"name":"Comp","width":100,"height":100}"#,
                )
                .expect("component props"),
            )
            .expect("component");
        let child = g
            .create_node(
                "RECTANGLE",
                &component,
                &scene_graph::types::decode_node_patch(
                    r#"{"name":"Part","width":20,"height":20,"cornerRadius":8}"#,
                )
                .expect("child props"),
            )
            .expect("child");
        let collection = g
            .create_collection(JsString::from("C"))
            .expect("collection");
        let variable = g
            .create_variable(
                JsString::from("radius"),
                VarType::Float,
                collection,
                Some(VarValue::Num(8.0)),
            )
            .expect("variable");
        let instance = g
            .create_instance(&component, &page, &NodePatch(Vec::new()))
            .expect("instance creates")
            .expect("instance");
        let instance_child = g
            .node(&instance)
            .and_then(|node| node.child_ids.value().cloned())
            .and_then(|ids| ids.first().cloned())
            .expect("instance child");
        let variable_name = String::from_utf16_lossy(&variable.0);
        let request = format!(
            r#"{{"kind":"bind-variable","path":"cornerRadius","variableId":"{variable_name}","variableName":"radius"}}"#
        );
        let units: Vec<u16> = request.encode_utf16().collect();
        let json = js_json::parse(&units).expect("request json");
        let (applied, _) = apply_fixes(&mut g, &[(child.clone(), json)]).expect("fix applies");
        assert_eq!(applied, 1.0);
        for id in [child, instance_child] {
            let bound = g
                .node(&id)
                .and_then(|node| node.bound_variables.value().cloned())
                .and_then(|bound| bound.get("cornerRadius").cloned());
            assert_eq!(
                bound,
                Some(variable.clone()),
                "the fix binds cornerRadius on the component child and its instance child"
            );
        }
    }

    #[test]
    fn a_component_sync_relayout_measures_empty_text_with_the_process_faces() {
        use super::super::font_state::test_source;
        test_source::load_bundled("Inter", "Regular");
        let next_id = Rc::new(RefCell::new(0u32));
        let id_gen: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            let mut next = next_id.borrow_mut();
            let id = format!("0:{}", *next);
            *next += 1;
            id
        }));
        let mut g = Graph::new(id_gen).expect("graph");
        let page = g.get_pages(false)[0].clone();
        let component = g
            .create_node(
                "COMPONENT",
                &page,
                &scene_graph::types::decode_node_patch(
                    r#"{"name":"Comp","width":100,"height":100,"layoutMode":"HORIZONTAL","paddingLeft":8,"paddingRight":8,"paddingTop":8,"paddingBottom":8,"primaryAxisSizing":"HUG","counterAxisSizing":"HUG"}"#,
                )
                .expect("component props"),
            )
            .expect("component");
        let text = g
            .create_node(
                "TEXT",
                &component,
                &scene_graph::types::decode_node_patch(
                    r#"{"name":"Label","text":"","fontFamily":"Inter","fontSize":32,"width":0,"height":0,"textAutoResize":"WIDTH_AND_HEIGHT"}"#,
                )
                .expect("text props"),
            )
            .expect("text");
        let child = g
            .create_node(
                "RECTANGLE",
                &component,
                &scene_graph::types::decode_node_patch(
                    r#"{"name":"Part","width":10,"height":10,"cornerRadius":8}"#,
                )
                .expect("child props"),
            )
            .expect("child");
        let collection = g
            .create_collection(JsString::from("C"))
            .expect("collection");
        let variable = g
            .create_variable(
                JsString::from("radius"),
                VarType::Float,
                collection,
                Some(VarValue::Num(8.0)),
            )
            .expect("variable");
        g.create_instance(&component, &page, &NodePatch(Vec::new()))
            .expect("instance creates")
            .expect("instance");
        let variable_name = String::from_utf16_lossy(&variable.0);
        let request = format!(
            r#"{{"kind":"bind-variable","path":"cornerRadius","variableId":"{variable_name}","variableName":"radius"}}"#
        );
        let units: Vec<u16> = request.encode_utf16().collect();
        let json = js_json::parse(&units).expect("request json");
        let (applied, _) = apply_fixes(&mut g, &[(child, json)]).expect("fix applies");
        assert_eq!(applied, 1.0);
        let height = g.node(&text).and_then(|node| node.height.value().copied());
        assert_eq!(height, Some(39.0), "Inter Regular measures empty 32px text");
        let component_height = g
            .node(&component)
            .and_then(|node| node.height.value().copied());
        assert_eq!(component_height, Some(55.0), "8 + 39 + 8");
    }
}
