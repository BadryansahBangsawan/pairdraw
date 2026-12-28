//! `lint/` (`linter.ts`, `presets.ts`, `utils.ts`, `rules/`): the linter on a Rust graph, and the
//! parity driver's `lint` operation, with a document's design memory (`super::design`).

use std::collections::HashMap;

use scene_graph::scene::Graph;
use scene_graph::scene::geometry::ancestor_turn::{deg_to_rad, rotate_point};
use scene_graph::scene::geometry::visual::rotated_corners;
use scene_graph::scene::shared_styles::shared_style_type_for_kind;
use scene_graph::scene::variables::{Fallback, VarValue};
use scene_graph::types::{Effect, Field, JsString, SceneNode, Val};
use sg_script::encode::{enc_num, enc_units};

use super::design;
use crate::{R, kind};

/// `DESIGN_MEMORY_RULE_IDS` (rules/design-memory.ts:7), in `DESIGN_MEMORY_GROUPS` order.
const MEMORY_RULES: [&str; 5] = [
    "design-memory-colors",
    "design-memory-fonts",
    "design-memory-font-sizes",
    "design-memory-spacing",
    "design-memory-radius",
];

/// `DESIGN_VALUE_NOUNS` (design-memory/refusal.ts:12).
const MEMORY_NOUNS: [&str; 5] = ["color", "font", "font size", "spacing", "corner radius"];

/// The fields a design memory finding may set (`SETTABLE`, rules/design-memory.ts:25).
const MEMORY_SETTABLE: [&str; 7] = [
    "fontSize",
    "itemSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "cornerRadius",
];

fn memory_value(value: &design::Value) -> (Vec<u16>, Datum) {
    match value {
        design::Value::Text(t) => (t.clone(), Datum::Text(t.clone())),
        design::Value::Num(n) => (units(&enc_num(*n)), Datum::Num(*n)),
    }
}

/// `memoryRule(group)` (rules/design-memory.ts:68).
fn design_memory(run: &mut Run<'_>, node: usize, check: &Check, rule: &str) -> R<()> {
    let Some(group) = MEMORY_RULES.iter().position(|r| *r == rule) else {
        return Ok(());
    };
    let id = run.arena[node].id.clone();
    let found = match run.violations.get(&id) {
        Some(found) => found.clone(),
        None => {
            let found = match (&run.design, run.g.node(&id)) {
                (Some(rules), Some(raw)) => design::violations(rules, raw)?,
                _ => Vec::new(),
            };
            let found = std::rc::Rc::new(found);
            run.violations.insert(id, found.clone());
            found
        }
    };
    for violation in found.iter().filter(|v| v.group == group) {
        let (value_text, value) = memory_value(&violation.value);
        let message = Text::default()
            .s(&violation.path)
            .s(" ")
            .u(&value_text)
            .s(&format!(" is not an allowed {}", MEMORY_NOUNS[group]))
            .0;
        let mut data = vec![
            ("group", Datum::Text(units(design::GROUPS[group]))),
            ("path", Datum::Text(units(&violation.path))),
            ("value", value),
        ];
        let suggest = match &violation.nearest {
            Some(nearest) => {
                let (text, datum) = memory_value(&nearest.value);
                data.push(("nearest", datum));
                let mut suggest = Text::default().s("Use ");
                if let Some(name) = nearest.name.as_ref().filter(|n| !n.0.is_empty()) {
                    data.push(("nearestName", Datum::Text(name.0.clone())));
                    suggest = suggest.s("\"").u(&name.0).s("\" ");
                }
                suggest.u(&text).0
            }
            None => units("Use an allowed value, or allow this one in the design memory"),
        };
        let fix = violation.nearest.as_ref().and_then(|nearest| {
            if group == 0 {
                let paint = violation
                    .path
                    .strip_suffix("/color")
                    .and_then(|rest| rest.split_once('/'))
                    .is_some_and(|(list, digits)| {
                        matches!(list, "fills" | "strokes")
                            && !digits.is_empty()
                            && digits.bytes().all(|b| b.is_ascii_digit())
                    });
                let variable_id = nearest.variable_id.clone()?;
                if variable_id.0.is_empty() || !paint {
                    return None;
                }
                let variable_name = match &nearest.name {
                    Some(name) => name.clone(),
                    None => JsString(memory_value(&nearest.value).0),
                };
                return Some(Fix::BindVariable {
                    path: violation.path.clone(),
                    variable_id,
                    variable_name,
                });
            }
            let design::Value::Num(n) = nearest.value else {
                return None;
            };
            let field = MEMORY_SETTABLE.iter().find(|f| **f == violation.path)?;
            Some(set_fix(field, n))
        });
        run.report(
            check,
            node,
            Report {
                message,
                suggest: Some(suggest),
                data: Some(data),
                suggestions: fix.map(|f| vec![f]),
                milder: violation.warn.then_some("warning"),
                ..Report::default()
            },
        );
    }
    Ok(())
}

/// Every rule `allRules` names, in its order: its id, its category and what it asks for.
pub const LINT_RULES: [(&str, &str, &str); 23] = [
    (
        "no-hardcoded-colors",
        "design-tokens",
        "Colors that match a color variable should be bound to it",
    ),
    (
        "no-unbound-token-values",
        "design-tokens",
        "Radii, spacing, and font sizes that equal a token should be bound to it",
    ),
    (
        "no-default-names",
        "naming",
        "Layers should have descriptive names",
    ),
    (
        "prefer-auto-layout",
        "layout",
        "Frames with multiple children should use auto layout",
    ),
    (
        "consistent-spacing",
        "layout",
        "Spacing should follow the spacing scale",
    ),
    (
        "consistent-radius",
        "layout",
        "Corner radius should follow the radius scale",
    ),
    (
        "color-contrast",
        "accessibility",
        "Text must have sufficient contrast against its background",
    ),
    (
        "touch-target-size",
        "accessibility",
        "Interactive elements should be large enough to tap (44×44px, or 24×24px for WCAG AA)",
    ),
    (
        "text-style-required",
        "typography",
        "Text layers should use shared typography tokens or styles",
    ),
    (
        "min-text-size",
        "accessibility",
        "Text should be large enough to be readable (minimum 12px)",
    ),
    (
        "no-hidden-layers",
        "structure",
        "Hidden layers may indicate unused elements",
    ),
    (
        "no-deeply-nested",
        "structure",
        "Avoid deeply nested layers",
    ),
    (
        "no-empty-frames",
        "structure",
        "Frames should not be empty unless used as spacers",
    ),
    (
        "pixel-perfect",
        "layout",
        "Elements should align to whole pixels",
    ),
    (
        "no-groups",
        "structure",
        "Use frames instead of groups for better layout control",
    ),
    (
        "effect-style-required",
        "design-tokens",
        "Effects should use shared effect presets or tokens",
    ),
    (
        "no-mixed-styles",
        "typography",
        "Text layers should not mix multiple styles in one node",
    ),
    (
        "no-detached-instances",
        "components",
        "Frames that look like components should be instances, not detached copies",
    ),
    (
        "design-memory-colors",
        "design-memory",
        "Colors should be ones the document's design memory allows",
    ),
    (
        "design-memory-fonts",
        "design-memory",
        "Fonts should be ones the document's design memory allows",
    ),
    (
        "design-memory-font-sizes",
        "design-memory",
        "Font sizes should follow the document's design memory",
    ),
    (
        "design-memory-spacing",
        "design-memory",
        "Spacing should follow the document's design memory",
    ),
    (
        "design-memory-radius",
        "design-memory",
        "Corner radii should follow the document's design memory",
    ),
];

/// `recommended.rules` (presets.ts:11), with the severity and options each has.
/// A rule's id, its severity and its options in a preset.
type PresetRule = (&'static str, &'static str, &'static [(&'static str, f64)]);

const RECOMMENDED: [PresetRule; 18] = [
    ("no-hardcoded-colors", "info", &[]),
    ("no-unbound-token-values", "info", &[]),
    ("no-default-names", "info", &[]),
    ("prefer-auto-layout", "info", &[]),
    ("consistent-spacing", "info", &[]),
    ("consistent-radius", "info", &[]),
    ("color-contrast", "error", &[]),
    ("touch-target-size", "warning", &[("minSize", 24.0)]),
    ("text-style-required", "info", &[]),
    ("min-text-size", "warning", &[]),
    ("no-hidden-layers", "info", &[]),
    ("no-deeply-nested", "info", &[]),
    ("no-empty-frames", "info", &[]),
    ("pixel-perfect", "info", &[]),
    ("no-groups", "info", &[]),
    ("effect-style-required", "info", &[]),
    ("no-mixed-styles", "info", &[]),
    ("no-detached-instances", "off", &[]),
];

/// `accessibility.rules` (presets.ts:37), in its own order.
const ACCESSIBILITY: [(&str, &str); 18] = [
    ("color-contrast", "error"),
    ("touch-target-size", "error"),
    ("min-text-size", "error"),
    ("no-hardcoded-colors", "off"),
    ("no-unbound-token-values", "off"),
    ("no-default-names", "off"),
    ("prefer-auto-layout", "off"),
    ("consistent-spacing", "off"),
    ("consistent-radius", "off"),
    ("text-style-required", "off"),
    ("no-hidden-layers", "off"),
    ("no-deeply-nested", "off"),
    ("no-empty-frames", "off"),
    ("pixel-perfect", "off"),
    ("no-groups", "off"),
    ("effect-style-required", "off"),
    ("no-mixed-styles", "off"),
    ("no-detached-instances", "off"),
];

/// A rule's settings: `{ severity, options }`.
#[derive(Clone, Debug)]
pub struct Settings {
    severity: String,
    options: Vec<(String, f64)>,
    /// Whether the setting was a bare severity string, which `'off'` skips at load.
    bare: bool,
}

impl Settings {
    fn option(&self, key: &str) -> Option<f64> {
        self.options.iter().find(|(k, _)| k == key).map(|(_, v)| *v)
    }
}

/// `{ ...base, ...more }`: later values replace earlier ones, keeping the first position.
fn merge(base: &mut Vec<(String, Settings)>, more: Vec<(String, Settings)>) {
    for (id, settings) in more {
        match base.iter_mut().find(|(k, _)| *k == id) {
            Some(slot) => slot.1 = settings,
            None => base.push((id, settings)),
        }
    }
}

fn bare(severity: &str) -> Settings {
    Settings {
        severity: severity.to_owned(),
        options: Vec::new(),
        bare: true,
    }
}

/// `presetRules(id)` (linter.ts:52).
fn preset_rules(id: &str) -> R<Vec<(String, Settings)>> {
    match id {
        "recommended" => Ok(RECOMMENDED
            .iter()
            .map(|(rule, severity, options)| {
                let settings = if options.is_empty() {
                    bare(severity)
                } else {
                    Settings {
                        severity: (*severity).to_owned(),
                        options: options.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
                        bare: false,
                    }
                };
                ((*rule).to_owned(), settings)
            })
            .collect()),
        "strict" => Ok(RECOMMENDED
            .iter()
            .map(|(rule, ..)| {
                let severity = if *rule == "color-contrast" {
                    "error"
                } else {
                    "warning"
                };
                ((*rule).to_owned(), bare(severity))
            })
            .collect()),
        "accessibility" => Ok(ACCESSIBILITY
            .iter()
            .map(|(rule, severity)| ((*rule).to_owned(), bare(severity)))
            .collect()),
        _ => Err(format!(
            "Error: Unknown lint preset \"{id}\". Known presets: accessibility, recommended, strict"
        )),
    }
}

/// What `lint` takes: `createLinter`'s options and the roots.
#[derive(Debug, Default)]
pub struct LintOptions {
    pub preset: Option<String>,
    pub rules: Option<Vec<String>>,
    pub extends: Option<Vec<String>>,
    pub config_rules: Option<Vec<(String, Settings)>>,
    pub root_ids: Vec<JsString>,
}

fn text_of(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// `lintConfig(op)` of `e7.ts`: `config` read for its shape.
pub fn read_config(raw: Val, options: &mut LintOptions) -> Result<(), String> {
    let bad = |what: String| sg_script::read::invalid(format!("\"config\" {what}"));
    let entries = match raw {
        Val::Undefined | Val::Null => return Ok(()),
        Val::Obj(entries) => entries,
        _ => return Err(bad("must be an object".to_owned())),
    };
    let find = |key: &str| -> Option<&Val> {
        entries
            .iter()
            .rev()
            .find(|(k, _)| k.iter().copied().eq(key.encode_utf16()))
            .map(|(_, v)| v)
    };
    match find("extends") {
        None | Some(Val::Undefined) => {}
        // An empty string is falsy, so it extends nothing.
        Some(Val::Str(id)) => options.extends = (!id.is_empty()).then(|| vec![text_of(id)]),
        Some(Val::Arr(items)) => {
            let ids = items
                .iter()
                .map(|item| match item {
                    Val::Str(id) => Ok(text_of(id)),
                    _ => Err(bad(
                        ".extends must be a string or a list of strings".to_owned()
                    )),
                })
                .collect::<Result<Vec<_>, _>>()?;
            options.extends = Some(ids);
        }
        Some(_) => {
            return Err(bad(
                ".extends must be a string or a list of strings".to_owned()
            ));
        }
    }
    match find("rules") {
        None | Some(Val::Undefined) => {}
        Some(Val::Obj(rules)) => {
            let mut checked: Vec<(String, Settings)> = Vec::new();
            for (id_units, rule) in rules {
                let id = text_of(id_units);
                let settings = match rule {
                    Val::Str(severity) => bare(&text_of(severity)),
                    Val::Obj(members) => {
                        let member = |key: &str| {
                            members
                                .iter()
                                .rev()
                                .find(|(k, _)| k.iter().copied().eq(key.encode_utf16()))
                                .map(|(_, v)| v)
                        };
                        let Some(Val::Str(severity)) = member("severity") else {
                            return Err(bad(format!(".rules.{id}.severity must be a string")));
                        };
                        let mut numbers = Vec::new();
                        match member("options") {
                            None | Some(Val::Undefined) => {}
                            Some(Val::Obj(items)) => {
                                for (key, value) in items {
                                    let key = text_of(key);
                                    let Val::Num(n) = value else {
                                        return Err(bad(format!(
                                            ".rules.{id}.options.{key} must be a number"
                                        )));
                                    };
                                    match numbers
                                        .iter_mut()
                                        .find(|(k, _): &&mut (String, f64)| *k == key)
                                    {
                                        Some(slot) => slot.1 = *n,
                                        None => numbers.push((key, *n)),
                                    }
                                }
                            }
                            Some(_) => {
                                return Err(bad(format!(".rules.{id}.options must be an object")));
                            }
                        }
                        Settings {
                            severity: text_of(severity),
                            options: numbers,
                            bare: false,
                        }
                    }
                    _ => return Err(bad(format!(".rules.{id} must be a severity or an object"))),
                };
                match checked.iter_mut().find(|(k, _)| *k == id) {
                    Some(slot) => slot.1 = settings,
                    None => checked.push((id, settings)),
                }
            }
            options.config_rules = Some(checked);
        }
        Some(_) => return Err(bad(".rules must be an object".to_owned())),
    }
    Ok(())
}

// --- The rules' view of a layer -------------------------------------------------------------------

#[derive(Debug)]
struct Paint {
    kind: String,
    visible: bool,
    opacity: f64,
    /// The colour's alpha, which only a solid paint draws with.
    alpha: f64,
    /// A solid paint's colour as it renders, a bound variable resolved in the layer's mode; the
    /// paint's own alpha is kept (linter.ts:141).
    color: Option<[f64; 4]>,
}

#[derive(Debug)]
struct Fx {
    kind: &'static str,
    visible: bool,
    radius: f64,
}

/// `LintNode` (types.ts:84): what the rules read of a layer.
#[derive(Debug)]
struct Node {
    id: JsString,
    name: JsString,
    kind: &'static str,
    width: f64,
    height: f64,
    x: f64,
    y: f64,
    rotation: f64,
    opacity: f64,
    visible: bool,
    locked: bool,
    layout_mode: &'static str,
    layout_positioning: &'static str,
    layout_grow: f64,
    layout_align_self: &'static str,
    primary_axis_sizing: &'static str,
    counter_axis_sizing: &'static str,
    text_auto_resize: &'static str,
    item_spacing: f64,
    padding: [f64; 4],
    corner_radius: f64,
    child_ids: Vec<JsString>,
    has_component: bool,
    text_len: usize,
    font_size: f64,
    /// `effectiveTextStyles(raw)` of a text layer: font size and weight (linter.ts:30).
    text_styles: Option<Vec<(f64, f64)>>,
    style_run_count: usize,
    binds_font_size: bool,
    binds_font_family: bool,
    fills: Vec<Paint>,
    strokes: Vec<Paint>,
    /// The `boundVariables` keys bound to a variable.
    bound: Vec<JsString>,
    effects: Vec<Fx>,
    text_style_id: Option<JsString>,
    effect_style_id: Option<JsString>,
    parent: Option<usize>,
}

fn num_of(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(0.0)
}

fn enum_text<T: Copy>(field: &Field<T>, text: fn(T) -> &'static str) -> &'static str {
    field.value().map_or("", |v| text(*v))
}

/// `Math.round(x)`.
fn js_round(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let floor = x.floor();
    let rounded = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if rounded == 0.0 && x < 0.0 {
        -0.0
    } else {
        rounded
    }
}

fn toggled(field: &Field<bool>) -> bool {
    field.value().copied().unwrap_or(false)
}

fn effect_view(effect: &Effect) -> Fx {
    match effect {
        Effect::ShadowEffect(e) => Fx {
            kind: e.type_.as_str(),
            visible: e.visible,
            radius: e.radius,
        },
        Effect::TextureEffect(e) => Fx {
            kind: e.type_.as_str(),
            visible: e.visible,
            radius: e.radius,
        },
        Effect::NoiseEffect(e) => Fx {
            kind: e.type_.as_str(),
            visible: e.visible,
            radius: 0.0,
        },
        Effect::ShaderEffect(e) => Fx {
            kind: e.type_.as_str(),
            visible: e.visible,
            radius: 0.0,
        },
    }
}

fn truthy(id: &Option<JsString>) -> Option<JsString> {
    id.clone().filter(|id| !id.0.is_empty())
}

fn style_id(field: &Field<Option<JsString>>) -> Option<JsString> {
    field.value().and_then(Clone::clone)
}

/// `effectiveTextStyles(node)` (linter.ts:30).
fn effective_text_styles(raw: &SceneNode) -> Vec<(f64, f64)> {
    let base = (num_of(&raw.font_size), num_of(&raw.font_weight));
    let runs_of = raw
        .style_runs
        .value()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let runs: Vec<(f64, f64)> = runs_of
        .iter()
        .map(|run| {
            (
                run.style.font_size.value().copied().unwrap_or(base.0),
                run.style.font_weight.value().copied().unwrap_or(base.1),
            )
        })
        .collect();
    let covered: f64 = runs_of.iter().map(|run| run.length).sum();
    let length = raw.text.value().map_or(0, |t| t.0.len()) as f64;
    if covered < length || runs.is_empty() {
        std::iter::once(base).chain(runs).collect()
    } else {
        runs
    }
}

fn to_node(g: &Graph, raw: &SceneNode, parent: Option<usize>) -> Node {
    let bound_id = |key: &str| {
        raw.bound_variables.value().and_then(|record| {
            record
                .0
                .iter()
                .find(|(k, v)| k.0.iter().copied().eq(key.encode_utf16()) && !v.0.is_empty())
                .map(|(_, v)| v.clone())
        })
    };
    let bound = |key: &str| bound_id(key).is_some();
    let id = crate::node_id(raw);
    let paint_color = |field: &str, index: usize, color: &scene_graph::types::Color| {
        let resolved = bound_id(&format!("{field}/{index}/color")).and_then(|variable| {
            match g.resolve_variable_for_node(&id, &variable, Fallback::Active) {
                Some(VarValue::Color(c)) => Some(c),
                _ => None,
            }
        });
        let c = resolved.as_ref().unwrap_or(color);
        [c.r, c.g, c.b, color.a]
    };
    Node {
        id: crate::node_id(raw),
        name: raw.name.value().cloned().unwrap_or_default(),
        kind: kind(raw),
        width: num_of(&raw.width),
        height: num_of(&raw.height),
        x: num_of(&raw.x),
        y: num_of(&raw.y),
        rotation: num_of(&raw.rotation),
        opacity: num_of(&raw.opacity),
        visible: toggled(&raw.visible),
        locked: toggled(&raw.locked),
        layout_mode: enum_text(&raw.layout_mode, |v| v.as_str()),
        layout_positioning: enum_text(&raw.layout_positioning, |v| v.as_str()),
        layout_grow: num_of(&raw.layout_grow),
        layout_align_self: enum_text(&raw.layout_align_self, |v| v.as_str()),
        primary_axis_sizing: enum_text(&raw.primary_axis_sizing, |v| v.as_str()),
        counter_axis_sizing: enum_text(&raw.counter_axis_sizing, |v| v.as_str()),
        text_auto_resize: enum_text(&raw.text_auto_resize, |v| v.as_str()),
        item_spacing: num_of(&raw.item_spacing),
        padding: [
            num_of(&raw.padding_top),
            num_of(&raw.padding_right),
            num_of(&raw.padding_bottom),
            num_of(&raw.padding_left),
        ],
        corner_radius: num_of(&raw.corner_radius),
        child_ids: raw.child_ids.value().cloned().unwrap_or_default(),
        has_component: truthy(&style_id(&raw.component_id)).is_some(),
        text_len: raw.text.value().map_or(0, |t| t.0.len()),
        font_size: num_of(&raw.font_size),
        text_styles: (kind(raw) == "TEXT").then(|| effective_text_styles(raw)),
        style_run_count: raw.style_runs.value().map_or(0, Vec::len),
        binds_font_size: bound("fontSize"),
        binds_font_family: bound("fontFamily"),
        fills: raw
            .fills
            .value()
            .map(|fills| {
                fills
                    .iter()
                    .enumerate()
                    .map(|(index, f)| Paint {
                        kind: f.type_.as_str().to_owned(),
                        visible: f.visible,
                        opacity: f.opacity,
                        alpha: f.color.a,
                        color: (f.type_.as_str() == "SOLID")
                            .then(|| paint_color("fills", index, &f.color)),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        strokes: raw
            .strokes
            .value()
            .map(|strokes| {
                strokes
                    .iter()
                    .enumerate()
                    .map(|(index, f)| Paint {
                        kind: f.type_.as_str().to_owned(),
                        visible: f.visible,
                        opacity: f.opacity,
                        alpha: f.color.a,
                        color: Some(paint_color("strokes", index, &f.color)),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        bound: raw
            .bound_variables
            .value()
            .map(|record| {
                record
                    .0
                    .iter()
                    .filter(|(_, v)| !v.0.is_empty())
                    .map(|(k, _)| k.clone())
                    .collect()
            })
            .unwrap_or_default(),
        effects: raw
            .effects
            .value()
            .map(|effects| effects.iter().map(effect_view).collect())
            .unwrap_or_default(),
        text_style_id: style_id(&raw.text_style_id),
        effect_style_id: style_id(&raw.effect_style_id),
        parent,
    }
}

// --- Findings -------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Datum {
    Num(f64),
    Text(Vec<u16>),
}

#[derive(Clone, Debug)]
enum Fix {
    Set(Vec<(&'static str, f64)>),
    BindVariable {
        path: String,
        variable_id: JsString,
        variable_name: JsString,
    },
    Delete,
    ConvertToFrame,
}

#[derive(Debug, Default)]
struct Report {
    message: Vec<u16>,
    suggest: Option<Vec<u16>>,
    data: Option<Vec<(&'static str, Datum)>>,
    fix: Option<Fix>,
    suggestions: Option<Vec<Fix>>,
    /// The milder severity a finding asks for (`report({severity})`, linter.ts:271).
    milder: Option<&'static str>,
}

#[derive(Debug)]
struct Message {
    rule_id: &'static str,
    severity: String,
    node: usize,
    path: Vec<JsString>,
    report: Report,
}

/// Text built from pieces, each kept as UTF-16 so a layer name keeps its lone surrogates.
#[derive(Default)]
struct Text(Vec<u16>);

impl Text {
    fn s(mut self, text: &str) -> Self {
        self.0.extend(text.encode_utf16());
        self
    }
    fn u(mut self, units: &[u16]) -> Self {
        self.0.extend_from_slice(units);
        self
    }
    fn n(self, n: f64) -> Self {
        self.s(&js_json::number_to_string(n))
    }
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

// --- Helpers of `utils.ts` ------------------------------------------------------------------------

const SPACING_SCALE: [f64; 17] = [
    0.0, 1.0, 2.0, 4.0, 8.0, 12.0, 16.0, 20.0, 24.0, 32.0, 40.0, 48.0, 56.0, 64.0, 80.0, 96.0,
    128.0,
];

/// JS `\s`.
fn is_space(u: u16) -> bool {
    matches!(
        u,
        0x09..=0x0d
            | 0x20
            | 0xa0
            | 0x1680
            | 0x2000..=0x200a
            | 0x2028
            | 0x2029
            | 0x202f
            | 0x205f
            | 0x3000
            | 0xfeff
    )
}

/// `isDefaultName(name)` (utils.ts:2): `/^(Frame|Rectangle|...|Slice)\s*\d*$/i`.
fn is_default_name(name: &[u16]) -> bool {
    const WORDS: [&str; 13] = [
        "frame",
        "rectangle",
        "ellipse",
        "line",
        "text",
        "group",
        "vector",
        "polygon",
        "star",
        "section",
        "component",
        "instance",
        "slice",
    ];
    let lower = |u: u16| match u {
        0x41..=0x5a => u + 32,
        _ => u,
    };
    for word in WORDS {
        let word: Vec<u16> = word.encode_utf16().collect();
        if name.len() >= word.len() && name.iter().zip(&word).all(|(a, b)| lower(*a) == *b) {
            // `\s*\d*$`: spaces, then digits, to the end.
            let rest = &name[word.len()..];
            let spaces = rest.iter().take_while(|u| is_space(**u)).count();
            if rest[spaces..].iter().all(|u| (0x30..=0x39).contains(u)) {
                return true;
            }
        }
    }
    false
}

/// `nameWords(name)` (utils.ts:15).
fn name_words(name: &[u16]) -> Vec<String> {
    let is_lower = |u: u16| (0x61..=0x7a).contains(&u);
    let is_upper = |u: u16| (0x41..=0x5a).contains(&u);
    let is_digit = |u: u16| (0x30..=0x39).contains(&u);
    let split = |input: &[u16], first: &dyn Fn(u16) -> bool, second: &dyn Fn(u16) -> bool| {
        let mut out = Vec::with_capacity(input.len() + 4);
        let mut i = 0;
        while i < input.len() {
            if i + 1 < input.len() && first(input[i]) && second(input[i + 1]) {
                out.extend([input[i], 0x20, input[i + 1]]);
                i += 2;
            } else {
                out.push(input[i]);
                i += 1;
            }
        }
        out
    };
    let step = split(name, &|u| is_lower(u) || is_digit(u), &is_upper);
    let step = split(&step, &|u| is_lower(u) || is_upper(u), &is_digit);
    let lowered = String::from_utf16_lossy(&step).to_lowercase();
    lowered
        .split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `isMultipleOf(value, base, tolerance)` (utils.ts:24).
fn is_multiple_of(value: f64, base: f64) -> bool {
    if base == 0.0 {
        return false;
    }
    let remainder = value % base;
    remainder < 0.01 || base - remainder < 0.01
}

/// `nearestValue(value, candidates)` (utils.ts:31): a tie goes to the larger candidate.
fn nearest_value(value: f64, candidates: &[f64]) -> Option<f64> {
    let mut best: Option<f64> = None;
    for &candidate in candidates {
        let held = *best.get_or_insert(candidate);
        let distance = (candidate - value).abs();
        let best_distance = (held - value).abs();
        if distance < best_distance || (distance == best_distance && candidate > held) {
            best = Some(candidate);
        }
    }
    best
}

fn owns_component_tree(kind: &str) -> bool {
    matches!(kind, "COMPONENT" | "COMPONENT_SET" | "INSTANCE")
}

// --- The run --------------------------------------------------------------------------------------

struct Check {
    rule: &'static str,
    severity: String,
    options: Settings,
}

struct Run<'g> {
    g: &'g Graph,
    arena: Vec<Node>,
    index: HashMap<JsString, usize>,
    messages: Vec<Message>,
    checks: Vec<Check>,
    shared: HashMap<JsString, &'static str>,
    float_count: usize,
    string_count: usize,
    /// `graph.getLiveVariables()`.
    live: Vec<JsString>,
    /// `describeVariables(graph)`'s lookups by the layer's explicit modes (linter.ts:396).
    lookups: HashMap<Vec<(JsString, JsString)>, std::rc::Rc<Lookup>>,
    /// The document's design memory resolved (`describeDesign`, linter.ts:208).
    design: Option<design::Rules>,
    /// Each layer's design memory violations, found once per run.
    violations: HashMap<JsString, std::rc::Rc<Vec<design::Violation>>>,
    /// The children of each layer that was asked for them: every text of a parent asks again.
    listed: HashMap<usize, std::rc::Rc<[usize]>>,
    /// Of those, the ones that can stand behind a text.
    painters: HashMap<usize, std::rc::Rc<[Painter]>>,
}

/// A child that shows something a text above it can stand on.
struct Painter {
    /// Its place among all children of its parent.
    place: usize,
    node: usize,
    corners: [Pt; 4],
}

type Rule = fn(&mut Run<'_>, usize, &Check, &str) -> R<()>;

impl Run<'_> {
    /// `nodeFor(id, parent)` (linter.ts:128).
    fn node_for(&mut self, id: &JsString, parent: Option<usize>) -> Option<usize> {
        if let Some(i) = self.index.get(id) {
            return Some(*i);
        }
        let raw = self.g.node(id)?;
        self.arena.push(to_node(self.g, raw, parent));
        let i = self.arena.len() - 1;
        self.index.insert(id.clone(), i);
        Some(i)
    }

    /// `context.getChildren(node)`.
    fn children(&mut self, node: usize) -> std::rc::Rc<[usize]> {
        if let Some(found) = self.listed.get(&node) {
            return found.clone();
        }
        let ids = self.arena[node].child_ids.clone();
        let found: std::rc::Rc<[usize]> = ids
            .iter()
            .filter_map(|id| self.node_for(id, Some(node)))
            .collect();
        self.listed.insert(node, found.clone());
        found
    }

    /// The children of `node` that show something a text above them can stand on.
    fn painters(&mut self, node: usize) -> std::rc::Rc<[Painter]> {
        if let Some(found) = self.painters.get(&node) {
            return found.clone();
        }
        let found: std::rc::Rc<[Painter]> = self
            .children(node)
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, layer)| {
                let n = &self.arena[*layer];
                n.visible
                    && (n.opacity > 0.0 || n.opacity.is_nan())
                    && n.kind != "TEXT"
                    && (!n.child_ids.is_empty()
                        || n.fills.iter().any(|p| p.visible && p.opacity > 0.0))
            })
            .map(|(place, layer)| Painter {
                place,
                node: layer,
                corners: box_corners(&self.arena[layer]),
            })
            .collect();
        self.painters.insert(node, found.clone());
        found
    }

    fn parent(&self, node: usize) -> Option<usize> {
        self.arena[node].parent
    }

    /// `inComponentTree(node)` (utils.ts:67).
    fn in_component_tree(&self, node: usize) -> bool {
        let mut current = self.parent(node);
        while let Some(i) = current {
            if owns_component_tree(self.arena[i].kind) {
                return true;
            }
            current = self.parent(i);
        }
        false
    }

    /// `context.isSharedStyle(kind, id)`.
    fn is_shared_style(&self, kind_name: &str, id: &Option<JsString>) -> bool {
        id.as_ref()
            .is_some_and(|id| self.shared.get(id).copied() == shared_style_type_for_kind(kind_name))
    }

    fn path_of(&self, node: usize) -> Vec<JsString> {
        let mut path = Vec::new();
        let mut current = Some(node);
        while let Some(i) = current {
            path.push(self.arena[i].name.clone());
            current = self.arena[i].parent;
        }
        path.reverse();
        path
    }

    fn report(&mut self, check: &Check, node: usize, report: Report) {
        let path = self.path_of(node);
        let rank = |s: &str| match s {
            "error" => 0,
            "warning" => 1,
            _ => 2,
        };
        let severity = match report.milder {
            Some(milder) if rank(milder) > rank(&check.severity) => milder.to_owned(),
            _ => check.severity.clone(),
        };
        self.messages.push(Message {
            rule_id: check.rule,
            severity,
            node,
            path,
            report,
        });
    }
}

fn matches_kind(rule: &str, kind_name: &str) -> bool {
    match rule {
        "no-hardcoded-colors" => matches!(
            kind_name,
            "RECTANGLE"
                | "ELLIPSE"
                | "FRAME"
                | "TEXT"
                | "VECTOR"
                | "LINE"
                | "POLYGON"
                | "STAR"
                | "COMPONENT"
                | "INSTANCE"
        ),
        "prefer-auto-layout" | "consistent-spacing" => matches!(kind_name, "FRAME" | "COMPONENT"),
        "consistent-radius" => {
            matches!(kind_name, "RECTANGLE" | "FRAME" | "COMPONENT" | "INSTANCE")
        }
        "touch-target-size" => matches!(
            kind_name,
            "FRAME" | "COMPONENT" | "INSTANCE" | "RECTANGLE" | "ELLIPSE"
        ),
        "text-style-required" | "min-text-size" | "no-mixed-styles" | "color-contrast" => {
            kind_name == "TEXT"
        }
        "no-empty-frames" | "no-detached-instances" => kind_name == "FRAME",
        "no-groups" => kind_name == "GROUP",
        "no-unbound-token-values" => matches!(
            kind_name,
            "RECTANGLE" | "FRAME" | "COMPONENT" | "INSTANCE" | "TEXT"
        ),
        _ => true,
    }
}

fn set_fix(property: &'static str, value: f64) -> Fix {
    Fix::Set(vec![(property, value)])
}

fn rule_for(rule: &str) -> Option<Rule> {
    if rule.starts_with("design-memory-") {
        return Some(design_memory);
    }
    Some(match rule {
        "no-hardcoded-colors" => no_hardcoded_colors,
        "no-unbound-token-values" => no_unbound_token_values,
        "no-default-names" => |run, node, check, _| {
            let n = &run.arena[node];
            if !is_default_name(&n.name.0) {
                return Ok(());
            }
            if matches!(n.kind, "RECTANGLE" | "ELLIPSE" | "LINE")
                && n.width < 24.0
                && n.height < 24.0
            {
                return Ok(());
            }
            let message = Text::default()
                .s("Default layer name \"")
                .u(&n.name.0)
                .s("\" is not descriptive")
                .0;
            let name = n.name.0.clone();
            run.report(
                check,
                node,
                Report {
                    message,
                    suggest: Some(units("Rename to describe the layer purpose")),
                    data: Some(vec![("name", Datum::Text(name))]),
                    ..Report::default()
                },
            );
            Ok(())
        },
        "prefer-auto-layout" => |run, node, check, _| {
            let min_children = check.options.option("minChildren").unwrap_or(2.0);
            let children = run.children(node).len();
            if run.arena[node].layout_mode != "NONE" || (children as f64) < min_children {
                return Ok(());
            }
            let message = Text::default()
                .s("Frame with ")
                .n(children as f64)
                .s(" children doesn't use auto layout")
                .0;
            run.report(
                check,
                node,
                Report {
                    message,
                    suggest: Some(units("Add horizontal or vertical auto layout")),
                    data: Some(vec![("children", Datum::Num(children as f64))]),
                    ..Report::default()
                },
            );
            Ok(())
        },
        "consistent-spacing" => consistent_spacing,
        "consistent-radius" => |run, node, check, _| {
            let n = &run.arena[node];
            let radius = n.corner_radius;
            const SCALE: [f64; 10] = [0.0, 2.0, 4.0, 6.0, 8.0, 12.0, 16.0, 20.0, 24.0, 32.0];
            if radius <= 0.0 || radius == 9999.0 || SCALE.contains(&radius) {
                return Ok(());
            }
            let pill = radius >= n.width.min(n.height) / 2.0;
            let suggested = if pill {
                Some(9999.0)
            } else {
                nearest_value(radius, &SCALE[1..])
            };
            let message = Text::default()
                .s("Corner radius ")
                .n(radius)
                .s("px is not in scale")
                .0;
            run.report(
                check,
                node,
                Report {
                    message,
                    suggest: Some(units("Use a radius token or a scale value")),
                    data: Some(vec![("radius", Datum::Num(radius))]),
                    suggestions: suggested.map(|v| vec![set_fix("cornerRadius", v)]),
                    ..Report::default()
                },
            );
            Ok(())
        },
        "color-contrast" => color_contrast,
        "touch-target-size" => touch_target_size,
        "text-style-required" => |run, node, check, _| {
            let n = &run.arena[node];
            if n.text_len <= 2 || run.is_shared_style("text", &n.text_style_id) {
                return Ok(());
            }
            if n.binds_font_size || n.binds_font_family {
                return Ok(());
            }
            if run.float_count == 0 && run.string_count == 0 {
                return Ok(());
            }
            run.report(
                check,
                node,
                Report {
                    message: units("Text layer without typography variable bindings"),
                    suggest: Some(units(
                        "Bind font size or font family to a shared text token when possible",
                    )),
                    ..Report::default()
                },
            );
            Ok(())
        },
        "min-text-size" => |run, node, check, _| {
            let min = check.options.option("minSize").unwrap_or(12.0);
            let size = run.arena[node].font_size;
            if size < min {
                let message = Text::default()
                    .s("Text size ")
                    .n(size)
                    .s("px is below minimum ")
                    .n(min)
                    .s("px")
                    .0;
                let suggest = Text::default()
                    .s("Increase to at least ")
                    .n(min)
                    .s("px for readability")
                    .0;
                run.report(
                    check,
                    node,
                    Report {
                        message,
                        suggest: Some(suggest),
                        data: Some(vec![
                            ("fontSize", Datum::Num(size)),
                            ("minSize", Datum::Num(min)),
                        ]),
                        suggestions: Some(vec![set_fix("fontSize", min)]),
                        ..Report::default()
                    },
                );
            }
            Ok(())
        },
        "no-hidden-layers" => |run, node, check, _| {
            if run.arena[node].visible {
                return Ok(());
            }
            let suggestions = (!(run.arena[node].locked || run.in_component_tree(node)))
                .then(|| vec![Fix::Delete]);
            run.report(
                check,
                node,
                Report {
                    message: units("Hidden layer detected"),
                    suggest: Some(units(
                        "Delete if unused or keep only if required for component states",
                    )),
                    suggestions,
                    ..Report::default()
                },
            );
            Ok(())
        },
        "no-deeply-nested" => |run, node, check, _| {
            let max_depth = check.options.option("maxDepth").unwrap_or(6.0);
            let mut depth = 0.0_f64;
            let mut current = run.parent(node);
            while let Some(i) = current {
                depth += 1.0;
                current = run.parent(i);
            }
            if depth == max_depth + 1.0 {
                let message = Text::default()
                    .s("Layer nested ")
                    .n(depth)
                    .s(" levels deep (max ")
                    .n(max_depth)
                    .s(")")
                    .0;
                run.report(
                    check,
                    node,
                    Report {
                        message,
                        suggest: Some(units("Flatten structure or extract a component")),
                        data: Some(vec![
                            ("depth", Datum::Num(depth)),
                            ("maxDepth", Datum::Num(max_depth)),
                        ]),
                        ..Report::default()
                    },
                );
            }
            Ok(())
        },
        "no-empty-frames" => |run, node, check, _| {
            if !run.children(node).is_empty() {
                return Ok(());
            }
            let n = &run.arena[node];
            let spacer = text_of(&n.name.0).to_lowercase().contains("spacer")
                || n.width <= 1.0
                || n.height <= 1.0;
            let has_fill = n.fills.iter().any(|f| f.visible && f.kind == "SOLID");
            if !spacer && !has_fill {
                run.report(
                    check,
                    node,
                    Report {
                        message: units("Empty frame with no fill"),
                        suggest: Some(units("Delete if unused, or add content/fill")),
                        ..Report::default()
                    },
                );
            }
            Ok(())
        },
        "pixel-perfect" => pixel_perfect,
        "no-groups" => |run, node, check, _| {
            let suggestions = (!(run.arena[node].locked || run.in_component_tree(node)))
                .then(|| vec![Fix::ConvertToFrame]);
            run.report(
                check,
                node,
                Report {
                    message: units("Group should be converted to Frame"),
                    suggest: Some(units(
                        "Groups cannot use auto layout. Convert to Frame for better control.",
                    )),
                    suggestions,
                    ..Report::default()
                },
            );
            Ok(())
        },
        "effect-style-required" => |run, node, check, _| {
            let n = &run.arena[node];
            let visible: Vec<&Fx> = n.effects.iter().filter(|e| e.visible).collect();
            if visible.is_empty() || run.is_shared_style("effect", &n.effect_style_id) {
                return Ok(());
            }
            let mut message = Text::default().s("Effect without shared style: ");
            for (i, effect) in visible.iter().enumerate() {
                if i > 0 {
                    message = message.s(", ");
                }
                message = message.s(effect.kind).s(" ").n(effect.radius).s("px");
            }
            let data = vec![
                ("effect", Datum::Text(units(visible[0].kind))),
                ("count", Datum::Num(visible.len() as f64)),
            ];
            run.report(
                check,
                node,
                Report {
                    message: message.0,
                    suggest: Some(units(
                        "Extract reusable shadows and blurs into shared presets or variables",
                    )),
                    data: Some(data),
                    ..Report::default()
                },
            );
            Ok(())
        },
        "no-mixed-styles" => |run, node, check, _| {
            let n = &run.arena[node];
            if n.text_len > 1 && n.style_run_count > 0 {
                let runs = n.style_run_count as f64;
                run.report(
                    check,
                    node,
                    Report {
                        message: units("Text layer has mixed font styles"),
                        suggest: Some(units(
                            "Split into separate text layers or unify the text style",
                        )),
                        data: Some(vec![("styleRuns", Datum::Num(runs))]),
                        ..Report::default()
                    },
                );
            }
            Ok(())
        },
        "no-detached-instances" => |run, node, check, _| {
            const PREFIXES: [&str; 27] = [
                "button",
                "btn",
                "input",
                "field",
                "textfield",
                "text-field",
                "card",
                "modal",
                "dialog",
                "icon",
                "avatar",
                "badge",
                "nav",
                "menu",
                "tab",
                "header",
                "footer",
                "sidebar",
                "list",
                "item",
                "row",
                "chip",
                "tag",
                "label",
                "tooltip",
                "popover",
                "dropdown",
            ];
            let n = &run.arena[node];
            if n.has_component {
                return Ok(());
            }
            let ascii_lower: Vec<u16> = n
                .name
                .0
                .iter()
                .map(|u| {
                    if (0x41..=0x5a).contains(u) {
                        u + 32
                    } else {
                        *u
                    }
                })
                .collect();
            let looks = PREFIXES.iter().any(|prefix| {
                let prefix = units(prefix);
                ascii_lower.starts_with(&prefix)
            });
            if !looks || run.children(node).is_empty() || run.arena[node].layout_mode == "NONE" {
                return Ok(());
            }
            let name = run.arena[node].name.0.clone();
            let message = Text::default()
                .s("Frame \"")
                .u(&name)
                .s("\" looks like a component but isn't an instance")
                .0;
            run.report(
                check,
                node,
                Report {
                    message,
                    suggest: Some(units(
                        "Use a component instance instead of a detached frame",
                    )),
                    ..Report::default()
                },
            );
            Ok(())
        },
        _ => return None,
    })
}

fn consistent_spacing(run: &mut Run<'_>, node: usize, check: &Check, _: &str) -> R<()> {
    let n = &run.arena[node];
    if n.layout_mode == "NONE" {
        return Ok(());
    }
    let base = check.options.option("base").unwrap_or(4.0);
    let valid = |value: f64| SPACING_SCALE.contains(&value) || is_multiple_of(value, base);
    let values: [(&'static str, f64); 5] = [
        ("itemSpacing", n.item_spacing),
        ("paddingTop", n.padding[0]),
        ("paddingRight", n.padding[1]),
        ("paddingBottom", n.padding[2]),
        ("paddingLeft", n.padding[3]),
    ];
    let mut found = Vec::new();
    for (name, value) in values {
        if value > 0.0 && !valid(value) {
            let step = if base > 0.0 { base } else { 1.0 };
            let multiples = [(value / step).floor() * step, (value / step).ceil() * step];
            let candidates: Vec<f64> = SPACING_SCALE
                .iter()
                .copied()
                .chain(multiples)
                .filter(|c| *c > 0.0)
                .collect();
            let suggested = nearest_value(value, &candidates);
            let label = if name == "itemSpacing" { "gap" } else { name };
            let message = Text::default()
                .s(label)
                .s(" ")
                .n(value)
                .s("px is not in spacing scale")
                .0;
            let suggest = Text::default()
                .s("Use a spacing token or a multiple of ")
                .n(base)
                .s("px")
                .0;
            found.push(Report {
                message,
                suggest: Some(suggest),
                data: Some(vec![
                    ("property", Datum::Text(units(name))),
                    ("value", Datum::Num(value)),
                    ("base", Datum::Num(base)),
                ]),
                suggestions: suggested.map(|v| vec![set_fix(name, v)]),
                ..Report::default()
            });
        }
    }
    for report in found {
        run.report(check, node, report);
    }
    Ok(())
}

const CONTROL_WORDS: [&str; 18] = [
    "button", "btn", "link", "cta", "checkbox", "radio", "switch", "toggle", "input", "select",
    "dropdown", "menu", "tab", "chip", "tag", "close", "dismiss", "action",
];

fn is_plural_control_word(word: &str) -> bool {
    word.strip_suffix('s')
        .is_some_and(|single| CONTROL_WORDS.contains(&single))
}

fn is_interactive(name: &[u16]) -> bool {
    name_words(name)
        .iter()
        .any(|word| CONTROL_WORDS.contains(&word.as_str()) || is_plural_control_word(word))
}

fn is_plural_only_control_group(name: &[u16], child_count: usize) -> bool {
    if child_count < 2 {
        return false;
    }
    let words = name_words(name);
    words.iter().any(|w| is_plural_control_word(w))
        && !words.iter().any(|w| CONTROL_WORDS.contains(&w.as_str()))
}

fn touch_target_size(run: &mut Run<'_>, node: usize, check: &Check, _: &str) -> R<()> {
    let n = &run.arena[node];
    if !is_interactive(&n.name.0) || is_plural_only_control_group(&n.name.0, n.child_ids.len()) {
        return Ok(());
    }
    let min = check.options.option("minSize").unwrap_or(44.0);
    let (width, height) = (n.width, n.height);
    if width >= min && height >= min {
        return Ok(());
    }
    let mut ancestor = run.parent(node);
    while let Some(i) = ancestor {
        let a = &run.arena[i];
        if is_interactive(&a.name.0) && !is_plural_only_control_group(&a.name.0, a.child_ids.len())
        {
            return Ok(());
        }
        ancestor = run.parent(i);
    }
    let message = Text::default()
        .s("Touch target too small: ")
        .n(width)
        .s("\u{d7}")
        .n(height)
        .s("px")
        .0;
    let suggest = Text::default()
        .s("Resize to at least ")
        .n(min)
        .s("\u{d7}")
        .n(min)
        .s("px or add padding")
        .0;
    run.report(
        check,
        node,
        Report {
            message,
            suggest: Some(suggest),
            data: Some(vec![
                ("width", Datum::Num(width)),
                ("height", Datum::Num(height)),
                ("minSize", Datum::Num(min)),
            ]),
            ..Report::default()
        },
    );
    Ok(())
}

// --- Token candidates (linter.ts:332-:420, rules/no-hardcoded-colors.ts, no-unbound-token-values.ts)

/// `buildVariableLookup(...)`: colour variables by hex (first wins), and number variables by the
/// fields their namespace covers, by value.
#[derive(Debug, Default)]
struct Lookup {
    colors: Vec<(String, JsString, JsString)>,
    numbers: Vec<(&'static str, Vec<ByValue>)>,
}

/// A value and the number variables (id, name) that hold it.
type ByValue = (f64, Vec<(JsString, JsString)>);

/// `Object.prototype`'s keys, which a plain record lookup in TS finds too.
const PROTOTYPE_KEYS: [&str; 12] = [
    "constructor",
    "__defineGetter__",
    "__defineSetter__",
    "hasOwnProperty",
    "__lookupGetter__",
    "__lookupSetter__",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toString",
    "valueOf",
    "__proto__",
    "toLocaleString",
];

/// `SCOPE_NAMESPACES[scope]` (dom-css tokens/names.ts:17); a prototype key reads as itself.
fn scope_namespace(scope: &str) -> Option<String> {
    let ns = match scope {
        "CORNER_RADIUS" => "radius",
        "GAP" | "WIDTH_HEIGHT" => "spacing",
        "FONT_SIZE" => "text",
        "LINE_HEIGHT" => "leading",
        "LETTER_SPACING" => "tracking",
        "FONT_FAMILY" => "font",
        "FONT_STYLE" => "font-weight",
        "EFFECT_FLOAT" => "blur",
        key if PROTOTYPE_KEYS.contains(&key) => return Some(format!("\u{0}{key}")),
        _ => return None,
    };
    Some(ns.to_owned())
}

/// `NAMESPACE_WORDS[word]` (tokens/names.ts:29), twirlwind's `themeNamespaces` included.
fn word_namespace(word: &str) -> Option<String> {
    const THEME: [&str; 20] = [
        "color",
        "font",
        "text",
        "font-weight",
        "tracking",
        "leading",
        "tab-size",
        "breakpoint",
        "container",
        "spacing",
        "radius",
        "shadow",
        "inset-shadow",
        "drop-shadow",
        "blur",
        "perspective",
        "zoom",
        "aspect",
        "ease",
        "animate",
    ];
    let ns = match word {
        w if THEME.contains(&w) => w,
        "colors" | "colour" | "colours" => "color",
        "space" => "spacing",
        "radii" | "rounded" | "corner" | "corners" => "radius",
        "font-size" => "text",
        "line-height" => "leading",
        "letter-spacing" => "tracking",
        "fonts" | "font-family" => "font",
        "weight" => "font-weight",
        "shadows" => "shadow",
        key if PROTOTYPE_KEYS.contains(&key) => return Some(format!("\u{0}{key}")),
        _ => return None,
    };
    Some(ns.to_owned())
}

/// `tokenSlug(text)` (tokens/names.ts:55).
fn token_slug(text: &str) -> String {
    use std::sync::LazyLock;

    use regex::Regex;
    use unicode_normalization::UnicodeNormalization;
    static CASE_JOIN: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"(\p{Ll})(\p{Lu})").ok());
    static WORD_BREAK: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}]+").ok());
    let (Some(join), Some(split)) = (CASE_JOIN.as_ref(), WORD_BREAK.as_ref()) else {
        return String::new();
    };
    let normalized: String = text.nfkc().collect();
    let joined = join.replace_all(&normalized, "${1} ${2}").to_lowercase();
    let words: Vec<&str> = split.split(&joined).filter(|w| !w.is_empty()).collect();
    words.join("-")
}

/// `variableNamespace(variable)` (tokens/names.ts:65) for a number variable.
fn variable_namespace(v: &scene_graph::scene::variables::Variable) -> Option<String> {
    let scopes: Vec<Option<String>> = v
        .rest
        .iter()
        .find(|(k, _)| k.0.iter().copied().eq("scopes".encode_utf16()))
        .and_then(|(_, value)| match value {
            js_value::JsValue::Array(items) => Some(
                items
                    .iter()
                    .map(|item| match item {
                        js_value::JsValue::String(s) => {
                            scope_namespace(&String::from_utf16_lossy(s))
                        }
                        _ => None,
                    })
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default();
    let mut unique: Vec<Option<String>> = Vec::new();
    for scope in scopes {
        if !unique.contains(&scope) {
            unique.push(scope);
        }
    }
    if let [Some(only)] = unique.as_slice() {
        return Some(only.clone());
    }
    let name = String::from_utf16_lossy(&v.name.0);
    word_namespace(&token_slug(name.split('/').next().unwrap_or_default()))
}

/// `NAMESPACE_FIELDS[namespace]` (linter.ts:332).
fn namespace_fields(namespace: &str) -> &'static [&'static str] {
    match namespace {
        "radius" => &["cornerRadius"],
        "spacing" => &[
            "itemSpacing",
            "paddingTop",
            "paddingRight",
            "paddingBottom",
            "paddingLeft",
        ],
        "text" => &["fontSize"],
        _ => &[],
    }
}

fn same_value_zero(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

fn color_json(c: &scene_graph::types::Color) -> serde_json::Value {
    serde_json::json!({ "r": c.r, "g": c.g, "b": c.b, "a": c.a })
}

/// `buildVariableLookup(graph, live, nodeId)` (linter.ts:359).
fn build_lookup(g: &Graph, live: &[JsString], node: Option<&JsString>) -> R<Lookup> {
    let mut lookup = Lookup::default();
    for id in live {
        let Some(v) = g.vars().variables().get(id) else {
            continue;
        };
        let resolved = match node {
            Some(node) => g.resolve_variable_for_node(node, id, Fallback::Active),
            None => g.resolve_variable(id, None, None),
        };
        match v.type_.as_str() {
            "FLOAT" => {
                let Some(namespace) = variable_namespace(v) else {
                    continue;
                };
                let Some(VarValue::Num(value)) = resolved else {
                    continue;
                };
                for field in namespace_fields(&namespace) {
                    let at = match lookup.numbers.iter().position(|(f, _)| f == field) {
                        Some(at) => at,
                        None => {
                            lookup.numbers.push((field, Vec::new()));
                            lookup.numbers.len() - 1
                        }
                    };
                    let by_value = &mut lookup.numbers[at].1;
                    let entry = (v.id.clone(), v.name.clone());
                    match by_value
                        .iter_mut()
                        .find(|(x, _)| same_value_zero(*x, value))
                    {
                        Some((_, list)) => list.push(entry),
                        None => by_value.push((value, vec![entry])),
                    }
                }
            }
            "COLOR" => {
                let Some(VarValue::Color(color)) = resolved else {
                    continue;
                };
                if color.a < 1.0 {
                    continue;
                }
                let hex = sg_color::color_to_hex(color_json(&color))?;
                if !lookup.colors.iter().any(|(h, _, _)| *h == hex) {
                    lookup.colors.push((hex, v.id.clone(), v.name.clone()));
                }
            }
            _ => {}
        }
    }
    Ok(lookup)
}

impl Run<'_> {
    /// `context.variables.forNode(node.id)` (linter.ts:405).
    fn lookup_for(&mut self, node: usize) -> R<std::rc::Rc<Lookup>> {
        let id = self.arena[node].id.clone();
        let mut modes: Vec<(JsString, JsString)> = Vec::new();
        if !self.live.is_empty() {
            let mut current = self.g.node(&id);
            while let Some(n) = current {
                for (collection, mode) in n.variable_modes.value().map_or(&[][..], |r| &r.0[..]) {
                    if mode.0.is_empty() || modes.iter().any(|(c, _)| c == collection) {
                        continue;
                    }
                    modes.push((collection.clone(), mode.clone()));
                }
                current = n
                    .parent_id
                    .value()
                    .cloned()
                    .flatten()
                    .and_then(|p| self.g.node(&p));
            }
        }
        modes.sort_by(|a, b| a.0.0.cmp(&b.0.0));
        if let Some(found) = self.lookups.get(&modes) {
            return Ok(found.clone());
        }
        let node_id = (!modes.is_empty()).then_some(&id);
        let built = std::rc::Rc::new(build_lookup(self.g, &self.live, node_id)?);
        self.lookups.insert(modes, built.clone());
        Ok(built)
    }

    fn binds(&self, node: usize, key: &str) -> bool {
        self.arena[node]
            .bound
            .iter()
            .any(|k| k.0.iter().copied().eq(key.encode_utf16()))
    }
}

/// `no-hardcoded-colors` (rules/no-hardcoded-colors.ts:24).
fn no_hardcoded_colors(run: &mut Run<'_>, node: usize, check: &Check, _: &str) -> R<()> {
    let lookup = run.lookup_for(node)?;
    if lookup.colors.is_empty() {
        return Ok(());
    }
    for (field, label) in [("fills", "fill"), ("strokes", "stroke")] {
        type PaintView = (String, bool, f64, Option<[f64; 4]>);
        let paints: Vec<PaintView> = {
            let n = &run.arena[node];
            let list = if field == "fills" {
                &n.fills
            } else {
                &n.strokes
            };
            list.iter()
                .map(|p| (p.kind.clone(), p.visible, p.opacity, p.color))
                .collect()
        };
        for (i, (kind_name, visible, opacity, color)) in paints.into_iter().enumerate() {
            let Some(color) = color.filter(|_| kind_name == "SOLID" && visible) else {
                continue;
            };
            if opacity * color[3] < 1.0 {
                continue;
            }
            if run.binds(node, &format!("{field}/{i}/color")) {
                continue;
            }
            let hex = sg_color::color_to_hex(serde_json::json!({
                "r": color[0], "g": color[1], "b": color[2], "a": 1.0
            }))?;
            let Some((_, variable_id, variable_name)) =
                lookup.colors.iter().find(|(h, _, _)| *h == hex)
            else {
                continue;
            };
            let message = Text::default()
                .s(&format!(
                    "Hardcoded {label} color {hex} matches variable \""
                ))
                .u(&variable_name.0)
                .s("\"")
                .0;
            let suggest = Text::default()
                .s(&format!("Bind {label} to \""))
                .u(&variable_name.0)
                .s("\"")
                .0;
            run.report(
                check,
                node,
                Report {
                    message,
                    suggest: Some(suggest),
                    data: Some(vec![
                        ("paint", Datum::Text(units(label))),
                        ("index", Datum::Num(i as f64)),
                        ("color", Datum::Text(units(&hex))),
                        ("variableId", Datum::Text(variable_id.0.clone())),
                        ("variableName", Datum::Text(variable_name.0.clone())),
                    ]),
                    fix: Some(Fix::BindVariable {
                        path: format!("{field}/{i}/color"),
                        variable_id: variable_id.clone(),
                        variable_name: variable_name.clone(),
                    }),
                    ..Report::default()
                },
            );
        }
    }
    Ok(())
}

/// `no-unbound-token-values` (rules/no-unbound-token-values.ts:49).
fn no_unbound_token_values(run: &mut Run<'_>, node: usize, check: &Check, _: &str) -> R<()> {
    let lookup = run.lookup_for(node)?;
    if lookup.numbers.is_empty() {
        return Ok(());
    }
    let fields: Vec<(&'static str, &'static str, f64)> = {
        let n = &run.arena[node];
        if n.kind == "TEXT" {
            if n.text_style_id.as_ref().is_some_and(|s| !s.0.is_empty()) {
                Vec::new()
            } else {
                vec![("fontSize", "Font size", n.font_size)]
            }
        } else {
            let mut fields = vec![("cornerRadius", "Corner radius", n.corner_radius)];
            if n.layout_mode != "NONE" {
                fields.extend([
                    ("itemSpacing", "Gap", n.item_spacing),
                    ("paddingTop", "Top padding", n.padding[0]),
                    ("paddingRight", "Right padding", n.padding[1]),
                    ("paddingBottom", "Bottom padding", n.padding[2]),
                    ("paddingLeft", "Left padding", n.padding[3]),
                ]);
            }
            fields
        }
    };
    for (field, label, value) in fields {
        if value <= 0.0 || run.binds(node, field) {
            continue;
        }
        let matches: Vec<(JsString, JsString)> = lookup
            .numbers
            .iter()
            .find(|(f, _)| *f == field)
            .and_then(|(_, by_value)| by_value.iter().find(|(x, _)| same_value_zero(*x, value)))
            .map(|(_, list)| list.clone())
            .unwrap_or_default();
        let Some((only_id, only_name)) = matches.first().cloned() else {
            continue;
        };
        let mut message = Text::default()
            .s(label)
            .s(" ")
            .n(value)
            .s(" matches token ");
        for (i, (_, name)) in matches.iter().enumerate() {
            if i > 0 {
                message = message.s(", ");
            }
            message = message.s("\"").u(&name.0).s("\"");
        }
        let suggest = if matches.len() == 1 {
            Text::default()
                .s(&format!("Bind {} to \"", label.to_lowercase()))
                .u(&only_name.0)
                .s("\"")
                .0
        } else {
            units("Bind one token")
        };
        let bind_to = |(id, name): &(JsString, JsString)| Fix::BindVariable {
            path: field.to_owned(),
            variable_id: id.clone(),
            variable_name: name.clone(),
        };
        let (fix, suggestions) = if matches.len() == 1 {
            (Some(bind_to(&matches[0])), None)
        } else {
            (None, Some(matches.iter().map(bind_to).collect()))
        };
        run.report(
            check,
            node,
            Report {
                message: message.0,
                suggest: Some(suggest),
                data: Some(vec![
                    ("field", Datum::Text(units(field))),
                    ("value", Datum::Num(value)),
                    ("variableId", Datum::Text(only_id.0.clone())),
                    ("variableName", Datum::Text(only_name.0.clone())),
                ]),
                fix,
                suggestions,
                ..Report::default()
            },
        );
    }
    Ok(())
}

// --- color-contrast (rules/color-contrast.ts) -----------------------------------------------------

type Pt = (f64, f64);

/// A pixel as the canvas blends it, each channel already scaled by the alpha; also a colour.
type Px = [f64; 4];

const CLEAR: Px = [0.0, 0.0, 0.0, 0.0];
const BLACK: Px = [0.0, 0.0, 0.0, 1.0];
const WHITE: Px = [1.0, 1.0, 1.0, 1.0];

/// `Coat`: a colour and how much of what lies under it it hides.
#[derive(Clone, Copy)]
struct Coat {
    color: Px,
    alpha: f64,
}

fn rgba_json(c: &Px) -> serde_json::Value {
    serde_json::json!({ "r": c[0], "g": c[1], "b": c[2], "a": c[3] })
}

fn json_px(v: &serde_json::Value) -> Px {
    let at = |k: &str| {
        v.get(k)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(f64::NAN)
    };
    [at("r"), at("g"), at("b"), at("a")]
}

/// `minContrast(style)` (color-contrast.ts:17).
fn min_contrast((font_size, font_weight): (f64, f64)) -> f64 {
    let large = font_size >= 24.0 || (font_size >= 18.66 && font_weight >= 700.0);
    if large { 3.0 } else { 4.5 }
}

/// `crossProduct(a, b, p)` (clipping.ts:9).
fn cross(a: Pt, b: Pt, p: Pt) -> f64 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

/// `lineSegmentIntersect(p1, p2, p3, p4)` (clipping.ts:13).
fn intersect(p1: Pt, p2: Pt, p3: Pt, p4: Pt) -> Pt {
    let (dx1, dy1) = (p2.0 - p1.0, p2.1 - p1.1);
    let (dx2, dy2) = (p4.0 - p3.0, p4.1 - p3.1);
    let denom = dx1 * dy2 - dy1 * dx2;
    if denom == 0.0 {
        return p1;
    }
    let t = ((p3.0 - p1.0) * dy2 - (p3.1 - p1.1) * dx2) / denom;
    (p1.0 + t * dx1, p1.1 + t * dy1)
}

/// `clipHalfPlane(polygon, a, b, wantPositive)` (clipping.ts:24).
fn clip_half_plane(polygon: &[Pt], a: Pt, b: Pt, want_positive: bool, out: &mut Vec<Pt>) {
    let inside = |p: Pt| {
        let c = cross(a, b, p);
        if want_positive { c >= 0.0 } else { c <= 0.0 }
    };
    out.clear();
    for (i, &curr) in polygon.iter().enumerate() {
        let prev = polygon[if i == 0 { polygon.len() - 1 } else { i - 1 }];
        let (curr_in, prev_in) = (inside(curr), inside(prev));
        if curr_in {
            if !prev_in {
                out.push(intersect(prev, curr, a, b));
            }
            out.push(curr);
        } else if prev_in {
            out.push(intersect(prev, curr, a, b));
        }
    }
}

/// `clipPolygon(subject, clipCorners)` (clipping.ts:60).
fn clip_polygon(subject: &[Pt], corners: &[Pt]) -> Option<Vec<Pt>> {
    if corners.len() < 3 {
        return Some(subject.to_vec());
    }
    let n = corners.len() as f64;
    let (mut cx, mut cy) = (0.0, 0.0);
    for c in corners {
        cx += c.0;
        cy += c.1;
    }
    let centre = (cx / n, cy / n);
    // A half plane adds one corner to a convex shape at most.
    let most = subject.len() + corners.len();
    let (mut polygon, mut next) = (Vec::with_capacity(most), Vec::with_capacity(most));
    polygon.extend_from_slice(subject);
    for (i, &a) in corners.iter().enumerate() {
        if polygon.is_empty() {
            return None;
        }
        let b = corners[(i + 1) % corners.len()];
        clip_half_plane(&polygon, a, b, cross(a, b, centre) >= 0.0, &mut next);
        std::mem::swap(&mut polygon, &mut next);
    }
    (!polygon.is_empty()).then_some(polygon)
}

/// `area(polygon)` (color-contrast.ts:69).
fn area(polygon: &[Pt]) -> f64 {
    let mut twice = 0.0;
    for (i, p) in polygon.iter().enumerate() {
        let next = polygon[(i + 1) % polygon.len()];
        twice += p.0 * next.1 - next.0 * p.1;
    }
    f64::abs(twice) / 2.0
}

/// `boxCorners(node)` (color-contrast.ts:48).
fn box_corners(n: &Node) -> [Pt; 4] {
    let (hw, hh) = (n.width / 2.0, n.height / 2.0);
    rotated_corners(n.x + hw, n.y + hh, hw, hh, n.rotation)
}

/// `toParentSpace(points, container)` (color-contrast.ts:61).
fn to_parent_space(points: [Pt; 4], c: &Node) -> [Pt; 4] {
    let rad = deg_to_rad(c.rotation);
    points.map(|p| {
        let turned = rotate_point(p.0, p.1, c.width / 2.0, c.height / 2.0, rad);
        (turned.0 + c.x, turned.1 + c.y)
    })
}

#[derive(PartialEq)]
enum Cover {
    None,
    All,
    Part,
}

/// `coverage(text, layer)` (color-contrast.ts:79).
fn coverage(text: &[Pt], layer: &[Pt]) -> Cover {
    let covered = area(&clip_polygon(text, layer).unwrap_or_default());
    if covered <= 0.0 {
        return Cover::None;
    }
    if covered >= area(text) - 1e-6 {
        Cover::All
    } else {
        Cover::Part
    }
}

/// `flatten(paints)` (color-contrast.ts:96).
fn flatten(paints: &[Paint]) -> R<Option<Coat>> {
    let mut coat = Coat {
        color: BLACK,
        alpha: 0.0,
    };
    let mut unresolved = false;
    for paint in paints {
        if !paint.visible || paint.opacity <= 0.0 {
            continue;
        }
        let Some(color) = paint.color.filter(|_| paint.kind == "SOLID") else {
            unresolved = unresolved || paint.kind != "SOLID";
            continue;
        };
        let paint_alpha = paint.opacity * color[3];
        if paint_alpha <= 0.0 {
            continue;
        }
        let opaque = [color[0], color[1], color[2], 1.0];
        if paint_alpha >= 1.0 {
            coat = Coat {
                color: opaque,
                alpha: 1.0,
            };
            unresolved = false;
            continue;
        }
        let alpha = paint_alpha + coat.alpha * (1.0 - paint_alpha);
        let mixed = sg_color::composite_over(
            rgba_json(&opaque),
            rgba_json(&coat.color),
            serde_json::json!(paint_alpha / alpha),
        )?;
        coat = Coat {
            color: json_px(&mixed),
            alpha,
        };
    }
    Ok((!unresolved).then_some(coat))
}

fn pixel(coat: &Coat, opacity: f64) -> Px {
    let a = coat.alpha * opacity;
    [coat.color[0] * a, coat.color[1] * a, coat.color[2] * a, a]
}

fn over(top: &Px, bottom: &Px) -> Px {
    let shows = 1.0 - top[3];
    [
        top[0] + bottom[0] * shows,
        top[1] + bottom[1] * shows,
        top[2] + bottom[2] * shows,
        top[3] + bottom[3] * shows,
    ]
}

fn fade(layer: &Px, opacity: f64) -> Px {
    layer.map(|c| c * opacity)
}

/// `paintedUnder(parent, branch, text, context)` (color-contrast.ts:166).
fn painted_under(run: &mut Run<'_>, parent: usize, branch: usize, text: &[Pt]) -> R<Option<Px>> {
    let siblings = run.children(parent);
    let index = siblings.iter().position(|s| *s == branch).unwrap_or(0);
    let painters = run.painters(parent);
    let below = painters.partition_point(|painter| painter.place < index);
    let mut under = CLEAR;
    for painter in painters[..below].iter().rev() {
        if under[3] >= 1.0 {
            return Ok(Some(under));
        }
        let n = &run.arena[painter.node];
        let covers = coverage(text, &painter.corners);
        if covers == Cover::None {
            continue;
        }
        let boxed = matches!(
            n.kind,
            "FRAME" | "RECTANGLE" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE"
        );
        if covers == Cover::Part || !boxed || !n.child_ids.is_empty() {
            return Ok(None);
        }
        let Some(coat) = flatten(&n.fills)? else {
            return Ok(None);
        };
        under = over(&under, &pixel(&coat, n.opacity));
    }
    if under[3] >= 1.0 {
        return Ok(Some(under));
    }
    Ok(flatten(&run.arena[parent].fills)?.map(|own| over(&under, &pixel(&own, 1.0))))
}

/// `render(node, textPaint, context)` (color-contrast.ts:196): the text's pixel and its backdrop's.
fn render(run: &mut Run<'_>, node: usize, text_paint: Px) -> R<Option<(Px, Px)>> {
    let (mut text, mut backdrop) = (text_paint, CLEAR);
    let mut quad = box_corners(&run.arena[node]);
    let mut branch = node;
    loop {
        let opacity = run.arena[branch].opacity;
        if opacity <= 0.0 {
            return Ok(None);
        }
        text = fade(&text, opacity);
        backdrop = fade(&backdrop, opacity);
        let Some(parent) = run.parent(branch) else {
            return Ok(Some((text, backdrop)));
        };
        if backdrop[3] < 1.0 {
            let Some(under) = painted_under(run, parent, branch, &quad)? else {
                return Ok(None);
            };
            text = over(&text, &under);
            backdrop = over(&backdrop, &under);
        }
        quad = to_parent_space(quad, &run.arena[parent]);
        branch = parent;
    }
}

/// `measure(drawn, behind)` (color-contrast.ts:229).
fn measure((text, backdrop): &(Px, Px), behind: &Px) -> R<(Px, Px, f64)> {
    let opaque = |p: Px| [p[0], p[1], p[2], 1.0];
    let fg = opaque(over(text, behind));
    let bg = opaque(over(backdrop, behind));
    let ratio = sg_color::contrast_ratio(rgba_json(&fg), rgba_json(&bg))?;
    Ok((fg, bg, ratio))
}

/// `Number.prototype.toFixed(2)` for a finite ratio: the exact decimal expansion, rounded half up.
pub(crate) fn to_fixed2(x: f64) -> String {
    if !x.is_finite() {
        return js_json::number_to_string(x);
    }
    let exact = format!("{:.1100}", x.abs());
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut digits: Vec<u8> = int.bytes().chain(frac.bytes().take(2)).collect();
    if frac.as_bytes().get(2).is_some_and(|d| *d >= b'5') {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, b'1');
                break;
            }
            i -= 1;
            if digits[i] == b'9' {
                digits[i] = b'0';
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let split = digits.len() - 2;
    let text = String::from_utf8_lossy(&digits).into_owned();
    let sign = if x < 0.0 { "-" } else { "" };
    format!("{sign}{}.{}", &text[..split], &text[split..])
}

/// `color-contrast` (rules/color-contrast.ts:243).
fn color_contrast(run: &mut Run<'_>, node: usize, check: &Check, _: &str) -> R<()> {
    let fills = &run.arena[node].fills;
    // Paints under the topmost opaque solid fill are covered by it.
    let base = fills
        .iter()
        .rposition(|p| p.kind == "SOLID" && p.visible && p.opacity * p.alpha >= 1.0)
        .unwrap_or(0);
    let shown = &fills[base..];
    // Gradients and images are not composited, so a stack showing one has no single colour.
    if shown
        .iter()
        .any(|p| p.visible && p.kind != "SOLID" && p.opacity > 0.0)
    {
        return Ok(());
    }
    let Some(text_coat) = flatten(shown)? else {
        return Ok(());
    };
    if text_coat.alpha <= 0.0 {
        return Ok(());
    }
    let Some(drawn) = render(run, node, pixel(&text_coat, 1.0))? else {
        return Ok(());
    };
    let over_black = measure(&drawn, &BLACK)?;
    let over_white = measure(&drawn, &WHITE)?;
    let (fg, bg, ratio) = if over_black.2 >= over_white.2 {
        over_black
    } else {
        over_white
    };
    let n = &run.arena[node];
    let styles = n
        .text_styles
        .clone()
        .unwrap_or_else(|| vec![(n.font_size, 0.0)]);
    let min_ratio = styles
        .into_iter()
        .map(min_contrast)
        .fold(f64::NEG_INFINITY, |a, b| {
            if a.is_nan() || b.is_nan() {
                f64::NAN
            } else {
                a.max(b)
            }
        });
    if ratio < min_ratio {
        let hex = |c: &Px| sg_color::color_to_hex(rgba_json(c)).map(|h| units(&h));
        let data = vec![
            ("ratio", Datum::Num((ratio * 100.0).floor() / 100.0)),
            ("minRatio", Datum::Num(min_ratio)),
            ("foreground", Datum::Text(hex(&fg)?)),
            ("background", Datum::Text(hex(&bg)?)),
        ];
        run.report(
            check,
            node,
            Report {
                message: units(&format!(
                    "Contrast ratio {}:1 is below WCAG AA",
                    to_fixed2(ratio)
                )),
                suggest: Some(units("Increase contrast between text and background")),
                data: Some(data),
                ..Report::default()
            },
        );
    }
    Ok(())
}

fn pixel_perfect(run: &mut Run<'_>, node: usize, check: &Check, _: &str) -> R<()> {
    let n = &run.arena[node];
    let values: [(&'static str, f64); 4] = [
        ("x", n.x),
        ("y", n.y),
        ("width", n.width),
        ("height", n.height),
    ];
    let subpixel: Vec<(&'static str, f64)> = values
        .into_iter()
        .filter(|(_, v)| (v - js_round(*v)).abs() >= 0.01)
        .collect();
    if subpixel.is_empty() {
        return Ok(());
    }
    let parent = run.parent(node).map(|i| &run.arena[i]);
    // Geometry that auto layout or text auto-resize recomputes.
    let axes = |mode: &str| match mode {
        "HORIZONTAL" => Some(("width", "height")),
        "VERTICAL" => Some(("height", "width")),
        _ => None,
    };
    let mut owned: Vec<&str> = Vec::new();
    if let Some(parent) = parent
        && parent.layout_mode != "NONE"
        && n.layout_positioning == "AUTO"
    {
        owned.extend(["x", "y"]);
        if let Some((primary, counter)) = axes(parent.layout_mode) {
            if n.layout_grow > 0.0 {
                owned.push(primary);
            }
            if n.layout_align_self == "STRETCH" {
                owned.push(counter);
            }
        }
    }
    if n.kind == "TEXT" {
        if n.text_auto_resize == "WIDTH_AND_HEIGHT" {
            owned.extend(["width", "height"]);
        }
        if n.text_auto_resize == "HEIGHT" {
            owned.push("height");
        }
    }
    if let Some((primary, counter)) = axes(n.layout_mode) {
        if n.primary_axis_sizing != "FIXED" {
            owned.push(primary);
        }
        if n.counter_axis_sizing != "FIXED" {
            owned.push(counter);
        }
    }
    let artwork = matches!(
        n.kind,
        "VECTOR" | "BOOLEAN_OPERATION" | "STAR" | "POLYGON" | "LINE"
    ) || parent.is_some_and(|p| matches!(p.kind, "GROUP" | "BOOLEAN_OPERATION"));
    let rounded: Vec<(&'static str, f64)> = subpixel
        .iter()
        .filter(|(key, _)| !artwork && !owned.contains(key))
        .map(|(key, value)| (*key, js_round(*value)))
        .collect();
    let mut message = Text::default().s("Subpixel values: ");
    for (i, (key, value)) in subpixel.iter().enumerate() {
        if i > 0 {
            message = message.s(", ");
        }
        message = message.s(key).s(": ").n(*value);
    }
    run.report(
        check,
        node,
        Report {
            message: message.0,
            suggest: Some(units("Round to whole pixels for crisp rendering")),
            data: Some(subpixel.iter().map(|(k, v)| (*k, Datum::Num(*v))).collect()),
            fix: (!rounded.is_empty()).then_some(Fix::Set(rounded)),
            ..Report::default()
        },
    );
    Ok(())
}

// --- `Linter` -------------------------------------------------------------------------------------

/// `createLinter(options).lintGraph(graph, rootIds)` (linter.ts:75), encoded as the driver's
/// `lint` operation returns it.
pub fn lint(g: &Graph, options: &LintOptions) -> R<String> {
    // The constructor (linter.ts:84).
    let mut base: Vec<(String, Settings)> = Vec::new();
    if let Some(preset) = options.preset.as_ref().filter(|p| !p.is_empty()) {
        merge(&mut base, preset_rules(preset)?);
    }
    if let Some(ids) = &options.extends {
        for id in ids {
            merge(&mut base, preset_rules(id)?);
        }
    }
    if let Some(rules) = &options.config_rules {
        merge(&mut base, rules.clone());
    }
    let to_load: Vec<String> = options
        .rules
        .clone()
        .unwrap_or_else(|| base.iter().map(|(id, _)| id.clone()).collect());
    // `this.rules` (insertion order, no repeats) and `this.ruleConfigs`.
    let mut loaded: Vec<(&'static str, Option<Settings>)> = Vec::new();
    for id in &to_load {
        let Some(rule) = LINT_RULES.iter().map(|rule| &rule.0).find(|r| **r == id) else {
            return Err(format!("Error: Unknown lint rule \"{id}\""));
        };
        let config = base.iter().find(|(k, _)| k == id).map(|(_, s)| s.clone());
        if config
            .as_ref()
            .is_some_and(|c| c.bare && c.severity == "off")
        {
            continue;
        }
        match loaded.iter_mut().find(|(k, _)| k == rule) {
            Some(slot) => slot.1 = config,
            None => loaded.push((rule, config)),
        }
    }

    // `lintGraph` (linter.ts:111).
    let design = match g.read_design_memory() {
        Some(memory) => Some(design::design_rules(g, &memory)?),
        None => None,
    };
    let live = g.live_variables();
    let (mut floats, mut strings) = (0, 0);
    for id in &live {
        if let Some(v) = g.vars().variables().get(id) {
            match v.type_.as_str() {
                "FLOAT" => floats += 1,
                "STRING" => strings += 1,
                _ => {}
            }
        }
    }
    let mut shared = HashMap::new();
    for (id, node_id) in g.shared_style_layers() {
        if let Some(node) = g.node(&node_id)
            && let Some(kind) = node.shared_style_type.value().and_then(|t| t.as_ref())
        {
            shared.insert(id, kind.as_str());
        }
    }
    // `activeRules()` (linter.ts:227).
    let configured = |id: &str| {
        options
            .config_rules
            .as_ref()
            .is_some_and(|rules| rules.iter().any(|(k, _)| k == id))
    };
    let enforced = |group: usize| design.as_ref().is_some_and(|d| d.0[group].enforce != "off");
    let mut checks = Vec::new();
    for (rule, config) in &loaded {
        if rule.starts_with("design-memory-") && design.is_none() {
            continue;
        }
        let superseded = (*rule == "consistent-spacing" && enforced(3))
            || (*rule == "consistent-radius" && enforced(4));
        if superseded && !configured(rule) {
            continue;
        }
        let Some(config) = config else { continue };
        if config.severity == "off" {
            continue;
        }
        checks.push(Check {
            rule,
            severity: config.severity.clone(),
            options: config.clone(),
        });
    }
    if let Some(rules) = &design {
        for (group, rule) in MEMORY_RULES.iter().enumerate() {
            let has_config = loaded.iter().any(|(k, c)| k == rule && c.is_some());
            if has_config || configured(rule) {
                continue;
            }
            if options
                .rules
                .as_ref()
                .is_some_and(|only| !only.iter().any(|r| r == rule))
            {
                continue;
            }
            let enforce = rules.0[group].enforce.as_str();
            if enforce == "off" {
                continue;
            }
            let severity = if enforce == "refuse" {
                "error"
            } else {
                "warning"
            };
            checks.push(Check {
                rule,
                severity: severity.to_owned(),
                options: bare(severity),
            });
        }
    }
    let mut run = Run {
        g,
        arena: Vec::new(),
        index: HashMap::new(),
        messages: Vec::new(),
        checks: Vec::new(),
        shared,
        float_count: floats,
        string_count: strings,
        live,
        lookups: HashMap::new(),
        design,
        violations: HashMap::new(),
        listed: HashMap::new(),
        painters: HashMap::new(),
    };
    let roots: Vec<JsString> = if options.root_ids.is_empty() {
        g.get_pages(false)
    } else {
        options.root_ids.clone()
    };
    for id in outermost_roots(g, &roots) {
        walk(&mut run, &id, None, &checks)?;
    }
    run.checks = Vec::new();
    Ok(encode(&run))
}

/// `outermostRoots(graph, ids)` (linter.ts:325).
fn outermost_roots(g: &Graph, ids: &[JsString]) -> Vec<JsString> {
    let mut unique: Vec<JsString> = Vec::new();
    for id in ids {
        if !unique.contains(id) {
            unique.push(id.clone());
        }
    }
    unique
        .iter()
        .filter(|id| {
            let mut parent = g.node(id).and_then(|n| crate::truthy_parent(n).cloned());
            while let Some(p) = parent {
                if ids.contains(&p) {
                    return false;
                }
                parent = g.node(&p).and_then(|n| crate::truthy_parent(n).cloned());
            }
            true
        })
        .cloned()
        .collect()
}

/// `lintNode(id, parent)` (linter.ts:293).
fn walk(run: &mut Run<'_>, id: &JsString, parent: Option<usize>, checks: &[Check]) -> R<()> {
    let Some(node) = run.node_for(id, parent) else {
        return Ok(());
    };
    for check in checks {
        if !matches_kind(check.rule, run.arena[node].kind) {
            continue;
        }
        if let Some(rule) = rule_for(check.rule) {
            let name = check.rule;
            rule(run, node, check, name)?;
        }
    }
    if run.arena[node].kind == "INSTANCE" {
        return Ok(());
    }
    let children = run.arena[node].child_ids.clone();
    for child in children {
        walk(run, &child, Some(node), checks)?;
    }
    Ok(())
}

// --- Output ---------------------------------------------------------------------------------------

fn quoted(units_of: &[u16]) -> String {
    enc_units(units_of)
}

fn fix_json(fix: &Fix) -> String {
    match fix {
        Fix::Delete => r#"{"kind":"delete"}"#.to_owned(),
        Fix::ConvertToFrame => r#"{"kind":"convert-to-frame"}"#.to_owned(),
        Fix::BindVariable {
            path,
            variable_id,
            variable_name,
        } => format!(
            r#"{{"kind":"bind-variable","path":{},"variableId":{},"variableName":{}}}"#,
            quoted(&units(path)),
            quoted(&variable_id.0),
            quoted(&variable_name.0)
        ),
        Fix::Set(changes) => {
            let body: Vec<String> = changes
                .iter()
                .map(|(k, v)| format!("{}:{}", quoted(&units(k)), enc_num(*v)))
                .collect();
            format!(r#"{{"kind":"set","changes":{{{}}}}}"#, body.join(","))
        }
    }
}

fn encode(run: &Run<'_>) -> String {
    let (mut errors, mut warnings, mut infos) = (0, 0, 0);
    let mut out = Vec::new();
    for m in &run.messages {
        match m.severity.as_str() {
            "error" => errors += 1,
            "warning" => warnings += 1,
            "info" => infos += 1,
            _ => {}
        }
        let node = &run.arena[m.node];
        let path: Vec<String> = m.path.iter().map(|p| quoted(&p.0)).collect();
        let mut text = format!(
            "{{\"ruleId\":{},\"severity\":{},\"message\":{},\"nodeId\":{},\"nodeName\":{},\"nodePath\":[{}]",
            quoted(&units(m.rule_id)),
            quoted(&units(&m.severity)),
            quoted(&m.report.message),
            quoted(&node.id.0),
            quoted(&node.name.0),
            path.join(",")
        );
        if let Some(suggest) = &m.report.suggest {
            text.push_str(&format!(",\"suggest\":{}", quoted(suggest)));
        }
        if let Some(data) = &m.report.data {
            let body: Vec<String> = data
                .iter()
                .map(|(k, v)| {
                    let value = match v {
                        Datum::Num(n) => enc_num(*n),
                        Datum::Text(t) => quoted(t),
                    };
                    format!("{}:{}", quoted(&units(k)), value)
                })
                .collect();
            text.push_str(&format!(",\"data\":{{{}}}", body.join(",")));
        }
        if let Some(fix) = &m.report.fix {
            text.push_str(&format!(",\"fix\":{}", fix_json(fix)));
        }
        if let Some(suggestions) = &m.report.suggestions {
            let body: Vec<String> = suggestions.iter().map(fix_json).collect();
            text.push_str(&format!(",\"suggestions\":[{}]", body.join(",")));
        }
        text.push('}');
        out.push(text);
    }
    format!(
        "{{\"messages\":[{}],\"errorCount\":{errors},\"warningCount\":{warnings},\"infoCount\":{infos}}}",
        out.join(",")
    )
}
