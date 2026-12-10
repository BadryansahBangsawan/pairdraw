//! Icon layers (`packages/pen/src/icons.ts`) as the parity driver reads them: with no icon source,
//! so an icon is an empty frame and an icon inside a component is an instance of an empty icon
//! component, made per glyph and size on an "Icons" page.

use js_value::JsValue;
use scene_graph::instance_fields::INSTANCE_SYNC_PROPS;
use scene_graph::scene::Graph;
use scene_graph::scene::instances::CloneMode;
use scene_graph::types::{JsString, decode_node_patch};

use super::js::{get, n, number_at, obj, s, set, stringify, text_at};
use super::vars::{resolve_optional_number, resolve_string};
use super::{Build, load, store};

fn js(id: &str) -> JsString {
    crate::read::js::key(id)
}

fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

fn patch(value: &JsValue) -> Result<scene_graph::types::NodePatch, String> {
    decode_node_patch(&js_value::to_marker_json(value))
}

/// `insideComponent(graph, parentId)`.
pub fn inside_component(g: &Graph, parent_id: &str) -> Result<bool, String> {
    let mut current = Some(parent_id.to_owned());
    while let Some(id) = current {
        if g.node(&js(&id)).is_none() {
            return Ok(false);
        }
        let node = load(g, &id)?;
        if matches!(
            text_at(&node, "type").as_deref(),
            Some("COMPONENT" | "COMPONENT_SET")
        ) {
            return Ok(true);
        }
        current = text_at(&node, "parentId");
    }
    Ok(false)
}

fn truthy_text(value: &Option<String>) -> bool {
    value.as_deref().is_some_and(|t| !t.is_empty())
}

/// `drawIcon(node, pen, build)` with no icon source: the layer loses its fill and layers.
fn draw_icon(g: &mut Graph, id: &str, pen: &JsValue, build: &mut Build) -> Result<(), String> {
    let mut node = load(g, id)?;
    set(&mut node, "fills", JsValue::Array(Vec::new()));
    store(g, &node)?;
    for child in g.get_children(&js(id)) {
        g.delete_node(&child)?;
    }
    let ctx = &mut build.ctx;
    let library = resolve_string(get(pen, "library"), ctx);
    let icon = resolve_string(get(pen, "icon"), ctx);
    let size = js_min(
        number_at(&node, "width").unwrap_or(f64::NAN),
        number_at(&node, "height").unwrap_or(f64::NAN),
    );
    let name = match (&library, &icon) {
        (Some(l), Some(i)) if !l.is_empty() && !i.is_empty() => crate::assets::icon_name(l, i),
        _ => None,
    };
    if !truthy_text(&library) || name.is_none() || size <= 0.0 {
        return Ok(());
    }
    // `iconOptions(library, resolveOptionalNumber(pen.weight))`: the weight resolves even though
    // no icon source draws it.
    resolve_optional_number(get(pen, "weight"), ctx);
    Ok(())
}

/// `iconComponent(build, pen, width, height)`.
fn icon_component(
    g: &mut Graph,
    pen: &JsValue,
    width: f64,
    height: f64,
    build: &mut Build,
) -> Result<String, String> {
    let ctx = &mut build.ctx;
    let library = resolve_string(get(pen, "library"), ctx).unwrap_or_default();
    let icon = resolve_string(get(pen, "icon"), ctx).unwrap_or_default();
    let weight =
        crate::assets::icon_weight(&library, resolve_optional_number(get(pen, "weight"), ctx));
    let options = weight
        .map(|w| format!("/{}", stringify(&obj(vec![("wght", n(w))]))))
        .unwrap_or_default();
    let key = format!(
        "{library}/{icon}/{}x{}{options}",
        js_json::number_to_string(width),
        js_json::number_to_string(height)
    );
    if let Some((_, id)) = build.icon_components.iter().find(|(k, _)| *k == key) {
        return Ok(id.clone());
    }
    let page = match &build.icon_page_id {
        Some(page) => page.clone(),
        None => {
            let page = crate::read::js::units_text(&g.add_page(&js("Icons"))?.0);
            build.icon_page_id = Some(page.clone());
            page
        }
    };
    let mut end = 0.0;
    for (_, id) in &build.icon_components {
        let placed = if g.node(&js(id)).is_some() {
            Some(load(g, id)?)
        } else {
            None
        };
        let x = placed
            .as_ref()
            .and_then(|p| number_at(p, "x"))
            .unwrap_or(0.0);
        let w = placed
            .as_ref()
            .and_then(|p| number_at(p, "width"))
            .unwrap_or(0.0);
        end = js_max(end, x + w);
    }
    let x = if build.icon_components.is_empty() {
        0.0
    } else {
        end + 16.0
    };
    let fields = obj(vec![
        ("name", s(&key)),
        ("x", n(x)),
        ("width", n(width)),
        ("height", n(height)),
        (
            "fills",
            JsValue::Array(vec![obj(vec![
                ("type", s("SOLID")),
                ("color", super::js::black()),
                ("opacity", n(1.0)),
                ("visible", JsValue::Bool(true)),
            ])]),
        ),
    ]);
    let component = g.create_node("COMPONENT", &js(&page), &patch(&fields)?)?.0;
    let component = crate::read::js::units_text(&component);
    // writeIconOrigin
    let origin_weight = resolve_optional_number(get(pen, "weight"), &mut build.ctx);
    let mut origin = Vec::new();
    if !library.is_empty() {
        origin.push(("library", s(&library)));
    }
    origin.push(("icon", s(&icon)));
    if let Some(w) = origin_weight {
        origin.push(("weight", n(w)));
    }
    let mut node = load(g, &component)?;
    let key_name = "pen/pen/iconOrigin";
    let mut plugin: Vec<JsValue> = super::js::array_at(&node, "pluginData")
        .unwrap_or(&[])
        .iter()
        .filter(|item| text_at(item, "key").as_deref() != Some(key_name))
        .cloned()
        .collect();
    plugin.push(obj(vec![
        ("pluginId", s("pen")),
        ("key", s(key_name)),
        ("value", s(&stringify(&obj(origin)))),
    ]));
    set(&mut node, "pluginData", JsValue::Array(plugin));
    store(g, &node)?;
    draw_icon(g, &component, pen, build)?;
    build.icon_components.push((key, component.clone()));
    Ok(component)
}

/// `useIconComponent(node, pen, build)` with no icon source: no glyphs to recolor.
fn use_icon_component(
    g: &mut Graph,
    id: &str,
    pen: &JsValue,
    build: &mut Build,
) -> Result<(), String> {
    let mut node = load(g, id)?;
    set(&mut node, "fills", JsValue::Array(Vec::new()));
    store(g, &node)?;
    let own = load(g, id)?;
    let width = number_at(&own, "width").unwrap_or(f64::NAN);
    let height = number_at(&own, "height").unwrap_or(f64::NAN);
    let component = icon_component(g, pen, width, height, build)?;
    let current = text_at(&own, "componentId").filter(|c| !c.is_empty());
    match current {
        None => {
            g.update_node(&js(id), patch(&obj(vec![("componentId", s(&component))]))?)?;
            g.populate_instance_children(&js(id), &js(&component), CloneMode::Deep)?;
        }
        Some(_) => {
            let main = g
                .instance_main_component(&js(id))
                .map(|m| crate::read::js::units_text(&m.0));
            if main.as_deref() != Some(component.as_str()) {
                g.swap_instance_component(&js(id), &js(&component), true, false)?;
                g.record_instance_override(&js(id), &[js("name")])?;
            }
            // A component with no glyphs never shows a replaced one.
        }
    }
    // keepOwnFields
    let source = if g.node(&js(&component)).is_some() {
        Some(load(g, &component)?)
    } else {
        None
    };
    let differing: Vec<&str> = INSTANCE_SYNC_PROPS
        .iter()
        .copied()
        .filter(|f| get(&own, f) != source.as_ref().and_then(|c| get(c, f)))
        .collect();
    if differing.is_empty() {
        return Ok(());
    }
    let picked = obj(differing
        .iter()
        .filter_map(|f| get(&own, f).map(|v| (*f, v.clone())))
        .collect());
    g.update_node(&js(id), patch(&picked)?)?;
    let list: Vec<JsString> = differing.iter().map(|f| js(f)).collect();
    g.record_instance_override(&js(id), &list)
}

/// `drawIconLayer(node, pen, build)`.
pub fn draw_icon_layer(
    g: &mut Graph,
    id: &str,
    pen: &JsValue,
    build: &mut Build,
) -> Result<(), String> {
    let node = load(g, id)?;
    if text_at(&node, "type").as_deref() == Some("INSTANCE") {
        use_icon_component(g, id, pen, build)
    } else {
        draw_icon(g, id, pen, build)
    }
}

/// `removeUnusedIconComponents(build)`.
pub fn remove_unused_icon_components(g: &mut Graph, build: &mut Build) -> Result<(), String> {
    let mut kept = Vec::new();
    for (key, id) in std::mem::take(&mut build.icon_components) {
        if !g.get_instances(&js(&id)).is_empty() {
            kept.push((key, id));
            continue;
        }
        g.delete_node(&js(&id))?;
    }
    build.icon_components = kept;
    Ok(())
}
