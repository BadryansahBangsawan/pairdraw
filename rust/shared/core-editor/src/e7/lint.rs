//! `lint/` (`linter.ts`, `presets.ts`, `utils.ts`, `rules/`): the linter on a Rust graph, and the
//! parity driver's `lint` operation.
//!
//! Not ported, each returning `Unported` when a run reaches it: the design memory rules and a
//! document that has a design memory (`design-memory/`, slice E7 but not started), the rules that
//! suggest a variable (`no-hardcoded-colors`, `no-unbound-token-values`) in a document with live
//! variables (they need `variableNamespace` and `colorToHex`), and `color-contrast` on a text
//! layer it does not rule out early (it needs polygon clipping and WCAG contrast).

use std::collections::HashMap;

use scene_graph::scene::Graph;
use scene_graph::scene::shared_styles::shared_style_type_for_kind;
use scene_graph::types::{Effect, Field, JsString, SceneNode, Val};
use sg_script::encode::{enc_num, enc_units};

use crate::{R, kind};

/// Every rule id `allRules` names, in its order.
const RULES: [&str; 23] = [
    "no-hardcoded-colors",
    "no-unbound-token-values",
    "no-default-names",
    "prefer-auto-layout",
    "consistent-spacing",
    "consistent-radius",
    "color-contrast",
    "touch-target-size",
    "text-style-required",
    "min-text-size",
    "no-hidden-layers",
    "no-deeply-nested",
    "no-empty-frames",
    "pixel-perfect",
    "no-groups",
    "effect-style-required",
    "no-mixed-styles",
    "no-detached-instances",
    "design-memory-colors",
    "design-memory-fonts",
    "design-memory-font-sizes",
    "design-memory-spacing",
    "design-memory-radius",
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
    style_run_count: usize,
    binds_font_size: bool,
    binds_font_family: bool,
    fills: Vec<Paint>,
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

fn to_node(raw: &SceneNode, parent: Option<usize>) -> Node {
    let bound = |key: &str| {
        raw.bound_variables.value().is_some_and(|record| {
            record
                .0
                .iter()
                .any(|(k, v)| k.0.iter().copied().eq(key.encode_utf16()) && !v.0.is_empty())
        })
    };
    Node {
        id: crate::node_id(raw),
        name: raw.name.value().cloned().unwrap_or_default(),
        kind: kind(raw),
        width: num_of(&raw.width),
        height: num_of(&raw.height),
        x: num_of(&raw.x),
        y: num_of(&raw.y),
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
        style_run_count: raw.style_runs.value().map_or(0, Vec::len),
        binds_font_size: bound("fontSize"),
        binds_font_family: bound("fontFamily"),
        fills: raw
            .fills
            .value()
            .map(|fills| {
                fills
                    .iter()
                    .map(|f| Paint {
                        kind: f.type_.as_str().to_owned(),
                        visible: f.visible,
                        opacity: f.opacity,
                        alpha: f.color.a,
                    })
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
    any_variable: bool,
}

type Rule = fn(&mut Run<'_>, usize, &Check, &str) -> R<()>;

impl Run<'_> {
    /// `nodeFor(id, parent)` (linter.ts:128).
    fn node_for(&mut self, id: &JsString, parent: Option<usize>) -> Option<usize> {
        if let Some(i) = self.index.get(id) {
            return Some(*i);
        }
        let raw = self.g.node(id)?;
        self.arena.push(to_node(raw, parent));
        let i = self.arena.len() - 1;
        self.index.insert(id.clone(), i);
        Some(i)
    }

    /// `context.getChildren(node)`.
    fn children(&mut self, node: usize) -> Vec<usize> {
        let ids = self.arena[node].child_ids.clone();
        ids.iter()
            .filter_map(|id| self.node_for(id, Some(node)))
            .collect()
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
        self.messages.push(Message {
            rule_id: check.rule,
            severity: check.severity.clone(),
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

fn unported(what: &str) -> String {
    format!("Unported: {what} (slice E7)")
}

fn set_fix(property: &'static str, value: f64) -> Fix {
    Fix::Set(vec![(property, value)])
}

fn rule_for(rule: &str) -> Option<Rule> {
    Some(match rule {
        "no-hardcoded-colors" | "no-unbound-token-values" => |run, _, _, name| {
            if run.any_variable {
                return Err(unported(&format!(
                    "the {name} rule in a document with variables (variableNamespace, colorToHex)"
                )));
            }
            Ok(())
        },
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

/// `color-contrast` (rules/color-contrast.ts:243), up to the checks that end before any
/// compositing; a text layer that reaches it needs polygon clipping and WCAG contrast.
fn color_contrast(run: &mut Run<'_>, node: usize, _: &Check, _: &str) -> R<()> {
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
    // No paint with any alpha leaves nothing to measure.
    if shown
        .iter()
        .any(|p| p.visible && p.opacity > 0.0 && p.opacity * p.alpha > 0.0)
    {
        return Err(unported(
            "the color-contrast rule on a text layer with a visible solid paint (polygon clipping, WCAG contrast)",
        ));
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
        let Some(rule) = RULES.iter().find(|r| **r == id) else {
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
    if g.read_design_memory().is_some() {
        return Err(unported(
            "linting a document with a design memory (design-memory/)",
        ));
    }
    let live = g.live_variables();
    let (mut floats, mut strings, mut colors) = (0, 0, 0);
    for id in &live {
        if let Some(v) = g.vars().variables().get(id) {
            match v.type_.as_str() {
                "FLOAT" => floats += 1,
                "STRING" => strings += 1,
                "COLOR" => colors += 1,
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
    let mut checks = Vec::new();
    for (rule, config) in &loaded {
        if rule.starts_with("design-memory-") {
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
    let mut run = Run {
        g,
        arena: Vec::new(),
        index: HashMap::new(),
        messages: Vec::new(),
        checks: Vec::new(),
        shared,
        float_count: floats,
        string_count: strings,
        // Only colour and number variables become token candidates.
        any_variable: floats + colors > 0,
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
