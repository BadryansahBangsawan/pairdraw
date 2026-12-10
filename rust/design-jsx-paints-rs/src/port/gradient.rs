//! `gradient` (`packages/design-jsx/src/paints.ts:106`): its Valibot schemas, `parseScriptInput`
//! (`packages/design-jsx/src/schema.ts:28`) with `v.summarize`, and the stop conversion.

use js_value::{JsObject, JsValue as Js, ops};
use valibot::{self as vb, Issue, Schema};

const MATRIX_KEYS: [&str; 6] = ["m00", "m01", "m02", "m10", "m11", "m12"];
const IDENTITY: [f64; 6] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// `GRADIENT_HELPERS[type]` as a template literal prints it: a plain object's lookup, so keys of
/// `Object.prototype` find its members.
fn helper_name(kind: &Js) -> Result<String, String> {
    let key = String::from_utf16_lossy(&ops::to_js_string(kind)?);
    Ok(match key.as_str() {
        "GRADIENT_LINEAR" => "linearGradient".into(),
        "GRADIENT_RADIAL" => "radialGradient".into(),
        "GRADIENT_ANGULAR" => "angularGradient".into(),
        "GRADIENT_DIAMOND" => "diamondGradient".into(),
        other => js_object::inherited(other).map_or("undefined".into(), |i| i.to_js_string()),
    })
}

/// A union message function: `<expected> but received ${issue.received}`.
fn received(expected: &'static str) -> impl Fn(&Issue) -> String {
    move |issue| format!("Expected {expected} but received {}", issue.received)
}

/// `colorSchema` of `paints.ts`: a CSS color string or `{ r, g, b, a }`.
fn color_schema() -> Schema {
    let channels = ["r", "g", "b", "a"].map(|k| (k, vb::number()));
    vb::union([vb::string(), vb::object(channels)])
}

/// `stopsSchema`.
fn stops_schema() -> Schema {
    let stop = vb::union([
        vb::tuple([color_schema(), vb::number()]),
        vb::object([("color", color_schema()), ("position", vb::number())]),
    ])
    .message_with(received("[color, position] or { color, position }"));
    vb::array(stop)
}

fn finite() -> Schema {
    vb::pipe(vb::number(), [vb::finite().into()])
}

/// `paintTransformSchema` (`packages/scene-graph/src/paints/schema.ts`).
fn transform_schema() -> Schema {
    let row = || vb::strict_tuple([finite(), finite(), finite()]);
    let to_fields = vb::transform(|rows| {
        let cells = match &rows {
            Js::Array(rows) => rows
                .iter()
                .flat_map(|row| match row {
                    Js::Array(items) => items.clone(),
                    _ => Vec::new(),
                })
                .collect(),
            _ => Vec::new(),
        };
        let mut out = JsObject::new();
        for (key, value) in MATRIX_KEYS.iter().zip(cells) {
            out.insert(*key, value);
        }
        Js::Object(out)
    });
    let rows = vb::pipe(vb::strict_tuple([row(), row()]), [to_fields.into()]);
    let fields = vb::strict_object(MATRIX_KEYS.map(|k| (k, finite())));
    vb::union([rows, fields]).message_with(received(
        "[[a, b, c], [d, e, f]] or { m00, m01, m02, m10, m11, m12 }",
    ))
}

/// `v.summarize(issues)`: each message, with its dot path when it has one.
fn summarize(issues: &[Issue]) -> String {
    let mut summary = String::new();
    for issue in issues {
        if !summary.is_empty() {
            summary.push('\n');
        }
        summary.push_str(&format!("× {}", issue.message));
        let keys: Vec<String> = issue
            .path
            .iter()
            .flatten()
            .map(|item| String::from_utf16_lossy(&ops::to_js_string(&item.key).unwrap_or_default()))
            .collect();
        if !keys.is_empty() {
            summary.push_str(&format!("\n  → at {}", keys.join(".")));
        }
    }
    summary
}

/// `parseScriptInput(heading, schema, value)`.
fn parse_script_input(heading: &str, schema: &Schema, value: Js) -> Result<Js, String> {
    let result = vb::safe_parse(schema, value);
    if result.success {
        return Ok(result.output);
    }
    let issues = result.issues.unwrap_or_default();
    Err(format!("{heading}:\n{}", summarize(&issues)))
}

/// `toColor`: a string is parsed in sRGB, black when it is no color.
fn to_color(color: Js) -> Result<Js, String> {
    match color {
        Js::String(units) => {
            let parsed = sg_color::parse_color(String::from_utf16_lossy(&units), None)?;
            js_value::from_marker_json(&parsed.to_string())
        }
        other => Ok(other),
    }
}

/// `toStop`.
fn to_stop(stop: Js) -> Result<Js, String> {
    let (color, position) = match stop {
        Js::Object(object) => (
            ops::get(&Js::Object(object.clone()), "color")?,
            ops::get(&Js::Object(object), "position")?,
        ),
        tuple => (ops::get_at(&tuple, 0.0)?, ops::get_at(&tuple, 1.0)?),
    };
    let mut out = JsObject::new();
    out.insert("color", to_color(color)?);
    out.insert("position", position);
    Ok(Js::Object(out))
}

/// `options.<key> ?? fallback`.
pub(super) fn or_default(options: &Js, key: &str, fallback: Js) -> Result<Js, String> {
    let value = ops::get(options, key)?;
    Ok(if ops::nullish(&value) {
        fallback
    } else {
        value
    })
}

/// `gradient(type, stops, options)`, with `options` already defaulted to `{}`.
pub(super) fn gradient(kind: Js, stops: Js, options: &Js) -> Result<Js, String> {
    let mut out = JsObject::new();
    out.insert("type", kind.clone());
    let mut color = JsObject::new();
    for key in ["r", "g", "b", "a"] {
        color.insert(key, Js::Number(0.0));
    }
    out.insert("color", Js::Object(color));
    out.insert("opacity", or_default(options, "opacity", Js::Number(1.0))?);
    out.insert("visible", or_default(options, "visible", Js::Bool(true))?);
    out.insert("blendMode", ops::get(options, "blendMode")?);
    let name = helper_name(&kind)?;
    let heading =
        format!("{name}() expects an array of stops, such as [['#3b82f6', 0], ['#8b5cf6', 1]]");
    let Js::Array(parsed) = parse_script_input(&heading, &stops_schema(), stops)? else {
        return Err("stopsSchema returned no array".into());
    };
    let stops = parsed.into_iter().map(to_stop).collect::<Result<_, _>>()?;
    out.insert("gradientStops", Js::Array(stops));
    let transform = match ops::get(options, "transform")? {
        Js::Undefined => {
            let mut identity = JsObject::new();
            for (key, value) in MATRIX_KEYS.iter().zip(IDENTITY) {
                identity.insert(*key, Js::Number(value));
            }
            Js::Object(identity)
        }
        given => {
            let heading = format!(
                "{name}() expects a transform as Figma's [[a, b, c], [d, e, f]], such as [[0, 1, 0], [-1, 0, 1]], or {{ m00, m01, m02, m10, m11, m12 }}"
            );
            parse_script_input(&heading, &transform_schema(), given)?
        }
    };
    out.insert("gradientTransform", transform);
    Ok(Js::Object(out))
}
