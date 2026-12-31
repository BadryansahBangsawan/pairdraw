//! `export/paint.ts`: a node's fills, strokes and effects as props.

use js_value::{JsObject, JsValue, ops};
use scene_graph::scene::plugin_data::{fields, read_all_plugin_data};
use scene_graph::types::{Fill, SceneNode};

use super::helpers::{format_color, format_shadow};
use crate::values::{
    as_text, eq, get, helper_call, is_undefined, items, n, ne, node_value, object, options,
    plain_value, print_lower, prop, s,
};

fn num(value: &JsValue) -> f64 {
    match value {
        JsValue::Number(x) => *x,
        _ => f64::NAN,
    }
}

/// `formatColor(color, color.a, profile)`.
fn color_text(color: &JsValue, profile: &str) -> Result<String, String> {
    let alpha = num(&get(color, "a")?);
    format_color(color, alpha, profile)
}

/// `blendMode(mode)`: the default blend modes are left out.
fn blend_mode(mode: &JsValue) -> JsValue {
    match as_text(mode).as_deref() {
        Some("NORMAL" | "PASS_THROUGH") => JsValue::Undefined,
        _ => mode.clone(),
    }
}

/// `isIdentity(transform)`.
fn is_identity(transform: &JsValue) -> Result<bool, String> {
    if !ops::truthy(transform) {
        return Ok(true);
    }
    for (key, want) in [
        ("m00", 1.0),
        ("m01", 0.0),
        ("m02", 0.0),
        ("m10", 0.0),
        ("m11", 1.0),
        ("m12", 0.0),
    ] {
        if ne(&get(transform, key)?, &n(want)) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `rows(transform)`: Figma's rows, or `undefined` for no transform.
fn rows(transform: &JsValue) -> Result<JsValue, String> {
    if !ops::truthy(transform) {
        return Ok(transform.clone());
    }
    let row = |a: &str, b: &str, c: &str| -> Result<JsValue, String> {
        Ok(JsValue::Array(vec![
            get(transform, a)?,
            get(transform, b)?,
            get(transform, c)?,
        ]))
    };
    Ok(JsValue::Array(vec![
        row("m00", "m01", "m02")?,
        row("m10", "m11", "m12")?,
    ]))
}

fn gradient_helper(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "GRADIENT_LINEAR" => "linearGradient",
        "GRADIENT_RADIAL" => "radialGradient",
        "GRADIENT_ANGULAR" => "angularGradient",
        "GRADIENT_DIAMOND" => "diamondGradient",
        _ => return None,
    })
}

/// `shaderOfPaint(node, paint)`: the shader an image paint draws.
fn shader_of_paint(node: &SceneNode, paint: &JsValue) -> Result<Option<JsValue>, String> {
    if as_text(&get(paint, "type")?).as_deref() != Some("IMAGE") {
        return Ok(None);
    }
    let hash = get(paint, "imageHash")?;
    if !ops::truthy(&hash) {
        return Ok(None);
    }
    let entries = node.plugin_data.value().map(Vec::as_slice);
    for shader in read_all_plugin_data(entries, &fields::SHADER) {
        if eq(&get(&shader, "image")?, &hash) {
            return Ok(Some(shader));
        }
    }
    Ok(None)
}

fn has_key(value: &JsValue, key: &str) -> bool {
    matches!(value, JsValue::Object(object) if object.contains_key(key))
}

fn opacity_unless_one(fill: &JsValue) -> Result<JsValue, String> {
    let opacity = get(fill, "opacity")?;
    Ok(if eq(&opacity, &n(1.0)) {
        JsValue::Undefined
    } else {
        opacity
    })
}

/// Whether `fillValue` prints the paint from its own fields (image, pattern and other paints with
/// no helper), where the keys come out in the order the paint holds them.
///
/// # Errors
/// A read of a missing member.
pub fn prints_raw_paint(fill: &JsValue, node: &SceneNode) -> Result<bool, String> {
    if shader_of_paint(node, fill)?.is_some() {
        return Ok(false);
    }
    let kind = as_text(&get(fill, "type")?).unwrap_or_default();
    if kind == "SOLID" {
        return Ok(false);
    }
    Ok(!(gradient_helper(&kind).is_some() && ops::truthy(&get(fill, "gradientStops")?)))
}

/// The order TS writes a paint's plain sub-objects in (a stored paint's `Color`, `Vector`,
/// gradient stops, mesh points and image filters): the canonical codec sorts their keys.
fn paint_nested(key: &str, value: JsValue) -> JsValue {
    let order: &[&str] = match key {
        "color" => &["r", "g", "b", "a"],
        "position" => &["x", "y"],
        "noiseSize" | "patternSpacing" => &["x", "y"],
        "filters" => &[
            "exposure",
            "contrast",
            "saturation",
            "temperature",
            "tint",
            "highlights",
            "shadows",
        ],
        "gradientStops" => {
            let JsValue::Array(items) = value else {
                return value;
            };
            return JsValue::Array(
                items
                    .into_iter()
                    .map(|item| reorder_paint_object(item, &["color", "position"]))
                    .collect(),
            );
        }
        "meshPoints" => {
            let JsValue::Array(items) = value else {
                return value;
            };
            return JsValue::Array(
                items
                    .into_iter()
                    .map(|item| reorder_paint_object(item, &["position", "color"]))
                    .collect(),
            );
        }
        _ => return value,
    };
    reorder_paint_object(value, order)
}

/// `value`'s own keys in `order`, a nested plain object's keys in theirs, and any other key
/// after them as the canonical codec wrote it.
fn reorder_paint_object(value: JsValue, order: &[&str]) -> JsValue {
    let JsValue::Object(object) = value else {
        return value;
    };
    let mut out = JsObject::new();
    for key in order {
        if let Some(item) = object.get(*key) {
            out.insert(*key, paint_nested(key, item.clone()));
        }
    }
    for (key, item) in object.iter() {
        if !order
            .iter()
            .any(|name| name.encode_utf16().eq(key.iter().copied()))
        {
            out.insert(key, item.clone());
        }
    }
    JsValue::Object(out)
}

/// `plainValue(fill)` with the paint's stored key order: the canonical codec writes a paint's
/// fields sorted, and a paint with no helper prints them as the paint holds them.
fn stored_plain(source: &JsObject, stored: Option<&Fill>) -> Result<JsValue, String> {
    let defined = source
        .iter()
        .filter(|(_, value)| !matches!(value, JsValue::Undefined))
        .count();
    let order = stored.map(|fill| &fill.key_order.0);
    let keeps_order = order.is_some_and(|order| {
        order.len() == defined
            && order.iter().all(|key| {
                source
                    .get(*key)
                    .is_some_and(|value| !matches!(value, JsValue::Undefined))
            })
    });
    let Some(order) = order.filter(|_| keeps_order) else {
        let mut out = JsObject::new();
        for (key, value) in source.iter() {
            let name = String::from_utf16_lossy(key);
            out.insert(key, paint_nested(&name, value.clone()));
        }
        return plain_value(&JsValue::Object(out));
    };
    let mut out = JsObject::new();
    for key in order {
        if let Some(value) = source.get(*key) {
            out.insert(*key, paint_nested(key, value.clone()));
        }
    }
    plain_value(&JsValue::Object(out))
}

/// `fillValue(fill, node, profile)`, with the typed fill when the paint is `node`'s.
fn fill_value(
    fill: &JsValue,
    node: &SceneNode,
    profile: &str,
    stored: Option<&Fill>,
) -> Result<JsValue, String> {
    let visible = if ops::truthy(&get(fill, "visible")?) {
        JsValue::Undefined
    } else {
        JsValue::Bool(false)
    };
    let mode = blend_mode(&get(fill, "blendMode")?);
    if let Some(shader) = shader_of_paint(node, fill)? {
        if has_key(&shader, "preset") {
            // A preset with nothing but effects is written as just its effects.
            let preset = get(&shader, "preset")?;
            let only_components = matches!(&preset, JsValue::Object(object)
                if object.keys().all(|key| key == "components".encode_utf16().collect::<Vec<u16>>().as_slice()));
            let given = if only_components {
                get(&preset, "components")?
            } else {
                preset
            };
            return Ok(helper_call(
                "shader",
                vec![
                    plain_value(&given)?,
                    options([
                        ("opacity", opacity_unless_one(fill)?),
                        ("visible", visible),
                        ("blendMode", mode),
                    ]),
                ],
            ));
        }
        // Code the user wrote comes back as the same paint only through its own helper.
        let uniforms = get(&shader, "uniforms")?;
        let uniforms = if is_undefined(&uniforms) {
            JsValue::Object(JsObject::new())
        } else {
            uniforms
        };
        let empty = matches!(&uniforms, JsValue::Object(object) if object.keys().next().is_none());
        return Ok(helper_call(
            "shaderSource",
            vec![
                get(&shader, "source")?,
                options([
                    (
                        "uniforms",
                        if empty {
                            JsValue::Undefined
                        } else {
                            plain_value(&uniforms)?
                        },
                    ),
                    ("opacity", opacity_unless_one(fill)?),
                    ("visible", visible),
                    ("blendMode", mode),
                ]),
            ],
        ));
    }
    let kind = as_text(&get(fill, "type")?).unwrap_or_default();
    if kind == "SOLID" {
        let color = get(fill, "color")?;
        let text = color_text(&color, profile)?;
        let opacity = get(fill, "opacity")?;
        let opacity = if eq(&opacity, &get(&color, "a")?) {
            JsValue::Undefined
        } else {
            opacity
        };
        return Ok(helper_call(
            "solid",
            vec![
                s(&text),
                options([
                    ("opacity", opacity),
                    ("visible", visible),
                    ("blendMode", mode),
                ]),
            ],
        ));
    }
    let stops = get(fill, "gradientStops")?;
    if let Some(helper) = gradient_helper(&kind)
        && ops::truthy(&stops)
    {
        let mut listed = Vec::new();
        for stop in items(&stops) {
            listed.push(JsValue::Array(vec![
                s(&color_text(&get(stop, "color")?, profile)?),
                get(stop, "position")?,
            ]));
        }
        let transform = get(fill, "gradientTransform")?;
        let transform = if is_identity(&transform)? {
            JsValue::Undefined
        } else {
            plain_value(&rows(&transform)?)?
        };
        return Ok(helper_call(
            helper,
            vec![
                JsValue::Array(listed),
                options([
                    ("opacity", opacity_unless_one(fill)?),
                    ("visible", visible),
                    ("blendMode", mode),
                    ("transform", transform),
                ]),
            ],
        ));
    }
    // Image, pattern, and other paints have no helper; they render back from their fields.
    let JsValue::Object(source) = fill else {
        return Err("TypeError: fill is not an object".into());
    };
    let mut spread = source.clone();
    spread.insert("gradientTransform", rows(&get(fill, "gradientTransform")?)?);
    spread.insert("imageTransform", rows(&get(fill, "imageTransform")?)?);
    stored_plain(&spread, stored)
}

/// `solidShorthand(fills, profile)`: a single visible solid paint fits `bg` or text `color`.
fn solid_shorthand(fills: &[JsValue], profile: &str) -> Result<Option<String>, String> {
    let [fill] = fills else {
        return Ok(None);
    };
    if as_text(&get(fill, "type")?).as_deref() != Some("SOLID")
        || !ops::truthy(&get(fill, "visible")?)
        || ops::truthy(&blend_mode(&get(fill, "blendMode")?))
    {
        return Ok(None);
    }
    let color = get(fill, "color")?;
    // The shorthand has one alpha; a fill whose opacity differs from its colour's needs `solid`.
    if ne(&get(fill, "opacity")?, &get(&color, "a")?) {
        return Ok(None);
    }
    color_text(&color, profile).map(Some)
}

/// `paintPropValue(fill, node, profile)`: a colour string when the paint is plain, its helper
/// otherwise.
///
/// # Errors
/// A read of a missing member, or the color helper's error.
pub fn paint_prop_value(
    fill: &JsValue,
    node: &SceneNode,
    profile: &str,
) -> Result<JsValue, String> {
    match solid_shorthand(std::slice::from_ref(fill), profile)? {
        Some(text) => Ok(s(&text)),
        None => fill_value(fill, node, profile, None),
    }
}

/// `collectFillProps(node, props, profile)`.
///
/// # Errors
/// A read of a missing member, or the color helper's error.
pub fn collect_fill_props(
    node: &SceneNode,
    props: &mut Vec<JsValue>,
    profile: &str,
) -> Result<(), String> {
    collect_fill_props_of(&node_value(node)?, node, props, profile)
}

/// `collectFillProps(value, props, profile)` where `value` is `node`'s own fields, or `node`
/// spread with other fills as `{ ...node, fills }`: the shader paints and the type are `node`'s.
///
/// # Errors
/// A read of a missing member, or the color helper's error.
pub fn collect_fill_props_of(
    value: &JsValue,
    node: &SceneNode,
    props: &mut Vec<JsValue>,
    profile: &str,
) -> Result<(), String> {
    let fills = get(value, "fills")?;
    let fills = items(&fills);
    if fills.is_empty() {
        // A text is painted black unless it says it is not painted.
        if as_text(&get(value, "type")?).as_deref() == Some("TEXT") {
            props.push(prop("fills", JsValue::Array(Vec::new())));
        }
        return Ok(());
    }
    if let Some(shorthand) = solid_shorthand(fills, profile)? {
        let text = as_text(&get(value, "type")?).as_deref() == Some("TEXT");
        props.push(prop(if text { "color" } else { "bg" }, s(&shorthand)));
    } else {
        let mut listed = Vec::new();
        let stored = node.fills.value();
        for (at, fill) in fills.iter().enumerate() {
            listed.push(fill_value(
                fill,
                node,
                profile,
                stored.and_then(|fills| fills.get(at)),
            )?);
        }
        props.push(prop("fills", JsValue::Array(listed)));
    }
    Ok(())
}

fn stroke_value(stroke: &JsValue, profile: &str) -> Result<JsValue, String> {
    let color = get(stroke, "color")?;
    let text = color_text(&color, profile)?;
    let opacity = get(stroke, "opacity")?;
    let weight = get(stroke, "weight")?;
    let align = get(stroke, "align")?;
    let dashes = get(stroke, "dashPattern")?;
    let cap = get(stroke, "cap")?;
    let join = get(stroke, "join")?;
    let some = |value: &JsValue| ops::truthy(value);
    Ok(object([
        ("color", s(&text)),
        (
            "opacity",
            if eq(&opacity, &get(&color, "a")?) {
                JsValue::Undefined
            } else {
                opacity
            },
        ),
        (
            "weight",
            if eq(&weight, &n(1.0)) {
                JsValue::Undefined
            } else {
                weight
            },
        ),
        (
            "align",
            if as_text(&align).as_deref() == Some("INSIDE") {
                JsValue::Undefined
            } else {
                print_lower(&align)
            },
        ),
        (
            "dash",
            if matches!(&dashes, JsValue::Array(list) if !list.is_empty()) {
                dashes
            } else {
                JsValue::Undefined
            },
        ),
        ("cap", if some(&cap) { print_lower(&cap) } else { cap }),
        (
            "join",
            if some(&join) {
                print_lower(&join)
            } else {
                join
            },
        ),
        (
            "visible",
            if ops::truthy(&get(stroke, "visible")?) {
                JsValue::Undefined
            } else {
                JsValue::Bool(false)
            },
        ),
    ]))
}

fn shorthand_name(key: &str) -> Option<&'static str> {
    Some(match key {
        "color" => "stroke",
        "weight" => "strokeWidth",
        "align" => "strokeAlign",
        "dash" => "strokeDash",
        _ => return None,
    })
}

/// `collectStrokeProps(node, props, profile)`.
///
/// # Errors
/// A read of a missing member, or the color helper's error.
pub fn collect_stroke_props(
    node: &SceneNode,
    props: &mut Vec<JsValue>,
    profile: &str,
) -> Result<(), String> {
    let value = node_value(node)?;
    let strokes_in = get(&value, "strokes")?;
    let mut strokes = Vec::new();
    for stroke in items(&strokes_in) {
        strokes.push(stroke_value(stroke, profile)?);
    }
    let node_cap = print_lower(&get(&value, "strokeCap")?);
    let node_join = print_lower(&get(&value, "strokeJoin")?);
    let fits = |only: &JsValue| -> Result<bool, String> {
        if !is_undefined(&get(only, "visible")?) || !is_undefined(&get(only, "opacity")?) {
            return Ok(false);
        }
        let cap = get(only, "cap")?;
        let join = get(only, "join")?;
        let cap = if matches!(cap, JsValue::Undefined | JsValue::Null) {
            node_cap.clone()
        } else {
            cap
        };
        let join = if matches!(join, JsValue::Undefined | JsValue::Null) {
            node_join.clone()
        } else {
            join
        };
        Ok(eq(&cap, &node_cap) && eq(&join, &node_join))
    };
    let shorthand = match strokes.as_slice() {
        [only] => fits(only)?,
        _ => false,
    };
    if shorthand {
        if let Some(JsValue::Object(only)) = strokes.first() {
            for key in only.keys() {
                let name = String::from_utf16_lossy(key);
                let Some(item) = only.get(key) else {
                    continue;
                };
                if !is_undefined(item)
                    && let Some(short) = shorthand_name(&name)
                {
                    props.push(prop(short, item.clone()));
                }
            }
        }
    } else if !strokes.is_empty() {
        props.push(prop("strokes", JsValue::Array(strokes)));
    }
    if as_text(&get(&value, "strokeCap")?).as_deref() != Some("NONE") {
        props.push(prop("strokeCap", node_cap));
    }
    if as_text(&get(&value, "strokeJoin")?).as_deref() != Some("MITER") {
        props.push(prop("strokeJoin", node_join));
    }
    // With strokes, each stroke's own dash says it; the layer's follows the first.
    let dashes = get(&value, "dashPattern")?;
    if items(&strokes_in).is_empty() && !items(&dashes).is_empty() {
        props.push(prop("dashPattern", dashes));
    }
    if ops::truthy(&get(&value, "independentStrokeWeights")?) {
        props.push(prop(
            "strokeWeights",
            object([
                ("top", get(&value, "borderTopWeight")?),
                ("right", get(&value, "borderRightWeight")?),
                ("bottom", get(&value, "borderBottomWeight")?),
                ("left", get(&value, "borderLeftWeight")?),
            ]),
        ));
    }
    Ok(())
}

fn effect_helper(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "DROP_SHADOW" => "dropShadow",
        "INNER_SHADOW" => "innerShadow",
        "LAYER_BLUR" => "layerBlur",
        "BACKGROUND_BLUR" => "backgroundBlur",
        "FOREGROUND_BLUR" => "foregroundBlur",
        "NOISE" => "noise",
        "TEXTURE" => "texture",
        _ => return None,
    })
}

/// `noiseSizeValue(size)`: one number when both axes match.
fn noise_size_value(size: &JsValue) -> Result<JsValue, String> {
    let (x, y) = (get(size, "x")?, get(size, "y")?);
    Ok(if eq(&x, &y) {
        x
    } else {
        object([("x", x), ("y", y)])
    })
}

/// `effectValue(effect, profile)`.
fn effect_value(effect: &JsValue, profile: &str) -> Result<JsValue, String> {
    let visible = if ops::truthy(&get(effect, "visible")?) {
        JsValue::Undefined
    } else {
        JsValue::Bool(false)
    };
    let kind = as_text(&get(effect, "type")?).unwrap_or_default();
    let helper = effect_helper(&kind).unwrap_or("undefined");
    let color = |value: &JsValue| color_text(value, profile);
    match kind.as_str() {
        "DROP_SHADOW" | "INNER_SHADOW" => {
            let offset = get(effect, "offset")?;
            let spread = get(effect, "spread")?;
            Ok(helper_call(
                helper,
                vec![options([
                    ("x", get(&offset, "x")?),
                    ("y", get(&offset, "y")?),
                    ("radius", get(effect, "radius")?),
                    (
                        "spread",
                        if eq(&spread, &n(0.0)) {
                            JsValue::Undefined
                        } else {
                            spread
                        },
                    ),
                    ("color", s(&color(&get(effect, "color")?)?)),
                    ("visible", visible),
                    ("blendMode", blend_mode(&get(effect, "blendMode")?)),
                    ("showShadowBehindNode", get(effect, "showShadowBehindNode")?),
                ])],
            ))
        }
        "NOISE" => {
            let grain = get(effect, "noise")?;
            let secondary = get(&grain, "secondaryColor")?;
            Ok(helper_call(
                helper,
                vec![options([
                    ("noiseType", get(&grain, "noiseType")?),
                    ("noiseSize", noise_size_value(&get(&grain, "noiseSize")?)?),
                    ("density", get(&grain, "density")?),
                    ("color", s(&color(&get(effect, "color")?)?)),
                    (
                        "secondaryColor",
                        if ops::truthy(&secondary) {
                            s(&color(&secondary)?)
                        } else {
                            JsValue::Undefined
                        },
                    ),
                    ("opacity", get(&grain, "opacity")?),
                    ("seed", get(&grain, "seed")?),
                    ("visible", visible),
                ])],
            ))
        }
        "TEXTURE" => {
            let grain = get(effect, "texture")?;
            Ok(helper_call(
                helper,
                vec![options([
                    ("noiseSize", noise_size_value(&get(&grain, "noiseSize")?)?),
                    ("radius", get(effect, "radius")?),
                    ("clipToShape", get(&grain, "clipToShape")?),
                    ("seed", get(&grain, "seed")?),
                    ("visible", visible),
                ])],
            ))
        }
        _ => {
            let radius = get(effect, "radius")?;
            Ok(helper_call(
                helper,
                vec![if is_undefined(&visible) {
                    radius
                } else {
                    object([("radius", radius), ("visible", visible)])
                }],
            ))
        }
    }
}

/// `plainDropShadow(effect, profile)`.
fn plain_drop_shadow(effect: &JsValue, profile: &str) -> Result<Option<String>, String> {
    let plain = as_text(&get(effect, "type")?).as_deref() == Some("DROP_SHADOW")
        && eq(&get(effect, "spread")?, &n(0.0))
        && !ops::truthy(&blend_mode(&get(effect, "blendMode")?))
        && is_undefined(&get(effect, "showShadowBehindNode")?);
    if plain {
        format_shadow(effect, profile)
    } else {
        Ok(None)
    }
}

/// `effectShorthand(effects, profile)`: `shadow` and `blur`, each optional, in that order.
fn effect_shorthand(effects: &[JsValue], profile: &str) -> Result<Option<Vec<JsValue>>, String> {
    for effect in effects {
        if !ops::truthy(&get(effect, "visible")?) {
            return Ok(None);
        }
    }
    let shadow = match effects.first() {
        Some(first) => plain_drop_shadow(first, profile)?.filter(|text| !text.is_empty()),
        None => None,
    };
    let rest = if shadow.is_some() {
        &effects[1..]
    } else {
        effects
    };
    if rest.len() > 1 {
        return Ok(None);
    }
    for effect in rest {
        if as_text(&get(effect, "type")?).as_deref() != Some("LAYER_BLUR") {
            return Ok(None);
        }
    }
    let mut props = Vec::new();
    if let Some(shadow) = shadow {
        props.push(prop("shadow", s(&shadow)));
    }
    for blur in rest {
        props.push(prop("blur", get(blur, "radius")?));
    }
    Ok(Some(props))
}

/// `collectEffectProps(node, props, profile)`.
///
/// # Errors
/// A read of a missing member, or the color helper's error.
pub fn collect_effect_props(
    node: &SceneNode,
    props: &mut Vec<JsValue>,
    profile: &str,
) -> Result<(), String> {
    let value = node_value(node)?;
    let all = get(&value, "effects")?;
    // An effect without a helper cannot be written as JSX; leaving it out keeps the source
    // importable.
    let mut effects = Vec::new();
    for effect in items(&all) {
        let kind = as_text(&get(effect, "type")?).unwrap_or_default();
        if kind != "SHADER" && effect_helper(&kind).is_some() {
            effects.push(effect.clone());
        }
    }
    if effects.is_empty() {
        return Ok(());
    }
    match effect_shorthand(&effects, profile)? {
        Some(shorthand) => props.extend(shorthand),
        None => {
            let mut listed = Vec::new();
            for effect in &effects {
                listed.push(effect_value(effect, profile)?);
            }
            props.push(prop("effects", JsValue::Array(listed)));
        }
    }
    Ok(())
}
