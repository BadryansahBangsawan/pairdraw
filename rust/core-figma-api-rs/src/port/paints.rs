//! `parseFigmaPaints` (`paints.ts`) on the shared Valibot mirror.

use js_value::{JsObject, JsValue as V, ops};
use valibot::{self as vb, Issue, Origin, PathItem, Schema};

use super::effects::{BLEND_MODES, issue_path};
use super::setter_message;

/// `PAINT_TYPES` (`paints.ts:22`), in the order Figma's message lists them.
const PAINT_TYPES: [&str; 8] = [
    "SOLID",
    "SHADER",
    "GRADIENT_LINEAR",
    "GRADIENT_RADIAL",
    "GRADIENT_ANGULAR",
    "GRADIENT_DIAMOND",
    "IMAGE",
    "VIDEO",
];

const SCALE_MODES: [&str; 4] = ["FILL", "FIT", "CROP", "TILE"];

const FILTERS: [&str; 7] = [
    "exposure",
    "contrast",
    "saturation",
    "temperature",
    "tint",
    "highlights",
    "shadows",
];

/// `invalidOption`: Figma's message for a value that is none of `options`.
fn invalid_option(options: &[&str]) -> String {
    let quoted: Vec<String> = options.iter().map(|o| format!("\"{o}\"")).collect();
    format!("Invalid option: expected one of {}", quoted.join("|"))
}

fn range(min: f64, max: f64) -> Schema {
    let actions = [vb::min_value(min).into(), vb::max_value(max).into()];
    vb::pipe(vb::number(), actions)
}

fn unit() -> Schema {
    range(0.0, 1.0)
}

fn rgba(alpha: Schema) -> Schema {
    vb::strict_object([("r", unit()), ("g", unit()), ("b", unit()), ("a", alpha)])
}

fn color_binding() -> Schema {
    let alias = vb::object([
        ("type", vb::literal(V::string("VARIABLE_ALIAS"))),
        ("id", vb::string()),
    ]);
    vb::optional(vb::strict_object([("color", vb::optional(alias))]))
}

fn choice(options: &[&str]) -> Schema {
    vb::picklist_str(options.iter().copied()).message(&invalid_option(options))
}

fn paint_entries() -> [(&'static str, Schema); 3] {
    [
        ("visible", vb::optional(vb::boolean())),
        ("opacity", vb::optional(unit())),
        ("blendMode", vb::optional(choice(&BLEND_MODES))),
    ]
}

fn media(kind: &'static str, hash: &'static str, transform: &'static str) -> Schema {
    let filters = FILTERS.map(|name| (name, vb::optional(range(-1.0, 1.0))));
    let mut entries = vec![
        ("type", vb::literal(V::string(kind))),
        (hash, vb::nullable(vb::string())),
        (transform, vb::optional(vb::unknown())),
        ("scaleMode", choice(&SCALE_MODES)),
        ("scalingFactor", vb::optional(vb::number())),
        ("rotation", vb::optional(vb::number())),
        ("filters", vb::optional(vb::strict_object(filters))),
    ];
    entries.extend(paint_entries());
    vb::strict_object(entries)
}

/// `v.array(paintSchema)` (`paints.ts:100`).
fn paints_schema() -> Schema {
    let mut solid = vec![
        ("type", vb::literal(V::string("SOLID"))),
        ("color", rgba(vb::optional(unit()))),
    ];
    solid.extend(paint_entries());
    solid.push(("boundVariables", color_binding()));
    let stop = vb::strict_object([
        ("position", unit()),
        ("color", rgba(unit())),
        ("boundVariables", color_binding()),
    ]);
    let mut gradient = vec![
        ("type", vb::picklist_str(PAINT_TYPES[2..6].iter().copied())),
        ("gradientTransform", vb::optional(vb::unknown())),
        ("gradientStops", vb::array(stop)),
    ];
    gradient.extend(paint_entries());
    vb::array(vb::variant(
        "type",
        [
            vb::strict_object(solid),
            vb::strict_object(gradient),
            media("IMAGE", "imageHash", "imageTransform"),
            media("VIDEO", "videoHash", "videoTransform"),
        ],
    ))
}

fn get(value: &V, key: &str) -> V {
    ops::get(value, key).unwrap_or(V::Undefined)
}

fn text(value: &V) -> String {
    String::from_utf16_lossy(&ops::to_js_string(value).unwrap_or_default())
}

/// `received` (`accessors/text/messages.ts:6`).
fn received(value: &V) -> &'static str {
    match value {
        V::Number(n) if n.is_nan() => "nan",
        V::Array(_) => "array",
        V::Null => "null",
        other => ops::type_of(other),
    }
}

/// `where`: a paint itself by its index, a field by its path.
fn place(path: &[PathItem]) -> String {
    match path {
        [] => String::new(),
        [only] if matches!(only.key, V::Number(_)) => format!(" at index {}", text(&only.key)),
        _ => format!(" at {}", issue_path(Some(path))),
    }
}

/// `issueProblem` (`paints.ts:224`). Valibot's `requirement` is read back from `expected`.
fn issue_problem(issue: &Issue) -> String {
    let path = issue.path.as_deref().unwrap_or_default();
    let requirement = || issue.expected.as_deref().unwrap_or_default().get(2..);
    if let Some(last) = path.last().filter(|item| item.origin == Origin::Key) {
        if issue.expected.as_deref() == Some("never") {
            let rest = &path[..path.len() - 1];
            return format!("Unrecognized key: \"{}\"{}", text(&last.key), place(rest));
        }
        let problem = if last.key == V::string("scaleMode") {
            invalid_option(&SCALE_MODES)
        } else {
            "Required value missing".into()
        };
        return format!("{problem}{}", place(path));
    }
    let at = place(path);
    match issue.type_ {
        "picklist" => format!("{}{at}", issue.message),
        "max_value" => format!(
            "Too big: expected number to be <={}{at}",
            requirement().unwrap_or_default()
        ),
        "min_value" => format!(
            "Too small: expected number to be >={}{at}",
            requirement().unwrap_or_default()
        ),
        _ if issue.input == V::Undefined => format!("Required value missing{at}"),
        kind => {
            let expected = match kind {
                "strict_object" | "object" | "variant" => "object",
                "array" | "number" | "string" | "boolean" => kind,
                _ => issue.expected.as_deref().unwrap_or(kind),
            };
            format!(
                "Expected {expected}, received {}{at}",
                received(&issue.input)
            )
        }
    }
}

/// `typeProblem` (`paints.ts:248`).
fn type_problem(paints: &[V]) -> Option<String> {
    let typed = vb::object([("type", vb::unknown())]);
    for (index, paint) in paints.iter().enumerate() {
        if !vb::is(&typed, paint) {
            continue;
        }
        let kind = get(paint, "type");
        if kind == V::string("SHADER") {
            return Some(format!("SHADER paints are not supported at [{index}].type"));
        }
        if !PAINT_TYPES
            .iter()
            .any(|t| ops::same_value_zero(&kind, &V::string(t)))
        {
            return Some(format!(
                "Expected [{index}].type to be one of the following: {}",
                PAINT_TYPES.join(", ")
            ));
        }
    }
    None
}

fn is_row(value: &V) -> bool {
    matches!(value, V::Array(cells) if cells.len() == 3
        && cells.iter().all(|c| matches!(c, V::Number(n) if n.is_finite())))
}

/// `transformProblem` (`paints.ts:273`).
fn transform_problem(value: &V) -> Option<String> {
    let V::Array(rows) = value else {
        if *value == V::Undefined {
            return Some("Required value missing".into());
        }
        let kind = if *value == V::Null {
            "null"
        } else {
            ops::type_of(value)
        };
        return Some(format!("Expected array, received {kind}"));
    };
    match rows.len() {
        0 | 1 => Some("Too small: expected array to have exactly 2 items".into()),
        2 if rows.iter().all(is_row) => None,
        2 => Some("Expected array of 3 numbers".into()),
        _ => Some("Too big: expected array to have exactly 2 items".into()),
    }
}

struct Site<'a> {
    index: usize,
    method: &'a str,
    property: &'a str,
}

/// `sceneTransform` (`paints.ts:289`).
fn scene_transform(paint: &V, field: &str, site: &Site) -> Result<Option<V>, String> {
    let value = get(paint, field);
    if value == V::Undefined && field != "gradientTransform" {
        return Ok(None);
    }
    if let Some(problem) = transform_problem(&value) {
        let at = format!("[{}].{field}", site.index);
        let message = format!(
            "Expected {at} to be one of the following, but none matched:\n  {problem} at {at}"
        );
        return Err(setter_message(site.method, site.property, &message));
    }
    let cell = |row: usize, col: usize| get(&get(&value, &row.to_string()), &col.to_string());
    let names = [("m00", 0, 0), ("m01", 0, 1), ("m02", 0, 2)];
    let lower = [("m10", 1, 0), ("m11", 1, 1), ("m12", 1, 2)];
    let matrix = names
        .into_iter()
        .chain(lower)
        .map(|(k, r, c)| (k, cell(r, c)));
    Ok(Some(V::Object(matrix.collect())))
}

fn black() -> V {
    let n = V::Number;
    let color = [("r", n(0.0)), ("g", n(0.0)), ("b", n(0.0)), ("a", n(1.0))];
    V::Object(color.into_iter().collect())
}

/// `sceneFill` (`paints.ts:317`).
fn scene_fill(paint: &V, site: &Site) -> Result<V, String> {
    let field = |key: &str| get(paint, key);
    let or = |value: V, fallback: V| {
        if ops::nullish(&value) {
            fallback
        } else {
            value
        }
    };
    let kind = field("type");
    let mut fill = JsObject::new();
    fill.insert("type", kind.clone());
    fill.insert("visible", or(field("visible"), V::Bool(true)));
    fill.insert("opacity", or(field("opacity"), V::Number(1.0)));
    let blend = field("blendMode");
    if ops::truthy(&blend) {
        fill.insert("blendMode", blend);
    }
    if kind == V::string("SOLID") {
        let color = field("color");
        let alpha = or(get(&color, "a"), V::Number(1.0));
        fill.insert("opacity", or(field("opacity"), alpha));
        let channel = |key: &'static str| (key, get(&color, key));
        let rgb = [
            channel("r"),
            channel("g"),
            channel("b"),
            ("a", V::Number(1.0)),
        ];
        fill.insert("color", V::Object(rgb.into_iter().collect()));
        return Ok(V::Object(fill));
    }
    fill.insert("color", black());
    if kind == V::string("IMAGE") || kind == V::string("VIDEO") {
        let (hash, transform) = if kind == V::string("IMAGE") {
            (
                field("imageHash"),
                scene_transform(paint, "imageTransform", site)?,
            )
        } else {
            (
                field("videoHash"),
                scene_transform(paint, "videoTransform", site)?,
            )
        };
        fill.insert("imageScaleMode", field("scaleMode"));
        if hash != V::Null {
            fill.insert("imageHash", hash);
        }
        if let Some(transform) = transform {
            fill.insert("imageTransform", transform);
        }
        for (from, to) in [("rotation", "imageRotation"), ("scalingFactor", "scale")] {
            if field(from) != V::Undefined {
                fill.insert(to, field(from));
            }
        }
        // `pickBy(filters ?? {}, Boolean)`, kept only when a slider is left.
        if let V::Object(filters) = field("filters") {
            let mut moved = JsObject::new();
            for (key, value) in filters.iter().filter(|(_, value)| ops::truthy(value)) {
                moved.insert(key, value.clone());
            }
            if !moved.is_empty() {
                fill.insert("filters", V::Object(moved));
            }
        }
        return Ok(V::Object(fill));
    }
    let stops = match field("gradientStops") {
        V::Array(stops) => stops
            .iter()
            .map(|stop| {
                let pair = [
                    ("position", get(stop, "position")),
                    ("color", get(stop, "color")),
                ];
                V::Object(pair.into_iter().collect())
            })
            .collect(),
        _ => Vec::new(),
    };
    fill.insert("gradientStops", V::Array(stops));
    let transform = scene_transform(paint, "gradientTransform", site)?;
    fill.insert("gradientTransform", transform.unwrap_or(V::Undefined));
    Ok(V::Object(fill))
}

/// `/^[0-9a-f]{40}$/i`.
fn is_sha1(hash: &[u16]) -> bool {
    hash.len() == 40
        && hash
            .iter()
            .all(|u| char::from_u32(u32::from(*u)).is_some_and(|c| c.is_ascii_hexdigit()))
}

/// `parseFigmaPaints` (`paints.ts:362`).
pub(super) fn parse(value: &V, method: &str, property: &str) -> Result<Vec<V>, String> {
    let V::Array(paints) = value else {
        let problem = format!("Expected array, received {}", received(value));
        return Err(setter_message(method, property, &problem));
    };
    if let Some(problem) = type_problem(paints) {
        return Err(setter_message(method, property, &problem));
    }
    let result = vb::safe_parse(&paints_schema(), value.clone());
    if let Some(issues) = &result.issues {
        let lines: Vec<String> = issues.iter().map(issue_problem).collect();
        return Err(setter_message(method, property, &lines.join("\n")));
    }
    let V::Array(output) = &result.output else {
        return Ok(Vec::new());
    };
    for paint in output {
        if get(paint, "type") == V::string("VIDEO")
            && let V::String(hash) = get(paint, "videoHash")
            && !is_sha1(&hash)
        {
            return Err(format!("in {method}: Invalid SHA1 hash"));
        }
    }
    let site = |index| Site {
        index,
        method,
        property,
    };
    output
        .iter()
        .enumerate()
        .map(|(index, paint)| scene_fill(paint, &site(index)))
        .collect()
}
