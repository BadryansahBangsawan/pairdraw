//! `createAnnotation` and `applyAnnotation` (`packages/pen/src/annotations.ts`): pen.dev's note,
//! prompt and context cards as FigJam sticky notes.

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::sticky::{
    STICKY_SIZE, STICKY_WIDE_WIDTH, StickyContent, default_sticky_color, sticky_color,
    sticky_scale, sticky_width,
};

use super::js::{get, given, n, number_at, obj, s, set, text_at};
use super::props::{apply_pen_plugin_data, bind_if_var, parse_size};
use super::vars::{resolve_boolean, resolve_number};
use super::{Build, load, set_entry, store};

const MIN_SCALE: f64 = 0.25;
const MAX_SCALE: f64 = 4.0;

fn annotation_color(kind: &str) -> Option<[f64; 4]> {
    match kind {
        "note" => sticky_color("yellow"),
        "prompt" => sticky_color("blue"),
        "context" => sticky_color("gray"),
        _ => None,
    }
}

/// `Math.min(a, b)` and `Math.max(a, b)`: NaN wins.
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

/// `createAnnotation({...fields, id}, parentId, build)`.
pub fn create_annotation(
    g: &mut Graph,
    pen: &JsValue,
    id: &str,
    parent_id: &str,
    build: &mut Build,
) -> Result<String, String> {
    // stickyShape
    let size = parse_size(get(pen, "width"), STICKY_SIZE, &mut build.ctx);
    let width = if size.sizing == "FIXED" && size.value > 0.0 {
        size.value
    } else {
        STICKY_SIZE
    };
    let wide = width > (STICKY_SIZE + STICKY_WIDE_WIDTH) / 2.0;
    let scale = js_min(
        MAX_SCALE,
        js_max(MIN_SCALE, width / sticky_width(1.0, wide)),
    );
    let kind = text_at(pen, "type").unwrap_or_default();
    let content = StickyContent {
        author_visible: Some(false),
        color: Some(annotation_color(&kind).unwrap_or_else(default_sticky_color)),
        wide,
        scale: Some(scale),
    };
    let created = g.create_sticky(
        &crate::read::js::key(parent_id),
        content,
        &obj(vec![("id", s(id))]),
    )?;
    Ok(crate::read::js::units_text(&created.0))
}

fn author_scale(g: &Graph, sticky: &str) -> Result<f64, String> {
    let Some((_, author)) = g.sticky_sublayers(&crate::read::js::key(sticky)) else {
        return Ok(sticky_scale(None));
    };
    let author = load(g, &crate::read::js::units_text(&author.0))?;
    Ok(sticky_scale(Some(
        number_at(&author, "fontSize").unwrap_or(f64::NAN),
    )))
}

/// `applyAnnotation(node, pen, build)`.
pub fn apply_annotation(
    g: &mut Graph,
    node: &mut JsValue,
    pen: &JsValue,
    parent_layout: &str,
    build: &mut Build,
) -> Result<(), String> {
    let id = text_at(node, "id").unwrap_or_default();
    let absolute =
        text_at(pen, "layoutPosition").as_deref() == Some("absolute") && parent_layout != "NONE";
    let flow = if absolute { "NONE" } else { parent_layout };
    let name = given(pen, "name")
        .or_else(|| get(pen, "type"))
        .cloned()
        .unwrap_or(JsValue::Undefined);
    let x = given(pen, "x").cloned().unwrap_or(n(0.0));
    let y = given(pen, "y").cloned().unwrap_or(n(0.0));
    let ctx = &mut build.ctx;
    let visible = resolve_boolean(get(pen, "enabled"), ctx, true);
    let opacity = resolve_number(get(pen, "opacity"), ctx, 1.0);

    // annotationSizeFields
    let node_width = number_at(node, "width").unwrap_or(f64::NAN);
    let node_height = number_at(node, "height").unwrap_or(f64::NAN);
    let width = parse_size(get(pen, "width"), node_width, ctx);
    let height = parse_size(get(pen, "height"), node_height, ctx);
    let fixed_height = get(pen, "height").is_some() && height.sizing != "HUG";
    let min_height = if fixed_height {
        JsValue::Null
    } else {
        match height.fit_content_fallback {
            Some(v) => n(v),
            None => n(STICKY_SIZE * author_scale(g, &id)?),
        }
    };
    for (key, value) in [
        ("name", name),
        ("x", x),
        ("y", y),
        ("visible", JsValue::Bool(visible)),
        ("opacity", n(opacity)),
        (
            "layoutPositioning",
            s(if absolute { "ABSOLUTE" } else { "AUTO" }),
        ),
        (
            "width",
            n(if width.sizing == "HUG" {
                node_width
            } else {
                width.value
            }),
        ),
        (
            "height",
            n(if fixed_height {
                height.value
            } else {
                node_height
            }),
        ),
        (
            "primaryAxisSizing",
            s(if fixed_height { "FIXED" } else { "HUG" }),
        ),
        ("minHeight", min_height),
        ("layoutGrow", n(0.0)),
        ("layoutAlignSelf", s("AUTO")),
    ] {
        set(node, key, value);
    }
    if flow != "NONE" {
        let primary = if flow == "VERTICAL" {
            "VERTICAL"
        } else {
            "HORIZONTAL"
        };
        for (sizing, axis) in [(width.sizing, "HORIZONTAL"), (height.sizing, "VERTICAL")] {
            if sizing != "FILL" {
                continue;
            }
            if axis == primary {
                set(node, "layoutGrow", n(1.0));
            } else {
                set(node, "layoutAlignSelf", s("STRETCH"));
            }
        }
    }
    bind_if_var(node, "width", get(pen, "width"), &build.ctx);
    bind_if_var(node, "height", get(pen, "height"), &build.ctx);
    build.placements.retain(|(k, _)| *k != id);

    if let Some((body, _)) = g.sticky_sublayers(&crate::read::js::key(id.as_str())) {
        let body_id = crate::read::js::units_text(&body.0);
        let mut body_node = load(g, &body_id)?;
        let text = given(pen, "content").cloned().unwrap_or_else(|| s(""));
        if get(&body_node, "text") != Some(&text) {
            set(&mut body_node, "text", text);
            store(g, &body_node)?;
            g.record_instance_override(&body, &[crate::read::js::key("text")])?;
        }
    }
    apply_pen_plugin_data(node, pen);
    set_entry(&mut build.effective, &id, pen.clone());
    Ok(())
}
