//! Icon layers (`packages/pen/src/icons.ts`) as the parity driver reads them: with no icon source,
//! so an icon is an empty frame and an icon inside a component is an instance of an empty icon
//! component, made per glyph and size on an "Icons" page.

use js_value::JsValue;
use scene_graph::instance_fields::INSTANCE_SYNC_PROPS;
use scene_graph::scene::Graph;
use scene_graph::scene::instances::CloneMode;
use scene_graph::types::{JsString, decode_node_patch};

use super::js::{get, js_string, n, number_at, obj, s, set, stringify, text_at};
use super::vars::{VarContext, is_var_ref, resolve_optional_number};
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

/// Callback matching `PenIconSource.draw(graph, parentId, name, size, color, options)`.
pub type IconDrawFn =
    fn(&mut Graph, &str, &str, f64, &JsValue, Option<f64>) -> Result<bool, String>;

fn solid_color_of(node: &JsValue) -> JsValue {
    super::js::array_at(node, "fills")
        .unwrap_or(&[])
        .iter()
        .find(|f| text_at(f, "type").as_deref() == Some("SOLID"))
        .and_then(|f| get(f, "color").cloned())
        .unwrap_or_else(super::js::black)
}

/// `drawIcon(node, pen, build)` (`icons.ts:31`).
pub fn draw_icon(g: &mut Graph, id: &str, pen: &JsValue, build: &mut Build) -> Result<(), String> {
    let mut node = load(g, id)?;
    let color = solid_color_of(&node);
    let width = number_at(&node, "width").unwrap_or(f64::NAN);
    let height = number_at(&node, "height").unwrap_or(f64::NAN);
    set(&mut node, "fills", JsValue::Array(Vec::new()));
    store(g, &node)?;
    for child in g.get_children(&js(id)) {
        g.delete_node(&child)?;
    }
    let ctx = &mut build.ctx;
    let library = resolved_optional_text(get(pen, "library"), ctx);
    let icon = resolved_optional_text(get(pen, "icon"), ctx);
    let size = js_min(width, height);
    let name = match (&library, &icon) {
        (Some(l), Some(i)) if !l.is_empty() && !i.is_empty() => crate::assets::icon_name(l, i),
        _ => None,
    };
    if !truthy_text(&library) || name.is_none() || size <= 0.0 {
        return Ok(());
    }
    let library_str = library.unwrap_or_default();
    let name_str = name.unwrap_or_default();
    let weight = crate::assets::icon_weight(
        &library_str,
        resolve_optional_number(get(pen, "weight"), ctx),
    );
    let Some(draw_fn) = build.icons else {
        return Ok(());
    };
    if !draw_fn(g, id, &name_str, size, &color, weight)? {
        return Ok(());
    }
    let dx = (width - size) / 2.0;
    let dy = (height - size) / 2.0;
    for child in g.get_children(&js(id)) {
        let child_id = crate::read::js::units_text(&child.0);
        let glyph = load(g, &child_id)?;
        let gx = number_at(&glyph, "x").unwrap_or(0.0);
        let gy = number_at(&glyph, "y").unwrap_or(0.0);
        g.update_node(
            &child,
            patch(&obj(vec![("x", n(gx + dx)), ("y", n(gy + dy))]))?,
        )?;
    }
    Ok(())
}

/// A field as `resolveString(value, ctx)`: a null or missing value names nothing, where
/// `js_string` would have read a literal icon called "null".
fn resolved_optional_text(value: Option<&JsValue>, ctx: &mut VarContext) -> Option<String> {
    match value {
        None | Some(JsValue::Null) | Some(JsValue::Undefined) => None,
        Some(text) if is_var_ref(text) => Some(ctx.resolve_string_ref(&js_string(text))),
        Some(other) => Some(js_string(other)),
    }
}

/// A field as `resolveString(value, ctx) ?? ''` reads it: a null or missing value is no text,
/// where `js_string` would have written "null" into the component's name and origin.
fn resolved_text(value: Option<&JsValue>, ctx: &mut VarContext) -> String {
    match value {
        None | Some(JsValue::Null) | Some(JsValue::Undefined) => String::new(),
        Some(text) if is_var_ref(text) => ctx.resolve_string_ref(&js_string(text)),
        Some(other) => js_string(other),
    }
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
    let library = resolved_text(get(pen, "library"), ctx);
    let icon = resolved_text(get(pen, "icon"), ctx);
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

fn read_icon_tint(glyph: &JsValue) -> Vec<String> {
    let entries = super::js::array_at(glyph, "pluginData").unwrap_or(&[]);
    let Some(entry) = entries.iter().find(|e| {
        matches!(
            text_at(e, "pluginId").as_deref(),
            Some("pairdraw" | "open-pencil")
        ) && text_at(e, "key").as_deref() == Some("iconTint")
    }) else {
        return Vec::new();
    };
    let Some(raw) = text_at(entry, "value") else {
        return Vec::new();
    };
    let units: Vec<u16> = raw.encode_utf16().collect();
    let Some(parsed) = js_json::parse(&units) else {
        return Vec::new();
    };
    let Ok(val) = js_value::from_json(&parsed) else {
        return Vec::new();
    };
    match val {
        JsValue::Array(items) => items
            .iter()
            .filter_map(|v| match v {
                JsValue::String(u) => {
                    let s = crate::read::js::units_text(u);
                    matches!(s.as_str(), "fill" | "stroke").then_some(s)
                }
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn js_equal(a: &JsValue, b: &JsValue) -> bool {
    match (a, b) {
        (JsValue::Undefined, JsValue::Undefined) | (JsValue::Null, JsValue::Null) => true,
        (JsValue::Bool(x), JsValue::Bool(y)) => x == y,
        (JsValue::Number(x), JsValue::Number(y)) => x == y || (x.is_nan() && y.is_nan()),
        (JsValue::String(x), JsValue::String(y)) => x == y,
        (JsValue::Array(xs), JsValue::Array(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| js_equal(x, y))
        }
        (JsValue::Object(xo), JsValue::Object(yo)) => {
            xo.len() == yo.len()
                && xo
                    .iter()
                    .all(|(k, xv)| yo.get(k).is_some_and(|yv| js_equal(xv, yv)))
        }
        _ => a == b,
    }
}

fn recolor_glyph(g: &mut Graph, instance_id: &str, color: &JsValue) -> Result<(), String> {
    for child in g.get_children(&js(instance_id)) {
        let child_id = crate::read::js::units_text(&child.0);
        let glyph = load(g, &child_id)?;
        let tint = read_icon_tint(&glyph);
        let orig_fills = super::js::array_at(&glyph, "fills").unwrap_or(&[]);
        let orig_strokes = super::js::array_at(&glyph, "strokes").unwrap_or(&[]);
        let fills: Vec<JsValue> = if tint.iter().any(|t| t == "fill") {
            orig_fills
                .iter()
                .map(|f| {
                    let mut copy = f.clone();
                    set(&mut copy, "color", color.clone());
                    copy
                })
                .collect()
        } else {
            orig_fills.to_vec()
        };
        let strokes: Vec<JsValue> = if tint.iter().any(|t| t == "stroke") {
            orig_strokes
                .iter()
                .map(|st| {
                    let mut copy = st.clone();
                    set(&mut copy, "color", color.clone());
                    copy
                })
                .collect()
        } else {
            orig_strokes.to_vec()
        };
        let mut changed = Vec::new();
        if fills.len() != orig_fills.len()
            || !fills.iter().zip(orig_fills).all(|(a, b)| js_equal(a, b))
        {
            changed.push(js("fills"));
        }
        if strokes.len() != orig_strokes.len()
            || !strokes
                .iter()
                .zip(orig_strokes)
                .all(|(a, b)| js_equal(a, b))
        {
            changed.push(js("strokes"));
        }
        if changed.is_empty() {
            continue;
        }
        g.update_node(
            &child,
            patch(&obj(vec![
                ("fills", JsValue::Array(fills)),
                ("strokes", JsValue::Array(strokes)),
            ]))?,
        )?;
        g.record_instance_override(&child, &changed)?;
    }
    Ok(())
}

fn shows_replaced_glyph(g: &Graph, copy_id: &str, source_id: &str) -> Result<bool, String> {
    let source_children = g.get_children(&js(source_id));
    for child in g.get_children(&js(copy_id)) {
        let child_id = crate::read::js::units_text(&child.0);
        let glyph = load(g, &child_id)?;
        let cid = text_at(&glyph, "componentId").filter(|c| !c.is_empty());
        let Some(cid) = cid else {
            return Ok(true);
        };
        if !source_children.iter().any(|sc| sc == &js(&cid)) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `useIconComponent(node, pen, build)` (`icons.ts:148`).
pub fn use_icon_component(
    g: &mut Graph,
    id: &str,
    pen: &JsValue,
    build: &mut Build,
) -> Result<(), String> {
    let mut node = load(g, id)?;
    let color = solid_color_of(&node);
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
        Some(curr_cid) => {
            let main = g
                .instance_main_component(&js(id))
                .map(|m| crate::read::js::units_text(&m.0));
            if main.as_deref() != Some(component.as_str()) {
                g.swap_instance_component(&js(id), &js(&component), true, false)?;
                g.record_instance_override(&js(id), &[js("name")])?;
            } else if shows_replaced_glyph(g, id, &curr_cid)? {
                for child in g.get_children(&js(id)) {
                    g.delete_node(&child)?;
                }
                g.populate_instance_children(&js(id), &js(&curr_cid), CloneMode::Deep)?;
            }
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
    if !differing.is_empty() {
        let picked = obj(differing
            .iter()
            .filter_map(|f| get(&own, f).map(|v| (*f, v.clone())))
            .collect());
        g.update_node(&js(id), patch(&picked)?)?;
        let list: Vec<JsString> = differing.iter().map(|f| js(f)).collect();
        g.record_instance_override(&js(id), &list)?;
    }
    recolor_glyph(g, id, &color)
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
