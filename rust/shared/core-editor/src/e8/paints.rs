//! The paint setters of `accessors/visual.ts` with `parseFigmaPaints` (paints.ts): solid paints,
//! and the errors `parseFigmaPaints` gives before its schema runs.

use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use super::value::{self, V, obj, s, units};
use super::{error, type_error};
use crate::{Editor, R, kind};

const GRADIENT_TYPES: [&str; 4] = [
    "GRADIENT_LINEAR",
    "GRADIENT_RADIAL",
    "GRADIENT_ANGULAR",
    "GRADIENT_DIAMOND",
];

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

/// `received(value)` (text/messages.ts).
fn received(v: &V) -> &'static str {
    match v {
        V::Num(n) if n.is_nan() => "nan",
        V::Arr(_) => "array",
        V::Null => "null",
        other => other.type_name(),
    }
}

const BLEND_MODES: [&str; 19] = [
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
    "PASS_THROUGH",
];

/// The issues of one paint's schema check, worded by `issueProblem` (paints.ts).
struct Issues(Vec<String>);

impl Issues {
    /// `where(path)`: a paint by its index, a field by its path.
    fn at(path: &str) -> String {
        if path.starts_with('[') && !path[1..].contains(['[', '.']) {
            format!(" at index {}", &path[1..path.len() - 1])
        } else {
            format!(" at {path}")
        }
    }

    fn missing(&mut self, path: &str) {
        self.0
            .push(format!("Required value missing{}", Self::at(path)));
    }

    fn expected(&mut self, what: &str, input: &V, path: &str) {
        if matches!(input, V::Undef) {
            return self.missing(path);
        }
        self.0.push(format!(
            "Expected {what}, received {}{}",
            received(input),
            Self::at(path)
        ));
    }

    /// `v.pipe(v.number(), v.minValue(0), v.maxValue(1))`.
    fn unit(&mut self, input: &V, path: &str) -> f64 {
        match input {
            V::Num(n) if !n.is_nan() => {
                if *n < 0.0 {
                    self.0.push(format!(
                        "Too small: expected number to be >=0{}",
                        Self::at(path)
                    ));
                }
                if *n > 1.0 {
                    self.0.push(format!(
                        "Too big: expected number to be <=1{}",
                        Self::at(path)
                    ));
                }
                *n
            }
            other => {
                self.expected("number", other, path);
                f64::NAN
            }
        }
    }

    /// A `strictObject` entry: missing when the key is absent.
    fn entry<'a>(fields: &'a [(Vec<u16>, V)], key: &str) -> Option<&'a V> {
        fields
            .iter()
            .find(|(k, _)| *k == units(key))
            .map(|(_, v)| v)
    }

    /// `strictObject`'s unknown keys, after its entries.
    fn unknown(&mut self, fields: &[(Vec<u16>, V)], known: &[&str], path: &str) {
        for (key, _) in fields {
            if !known.iter().any(|k| units(k) == *key) {
                self.0.push(format!(
                    "Unrecognized key: \"{}\"{}",
                    String::from_utf16_lossy(key),
                    Self::at(path)
                ));
            }
        }
    }
}

/// `colorBindingSchema` at `{at}.boundVariables`; a binding to a variable the graph holds is
/// not ported (`setPaintBindings`).
fn color_binding(fields: &[(Vec<u16>, V)], at: &str, issues: &mut Issues) -> R<()> {
    let bat = format!("{at}.boundVariables");
    match Issues::entry(fields, "boundVariables") {
        None | Some(V::Undef) => {}
        Some(V::Obj(binding)) => {
            let cat = format!("{bat}.color");
            match Issues::entry(binding, "color") {
                None | Some(V::Undef) => {}
                Some(V::Obj(alias)) => {
                    match Issues::entry(alias, "type") {
                        None => issues.missing(&format!("{cat}.type")),
                        Some(ty) if ty.same(&s("VARIABLE_ALIAS")) => {}
                        Some(ty) => {
                            issues.expected("\"VARIABLE_ALIAS\"", ty, &format!("{cat}.type"))
                        }
                    }
                    match Issues::entry(alias, "id") {
                        None => issues.missing(&format!("{cat}.id")),
                        Some(V::Str(_)) => {}
                        Some(other) => issues.expected("string", other, &format!("{cat}.id")),
                    }
                }
                Some(other) => issues.expected("object", other, &cat),
            }
            issues.unknown(binding, &["color"], &bat);
        }
        Some(other) => issues.expected("object", other, &bat),
    }
    Ok(())
}

/// `v.strictObject({ r, g, b, a })` of unit channels at `at`; `a` is NaN when optional and absent.
fn color_channels(color: &V, at: &str, alpha_optional: bool, issues: &mut Issues) -> [f64; 4] {
    let mut out = [f64::NAN; 4];
    let V::Obj(fields) = color else {
        issues.expected("object", color, at);
        return out;
    };
    for (slot, key) in out.iter_mut().zip(["r", "g", "b", "a"]) {
        let path = format!("{at}.{key}");
        match Issues::entry(fields, key) {
            None | Some(V::Undef) if key == "a" && alpha_optional => {}
            None => issues.missing(&path),
            Some(v) => *slot = issues.unit(v, &path),
        }
    }
    issues.unknown(fields, &["r", "g", "b", "a"], at);
    out
}

fn color_object(c: [f64; 4]) -> V {
    obj(vec![
        ("r", V::Num(c[0])),
        ("g", V::Num(c[1])),
        ("b", V::Num(c[2])),
        ("a", V::Num(c[3])),
    ])
}

/// `paintEntries`: visible, opacity and blendMode at `at`.
fn paint_entries(
    fields: &[(Vec<u16>, V)],
    at: &str,
    issues: &mut Issues,
) -> (bool, Option<f64>, V) {
    let visible = match Issues::entry(fields, "visible") {
        None | Some(V::Undef) => true,
        Some(V::Bool(b)) => *b,
        Some(other) => {
            issues.expected("boolean", other, &format!("{at}.visible"));
            true
        }
    };
    let opacity = match Issues::entry(fields, "opacity") {
        None | Some(V::Undef) => None,
        Some(v) => Some(issues.unit(v, &format!("{at}.opacity"))),
    };
    let blend = Issues::entry(fields, "blendMode")
        .cloned()
        .unwrap_or(V::Undef);
    if !matches!(blend, V::Undef) && !BLEND_MODES.iter().any(|m| blend.same(&s(m))) {
        let options: Vec<String> = BLEND_MODES.iter().map(|m| format!("\"{m}\"")).collect();
        issues.0.push(format!(
            "Invalid option: expected one of {}{}",
            options.join("|"),
            Issues::at(&format!("{at}.blendMode"))
        ));
    }
    (visible, opacity, blend)
}

/// A gradient's `gradientStops` at `at`, as `sceneFill` copies them.
fn gradient_stops(fields: &[(Vec<u16>, V)], at: &str, issues: &mut Issues) -> R<Vec<V>> {
    let path = format!("{at}.gradientStops");
    let mut stops = Vec::new();
    match Issues::entry(fields, "gradientStops") {
        None => issues.missing(&path),
        Some(V::Arr(items)) => {
            for (j, stop) in items.iter().enumerate() {
                let sat = format!("{path}[{j}]");
                let V::Obj(stop_fields) = stop else {
                    issues.expected("object", stop, &sat);
                    continue;
                };
                let position = match Issues::entry(stop_fields, "position") {
                    None => {
                        issues.missing(&format!("{sat}.position"));
                        f64::NAN
                    }
                    Some(v) => issues.unit(v, &format!("{sat}.position")),
                };
                let cat = format!("{sat}.color");
                let color = match Issues::entry(stop_fields, "color") {
                    None => {
                        issues.missing(&cat);
                        [f64::NAN; 4]
                    }
                    Some(c) => color_channels(c, &cat, false, issues),
                };
                color_binding(stop_fields, &sat, issues)?;
                issues.unknown(stop_fields, &["position", "color", "boundVariables"], &sat);
                stops.push(obj(vec![
                    ("position", V::Num(position)),
                    ("color", color_object(color)),
                ]));
            }
        }
        Some(other) => issues.expected("array", other, &path),
    }
    Ok(stops)
}

/// `transformProblem(value)` (paints.ts).
fn transform_problem(value: &V) -> R<Option<String>> {
    Ok(match value {
        V::Undef => Some("Required value missing".to_owned()),
        V::Arr(rows) if rows.len() < 2 => {
            Some("Too small: expected array to have exactly 2 items".to_owned())
        }
        V::Arr(rows) if rows.len() > 2 => {
            Some("Too big: expected array to have exactly 2 items".to_owned())
        }
        V::Arr(rows) => {
            let row = |r: &V| {
                matches!(r, V::Arr(items) if items.len() == 3
                    && items.iter().all(|i| matches!(i, V::Num(n) if n.is_finite())))
            };
            (!rows.iter().all(row)).then(|| "Expected array of 3 numbers".to_owned())
        }
        V::Null => Some("Expected array, received null".to_owned()),
        V::Func | V::Other(_) | V::Node(_) | V::Bytes(_) => {
            Some(format!("Expected array, received {}", value.js_string()))
        }
        other => Some(format!("Expected array, received {}", other.type_name())),
    })
}

/// A paint the schema accepted, waiting for `sceneFill`.
enum Checked {
    Solid(V),
    Gradient {
        base: Vec<(&'static str, V)>,
        stops: Vec<V>,
        transform: V,
    },
    /// An image or video paint: its hash, scale mode and the media fields it carries.
    Media {
        base: Vec<(&'static str, V)>,
        hash: V,
        transform_key: &'static str,
        transform: V,
    },
}

const SCALE_MODES: [&str; 4] = ["FILL", "FIT", "CROP", "TILE"];

/// `mediaEntries` of `paintSchema`: an `IMAGE` or `VIDEO` paint, checked in Valibot's words.
fn check_media(fields: &[(Vec<u16>, V)], video: bool, at: &str, issues: &mut Issues) -> R<Checked> {
    let (hash_key, transform_key) = if video {
        ("videoHash", "videoTransform")
    } else {
        ("imageHash", "imageTransform")
    };
    let before = issues.0.len();
    let hash = match Issues::entry(fields, hash_key) {
        None => {
            issues.missing(&format!("{at}.{hash_key}"));
            V::Undef
        }
        Some(V::Null) => V::Null,
        Some(V::Str(_)) => Issues::entry(fields, hash_key).cloned().unwrap_or(V::Undef),
        Some(other) => {
            issues.expected("string", other, &format!("{at}.{hash_key}"));
            V::Undef
        }
    };
    let option = format!(
        "Invalid option: expected one of {}",
        SCALE_MODES
            .iter()
            .map(|m| format!("\"{m}\""))
            .collect::<Vec<_>>()
            .join("|")
    );
    let mode = match Issues::entry(fields, "scaleMode") {
        None => {
            issues.0.push(format!(
                "{option}{}",
                Issues::at(&format!("{at}.scaleMode"))
            ));
            V::Undef
        }
        Some(mode) => {
            if !SCALE_MODES.iter().any(|m| mode.same(&s(m))) {
                issues.0.push(format!(
                    "{option}{}",
                    Issues::at(&format!("{at}.scaleMode"))
                ));
            }
            mode.clone()
        }
    };
    let transform = Issues::entry(fields, transform_key)
        .cloned()
        .unwrap_or(V::Undef);
    for (key, unit) in [("scalingFactor", false), ("rotation", false)] {
        match Issues::entry(fields, key) {
            None | Some(V::Undef) => {}
            Some(v) => {
                if !matches!(v, V::Num(_)) {
                    issues.expected("number", v, &format!("{at}.{key}"));
                }
            }
        }
        let _ = unit;
    }
    let filters = Issues::entry(fields, "filters")
        .cloned()
        .unwrap_or(V::Undef);
    let mut filter_fields: Vec<(Vec<u16>, V)> = Vec::new();
    if !matches!(filters, V::Undef | V::Null) {
        let cat = format!("{at}.filters");
        let V::Obj(entries) = &filters else {
            issues.expected("object", &filters, &cat);
            return Ok(Checked::Media {
                base: Vec::new(),
                hash,
                transform_key,
                transform,
            });
        };
        const FILTERS: [&str; 7] = [
            "exposure",
            "contrast",
            "saturation",
            "temperature",
            "tint",
            "highlights",
            "shadows",
        ];
        for key in FILTERS {
            let Some(v) = Issues::entry(entries, key) else {
                continue;
            };
            if matches!(v, V::Undef) {
                continue;
            }
            let path = format!("{cat}.{key}");
            match v {
                V::Num(n) if !n.is_nan() && *n < -1.0 => {
                    issues.0.push(format!(
                        "Too small: expected number to be >=-1{}",
                        Issues::at(&path)
                    ));
                }
                V::Num(n) if !n.is_nan() && *n > 1.0 => {
                    issues.0.push(format!(
                        "Too big: expected number to be <=1{}",
                        Issues::at(&path)
                    ));
                }
                V::Num(n) if !n.is_nan() => {
                    filter_fields.push((units(key), v.clone()));
                }
                other => issues.expected("number", other, &path),
            }
        }
        issues.unknown(entries, &FILTERS, &cat);
    }
    issues.unknown(
        fields,
        &[
            "type",
            hash_key,
            transform_key,
            "scaleMode",
            "scalingFactor",
            "rotation",
            "filters",
            "visible",
            "opacity",
            "blendMode",
        ],
        at,
    );
    let (visible, opacity, blend) = paint_entries(fields, at, issues);
    if issues.0.len() > before {
        return Ok(Checked::Media {
            base: Vec::new(),
            hash,
            transform_key,
            transform,
        });
    }
    let mut base = vec![("type", if video { s("VIDEO") } else { s("IMAGE") })];
    base.push(("imageScaleMode", mode.clone()));
    base.push(("visible", V::Bool(visible)));
    base.push(("opacity", V::Num(opacity.unwrap_or(1.0))));
    if blend.truthy() {
        base.push(("blendMode", blend));
    }
    if let Some(v) = Issues::entry(fields, "rotation") {
        base.push(("imageRotation", v.clone()));
    }
    if let Some(v) = Issues::entry(fields, "scalingFactor") {
        base.push(("scale", v.clone()));
    }
    if !filter_fields.is_empty() {
        base.push(("filters", V::Obj(filter_fields)));
    }
    Ok(Checked::Media {
        base,
        hash,
        transform_key,
        transform,
    })
}

/// `paintSchema` for solid and gradient paints: the checked paint, or `None` after recording
/// the schema's issues.
fn check_paint(paint: &V, index: usize, issues: &mut Issues) -> R<Option<Checked>> {
    let at = format!("[{index}]");
    let V::Obj(fields) = paint else {
        issues.expected("object", paint, &at);
        return Ok(None);
    };
    let before = issues.0.len();
    let solid = paint.get("type").same(&s("SOLID"));
    if paint.get("type").same(&s("IMAGE")) || paint.get("type").same(&s("VIDEO")) {
        let video = paint.get("type").same(&s("VIDEO"));
        return check_media(fields, video, &at, issues).map(Some);
    }
    if !solid && !GRADIENT_TYPES.iter().any(|t| paint.get("type").same(&s(t))) {
        return Err(type_error("paint.type is not a function"));
    }
    let mut channels = [f64::NAN; 4];
    let mut stops = Vec::new();
    if solid {
        match Issues::entry(fields, "color") {
            None => issues.missing(&format!("{at}.color")),
            Some(c) => channels = color_channels(c, &format!("{at}.color"), true, issues),
        }
    } else {
        stops = gradient_stops(fields, &at, issues)?;
    }
    let (visible, opacity, blend) = paint_entries(fields, &at, issues);
    if solid {
        color_binding(fields, &at, issues)?;
        issues.unknown(
            fields,
            &[
                "type",
                "color",
                "visible",
                "opacity",
                "blendMode",
                "boundVariables",
            ],
            &at,
        );
    } else {
        issues.unknown(
            fields,
            &[
                "type",
                "gradientTransform",
                "gradientStops",
                "visible",
                "opacity",
                "blendMode",
            ],
            &at,
        );
    }
    if issues.0.len() > before {
        return Ok(None);
    }
    let alpha = Some(channels[3]).filter(|a| !a.is_nan());
    let mut base = vec![("type", paint.get("type")), ("visible", V::Bool(visible))];
    base.push((
        "opacity",
        V::Num(if solid {
            opacity.or(alpha).unwrap_or(1.0)
        } else {
            opacity.unwrap_or(1.0)
        }),
    ));
    if blend.truthy() {
        base.push(("blendMode", blend));
    }
    if solid {
        channels[3] = 1.0;
        base.push(("color", color_object(channels)));
        return Ok(Some(Checked::Solid(obj(base))));
    }
    Ok(Some(Checked::Gradient {
        base,
        stops,
        transform: paint.get("gradientTransform"),
    }))
}

/// `parseFigmaPaints(value, method, property)` for lists of solid paints.
pub(crate) fn parse_paints(value: &V, method: &str, property: &str) -> R<Vec<V>> {
    let invalid = |problem: String| {
        error(format!(
            "in {method}: Property \"{property}\" failed validation: {problem}"
        ))
    };
    let V::Arr(items) = value else {
        if matches!(value, V::Func | V::Other(_) | V::Node(_) | V::Bytes(_)) {
            return Err(invalid(format!(
                "Invalid type: Expected Array but received {}",
                shown(value)
            )));
        }
        return Err(invalid(format!(
            "Expected array, received {}",
            received(value)
        )));
    };
    // `typeProblem`: the first paint whose type is unsupported or unknown.
    for (index, paint) in items.iter().enumerate() {
        if !matches!(paint, V::Obj(_)) {
            continue;
        }
        let ty = paint.get("type");
        if ty.same(&s("SHADER")) {
            return Err(invalid(format!(
                "SHADER paints are not supported at [{index}].type"
            )));
        }
        if !PAINT_TYPES.iter().any(|t| ty.same(&s(t))) {
            return Err(invalid(format!(
                "Expected [{index}].type to be one of the following: {}",
                PAINT_TYPES.join(", ")
            )));
        }
    }
    let mut checked = Vec::new();
    let mut issues = Issues(Vec::new());
    for (index, paint) in items.iter().enumerate() {
        if let Some(paint) = check_paint(paint, index, &mut issues)? {
            checked.push(paint);
        }
    }
    if !issues.0.is_empty() {
        return Err(invalid(issues.0.join("\n")));
    }
    // `paint.type === 'VIDEO' && paint.videoHash !== null && !SHA1_HASH.test(...)`.
    for paint in items {
        if !paint.get("type").same(&s("VIDEO")) {
            continue;
        }
        if let V::Str(units) = paint.get("videoHash") {
            let hex = units.len() == 40
                && units
                    .iter()
                    .all(|u| (*u as u32) < 128 && (*u as u8 as char).is_ascii_hexdigit());
            if !hex {
                return Err(error(format!("in {method}: Invalid SHA1 hash")));
            }
        }
    }
    // `sceneFill` per paint, whose transform check throws at the first bad gradient.
    let mut fills = Vec::new();
    for (index, paint) in checked.into_iter().enumerate() {
        match paint {
            Checked::Solid(fill) => fills.push(fill),
            Checked::Media {
                base,
                hash,
                transform_key,
                transform,
            } => {
                let mut fields = base;
                fields.push(("color", color_object([0.0, 0.0, 0.0, 1.0])));
                if !matches!(hash, V::Undef | V::Null) {
                    fields.push(("imageHash", hash));
                }
                if !matches!(transform, V::Undef) {
                    if let Some(problem) = transform_problem(&transform)? {
                        let at = format!("[{index}].{transform_key}");
                        return Err(invalid(format!(
                            "Expected {at} to be one of the following, but none matched:\n  {problem} at {at}"
                        )));
                    }
                    let row = |i: usize| match transform.get(&i.to_string()) {
                        V::Arr(items) => items,
                        _ => Vec::new(),
                    };
                    let (r0, r1) = (row(0), row(1));
                    fields.push((
                        transform_key,
                        obj(vec![
                            ("m00", r0[0].clone()),
                            ("m01", r0[1].clone()),
                            ("m02", r0[2].clone()),
                            ("m10", r1[0].clone()),
                            ("m11", r1[1].clone()),
                            ("m12", r1[2].clone()),
                        ]),
                    ));
                }
                fills.push(obj(fields));
            }
            Checked::Gradient {
                mut base,
                stops,
                transform,
            } => {
                if let Some(problem) = transform_problem(&transform)? {
                    let at = format!("[{index}].gradientTransform");
                    return Err(invalid(format!(
                        "Expected {at} to be one of the following, but none matched:\n  {problem} at {at}"
                    )));
                }
                let row = |i: usize| match transform.get(&i.to_string()) {
                    V::Arr(items) => items,
                    _ => Vec::new(),
                };
                let (r0, r1) = (row(0), row(1));
                base.push(("color", color_object([0.0, 0.0, 0.0, 1.0])));
                base.push(("gradientStops", V::Arr(stops)));
                base.push((
                    "gradientTransform",
                    obj(vec![
                        ("m00", r0[0].clone()),
                        ("m01", r0[1].clone()),
                        ("m02", r0[2].clone()),
                        ("m10", r1[0].clone()),
                        ("m11", r1[1].clone()),
                        ("m12", r1[2].clone()),
                    ]),
                ));
                fills.push(obj(base));
            }
        }
    }
    Ok(fills)
}

impl Editor {
    /// The `fills` and `strokes` setters.
    pub(super) fn paint_set(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        prop: &str,
        value: V,
    ) -> R<()> {
        if prop == "fills" {
            let node = self.raw(g, id)?;
            let fills = parse_paints(&value, "set_fills", "fills")?;
            if kind(&node) == "TEXT" {
                // `textStyleChanges(node, { fills })`: every range leaves its own fills.
                let change = V::Obj(vec![(units("fills"), V::Arr(fills))]);
                let patch = value::to_patch(&change)?;
                let changes = crate::e6::text_style_changes(&node, &patch);
                let V::Obj(fields) = value::from_patch(&changes) else {
                    return Ok(());
                };
                Self::edit_node(g, id, fields)?;
            } else {
                Self::edit_node(g, id, vec![(units("fills"), V::Arr(fills))])?;
            }
            return self.apply_paint_bindings(g, id, "fills", &value);
        }
        let owner = self.stroke_owner(g, id)?;
        let owner_id = crate::node_id(&owner);
        let first = value::node_field(&owner, "strokes").get("0");
        let pick = |member: &str, field: &str| match first.get(member) {
            V::Undef | V::Null => value::node_field(&owner, field),
            other => other,
        };
        let (weight, align) = (pick("weight", "strokeWeight"), pick("align", "strokeAlign"));
        let strokes: Vec<V> = parse_paints(&value, "set_strokes", "strokes")?
            .into_iter()
            .map(|paint| {
                let mut fields = match paint {
                    V::Obj(fields) => fields,
                    _ => Vec::new(),
                };
                value::assign(
                    &mut fields,
                    &obj(vec![("weight", weight.clone()), ("align", align.clone())]),
                );
                V::Obj(fields)
            })
            .collect();
        Self::edit_node(
            g,
            &owner_id,
            vec![
                (units("strokes"), V::Arr(strokes)),
                (units("strokeWeight"), weight),
                (units("strokeAlign"), align),
            ],
        )?;
        self.apply_paint_bindings(g, &owner_id, "strokes", &value)
    }

    /// `setPaintBindings`: each paint's colour binds to the variable its `boundVariables.color`
    /// names, and the bindings of paints that no longer carry one go, as Figma sets paints.
    fn apply_paint_bindings(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        key: &str,
        paints: &V,
    ) -> R<()> {
        let Some(node) = g.node(id).cloned() else {
            return Ok(());
        };
        let current: Vec<(String, JsString)> = match value::node_field(&node, "boundVariables") {
            V::Obj(fields) => fields
                .iter()
                .filter_map(|(k, v)| {
                    let field = String::from_utf16_lossy(k);
                    let (list, _) = scene_graph::scene::variables::paint_binding_target(&field)?;
                    if list.as_str() != key {
                        return None;
                    }
                    match v {
                        V::Str(id) => Some((field, JsString(id.clone()))),
                        _ => None,
                    }
                })
                .collect(),
            _ => Vec::new(),
        };
        // `wanted`: the variable of each paint that names a colour variable the document holds.
        let mut wanted: Vec<(usize, JsString)> = Vec::new();
        if let V::Arr(items) = paints {
            for (index, paint) in items.iter().enumerate() {
                let alias = paint.get("boundVariables").get("color");
                let V::Str(units) = alias.get("id") else {
                    continue;
                };
                let variable = JsString(units.clone());
                let is_color = g
                    .vars()
                    .variables()
                    .get(&variable)
                    .is_some_and(|found| found.type_.as_str() == "COLOR");
                if is_color {
                    wanted.push((index, variable));
                }
            }
        }
        let mut changed = false;
        for (field, _) in &current {
            let index =
                scene_graph::scene::variables::paint_binding_target(field).map(|(_, index)| index);
            let kept = wanted
                .iter()
                .any(|(wanted_index, _)| Some(*wanted_index as f64) == index);
            if !kept {
                g.unbind_variable(id, field)?;
                changed = true;
            }
        }
        for (index, variable) in &wanted {
            let field = format!("{key}/{index}/color");
            let same = current.iter().any(|(f, id)| *f == field && id == variable);
            if !same {
                g.bind_variable(id, &field, variable)?;
                changed = true;
            }
        }
        if !changed && current.is_empty() {
            return Ok(());
        }
        // The original lays the layer out whenever either side held a binding.
        self.reconcile_variable_layouts(g, &crate::e7::Scope::Subtrees(vec![id.clone()]))?;
        Ok(())
    }
}

/// Valibot's `_stringify(input)` in its default messages.
fn shown(v: &V) -> String {
    match v {
        V::Str(_) => format!("\"{}\"", v.js_string()),
        V::Arr(_) => "Array".to_owned(),
        V::Obj(_) | V::Node(_) => "Object".to_owned(),
        other => other.js_string(),
    }
}

/// The first issue of `effectsSchema`, in Valibot's default words, with its path.
struct FirstIssue(Option<String>);

impl FirstIssue {
    fn add(&mut self, message: String, path: &str) {
        if self.0.is_none() {
            let at = if path.is_empty() { "effects" } else { path };
            self.0 = Some(format!("{message} at {at}"));
        }
    }

    fn missing(&mut self, key: &str, path: &str) {
        self.add(
            format!("Invalid key: Expected \"{key}\" but received undefined"),
            path,
        );
    }

    /// `v.pipe(v.number(), v.finite(), min?, max?)`.
    fn number(&mut self, input: &V, path: &str, min: Option<f64>, max: Option<f64>) -> f64 {
        let n = match input {
            V::Num(n) if !n.is_nan() => *n,
            other => {
                self.add(
                    format!(
                        "Invalid type: Expected number but received {}",
                        shown(other)
                    ),
                    path,
                );
                return f64::NAN;
            }
        };
        if !n.is_finite() {
            self.add(
                format!("Invalid finite: Received {}", input.js_string()),
                path,
            );
            return n;
        }
        if let Some(min) = min
            && n < min
        {
            self.add(
                format!(
                    "Invalid value: Expected >={min} but received {}",
                    input.js_string()
                ),
                path,
            );
        }
        if let Some(max) = max
            && n > max
        {
            self.add(
                format!(
                    "Invalid value: Expected <={max} but received {}",
                    input.js_string()
                ),
                path,
            );
        }
        n
    }

    fn boolean(&mut self, input: &V, path: &str) -> V {
        if !matches!(input, V::Bool(_)) {
            self.add(
                format!(
                    "Invalid type: Expected boolean but received {}",
                    shown(input)
                ),
                path,
            );
        }
        input.clone()
    }

    /// A required `strictObject` entry.
    fn entry<'a>(&mut self, fields: &'a [(Vec<u16>, V)], key: &str, at: &str) -> Option<&'a V> {
        let found = Issues::entry(fields, key);
        if found.is_none() {
            self.missing(key, &format!("{at}.{key}"));
        }
        found
    }

    /// `v.strictObject(keys)` of numbers, `None` when `input` is no object.
    fn numbers(&mut self, input: &V, keys: &[&str], at: &str, unit: bool) -> Vec<(String, V)> {
        let V::Obj(fields) = input else {
            self.add(
                format!(
                    "Invalid type: Expected Object but received {}",
                    shown(input)
                ),
                at,
            );
            return Vec::new();
        };
        let mut out = Vec::new();
        for key in keys {
            if let Some(v) = self.entry(fields, key, at) {
                let (min, max) = if unit {
                    (Some(0.0), Some(1.0))
                } else {
                    (None, None)
                };
                let n = self.number(v, &format!("{at}.{key}"), min, max);
                out.push(((*key).to_owned(), V::Num(n)));
            }
        }
        self.unknown(fields, keys, at);
        out
    }

    fn unknown(&mut self, fields: &[(Vec<u16>, V)], known: &[&str], at: &str) {
        for (key, _) in fields {
            if !known.iter().any(|k| units(k) == *key) {
                let key = String::from_utf16_lossy(key);
                self.add(
                    format!("Invalid key: Expected never but received \"{key}\""),
                    &format!("{at}.{key}"),
                );
            }
        }
    }
}

fn object_of(pairs: Vec<(String, V)>) -> V {
    V::Obj(pairs.into_iter().map(|(k, v)| (units(&k), v)).collect())
}

/// `parseFigmaEffects(value)` (effects.ts) for shadows and blurs.
fn parse_effects(value: &V) -> R<Vec<V>> {
    let fail =
        |problem: String| error(format!("Property \"effects\" failed validation: {problem}"));
    if let V::Arr(items) = value {
        // `unsupportedEffect`.
        for (index, effect) in items.iter().enumerate() {
            if !matches!(effect, V::Obj(_)) {
                continue;
            }
            let ty = effect.get("type");
            if ty.same(&s("GLASS")) || ty.same(&s("SHADER")) {
                return Err(fail(format!(
                    "{} effects are not supported at [{index}].type",
                    ty.js_string()
                )));
            }
            if effect.get("blurType").same(&s("PROGRESSIVE")) {
                return Err(fail(format!(
                    "Progressive blur is not supported at [{index}].blurType"
                )));
            }
        }
    }
    let mut issue = FirstIssue(None);
    let V::Arr(items) = value else {
        if matches!(value, V::Func | V::Other(_) | V::Node(_) | V::Bytes(_)) {
            issue.add(
                format!("Invalid type: Expected Array but received {}", shown(value)),
                "",
            );
            return Err(fail(issue.0.unwrap_or_default()));
        }
        issue.add(
            format!("Invalid type: Expected Array but received {}", shown(value)),
            "",
        );
        return Err(fail(issue.0.unwrap_or_default()));
    };
    let mut effects = Vec::new();
    for (index, effect) in items.iter().enumerate() {
        let at = format!("[{index}]");
        let V::Obj(fields) = effect else {
            if matches!(effect, V::Func | V::Other(_) | V::Node(_) | V::Bytes(_)) {
                issue.add(
                    format!(
                        "Invalid type: Expected Object but received {}",
                        shown(effect)
                    ),
                    &at,
                );
                continue;
            }
            issue.add(
                format!(
                    "Invalid type: Expected Object but received {}",
                    shown(effect)
                ),
                &at,
            );
            continue;
        };
        let ty = effect.get("type");
        let is = |t: &str| ty.same(&s(t));
        if is("NOISE") {
            if let Some(effect) = noise_effect(&mut issue, fields, &at) {
                effects.push(effect);
            }
            continue;
        }
        if is("TEXTURE") {
            if let Some(effect) = texture_effect(&mut issue, fields, &at) {
                effects.push(effect);
            }
            continue;
        }
        let shadow = is("DROP_SHADOW") || is("INNER_SHADOW");
        if !shadow && !is("LAYER_BLUR") && !is("BACKGROUND_BLUR") {
            issue.add(
                format!(
                    "Invalid type: Expected (\"DROP_SHADOW\" | \"INNER_SHADOW\" | (\"LAYER_BLUR\" | \"BACKGROUND_BLUR\") | \"NOISE\" | \"TEXTURE\") but received {}",
                    shown(&ty)
                ),
                &format!("{at}.type"),
            );
            continue;
        }
        let field = |issue: &mut FirstIssue, key: &str| issue.entry(fields, key, &at).cloned();
        let boundvars = |issue: &mut FirstIssue| match Issues::entry(fields, "boundVariables") {
            None | Some(V::Undef) => {}
            Some(V::Obj(b)) => issue.unknown(b, &[], &format!("{at}.boundVariables")),
            Some(other) => issue.add(
                format!(
                    "Invalid type: Expected Object but received {}",
                    shown(other)
                ),
                &format!("{at}.boundVariables"),
            ),
        };
        if shadow {
            let color = field(&mut issue, "color")
                .map(|c| issue.numbers(&c, &["r", "g", "b", "a"], &format!("{at}.color"), true));
            let offset = field(&mut issue, "offset")
                .map(|o| issue.numbers(&o, &["x", "y"], &format!("{at}.offset"), false));
            let radius = field(&mut issue, "radius")
                .map(|r| issue.number(&r, &format!("{at}.radius"), Some(0.0), None));
            let spread = match Issues::entry(fields, "spread") {
                None | Some(V::Undef) => 0.0,
                Some(v) => issue.number(v, &format!("{at}.spread"), None, None),
            };
            let visible =
                field(&mut issue, "visible").map(|v| issue.boolean(&v, &format!("{at}.visible")));
            let blend = field(&mut issue, "blendMode");
            if let Some(b) = &blend
                && !BLEND_MODES.iter().any(|m| b.same(&s(m)))
            {
                let options: Vec<String> = BLEND_MODES.iter().map(|m| format!("\"{m}\"")).collect();
                issue.add(
                    format!(
                        "Invalid type: Expected ({}) but received {}",
                        options.join(" | "),
                        shown(b)
                    ),
                    &format!("{at}.blendMode"),
                );
            }
            boundvars(&mut issue);
            let mut known = vec![
                "type",
                "color",
                "offset",
                "radius",
                "spread",
                "visible",
                "blendMode",
                "boundVariables",
            ];
            let behind = if is("DROP_SHADOW") {
                known.push("showShadowBehindNode");
                match Issues::entry(fields, "showShadowBehindNode") {
                    None | Some(V::Undef) => None,
                    Some(v) => Some(issue.boolean(v, &format!("{at}.showShadowBehindNode"))),
                }
            } else {
                None
            };
            issue.unknown(fields, &known, &at);
            if issue.0.is_some() {
                continue;
            }
            let blend = blend.unwrap_or(V::Undef);
            let mut out = vec![
                ("type".to_owned(), ty.clone()),
                ("color".to_owned(), object_of(color.unwrap_or_default())),
                ("offset".to_owned(), object_of(offset.unwrap_or_default())),
                ("radius".to_owned(), V::Num(radius.unwrap_or(f64::NAN))),
                ("spread".to_owned(), V::Num(spread)),
                ("visible".to_owned(), visible.unwrap_or(V::Undef)),
                (
                    "blendMode".to_owned(),
                    if blend.same(&s("PASS_THROUGH")) {
                        s("NORMAL")
                    } else {
                        blend
                    },
                ),
            ];
            if let Some(behind) = behind {
                out.push(("showShadowBehindNode".to_owned(), behind));
            }
            effects.push(object_of(out));
        } else {
            let radius = field(&mut issue, "radius")
                .map(|r| issue.number(&r, &format!("{at}.radius"), Some(0.0), None));
            let visible =
                field(&mut issue, "visible").map(|v| issue.boolean(&v, &format!("{at}.visible")));
            match Issues::entry(fields, "blurType") {
                None | Some(V::Undef) => {}
                Some(b) if b.same(&s("NORMAL")) => {}
                Some(b) => issue.add(
                    format!(
                        "Invalid type: Expected \"NORMAL\" but received {}",
                        shown(b)
                    ),
                    &format!("{at}.blurType"),
                ),
            }
            boundvars(&mut issue);
            issue.unknown(
                fields,
                &["type", "radius", "visible", "blurType", "boundVariables"],
                &at,
            );
            if issue.0.is_some() {
                continue;
            }
            effects.push(obj(vec![
                ("type", ty.clone()),
                (
                    "color",
                    obj(vec![
                        ("r", V::Num(0.0)),
                        ("g", V::Num(0.0)),
                        ("b", V::Num(0.0)),
                        ("a", V::Num(0.0)),
                    ]),
                ),
                ("offset", obj(vec![("x", V::Num(0.0)), ("y", V::Num(0.0))])),
                ("radius", V::Num(radius.unwrap_or(f64::NAN))),
                ("spread", V::Num(0.0)),
                ("visible", visible.unwrap_or(V::Undef)),
            ]));
        }
    }
    match issue.0 {
        Some(problem) => Err(fail(problem)),
        None => {
            // `grainSizeMismatch`: a grain vector's x must repeat the grain size.
            if let V::Arr(items) = value {
                for effect in items {
                    let V::Obj(_) = effect else { continue };
                    let size = effect.get("noiseSize");
                    let x = effect.get("noiseSizeVector").get("x");
                    if let (V::Num(size), V::Num(x)) = (&size, &x)
                        && size != x
                    {
                        return Err(fail(format!(
                            "Effect noiseSize ({}) does not match noiseSizeVector.x ({}). Ensure these values are consistent.",
                            size.clone(),
                            x.clone()
                        )));
                    }
                }
            }
            // `firstTextureOnly`: a layer shows one texture, the first it lists.
            let mut seen_texture = false;
            let kept = effects
                .into_iter()
                .filter(|effect| {
                    if !effect.get("type").same(&s("TEXTURE")) {
                        return true;
                    }
                    let first = !seen_texture;
                    seen_texture = true;
                    first
                })
                .collect();
            Ok(kept)
        }
    }
}

/// `grainSchema` / `grainVectorSchema`: a grain size, kept at 100 rather than refused above it.
fn grain(issue: &mut FirstIssue, value: &V, path: &str) -> f64 {
    let n = issue.number(value, path, Some(0.0), None);
    n.min(100.0)
}

fn grain_vector(issue: &mut FirstIssue, value: Option<&V>, at: &str) -> Option<(f64, f64)> {
    let value = value?;
    if matches!(value, V::Undef) {
        return None;
    }
    let V::Obj(fields) = value else {
        issue.add(
            format!(
                "Invalid type: Expected Object but received {}",
                shown(value)
            ),
            at,
        );
        return None;
    };
    let x = issue
        .entry(fields, "x", at)
        .map(|v| grain(issue, &v.clone(), &format!("{at}.x")));
    let y = issue
        .entry(fields, "y", at)
        .map(|v| grain(issue, &v.clone(), &format!("{at}.y")));
    issue.unknown(fields, &["x", "y"], at);
    Some((x.unwrap_or(f64::NAN), y.unwrap_or(f64::NAN)))
}

/// `toSceneEffect` for a `NOISE` effect.
fn noise_effect(issue: &mut FirstIssue, fields: &[(Vec<u16>, V)], at: &str) -> Option<V> {
    let color = issue
        .entry(fields, "color", at)
        .cloned()
        .map(|c| issue.numbers(&c, &["r", "g", "b", "a"], &format!("{at}.color"), true));
    let visible = issue
        .entry(fields, "visible", at)
        .cloned()
        .map(|v| issue.boolean(&v, &format!("{at}.visible")));
    let noise_size = issue
        .entry(fields, "noiseSize", at)
        .cloned()
        .map(|v| grain(issue, &v, &format!("{at}.noiseSize")));
    let noise_vector = grain_vector(
        issue,
        Issues::entry(fields, "noiseSizeVector"),
        &format!("{at}.noiseSizeVector"),
    );
    let density = issue
        .entry(fields, "density", at)
        .cloned()
        .map(|v| issue.number(&v, &format!("{at}.density"), Some(0.0), Some(1.0)));
    let noise_type = issue
        .entry(fields, "noiseType", at)
        .cloned()
        .unwrap_or(V::Undef);
    let kind = ["MONOTONE", "DUOTONE", "MULTITONE"]
        .iter()
        .find(|k| noise_type.same(&s(k)))
        .copied();
    if kind.is_none() {
        issue.add(
            format!(
                "Invalid type: Expected (\"MONOTONE\" | \"DUOTONE\" | \"MULTITONE\") but received {}",
                shown(&noise_type)
            ),
            &format!("{at}.noiseType"),
        );
    }
    let secondary = if kind == Some("DUOTONE") {
        Some(issue.entry(fields, "secondaryColor", at).cloned().map(|c| {
            issue.numbers(
                &c,
                &["r", "g", "b", "a"],
                &format!("{at}.secondaryColor"),
                true,
            )
        }))
    } else {
        None
    };
    let opacity = if kind == Some("MULTITONE") {
        Some(
            issue
                .entry(fields, "opacity", at)
                .cloned()
                .map(|v| issue.number(&v, &format!("{at}.opacity"), Some(0.0), Some(1.0))),
        )
    } else {
        None
    };
    match Issues::entry(fields, "boundVariables") {
        None | Some(V::Undef) => {}
        Some(V::Obj(b)) => issue.unknown(b, &[], &format!("{at}.boundVariables")),
        Some(other) => issue.add(
            format!(
                "Invalid type: Expected Object but received {}",
                shown(other)
            ),
            &format!("{at}.boundVariables"),
        ),
    }
    let mut known = vec![
        "type",
        "visible",
        "boundVariables",
        "noiseSize",
        "noiseSizeVector",
        "color",
        "density",
        "noiseType",
    ];
    if kind == Some("DUOTONE") {
        known.push("secondaryColor");
    }
    if kind == Some("MULTITONE") {
        known.push("opacity");
    }
    issue.unknown(fields, &known, at);
    if issue.0.is_some() {
        return None;
    }
    let (x, y) = match noise_vector {
        Some((x, y)) => (x, y),
        None => {
            let size = noise_size.unwrap_or(f64::NAN);
            (size, size)
        }
    };
    let mut noise = vec![
        ("noiseType".to_owned(), noise_type),
        (
            "noiseSize".to_owned(),
            obj(vec![("x", V::Num(x)), ("y", V::Num(y))]),
        ),
        ("density".to_owned(), V::Num(density.unwrap_or(f64::NAN))),
    ];
    if let Some(secondary) = secondary {
        noise.push((
            "secondaryColor".to_owned(),
            object_of(secondary.unwrap_or_default()),
        ));
    }
    if let Some(opacity) = opacity {
        noise.push(("opacity".to_owned(), V::Num(opacity.unwrap_or(f64::NAN))));
    }
    Some(obj(vec![
        ("type", s("NOISE")),
        ("color", object_of(color.unwrap_or_default())),
        ("visible", visible.unwrap_or(V::Undef)),
        ("noise", object_of(noise)),
    ]))
}

/// `toSceneEffect` for a `TEXTURE` effect.
fn texture_effect(issue: &mut FirstIssue, fields: &[(Vec<u16>, V)], at: &str) -> Option<V> {
    let visible = Issues::entry(fields, "visible")
        .cloned()
        .map(|v| issue.boolean(&v, &format!("{at}.visible")));
    let radius = issue
        .entry(fields, "radius", at)
        .cloned()
        .map(|v| grain(issue, &v, &format!("{at}.radius")));
    let noise_size = issue
        .entry(fields, "noiseSize", at)
        .cloned()
        .map(|v| grain(issue, &v, &format!("{at}.noiseSize")));
    let noise_vector = grain_vector(
        issue,
        Issues::entry(fields, "noiseSizeVector"),
        &format!("{at}.noiseSizeVector"),
    );
    let clip = issue
        .entry(fields, "clipToShape", at)
        .cloned()
        .map(|v| issue.boolean(&v, &format!("{at}.clipToShape")));
    match Issues::entry(fields, "boundVariables") {
        None | Some(V::Undef) => {}
        Some(V::Obj(b)) => issue.unknown(b, &[], &format!("{at}.boundVariables")),
        Some(other) => issue.add(
            format!(
                "Invalid type: Expected Object but received {}",
                shown(other)
            ),
            &format!("{at}.boundVariables"),
        ),
    }
    issue.unknown(
        fields,
        &[
            "type",
            "visible",
            "radius",
            "boundVariables",
            "noiseSize",
            "noiseSizeVector",
            "clipToShape",
        ],
        at,
    );
    if issue.0.is_some() {
        return None;
    }
    let (x, y) = match noise_vector {
        Some((x, y)) => (x, y),
        None => {
            let size = noise_size.unwrap_or(f64::NAN);
            (size, size)
        }
    };
    Some(obj(vec![
        ("type", s("TEXTURE")),
        (
            "color",
            obj(vec![
                ("r", V::Num(0.0)),
                ("g", V::Num(0.0)),
                ("b", V::Num(0.0)),
                ("a", V::Num(1.0)),
            ]),
        ),
        ("radius", V::Num(radius.unwrap_or(f64::NAN))),
        ("visible", visible.unwrap_or(V::Undef)),
        (
            "texture",
            obj(vec![
                ("noiseSize", obj(vec![("x", V::Num(x)), ("y", V::Num(y))])),
                ("clipToShape", clip.unwrap_or(V::Undef)),
            ]),
        ),
    ]))
}

impl Editor {
    /// The `effects` setter.
    pub(super) fn effects_set(&mut self, g: &mut Graph, id: &JsString, value: V) -> R<()> {
        let effects = parse_effects(&value)?;
        Self::edit_node(g, id, vec![(units("effects"), V::Arr(effects))])
    }
}
