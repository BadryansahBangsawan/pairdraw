//! The viewport tools (`tools/vector/viewport.ts`): `viewport_get`, `viewport_set`,
//! `viewport_zoom_to_fit`. They read and write `figma.viewport` through slice E8's driver
//! operations, so the host's `onViewportChange` sees each change as it does for a script.

use js_value::JsValue;
use scene_graph::types::JsString;

use super::args;
use super::host::Host;
use crate::R;
use crate::e8::value::{V, obj, units};

/// A number as `Number(value)` reads it (`NaN` for anything else, as `+undefined`).
fn number(value: &V) -> f64 {
    match value {
        V::Num(n) => *n,
        _ => f64::NAN,
    }
}

/// `figma.viewport = { center: { x, y }, zoom }`.
fn set_viewport(host: &mut Host<'_>, x: f64, y: f64, zoom: f64) -> R<()> {
    host.api_set(
        "viewport",
        &obj(vec![
            ("center", obj(vec![("x", V::Num(x)), ("y", V::Num(y))])),
            ("zoom", V::Num(zoom)),
        ]),
    )
}

/// `figma.viewport`.
pub fn viewport_get(host: &mut Host<'_>, _: &JsValue) -> R<V> {
    host.api_get("viewport")
}

/// `figma.viewport = { center: { x, y }, zoom }`, answered with the assigned values.
pub fn viewport_set(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let x = args::num(input, "x").unwrap_or(f64::NAN);
    let y = args::num(input, "y").unwrap_or(f64::NAN);
    let zoom = args::num(input, "zoom").unwrap_or(f64::NAN);
    set_viewport(host, x, y, zoom)?;
    Ok(obj(vec![
        ("x", V::Num(x)),
        ("y", V::Num(y)),
        ("zoom", V::Num(zoom)),
    ]))
}

/// Fit the union of the layers' absolute bounds, at zoom 1 (`Math.min`/`Math.max` over each edge,
/// so a missing layer is skipped and no layer at all is `No valid nodes found`).
pub fn viewport_zoom_to_fit(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let ids = args::texts(input, "ids").unwrap_or_default();
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for id in ids {
        let id = JsString::from(String::from_utf16_lossy(&id).as_str());
        let Some(node) = host.node_by_id(&id)? else {
            continue;
        };
        let bounds = host.get(&node, "absoluteBoundingBox")?;
        if matches!(bounds, V::Null | V::Undef) {
            return Err("TypeError: Cannot read properties of null (reading 'x')".to_owned());
        }
        let x = number(&bounds.get("x"));
        let y = number(&bounds.get("y"));
        let width = number(&bounds.get("width"));
        let height = number(&bounds.get("height"));
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x + width);
        max_y = max_y.max(y + height);
    }
    if min_x == f64::INFINITY {
        return Ok(obj(vec![("error", V::Str(units("No valid nodes found")))]));
    }
    let center_x = (min_x + max_x) / 2.0;
    let center_y = (min_y + max_y) / 2.0;
    set_viewport(host, center_x, center_y, 1.0)?;
    Ok(obj(vec![
        (
            "center",
            obj(vec![("x", V::Num(center_x)), ("y", V::Num(center_y))]),
        ),
        (
            "bounds",
            obj(vec![
                ("x", V::Num(min_x)),
                ("y", V::Num(min_y)),
                ("width", V::Num(max_x - min_x)),
                ("height", V::Num(max_y - min_y)),
            ]),
        ),
    ]))
}
