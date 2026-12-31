//! The helpers Design JSX code calls (`solid`, `dropShadow`, `defineVars`, …), as Rust host
//! functions. They build the same plain values the TypeScript helpers do; the renderer never
//! sees this module.

use std::cell::RefCell;
use std::rc::Rc;

use js_value::JsValue;
use rquickjs::function::Rest;
use rquickjs::{Array, Ctx, Function, Object, Value};
use serde_json::{Map, Value as Json};

pub type Warnings = Rc<RefCell<Vec<String>>>;

fn throw<'js>(ctx: &Ctx<'js>, message: &str) -> rquickjs::Error {
    rquickjs::Exception::throw_message(ctx, message)
}

fn number<'js>(ctx: &Ctx<'js>, value: f64) -> Value<'js> {
    Value::new_number(ctx.clone(), value)
}

fn string<'js>(ctx: &Ctx<'js>, value: &str) -> Value<'js> {
    rquickjs::String::from_str(ctx.clone(), value)
        .map(|text| text.into_value())
        .unwrap_or_else(|_| Value::new_undefined(ctx.clone()))
}

fn object<'js>(ctx: &Ctx<'js>, entries: &[(&str, Value<'js>)]) -> rquickjs::Result<Object<'js>> {
    let object = Object::new(ctx.clone())?;
    for (key, value) in entries {
        object.set(*key, value.clone())?;
    }
    Ok(object)
}

fn empty_object<'js>(ctx: &Ctx<'js>) -> Value<'js> {
    Object::new(ctx.clone())
        .map(Value::from)
        .unwrap_or_else(|_| Value::new_null(ctx.clone()))
}

fn rq_to_json(value: &Value<'_>) -> Json {
    if value.is_undefined() || value.is_null() {
        return Json::Null;
    }
    if let Some(value) = value.as_bool() {
        return Json::Bool(value);
    }
    if let Some(value) = value.as_number() {
        return serde_json::Number::from_f64(value).map_or(Json::Null, Json::Number);
    }
    if let Some(value) = value.as_string() {
        return Json::String(value.to_string().unwrap_or_default());
    }
    if let Some(array) = value.as_array() {
        let mut items = Vec::new();
        for index in 0..array.len() {
            if let Ok(item) = array.get::<Value>(index) {
                items.push(rq_to_json(&item));
            }
        }
        return Json::Array(items);
    }
    if let Some(object) = value.as_object() {
        let mut map = Map::new();
        for (key, value) in object.props::<String, Value>().flatten() {
            map.insert(key, rq_to_json(&value));
        }
        return Json::Object(map);
    }
    Json::Null
}

fn json_to_rq<'js>(ctx: &Ctx<'js>, value: &Json) -> rquickjs::Result<Value<'js>> {
    Ok(match value {
        Json::Null => Value::new_null(ctx.clone()),
        Json::Bool(value) => Value::new_bool(ctx.clone(), *value),
        Json::Number(value) => number(ctx, value.as_f64().unwrap_or(0.0)),
        Json::String(value) => string(ctx, value),
        Json::Array(items) => {
            let array = Array::new(ctx.clone())?;
            for (index, item) in items.iter().enumerate() {
                array.set(index, json_to_rq(ctx, item)?)?;
            }
            Value::from(array)
        }
        Json::Object(map) => {
            let object = Object::new(ctx.clone())?;
            for (key, item) in map {
                object.set(key.as_str(), json_to_rq(ctx, item)?)?;
            }
            Value::from(object)
        }
    })
}

fn js_to_rq<'js>(ctx: &Ctx<'js>, value: &JsValue) -> rquickjs::Result<Value<'js>> {
    let json = js_value::to_json(value);
    let mut text = String::new();
    text.push_str(&String::from_utf16_lossy(&js_json::stringify(&json)));
    // js_json is the marker model; serde_json reads the same text.
    let parsed: Json = serde_json::from_str(&text).unwrap_or(Json::Null);
    json_to_rq(ctx, &parsed)
}

fn arg<'js>(args: &Rest<Value<'js>>, index: usize) -> Option<Value<'js>> {
    args.0.get(index).cloned()
}

fn text_arg<'js>(args: &Rest<Value<'js>>, index: usize) -> Option<String> {
    arg(args, index).and_then(|value| value.as_string().and_then(|text| text.to_string().ok()))
}

fn is_plain_object(value: &Value<'_>) -> bool {
    value.as_object().is_some() && value.as_array().is_none()
}

fn opt<'js>(args: &Rest<Value<'js>>, index: usize) -> Option<Object<'js>> {
    arg(args, index)
        .filter(is_plain_object)
        .and_then(|value| value.as_object().cloned())
}

fn entry<'js>(
    options: &Option<Object<'js>>,
    ctx: &Ctx<'js>,
    key: &str,
) -> rquickjs::Result<Value<'js>> {
    match options {
        Some(object) => object.get::<_, Value>(key),
        None => Ok(Value::new_undefined(ctx.clone())),
    }
}

fn check_options(warnings: &Warnings, name: &str, options: Option<Value<'_>>, known: &[&str]) {
    let Some(options) = options.filter(is_plain_object) else {
        return;
    };
    let Some(object) = options.as_object() else {
        return;
    };
    for item in object.props::<String, Value>() {
        let Ok((key, _)) = item else { continue };
        if known.contains(&key.as_str()) {
            continue;
        }
        let hint = if key == "blur" && known.contains(&"radius") {
            "Use \"radius\", the name Figma uses.".to_owned()
        } else {
            format!("Supported options: {}.", known.join(", "))
        };
        warnings.borrow_mut().push(format!(
            "Unsupported option \"{key}\" in {name}() is ignored. {hint}"
        ));
    }
}

fn parse_color<'js>(ctx: &Ctx<'js>, value: Value<'js>) -> rquickjs::Result<Value<'js>> {
    match value.as_string().and_then(|text| text.to_string().ok()) {
        Some(text) => {
            let color = sg_color::parse_color(text, None).map_err(|error| throw(ctx, &error))?;
            json_to_rq(ctx, &color)
        }
        None => Ok(value),
    }
}

fn fill_of<'js>(ctx: &Ctx<'js>, color: Value<'js>) -> rquickjs::Result<Value<'js>> {
    let fill =
        sg_color::color_to_fill(rq_to_json(&color), None).map_err(|error| throw(ctx, &error))?;
    json_to_rq(ctx, &fill)
}

fn solid<'js>(ctx: &Ctx<'js>, args: Rest<Value<'js>>) -> rquickjs::Result<Value<'js>> {
    let color = arg(&args, 0).unwrap_or_else(|| Value::new_undefined(ctx.clone()));
    if color.is_undefined() {
        return Err(throw(
            ctx,
            "Cannot read properties of undefined (reading 'r')",
        ));
    }
    if color.is_null() {
        return Err(throw(ctx, "Cannot read properties of null (reading 'r')"));
    }
    let fill = fill_of(ctx, color)?;
    let object = fill
        .as_object()
        .cloned()
        .unwrap_or(Object::new(ctx.clone())?);
    let options = opt(&args, 1);
    let opacity = entry(&options, ctx, "opacity")?;
    object.set(
        "opacity",
        if opacity.is_undefined() {
            object.get::<_, Value>("opacity")?
        } else {
            opacity
        },
    )?;
    let visible = entry(&options, ctx, "visible")?;
    object.set(
        "visible",
        if visible.is_undefined() {
            Value::new_bool(ctx.clone(), true)
        } else {
            visible
        },
    )?;
    object.set("blendMode", entry(&options, ctx, "blendMode")?)?;
    Ok(Value::from(object))
}

fn stop_color<'js>(
    ctx: &Ctx<'js>,
    stop: &Value<'js>,
    name: &str,
    index: usize,
) -> rquickjs::Result<(Value<'js>, Value<'js>)> {
    if let Some(array) = stop.as_array() {
        if array.len() != 2 {
            return Err(throw(
                ctx,
                &format!(
                    "{name}() expects an array of stops, such as [['#3b82f6', 0], ['#8b5cf6', 1]]:\n× Expected [color, position] or {{ color, position }} but received Array\n  → at {index}"
                ),
            ));
        }
        let color = array.get::<Value>(0)?;
        let position = array.get::<Value>(1)?;
        return Ok((parse_color(ctx, color)?, position));
    }
    let Some(object) = stop.as_object() else {
        return Err(throw(
            ctx,
            &format!(
                "{name}() expects an array of stops, such as [['#3b82f6', 0], ['#8b5cf6', 1]]:\n× Expected [color, position] or {{ color, position }} but received Array\n  → at {index}"
            ),
        ));
    };
    let color = object.get::<_, Value>("color")?;
    let position = object.get::<_, Value>("position")?;
    Ok((parse_color(ctx, color)?, position))
}

fn identity_transform<'js>(ctx: &Ctx<'js>) -> rquickjs::Result<Value<'js>> {
    Ok(Value::from(object(
        ctx,
        &[
            ("m00", number(ctx, 1.0)),
            ("m01", number(ctx, 0.0)),
            ("m02", number(ctx, 0.0)),
            ("m10", number(ctx, 0.0)),
            ("m11", number(ctx, 1.0)),
            ("m12", number(ctx, 0.0)),
        ],
    )?))
}

fn parse_transform<'js>(
    ctx: &Ctx<'js>,
    transform: Value<'js>,
    name: &str,
) -> rquickjs::Result<Value<'js>> {
    let error = format!(
        "{name}() expects a transform as Figma's [[a, b, c], [d, e, f]], such as [[0, 1, 0], [-1, 0, 1]], or {{ m00, m01, m02, m10, m11, m12 }}"
    );
    if let Some(object) = transform.as_object()
        && transform.as_array().is_none()
    {
        return Ok(Value::from(object.clone()));
    }
    let Some(array) = transform.as_array() else {
        return Err(throw(ctx, &error));
    };
    let Some(first) = array
        .get::<Value>(0)
        .ok()
        .and_then(|value| value.as_array().cloned())
    else {
        return Err(throw(ctx, &error));
    };
    let Some(second) = array
        .get::<Value>(1)
        .ok()
        .and_then(|value| value.as_array().cloned())
    else {
        return Err(throw(ctx, &error));
    };
    Ok(Value::from(object(
        ctx,
        &[
            ("m00", first.get::<Value>(0)?),
            ("m01", first.get::<Value>(1)?),
            ("m02", first.get::<Value>(2)?),
            ("m10", second.get::<Value>(0)?),
            ("m11", second.get::<Value>(1)?),
            ("m12", second.get::<Value>(2)?),
        ],
    )?))
}

fn blend_mode(value: &Value<'_>) -> Option<String> {
    const MODES: [&str; 18] = [
        "NORMAL",
        "DARKEN",
        "MULTIPLY",
        "LINEAR_BURN",
        "COLOR_BURN",
        "LIGHTEN",
        "SCREEN",
        "LINEAR_DODGE",
        "COLOR_DODGE",
        "OVERLAY",
        "SOFT_LIGHT",
        "HARD_LIGHT",
        "DIFFERENCE",
        "EXCLUSION",
        "HUE",
        "SATURATION",
        "COLOR",
        "LUMINOSITY",
    ];
    let text = value.as_string()?.to_string().ok()?.to_lowercase();
    MODES
        .into_iter()
        .find(|mode| mode.to_lowercase() == text)
        .map(str::to_owned)
}

fn gradient<'js>(
    ctx: &Ctx<'js>,
    kind: &str,
    args: Rest<Value<'js>>,
    stops_at: usize,
) -> rquickjs::Result<Value<'js>> {
    let name = match kind {
        "GRADIENT_LINEAR" => "linearGradient",
        "GRADIENT_RADIAL" => "radialGradient",
        "GRADIENT_ANGULAR" => "angularGradient",
        _ => "diamondGradient",
    };
    let Some(stops) = arg(&args, stops_at).and_then(|value| value.as_array().cloned()) else {
        return Err(throw(
            ctx,
            &format!(
                "{name}() expects an array of stops, such as [['#3b82f6', 0], ['#8b5cf6', 1]]"
            ),
        ));
    };
    let gradient_stops = Array::new(ctx.clone())?;
    for index in 0..stops.len() {
        let stop = stops.get::<Value>(index)?;
        let (color, position) = stop_color(ctx, &stop, name, index)?;
        gradient_stops.set(
            index,
            object(ctx, &[("color", color), ("position", position)])?,
        )?;
    }
    let options = opt(&args, stops_at + 1);
    let transform = entry(&options, ctx, "transform")?;
    let transform = if transform.is_undefined() {
        identity_transform(ctx)?
    } else {
        parse_transform(ctx, transform, name)?
    };
    let transparent = object(
        ctx,
        &[
            ("r", number(ctx, 0.0)),
            ("g", number(ctx, 0.0)),
            ("b", number(ctx, 0.0)),
            ("a", number(ctx, 0.0)),
        ],
    )?;
    let opacity = entry(&options, ctx, "opacity")?;
    let visible = entry(&options, ctx, "visible")?;
    Ok(Value::from(object(
        ctx,
        &[
            ("type", string(ctx, kind)),
            ("color", Value::from(transparent)),
            (
                "opacity",
                if opacity.is_undefined() {
                    number(ctx, 1.0)
                } else {
                    opacity
                },
            ),
            (
                "visible",
                if visible.is_undefined() {
                    Value::new_bool(ctx.clone(), true)
                } else {
                    visible
                },
            ),
            ("blendMode", entry(&options, ctx, "blendMode")?),
            ("gradientStops", Value::from(gradient_stops)),
            ("gradientTransform", transform),
        ],
    )?))
}

fn shadow<'js>(ctx: &Ctx<'js>, kind: &str, args: Rest<Value<'js>>) -> rquickjs::Result<Value<'js>> {
    let options = opt(&args, 0);
    let color = entry(&options, ctx, "color")?;
    let color = if color.is_undefined() {
        parse_color(ctx, string(ctx, "rgba(0, 0, 0, 0.25)"))?
    } else {
        parse_color(ctx, color)?
    };
    let offset = entry(&options, ctx, "offset")?;
    let offset = if offset.is_undefined() {
        let x = entry(&options, ctx, "x")?;
        let y = entry(&options, ctx, "y")?;
        Value::from(object(
            ctx,
            &[
                (
                    "x",
                    if x.is_undefined() {
                        number(ctx, 0.0)
                    } else {
                        x
                    },
                ),
                (
                    "y",
                    if y.is_undefined() {
                        number(ctx, 4.0)
                    } else {
                        y
                    },
                ),
            ],
        )?)
    } else {
        offset
    };
    let radius = entry(&options, ctx, "radius")?;
    let spread = entry(&options, ctx, "spread")?;
    let visible = entry(&options, ctx, "visible")?;
    let blend = entry(&options, ctx, "blendMode")?;
    Ok(Value::from(object(
        ctx,
        &[
            ("type", string(ctx, kind)),
            ("color", color),
            ("offset", offset),
            (
                "radius",
                if radius.is_undefined() {
                    number(ctx, 8.0)
                } else {
                    radius
                },
            ),
            (
                "spread",
                if spread.is_undefined() {
                    number(ctx, 0.0)
                } else {
                    spread
                },
            ),
            (
                "visible",
                if visible.is_undefined() {
                    Value::new_bool(ctx.clone(), true)
                } else {
                    visible
                },
            ),
            (
                "blendMode",
                blend_mode(&blend)
                    .map(|mode| string(ctx, &mode))
                    .unwrap_or_else(|| Value::new_undefined(ctx.clone())),
            ),
            (
                "showShadowBehindNode",
                entry(&options, ctx, "showShadowBehindNode")?,
            ),
        ],
    )?))
}

fn blur<'js>(ctx: &Ctx<'js>, kind: &str, args: Rest<Value<'js>>) -> rquickjs::Result<Value<'js>> {
    let first = arg(&args, 0).unwrap_or_else(|| Value::new_undefined(ctx.clone()));
    let (radius, visible) = if let Some(radius) = first.as_number() {
        (number(ctx, radius), Value::new_undefined(ctx.clone()))
    } else if let Some(options) = first.as_object() {
        (
            options.get::<_, Value>("radius")?,
            options.get::<_, Value>("visible")?,
        )
    } else {
        (
            Value::new_undefined(ctx.clone()),
            Value::new_undefined(ctx.clone()),
        )
    };
    let transparent = object(
        ctx,
        &[
            ("r", number(ctx, 0.0)),
            ("g", number(ctx, 0.0)),
            ("b", number(ctx, 0.0)),
            ("a", number(ctx, 0.0)),
        ],
    )?;
    Ok(Value::from(object(
        ctx,
        &[
            ("type", string(ctx, kind)),
            ("color", Value::from(transparent)),
            (
                "offset",
                Value::from(object(
                    ctx,
                    &[("x", number(ctx, 0.0)), ("y", number(ctx, 0.0))],
                )?),
            ),
            (
                "radius",
                if radius.is_undefined() {
                    number(ctx, 8.0)
                } else {
                    radius
                },
            ),
            ("spread", number(ctx, 0.0)),
            (
                "visible",
                if visible.is_undefined() {
                    Value::new_bool(ctx.clone(), true)
                } else {
                    visible
                },
            ),
        ],
    )?))
}

fn noise_size<'js>(
    ctx: &Ctx<'js>,
    value: Value<'js>,
    fallback: (f64, f64),
) -> rquickjs::Result<Value<'js>> {
    if value.is_undefined() {
        return Ok(Value::from(object(
            ctx,
            &[
                ("x", number(ctx, fallback.0)),
                ("y", number(ctx, fallback.1)),
            ],
        )?));
    }
    if let Some(size) = value.as_number() {
        return Ok(Value::from(object(
            ctx,
            &[("x", number(ctx, size)), ("y", number(ctx, size))],
        )?));
    }
    Ok(value)
}

fn noise<'js>(ctx: &Ctx<'js>, args: Rest<Value<'js>>) -> rquickjs::Result<Value<'js>> {
    let options = opt(&args, 0);
    let color = entry(&options, ctx, "color")?;
    let color = if color.is_undefined() {
        Value::from(object(
            ctx,
            &[
                ("r", number(ctx, 0.0)),
                ("g", number(ctx, 0.0)),
                ("b", number(ctx, 0.0)),
                ("a", number(ctx, 0.25)),
            ],
        )?)
    } else {
        parse_color(ctx, color)?
    };
    let noise_type = entry(&options, ctx, "noiseType")?;
    let noise_type = if noise_type.is_undefined() {
        string(ctx, "MONOTONE")
    } else {
        noise_type
    };
    let noise_type_text = noise_type
        .as_string()
        .and_then(|text| text.to_string().ok())
        .unwrap_or_default();
    let noise_size = noise_size(ctx, entry(&options, ctx, "noiseSize")?, (0.5, 0.5))?;
    let density = entry(&options, ctx, "density")?;
    let params = object(
        ctx,
        &[
            ("noiseType", noise_type.clone()),
            ("noiseSize", noise_size),
            (
                "density",
                if density.is_undefined() {
                    number(ctx, 1.0)
                } else {
                    density
                },
            ),
        ],
    )?;
    let alpha = color
        .as_object()
        .and_then(|object| object.get::<_, f64>("a").ok())
        .unwrap_or(0.25);
    let secondary = entry(&options, ctx, "secondaryColor")?;
    if !secondary.is_undefined() {
        params.set("secondaryColor", parse_color(ctx, secondary)?)?;
    } else if noise_type_text == "DUOTONE" {
        params.set(
            "secondaryColor",
            Value::from(object(
                ctx,
                &[
                    ("r", number(ctx, 1.0)),
                    ("g", number(ctx, 1.0)),
                    ("b", number(ctx, 1.0)),
                    ("a", number(ctx, alpha)),
                ],
            )?),
        )?;
    }
    let opacity = entry(&options, ctx, "opacity")?;
    if !opacity.is_undefined() {
        params.set("opacity", opacity)?;
    } else if noise_type_text == "MULTITONE" {
        params.set("opacity", number(ctx, alpha))?;
    }
    let seed = entry(&options, ctx, "seed")?;
    if !seed.is_undefined() {
        params.set("seed", seed)?;
    }
    let visible = entry(&options, ctx, "visible")?;
    Ok(Value::from(object(
        ctx,
        &[
            ("type", string(ctx, "NOISE")),
            ("color", color),
            (
                "visible",
                if visible.is_undefined() {
                    Value::new_bool(ctx.clone(), true)
                } else {
                    visible
                },
            ),
            ("noise", Value::from(params)),
        ],
    )?))
}

fn texture<'js>(ctx: &Ctx<'js>, args: Rest<Value<'js>>) -> rquickjs::Result<Value<'js>> {
    let options = opt(&args, 0);
    let noise_size = noise_size(ctx, entry(&options, ctx, "noiseSize")?, (4.0, 4.0))?;
    let clip = entry(&options, ctx, "clipToShape")?;
    let params = object(
        ctx,
        &[
            ("noiseSize", noise_size),
            (
                "clipToShape",
                if clip.is_undefined() {
                    Value::new_bool(ctx.clone(), false)
                } else {
                    clip
                },
            ),
        ],
    )?;
    let seed = entry(&options, ctx, "seed")?;
    if !seed.is_undefined() {
        params.set("seed", seed)?;
    }
    let radius = entry(&options, ctx, "radius")?;
    let visible = entry(&options, ctx, "visible")?;
    Ok(Value::from(object(
        ctx,
        &[
            ("type", string(ctx, "TEXTURE")),
            (
                "color",
                Value::from(object(
                    ctx,
                    &[
                        ("r", number(ctx, 0.0)),
                        ("g", number(ctx, 0.0)),
                        ("b", number(ctx, 0.0)),
                        ("a", number(ctx, 1.0)),
                    ],
                )?),
            ),
            (
                "radius",
                if radius.is_undefined() {
                    number(ctx, 4.0)
                } else {
                    radius
                },
            ),
            (
                "visible",
                if visible.is_undefined() {
                    Value::new_bool(ctx.clone(), true)
                } else {
                    visible
                },
            ),
            ("texture", Value::from(params)),
        ],
    )?))
}

/// The two kinds of handle, tagged with the symbols the TypeScript helpers use: a symbol key stays
/// out of the JSON tree, and the app's render wrapper reads it to write `$var` and `$mode`.
const VARIABLE_TAG: &str = "Symbol.for('pairdraw.variable')";
const MODE_TAG: &str = "Symbol.for('pairdraw.variable-mode')";

fn handle<'js>(
    ctx: &Ctx<'js>,
    tag: &str,
    entries: &[(&str, Value<'js>)],
) -> rquickjs::Result<Object<'js>> {
    let handle = object(ctx, entries)?;
    handle.set(ctx.eval::<Value, _>(tag)?, true)?;
    Ok(handle)
}

fn design_var<'js>(ctx: &Ctx<'js>, args: Rest<Value<'js>>) -> rquickjs::Result<Value<'js>> {
    let first = arg(&args, 0).unwrap_or_else(|| Value::new_undefined(ctx.clone()));
    match arg(&args, 1).filter(|value| !value.is_undefined()) {
        Some(name) => Ok(Value::from(handle(
            ctx,
            VARIABLE_TAG,
            &[("name", name), ("collection", first)],
        )?)),
        None => Ok(Value::from(handle(ctx, VARIABLE_TAG, &[("name", first)])?)),
    }
}

fn design_mode<'js>(ctx: &Ctx<'js>, args: Rest<Value<'js>>) -> rquickjs::Result<Value<'js>> {
    // `designMode` keeps the arguments as written; a coerced name is not what the original
    // returns (`designMode('Twin', -'Mode 1')` carries NaN, which JSON writes as null).
    let collection = arg(&args, 0).unwrap_or_else(|| Value::new_undefined(ctx.clone()));
    let name = arg(&args, 1).unwrap_or_else(|| Value::new_undefined(ctx.clone()));
    Ok(Value::from(handle(
        ctx,
        MODE_TAG,
        &[("name", name), ("collection", collection)],
    )?))
}

fn define_vars<'js>(ctx: &Ctx<'js>, args: Rest<Value<'js>>) -> rquickjs::Result<Value<'js>> {
    let collection = text_arg(&args, 0).unwrap_or_default();
    let values = arg(&args, 1).unwrap_or_else(|| empty_object(ctx));
    let mode = arg(&args, 2)
        .filter(is_plain_object)
        .and_then(|value| {
            value
                .as_object()
                .and_then(|object| object.get::<_, String>("mode").ok())
        })
        .unwrap_or_else(|| "Mode 1".to_owned());
    let modes = Array::new(ctx.clone())?;
    modes.set(
        0,
        object(
            ctx,
            &[("name", string(ctx, &mode)), ("values", values.clone())],
        )?,
    )?;
    let definition = object(
        ctx,
        &[
            ("name", string(ctx, &collection)),
            ("modes", Value::from(modes)),
        ],
    )?;
    let handles = Object::new(ctx.clone())?;
    if let Some(values) = values.as_object() {
        for item in values.props::<String, Value>() {
            let Ok((name, _)) = item else { continue };
            handles.set(
                name.as_str(),
                handle(
                    ctx,
                    VARIABLE_TAG,
                    &[
                        ("name", string(ctx, &name)),
                        ("collection", Value::from(definition.clone())),
                    ],
                )?,
            )?;
        }
    }
    Ok(Value::from(handles))
}

fn define_mode<'js>(ctx: &Ctx<'js>, args: Rest<Value<'js>>) -> rquickjs::Result<Value<'js>> {
    let name = text_arg(&args, 1).unwrap_or_default();
    let values = arg(&args, 2).unwrap_or_else(|| empty_object(ctx));
    let Some(vars) = arg(&args, 0).and_then(|value| value.as_object().cloned()) else {
        return Err(throw(
            ctx,
            "defineMode() takes the variables defineVars() returned",
        ));
    };
    let mut first_handle = None;
    if let Some((_, value)) = vars.props::<String, Value>().flatten().next() {
        first_handle = Some(value);
    }
    let Some(collection) = first_handle
        .and_then(|handle| {
            handle
                .as_object()
                .and_then(|object| object.get::<_, Value>("collection").ok())
        })
        .and_then(|value| value.as_object().cloned())
    else {
        return Err(throw(
            ctx,
            "defineMode() takes the variables defineVars() returned",
        ));
    };
    let modes = collection
        .get::<_, Value>("modes")?
        .as_array()
        .cloned()
        .ok_or_else(|| {
            throw(
                ctx,
                "defineMode() takes the variables defineVars() returned",
            )
        })?;
    for index in 0..modes.len() {
        let mode = modes.get::<Value>(index)?;
        if mode
            .as_object()
            .and_then(|object| object.get::<_, String>("name").ok())
            .as_deref()
            == Some(name.as_str())
        {
            let collection_name = collection.get::<_, String>("name").unwrap_or_default();
            return Err(throw(
                ctx,
                &format!("Collection {collection_name} already has a mode named {name}"),
            ));
        }
    }
    if modes.is_empty() {
        return Err(throw(
            ctx,
            "Cannot read properties of undefined (reading 'values')",
        ));
    }
    let known = modes
        .get::<Value>(0)
        .ok()
        .and_then(|mode| mode.as_object().cloned())
        .and_then(|mode| mode.get::<_, Value>("values").ok())
        .unwrap_or_else(|| Value::new_undefined(ctx.clone()));
    let has_own = |key: &str| -> Result<bool, String> {
        if known.is_undefined() || known.is_null() {
            return Err("Cannot convert undefined or null to object".to_owned());
        }
        if let Some(object) = known.as_object() {
            return object.contains_key(key).map_err(|error| error.to_string());
        }
        if let Some(array) = known.as_array() {
            return Ok(key == "length"
                || key
                    .parse::<usize>()
                    .ok()
                    .is_some_and(|index| index < array.len()));
        }
        if let Some(text) = known.as_string() {
            let units = text.to_string().unwrap_or_default();
            let length = units.chars().count();
            return Ok(key == "length"
                || key
                    .parse::<usize>()
                    .ok()
                    .is_some_and(|index| index < length));
        }
        Ok(false)
    };
    if let Some(values) = values.as_object() {
        for (key, _) in values.props::<String, Value>().flatten() {
            match has_own(key.as_str()) {
                Err(message) => return Err(throw(ctx, &message)),
                Ok(true) => {}
                Ok(false) => {
                    let collection_name = collection.get::<_, String>("name").unwrap_or_default();
                    return Err(throw(
                        ctx,
                        &format!("Collection {collection_name} has no variable named {key}"),
                    ));
                }
            }
        }
    }
    modes.set(
        modes.len(),
        object(ctx, &[("name", string(ctx, &name)), ("values", values)])?,
    )?;
    Ok(Value::from(handle(
        ctx,
        MODE_TAG,
        &[
            ("name", string(ctx, &name)),
            ("collection", Value::from(collection)),
        ],
    )?))
}

fn property<'js>(ctx: &Ctx<'js>, args: Rest<Value<'js>>) -> rquickjs::Result<Value<'js>> {
    let name = text_arg(&args, 0).unwrap_or_default();
    let default = arg(&args, 1).unwrap_or_else(|| Value::new_undefined(ctx.clone()));
    // The tree crosses the sandbox seam as JSON, which drops a symbol key; the handle carries
    // the `$property` marker the tree codec writes for `Symbol.for('pairdraw.component-property')`.
    let handle = object(
        ctx,
        &[("name", string(ctx, &name)), ("defaultValue", default)],
    )?;
    Ok(Value::from(object(
        ctx,
        &[("$property", Value::from(handle))],
    )?))
}

fn ref_value<'js>(ctx: &Ctx<'js>) -> rquickjs::Result<Value<'js>> {
    Ok(Value::from(Object::new(ctx.clone())?))
}

fn shader_fill<'js>(
    ctx: &Ctx<'js>,
    paint: JsValue,
    shader: JsValue,
    options: &Option<Object<'js>>,
) -> rquickjs::Result<Value<'js>> {
    let paint = js_to_rq(ctx, &paint)?;
    let object = paint
        .as_object()
        .cloned()
        .unwrap_or(Object::new(ctx.clone())?);
    let opacity = entry(options, ctx, "opacity")?;
    object.set(
        "opacity",
        if opacity.is_undefined() {
            number(ctx, 1.0)
        } else {
            opacity
        },
    )?;
    let visible = entry(options, ctx, "visible")?;
    object.set(
        "visible",
        if visible.is_undefined() {
            Value::new_bool(ctx.clone(), true)
        } else {
            visible
        },
    )?;
    object.set("blendMode", entry(options, ctx, "blendMode")?)?;
    object.set("shader", js_to_rq(ctx, &shader)?)?;
    Ok(Value::from(object))
}

fn image_key<'js>(ctx: &Ctx<'js>) -> rquickjs::Result<Vec<u16>> {
    let random: Function = ctx.globals().get("__jsx_random_hex")?;
    let key: String = random.call((20,))?;
    Ok(key.encode_utf16().collect())
}

fn shader_source<'js>(ctx: &Ctx<'js>, args: Rest<Value<'js>>) -> rquickjs::Result<Value<'js>> {
    let source = text_arg(&args, 0).unwrap_or_default();
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err(throw(
            ctx,
            "shaderSource() expects the shader code as a string: Expected the shader code to write",
        ));
    }
    let image = image_key(ctx)?;
    let (paint, shader) =
        sg_shaders::create_shader_source_paint(&trimmed.encode_utf16().collect::<Vec<_>>(), &image);
    let options = opt(&args, 1);
    let fill = shader_fill(ctx, paint, shader, &options)?;
    if let Some(options) = options
        && let Ok(uniforms) = options.get::<_, Value>("uniforms")
        && !uniforms.is_undefined()
        && let Some(shader) = fill
            .as_object()
            .and_then(|object| object.get::<_, Value>("shader").ok())
            .and_then(|value| value.as_object().cloned())
    {
        shader.set("uniforms", uniforms)?;
    }
    Ok(fill)
}

fn normalize_component<'js>(ctx: &Ctx<'js>, value: &Value<'js>) -> Result<Value<'js>, String> {
    let Some(object) = value.as_object() else {
        return Err("Expected a shader component { type }".to_owned());
    };
    let Some(kind) = object
        .get::<_, Value>("type")
        .ok()
        .and_then(|value| value.as_string().and_then(|text| text.to_string().ok()))
        .filter(|text| !text.is_empty())
    else {
        return Err("Expected a shader component type".to_owned());
    };
    let out = Object::new(ctx.clone()).map_err(|error| error.to_string())?;
    out.set("type", string(ctx, &kind))
        .map_err(|e| e.to_string())?;
    if let Ok(id) = object.get::<_, Value>("id")
        && let Some(text) = id.as_string().and_then(|text| text.to_string().ok())
    {
        out.set("id", string(ctx, &text))
            .map_err(|e| e.to_string())?;
    }
    if let Ok(props) = object.get::<_, Value>("props")
        && props.as_object().is_some()
    {
        out.set("props", props).map_err(|e| e.to_string())?;
    }
    if let Ok(children) = object.get::<_, Value>("children")
        && let Some(children) = children.as_array()
    {
        let array = Array::new(ctx.clone()).map_err(|e| e.to_string())?;
        for index in 0..children.len() {
            let child = children.get::<Value>(index).map_err(|e| e.to_string())?;
            array
                .set(index, normalize_component(ctx, &child)?)
                .map_err(|e| e.to_string())?;
        }
        out.set("children", Value::from(array))
            .map_err(|e| e.to_string())?;
    }
    Ok(Value::from(out))
}

fn normalize_preset<'js>(ctx: &Ctx<'js>, preset: &Value<'js>) -> Result<JsValue, String> {
    let components = match preset.as_array() {
        Some(array) => Value::from(array.clone()),
        None => preset
            .as_object()
            .and_then(|object| object.get::<_, Value>("components").ok())
            .ok_or_else(|| "Expected a preset { components: [...] }".to_owned())?,
    };
    let Some(components) = components.as_array() else {
        return Err("Expected components to be an array".to_owned());
    };
    if components.is_empty() {
        return Err("Invalid length: Expected >=1 but received 0\n  → at components".to_owned());
    }
    let array = Array::new(ctx.clone()).map_err(|e| e.to_string())?;
    for index in 0..components.len() {
        let component = components.get::<Value>(index).map_err(|e| e.to_string())?;
        array
            .set(index, normalize_component(ctx, &component)?)
            .map_err(|e| e.to_string())?;
    }
    let out = Object::new(ctx.clone()).map_err(|e| e.to_string())?;
    out.set("components", Value::from(array))
        .map_err(|e| e.to_string())?;
    if let Some(object) = preset.as_object()
        && let Ok(version) = object.get::<_, Value>("structureVersion")
        && version.is_number()
    {
        out.set("structureVersion", version)
            .map_err(|e| e.to_string())?;
    }
    let value = Value::from(out);
    let text = rq_to_json(&value).to_string();
    let marker_json = js_json::parse(&text.encode_utf16().collect::<Vec<_>>())
        .ok_or_else(|| "invalid shader preset".to_owned())?;
    js_value::from_json(&marker_json).map_err(|error| error.to_string())
}

fn shader<'js>(ctx: &Ctx<'js>, args: Rest<Value<'js>>) -> rquickjs::Result<Value<'js>> {
    let Some(preset) = arg(&args, 0) else {
        return Err(throw(
            ctx,
            "shader() expects a preset such as { components: [{ type: 'Aurora' }] } or an array of effects",
        ));
    };
    let preset_js = match normalize_preset(ctx, &preset) {
        Ok(preset) => preset,
        Err(error) => {
            return Err(throw(
                ctx,
                &format!(
                    "shader() expects a preset such as {{ components: [{{ type: 'Aurora' }}] }} or an array of effects:\n× {error}"
                ),
            ));
        }
    };
    let image = image_key(ctx)?;
    let (paint, shader) = sg_shaders::create_shader_paint(&preset_js, &image);
    let options = opt(&args, 1);
    shader_fill(ctx, paint, shader, &options)
}

pub fn register<'js>(ctx: &Ctx<'js>, warnings: Warnings) -> rquickjs::Result<Object<'js>> {
    let helpers = Object::new(ctx.clone())?;
    macro_rules! checked {
        ($name: literal, $run: expr, [$($known: literal),*], $at: expr) => {{
            let warnings = Rc::clone(&warnings);
            helpers.set($name, Function::new(ctx.clone(), move |ctx: Ctx<'js>, args: Rest<Value<'js>>| {
                check_options(&warnings, $name, arg(&args, $at), &[$($known),*]);
                $run(&ctx, args)
            })?)?;
        }};
    }
    checked!("solid", solid, ["opacity", "visible", "blendMode"], 1);
    checked!(
        "linearGradient",
        |ctx, args| gradient(ctx, "GRADIENT_LINEAR", args, 0),
        ["opacity", "visible", "blendMode", "transform"],
        1
    );
    checked!(
        "radialGradient",
        |ctx, args| gradient(ctx, "GRADIENT_RADIAL", args, 0),
        ["opacity", "visible", "blendMode", "transform"],
        1
    );
    checked!(
        "angularGradient",
        |ctx, args| gradient(ctx, "GRADIENT_ANGULAR", args, 0),
        ["opacity", "visible", "blendMode", "transform"],
        1
    );
    checked!(
        "diamondGradient",
        |ctx, args| gradient(ctx, "GRADIENT_DIAMOND", args, 0),
        ["opacity", "visible", "blendMode", "transform"],
        1
    );
    checked!(
        "gradient",
        |ctx, args| {
            let kind = text_arg(&args, 0).unwrap_or_else(|| "GRADIENT_LINEAR".to_owned());
            gradient(ctx, &kind, args, 1)
        },
        ["opacity", "visible", "blendMode", "transform"],
        2
    );
    checked!(
        "dropShadow",
        |ctx, args| shadow(ctx, "DROP_SHADOW", args),
        [
            "color",
            "x",
            "y",
            "offset",
            "radius",
            "spread",
            "visible",
            "blendMode",
            "showShadowBehindNode"
        ],
        0
    );
    checked!(
        "innerShadow",
        |ctx, args| shadow(ctx, "INNER_SHADOW", args),
        [
            "color",
            "x",
            "y",
            "offset",
            "radius",
            "spread",
            "visible",
            "blendMode",
            "showShadowBehindNode"
        ],
        0
    );
    checked!(
        "layerBlur",
        |ctx, args| blur(ctx, "LAYER_BLUR", args),
        ["radius", "visible"],
        0
    );
    checked!(
        "backgroundBlur",
        |ctx, args| blur(ctx, "BACKGROUND_BLUR", args),
        ["radius", "visible"],
        0
    );
    checked!(
        "foregroundBlur",
        |ctx, args| blur(ctx, "FOREGROUND_BLUR", args),
        ["radius", "visible"],
        0
    );
    checked!(
        "noise",
        noise,
        [
            "noiseType",
            "noiseSize",
            "density",
            "color",
            "secondaryColor",
            "opacity",
            "seed",
            "visible"
        ],
        0
    );
    checked!(
        "texture",
        texture,
        ["noiseSize", "radius", "clipToShape", "seed", "visible"],
        0
    );
    checked!("shader", shader, ["opacity", "visible", "blendMode"], 1);
    checked!(
        "shaderSource",
        shader_source,
        ["opacity", "visible", "blendMode", "uniforms"],
        1
    );
    helpers.set(
        "defineVars",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, args: Rest<Value<'js>>| {
            define_vars(&ctx, args)
        })?,
    )?;
    helpers.set(
        "defineMode",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, args: Rest<Value<'js>>| {
            define_mode(&ctx, args)
        })?,
    )?;
    helpers.set(
        "designVar",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, args: Rest<Value<'js>>| {
            design_var(&ctx, args)
        })?,
    )?;
    helpers.set(
        "designMode",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, args: Rest<Value<'js>>| {
            design_mode(&ctx, args)
        })?,
    )?;
    helpers.set(
        "property",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, args: Rest<Value<'js>>| {
            property(&ctx, args)
        })?,
    )?;
    helpers.set(
        "ref",
        Function::new(ctx.clone(), |ctx: Ctx<'js>| ref_value(&ctx))?,
    )?;
    Ok(helpers)
}
