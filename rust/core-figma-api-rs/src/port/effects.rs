//! `parseFigmaEffects` and `tryParseFigmaEffects` (`effects.ts`) on the shared Valibot mirror.

use js_value::{JsObject, JsValue as V, ops};
use valibot::{self as vb, Item, Schema};

/// `BLEND_MODES` (`effects.ts:38`), in `BLEND_MODE_KEYS` order.
pub(super) const BLEND_MODES: [&str; 19] = [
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

fn piped(first: Schema, rest: Vec<Item>) -> Schema {
    vb::pipe(first, rest)
}

fn finite() -> Schema {
    piped(vb::number(), vec![vb::finite().into()])
}

fn unit() -> Schema {
    piped(
        finite(),
        vec![vb::min_value(0.0).into(), vb::max_value(1.0).into()],
    )
}

fn non_negative() -> Schema {
    piped(finite(), vec![vb::min_value(0.0).into()])
}

/// `grainSchema`: a size above 100 is kept at 100 (`Math.min(size, GRAIN_MAX)`).
fn grain() -> Schema {
    let clamp = vb::transform(|size| match size {
        V::Number(n) if n > 100.0 => V::Number(100.0),
        other => other,
    });
    piped(non_negative(), vec![clamp.into()])
}

fn grain_vector() -> Schema {
    vb::optional(vb::strict_object([("x", grain()), ("y", grain())]))
}

fn color() -> Schema {
    vb::strict_object([("r", unit()), ("g", unit()), ("b", unit()), ("a", unit())])
}

fn bound_variables() -> Schema {
    vb::optional(vb::strict_object([]))
}

fn literal(text: &str) -> Schema {
    vb::literal(V::string(text))
}

fn shadow(kind: &'static str, behind: bool) -> Schema {
    let mut entries = vec![
        ("type", literal(kind)),
        ("color", color()),
        (
            "offset",
            vb::strict_object([("x", finite()), ("y", finite())]),
        ),
        ("radius", non_negative()),
        ("spread", vb::optional(finite())),
        ("visible", vb::boolean()),
        ("blendMode", vb::picklist_str(BLEND_MODES)),
        ("boundVariables", bound_variables()),
    ];
    if behind {
        entries.push(("showShadowBehindNode", vb::optional(vb::boolean())));
    }
    vb::strict_object(entries)
}

fn noise(kind: &'static str, extra: Option<(&'static str, Schema)>) -> Schema {
    let mut entries = vec![
        ("type", literal("NOISE")),
        ("visible", vb::boolean()),
        ("boundVariables", bound_variables()),
        ("noiseSize", grain()),
        ("noiseSizeVector", grain_vector()),
        ("color", color()),
        ("density", unit()),
        ("noiseType", literal(kind)),
    ];
    entries.extend(extra);
    vb::strict_object(entries)
}

/// `effectsSchema` (`effects.ts:116`).
fn effects_schema() -> Schema {
    let blur = vb::strict_object([
        ("type", vb::picklist_str(["LAYER_BLUR", "BACKGROUND_BLUR"])),
        ("radius", non_negative()),
        ("visible", vb::boolean()),
        (
            "blurType",
            vb::optional_with(literal("NORMAL"), V::string("NORMAL")),
        ),
        ("boundVariables", bound_variables()),
    ]);
    let texture = vb::strict_object([
        ("type", literal("TEXTURE")),
        ("visible", vb::boolean()),
        ("radius", grain()),
        ("boundVariables", bound_variables()),
        ("noiseSize", grain()),
        ("noiseSizeVector", grain_vector()),
        ("clipToShape", vb::boolean()),
    ]);
    let noises = vb::variant(
        "noiseType",
        [
            noise("MONOTONE", None),
            noise("DUOTONE", Some(("secondaryColor", color()))),
            noise("MULTITONE", Some(("opacity", unit()))),
        ],
    );
    vb::array(vb::variant(
        "type",
        [
            shadow("DROP_SHADOW", true),
            shadow("INNER_SHADOW", false),
            blur,
            noises,
            texture,
        ],
    ))
}

fn get(value: &V, key: &str) -> V {
    ops::get(value, key).unwrap_or(V::Undefined)
}

fn number_text(value: &V) -> String {
    String::from_utf16_lossy(&ops::to_js_string(value).unwrap_or_default())
}

/// Figma's spelling of a path into a value: `[0].color.r` (`issuePath`, `effects.ts:122`).
pub(super) fn issue_path(path: Option<&[vb::PathItem]>) -> String {
    path.unwrap_or_default()
        .iter()
        .map(|item| match &item.key {
            V::Number(_) => format!("[{}]", number_text(&item.key)),
            key => format!(".{}", number_text(key)),
        })
        .collect()
}

/// `unsupportedEffect` (`effects.ts:128`).
fn unsupported_effect(value: &V) -> Option<String> {
    let V::Array(effects) = value else {
        return None;
    };
    let typed = vb::object([("type", vb::unknown())]);
    let progressive = vb::object([("blurType", literal("PROGRESSIVE"))]);
    for (index, effect) in effects.iter().enumerate() {
        if vb::is(&typed, effect)
            && let V::String(kind) = get(effect, "type")
        {
            let kind = String::from_utf16_lossy(&kind);
            if kind == "GLASS" || kind == "SHADER" {
                return Some(format!(
                    "{kind} effects are not supported at [{index}].type"
                ));
            }
        }
        if vb::is(&progressive, effect) {
            return Some(format!(
                "Progressive blur is not supported at [{index}].blurType"
            ));
        }
    }
    None
}

/// `grainSizeMismatch` (`effects.ts:146`).
fn grain_size_mismatch(value: &V) -> Option<String> {
    let grain = vb::object([
        ("noiseSize", vb::number()),
        ("noiseSizeVector", vb::object([("x", vb::number())])),
    ]);
    let V::Array(effects) = value else {
        return None;
    };
    effects.iter().find_map(|effect| {
        let size = get(effect, "noiseSize");
        let x = get(&get(effect, "noiseSizeVector"), "x");
        (vb::is(&grain, effect) && !ops::strict_equals(&size, &x)).then(|| {
            format!(
                "Effect noiseSize ({}) does not match noiseSizeVector.x ({}). Ensure these values are consistent.",
                number_text(&size),
                number_text(&x)
            )
        })
    })
}

fn object<const N: usize>(entries: [(&str, V); N]) -> V {
    V::Object(entries.into_iter().collect::<JsObject>())
}

fn color_of(r: f64, a: f64) -> V {
    let n = V::Number;
    object([("r", n(r)), ("g", n(r)), ("b", n(r)), ("a", n(a))])
}

/// `grainSize`: the vector when given, else the one number on both axes.
fn grain_size(effect: &V) -> V {
    let vector = get(effect, "noiseSizeVector");
    if ops::truthy(&vector) {
        return vector;
    }
    let size = get(effect, "noiseSize");
    object([("x", size.clone()), ("y", size)])
}

/// `toSceneEffect` (`effects.ts:200`).
fn to_scene_effect(effect: &V) -> V {
    let field = |key: &str| get(effect, key);
    let kind = field("type");
    let is = |text: &str| kind == V::string(text);
    if is("NOISE") {
        let noise_type = field("noiseType");
        let mut noise: JsObject = [
            ("noiseType", noise_type.clone()),
            ("noiseSize", grain_size(effect)),
            ("density", field("density")),
        ]
        .into_iter()
        .collect();
        if noise_type == V::string("DUOTONE") {
            noise.insert("secondaryColor", field("secondaryColor"));
        }
        if noise_type == V::string("MULTITONE") {
            noise.insert("opacity", field("opacity"));
        }
        return object([
            ("type", kind),
            ("color", field("color")),
            ("visible", field("visible")),
            ("noise", V::Object(noise)),
        ]);
    }
    if is("TEXTURE") {
        let texture = object([
            ("noiseSize", grain_size(effect)),
            ("clipToShape", field("clipToShape")),
        ]);
        return object([
            ("type", kind),
            ("color", color_of(0.0, 1.0)),
            ("radius", field("radius")),
            ("visible", field("visible")),
            ("texture", texture),
        ]);
    }
    if is("DROP_SHADOW") || is("INNER_SHADOW") {
        let spread = match field("spread") {
            V::Undefined | V::Null => V::Number(0.0),
            spread => spread,
        };
        let blend = match field("blendMode") {
            mode if mode == V::string("PASS_THROUGH") => V::string("NORMAL"),
            mode => mode,
        };
        let mut shadow: JsObject = [
            ("type", kind.clone()),
            ("color", field("color")),
            ("offset", field("offset")),
            ("radius", field("radius")),
            ("spread", spread),
            ("visible", field("visible")),
            ("blendMode", blend),
        ]
        .into_iter()
        .collect();
        let behind = field("showShadowBehindNode");
        if is("DROP_SHADOW") && behind != V::Undefined {
            shadow.insert("showShadowBehindNode", behind);
        }
        return V::Object(shadow);
    }
    let n = V::Number;
    object([
        ("type", kind),
        ("color", color_of(0.0, 0.0)),
        ("offset", object([("x", n(0.0)), ("y", n(0.0))])),
        ("radius", field("radius")),
        ("spread", n(0.0)),
        ("visible", field("visible")),
    ])
}

/// `firstTextureOnly(result.output).map(toSceneEffect)`.
fn scene_effects(output: &V) -> Vec<V> {
    let V::Array(effects) = output else {
        return Vec::new();
    };
    let is_texture = |effect: &V| get(effect, "type") == V::string("TEXTURE");
    let first = effects.iter().position(is_texture);
    effects
        .iter()
        .enumerate()
        .filter(|(index, effect)| !is_texture(effect) || first == Some(*index))
        .map(|(_, effect)| to_scene_effect(effect))
        .collect()
}

/// `parseFigmaEffects` (`effects.ts:169`): the scene effects, or the message Figma throws.
pub(super) fn parse(value: &V) -> Result<Vec<V>, String> {
    let fail = |problem: String| format!("Property \"effects\" failed validation: {problem}");
    if let Some(problem) = unsupported_effect(value) {
        return Err(fail(problem));
    }
    let result = vb::safe_parse(&effects_schema(), value.clone());
    if let Some(issue) = result.issues.as_ref().and_then(|all| all.first()) {
        let path = issue_path(issue.path.as_deref());
        let at = if path.is_empty() { "effects" } else { &path };
        return Err(fail(format!("{} at {at}", issue.message)));
    }
    if let Some(problem) = grain_size_mismatch(value) {
        return Err(fail(problem));
    }
    Ok(scene_effects(&result.output))
}

/// `tryParseFigmaEffects` (`effects.ts:185`).
pub(super) fn try_parse(value: &V) -> Option<Vec<V>> {
    parse(value).ok()
}
