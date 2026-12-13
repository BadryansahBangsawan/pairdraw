//! What lint reads of a document's design memory (`design-memory/rules.ts`, `values.ts`,
//! `check.ts`'s `designViolations`): each group's allowed values resolved from the document, and
//! the values on a layer that break them.

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::variables::VarValue;
use scene_graph::types::{Color, Effect, Field, Fill, JsString, SceneNode};

use crate::R;

/// `DESIGN_MEMORY_GROUPS`, in their order.
pub(super) const GROUPS: [&str; 5] = ["colors", "fonts", "fontSizes", "spacing", "radius"];

/// `COLOR_TOLERANCE` and `NUMBER_TOLERANCE` (rules.ts:42).
const COLOR_TOLERANCE: f64 = 0.02;
const NUMBER_TOLERANCE: f64 = 0.01;

/// A value a group judges: a colour as `#RRGGBB` or a font as text, or a number.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    Text(Vec<u16>),
    Num(f64),
}

/// `AllowedValue` (rules.ts:15).
#[derive(Clone, Debug)]
pub(crate) struct Allowed {
    pub value: Value,
    pub name: Option<JsString>,
    pub variable_id: Option<JsString>,
}

/// `DesignGroupRules` (rules.ts:24), with its colours in OKLab (`pointsOf`).
#[derive(Debug)]
pub(crate) struct GroupRules {
    pub enforce: String,
    from_system: bool,
    allowed: Vec<Allowed>,
    points: Vec<(usize, [f64; 3])>,
}

/// `DesignRules` (rules.ts:31): the groups in `GROUPS` order.
#[derive(Debug)]
pub(crate) struct Rules(pub(crate) Vec<GroupRules>);

/// `DesignViolation` (check.ts:30) as lint lists it.
#[derive(Debug)]
pub(crate) struct Violation {
    pub group: usize,
    pub warn: bool,
    pub path: String,
    pub value: Value,
    pub nearest: Option<Allowed>,
}

fn hex_of(color: &Color) -> R<String> {
    sg_color::color_to_hex(
        serde_json::json!({ "r": color.r, "g": color.g, "b": color.b, "a": color.a }),
    )
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn lower(text: &[u16]) -> String {
    String::from_utf16_lossy(text).to_lowercase()
}

fn js_trim(text: &[u16]) -> Vec<u16> {
    let s = String::from_utf16_lossy(text);
    units(s.trim_matches(js_value::ops::is_js_space))
}

fn scopes_of(rest: &[(JsString, JsValue)]) -> Vec<String> {
    rest.iter()
        .find(|(k, _)| k.0.iter().copied().eq("scopes".encode_utf16()))
        .and_then(|(_, v)| match v {
            JsValue::Array(items) => Some(
                items
                    .iter()
                    .filter_map(|i| match i {
                        JsValue::String(s) => Some(String::from_utf16_lossy(s)),
                        _ => None,
                    })
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default()
}

/// `variableValues(graph, variable)` (rules.ts:86): each value with its group's index.
fn variable_values(
    g: &Graph,
    variable: &scene_graph::scene::variables::Variable,
) -> R<Vec<(usize, Value)>> {
    let modes: Vec<JsString> = match g.vars().collections().get(&variable.collection_id) {
        Some(c) => c.modes.iter().map(|m| m.mode_id.clone()).collect(),
        None => variable
            .values_by_mode
            .0
            .iter()
            .map(|(k, _)| k.clone())
            .collect(),
    };
    let values: Vec<Option<VarValue>> = modes
        .iter()
        .map(|m| g.resolve_variable(&variable.id, Some(m), None))
        .collect();
    let mut out = Vec::new();
    match variable.type_.as_str() {
        "COLOR" => {
            for value in values.into_iter().flatten() {
                if let VarValue::Color(c) = value {
                    out.push((0, Value::Text(units(&hex_of(&c)?))));
                }
            }
        }
        "STRING" => {
            if !scopes_of(&variable.rest).iter().any(|s| s == "FONT_FAMILY") {
                return Ok(out);
            }
            for value in values.into_iter().flatten() {
                if let VarValue::Str(s) = value {
                    let trimmed = js_trim(&s.0);
                    if !trimmed.is_empty() {
                        out.push((1, Value::Text(trimmed)));
                    }
                }
            }
        }
        "FLOAT" => {
            for scope in scopes_of(&variable.rest) {
                let group = match scope.as_str() {
                    "FONT_SIZE" => 2,
                    "GAP" => 3,
                    "CORNER_RADIUS" => 4,
                    _ => continue,
                };
                for value in values.iter().flatten() {
                    if let VarValue::Num(n) = value
                        && n.is_finite()
                    {
                        out.push((group, Value::Num(*n)));
                    }
                }
            }
        }
        _ => {}
    }
    Ok(out)
}

fn fills_of(field: &Field<Vec<Fill>>) -> &[Fill] {
    field.value().map(Vec::as_slice).unwrap_or_default()
}

/// `styleValues(node)` (rules.ts:118), for a layer `isStyleNode` accepts.
fn style_values(node: &SceneNode) -> R<Vec<(usize, Value)>> {
    let kind = node
        .shared_style_type
        .value()
        .and_then(|t| t.as_ref())
        .map(|t| t.as_str());
    let mut out = Vec::new();
    match kind {
        Some("FILL") => {
            for fill in fills_of(&node.fills) {
                if fill.type_.as_str() == "SOLID" && fill.visible {
                    out.push((0, Value::Text(units(&hex_of(&fill.color)?))));
                }
            }
            for stroke in node.strokes.value().map(Vec::as_slice).unwrap_or_default() {
                if stroke.type_.as_str() == "SOLID" && stroke.visible {
                    out.push((0, Value::Text(units(&hex_of(&stroke.color)?))));
                }
            }
        }
        Some("TEXT") => {
            if let Some(family) = node.font_family.value().filter(|f| !f.0.is_empty()) {
                out.push((1, Value::Text(family.0.clone())));
            }
            let size = node.font_size.value().copied().unwrap_or(0.0);
            if size > 0.0 {
                out.push((2, Value::Num(size)));
            }
        }
        _ => {}
    }
    Ok(out)
}

/// `isStyleNode(node)` (rules.ts:129).
fn is_style_node(node: &SceneNode) -> bool {
    node.shared_style_type.value().is_some_and(Option::is_some)
        && node
            .source
            .value()
            .and_then(|s| s.id.as_ref())
            .is_some_and(|id| !id.0.is_empty())
}

/// `toOKLab(hex)` (rules.ts:200) with culori's `rgb` to `oklab` conversion.
#[expect(
    clippy::excessive_precision,
    reason = "culori's constants as it writes them"
)]
fn to_oklab(hex: &[u16]) -> Option<[f64; 3]> {
    let text = String::from_utf16(hex).ok()?;
    if hex.len() != 7 {
        return None;
    }
    let rgb = u32::from_str_radix(text.get(1..)?, 16).ok()?;
    let channel = |v: u32| f64::from(v) / 255.0;
    let (r, g, b) = (
        channel(rgb >> 16),
        channel((rgb >> 8) & 255),
        channel(rgb & 255),
    );
    let linear = |c: f64| {
        let abs = c.abs();
        if abs <= 0.04045 {
            c / 12.92
        } else {
            (if c < 0.0 { -1.0 } else { 1.0 })
                * ferrigura_jsmath::node::pow((abs + 0.055) / 1.055, 2.4)
        }
    };
    let (lr, lg, lb) = (linear(r), linear(g), linear(b));
    let l = (0.412221469470763 * lr + 0.5363325372617348 * lg + 0.0514459932675022 * lb).cbrt();
    let m = (0.2119034958178252 * lr + 0.6806995506452344 * lg + 0.1073969535369406 * lb).cbrt();
    let s = (0.0883024591900564 * lr + 0.2817188391361215 * lg + 0.6299787016738222 * lb).cbrt();
    let mut lab = [
        0.210454268309314 * l + 0.7936177747023054 * m - 0.0040720430116193 * s,
        1.9779985324311684 * l - 2.4285922420485799 * m + 0.450593709617411 * s,
        0.0259040424655478 * l + 0.7827717124575296 * m - 0.8086757549230774 * s,
    ];
    if r == b && b == g {
        lab[1] = 0.0;
        lab[2] = 0.0;
    }
    Some(lab)
}

fn memory_group<'a>(memory: &'a JsValue, name: &str) -> Option<&'a js_value::JsObject> {
    match memory {
        JsValue::Object(o) => match o.get(name) {
            Some(JsValue::Object(group)) => Some(group),
            _ => None,
        },
        _ => None,
    }
}

/// `resolveDesignRules(graph, memory)` (rules.ts:179), the style layers in document order.
pub fn design_rules(g: &Graph, memory: &JsValue) -> R<Rules> {
    let settings: Vec<(bool, String, Vec<Value>)> = GROUPS
        .iter()
        .map(|name| {
            let group = memory_group(memory, name);
            let from_system = matches!(
                group.and_then(|o| o.get("fromSystem")),
                Some(JsValue::Bool(true))
            );
            let enforce = match group.and_then(|o| o.get("enforce")) {
                Some(JsValue::String(s)) => String::from_utf16_lossy(s),
                _ => "off".to_owned(),
            };
            let values = match group.and_then(|o| o.get("values")) {
                Some(JsValue::Array(items)) => items
                    .iter()
                    .filter_map(|v| match v {
                        JsValue::String(s) => Some(Value::Text(s.clone())),
                        JsValue::Number(n) => Some(Value::Num(*n)),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            (from_system, enforce, values)
        })
        .collect();
    let mut collected: Vec<Vec<Allowed>> = vec![Vec::new(); GROUPS.len()];
    if settings.iter().any(|(from_system, _, _)| *from_system) {
        for variable in g.vars().variables().values() {
            for (group, value) in variable_values(g, variable)? {
                collected[group].push(Allowed {
                    value,
                    name: Some(variable.name.clone()),
                    variable_id: Some(variable.id.clone()),
                });
            }
        }
        for node in g.nodes().filter(|n| is_style_node(n)) {
            for (group, value) in style_values(node)? {
                collected[group].push(Allowed {
                    value,
                    name: Some(node.name.value().cloned().unwrap_or_default()),
                    variable_id: None,
                });
            }
        }
    }
    let groups = settings
        .into_iter()
        .zip(collected)
        .enumerate()
        .map(|(index, ((from_system, enforce, own), system))| {
            let key = |v: &Value| match v {
                Value::Text(t) if index == 1 => Value::Text(units(&lower(t))),
                Value::Num(n) if *n == 0.0 => Value::Num(0.0),
                other => other.clone(),
            };
            let mut allowed: Vec<Allowed> = Vec::new();
            let candidates = if from_system { system } else { Vec::new() }
                .into_iter()
                .chain(own.into_iter().map(|value| Allowed {
                    value,
                    name: None,
                    variable_id: None,
                }));
            for candidate in candidates {
                let k = key(&candidate.value);
                if !allowed.iter().any(|a| key(&a.value) == k) {
                    allowed.push(candidate);
                }
            }
            let points = if index == 0 {
                allowed
                    .iter()
                    .enumerate()
                    .filter_map(|(i, a)| match &a.value {
                        Value::Text(t) => to_oklab(t).map(|p| (i, p)),
                        Value::Num(_) => None,
                    })
                    .collect()
            } else {
                Vec::new()
            };
            GroupRules {
                enforce: if allowed.is_empty() {
                    "off".to_owned()
                } else {
                    enforce
                },
                from_system,
                allowed,
                points,
            }
        })
        .collect();
    Ok(Rules(groups))
}

/// `DesignValue` (values.ts:7).
struct DesignValue {
    group: usize,
    /// The layer field that holds it, which an edit changes.
    field: &'static str,
    path: String,
    value: Value,
    from_system: bool,
    soft: bool,
}

fn truthy(id: &Field<Option<JsString>>) -> bool {
    id.value()
        .and_then(|i| i.as_ref())
        .is_some_and(|i| !i.0.is_empty())
}

fn bound(node: &SceneNode, key: &str) -> bool {
    node.bound_variables.value().is_some_and(|record| {
        record
            .0
            .iter()
            .any(|(k, v)| k.0.iter().copied().eq(key.encode_utf16()) && !v.0.is_empty())
    })
}

fn paint_values(
    node: &SceneNode,
    field: &str,
    paints: &[(
        bool,
        &str,
        &Color,
        Option<&[scene_graph::types::GradientStop]>,
    )],
    styled: bool,
    out: &mut Vec<DesignValue>,
) -> R<()> {
    for (index, (visible, kind, color, stops)) in paints.iter().enumerate() {
        if !visible {
            continue;
        }
        let path = format!("{field}/{index}/color");
        let field = if field == "fills" { "fills" } else { "strokes" };
        if *kind == "SOLID" {
            out.push(DesignValue {
                group: 0,
                field,
                from_system: styled || bound(node, &path),
                path,
                value: Value::Text(units(&hex_of(color)?)),
                soft: false,
            });
            continue;
        }
        for (stop_index, stop) in stops.unwrap_or_default().iter().enumerate() {
            out.push(DesignValue {
                group: 0,
                field,
                path: format!("{field}/{index}/gradientStops/{stop_index}"),
                value: Value::Text(units(&hex_of(&stop.color)?)),
                from_system: styled,
                soft: true,
            });
        }
    }
    Ok(())
}

fn text_values(node: &SceneNode, out: &mut Vec<DesignValue>) -> R<()> {
    let styled = truthy(&node.text_style_id);
    out.push(DesignValue {
        group: 1,
        field: "fontFamily",
        path: "fontFamily".to_owned(),
        value: Value::Text(
            node.font_family
                .value()
                .map(|f| f.0.clone())
                .unwrap_or_default(),
        ),
        from_system: styled || bound(node, "fontFamily"),
        soft: false,
    });
    out.push(DesignValue {
        group: 2,
        field: "fontSize",
        path: "fontSize".to_owned(),
        value: Value::Num(node.font_size.value().copied().unwrap_or(0.0)),
        from_system: styled || bound(node, "fontSize"),
        soft: false,
    });
    for (index, run) in node
        .style_runs
        .value()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        let style = &run.style;
        let run_styled = truthy(&style.text_style_id);
        let run_bound = |field: &str| {
            style
                .bound_variables
                .value()
                .is_some_and(|b| super::bindings::text_bound_var(b, field).is_some())
        };
        if let Some(family) = style.font_family.value() {
            out.push(DesignValue {
                group: 1,
                field: "styleRuns",
                path: format!("styleRuns/{index}/fontFamily"),
                value: Value::Text(family.0.clone()),
                from_system: run_styled || run_bound("fontFamily"),
                soft: false,
            });
        }
        if let Some(size) = style.font_size.value() {
            out.push(DesignValue {
                group: 2,
                field: "styleRuns",
                path: format!("styleRuns/{index}/fontSize"),
                value: Value::Num(*size),
                from_system: run_styled || run_bound("fontSize"),
                soft: false,
            });
        }
        for (paint_index, paint) in fills_of(&style.fills).iter().enumerate() {
            if paint.type_.as_str() != "SOLID" || !paint.visible {
                continue;
            }
            out.push(DesignValue {
                group: 0,
                field: "styleRuns",
                path: format!("styleRuns/{index}/fills/{paint_index}"),
                value: Value::Text(units(&hex_of(&paint.color)?)),
                from_system: truthy(&style.fill_style_id),
                soft: false,
            });
        }
    }
    Ok(())
}

fn number(field: &Field<f64>) -> Option<f64> {
    field.value().copied()
}

fn layout_values(node: &SceneNode, out: &mut Vec<DesignValue>) {
    let mode = node.layout_mode.value().map_or("", |m| m.as_str());
    if mode == "NONE" {
        return;
    }
    let wrap = node.layout_wrap.value().map_or("", |w| w.as_str());
    let fields: [(&str, Option<f64>); 8] = [
        ("itemSpacing", number(&node.item_spacing)),
        ("counterAxisSpacing", number(&node.counter_axis_spacing)),
        ("paddingTop", number(&node.padding_top)),
        ("paddingRight", number(&node.padding_right)),
        ("paddingBottom", number(&node.padding_bottom)),
        ("paddingLeft", number(&node.padding_left)),
        ("gridColumnGap", number(&node.grid_column_gap)),
        ("gridRowGap", number(&node.grid_row_gap)),
    ];
    for (field, value) in fields {
        let kept = if field == "counterAxisSpacing" {
            wrap == "WRAP"
        } else if field.ends_with("Gap") {
            mode == "GRID"
        } else {
            mode != "GRID" || field.starts_with("padding")
        };
        let Some(value) = value.filter(|v| kept && *v != 0.0) else {
            continue;
        };
        out.push(DesignValue {
            group: 3,
            field,
            path: field.to_owned(),
            value: Value::Num(value),
            from_system: bound(node, field),
            soft: false,
        });
    }
}

fn radius_values(node: &SceneNode, out: &mut Vec<DesignValue>) {
    let width = node.width.value().copied().unwrap_or(0.0);
    let height = node.height.value().copied().unwrap_or(0.0);
    let pill = width.min(height) / 2.0;
    let fields: Vec<(&str, Option<f64>)> =
        if node.independent_corners.value().copied().unwrap_or(false) {
            vec![
                ("topLeftRadius", number(&node.top_left_radius)),
                ("topRightRadius", number(&node.top_right_radius)),
                ("bottomRightRadius", number(&node.bottom_right_radius)),
                ("bottomLeftRadius", number(&node.bottom_left_radius)),
            ]
        } else {
            vec![("cornerRadius", number(&node.corner_radius))]
        };
    for (field, value) in fields {
        let Some(value) =
            value.filter(|v| !(*v <= 0.0 || v.is_nan() || (pill > 0.0 && *v >= pill)))
        else {
            continue;
        };
        out.push(DesignValue {
            group: 4,
            field,
            path: field.to_owned(),
            value: Value::Num(value),
            from_system: bound(node, field),
            soft: false,
        });
    }
}

/// `designValues(node)` (values.ts:154).
fn design_values(node: &SceneNode) -> R<Vec<DesignValue>> {
    let mut out = Vec::new();
    if node.shared_style_type.value().is_some_and(Option::is_some) {
        return Ok(out);
    }
    let fills: Vec<_> = fills_of(&node.fills)
        .iter()
        .map(|p| {
            (
                p.visible,
                p.type_.as_str(),
                &p.color,
                p.gradient_stops.value().map(Vec::as_slice),
            )
        })
        .collect();
    paint_values(node, "fills", &fills, truthy(&node.fill_style_id), &mut out)?;
    let strokes: Vec<_> = node
        .strokes
        .value()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|p| {
            (
                p.visible,
                p.type_.as_str(),
                &p.color,
                p.gradient_stops.value().map(Vec::as_slice),
            )
        })
        .collect();
    paint_values(
        node,
        "strokes",
        &strokes,
        truthy(&node.stroke_style_id),
        &mut out,
    )?;
    for (index, effect) in node
        .effects
        .value()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        let Effect::ShadowEffect(shadow) = effect else {
            continue;
        };
        if !shadow.visible || !matches!(shadow.type_.as_str(), "DROP_SHADOW" | "INNER_SHADOW") {
            continue;
        }
        out.push(DesignValue {
            group: 0,
            field: "effects",
            path: format!("effects/{index}/color"),
            value: Value::Text(units(&hex_of(&shadow.color)?)),
            from_system: truthy(&node.effect_style_id),
            soft: true,
        });
    }
    if crate::kind(node) == "TEXT" {
        text_values(node, &mut out)?;
    }
    layout_values(node, &mut out);
    radius_values(node, &mut out);
    Ok(out)
}

/// `judge(rules, node, value)` (check.ts:96).
fn judge(rules: &Rules, value: DesignValue) -> Option<Violation> {
    let group = &rules.0[value.group];
    if group.enforce == "off" || (value.from_system && group.from_system) {
        return None;
    }
    let mut nearest = None;
    match (&value.value, value.group) {
        (Value::Text(hex), 0) => {
            let found = match group.allowed.iter().find(|a| a.value == value.value) {
                Some(same) => Some((same, 0.0)),
                None => to_oklab(hex).and_then(|lab| {
                    let mut best: Option<(usize, f64)> = None;
                    for (i, p) in &group.points {
                        let squared = (p[0] - lab[0]).powi(2)
                            + (p[1] - lab[1]).powi(2)
                            + (p[2] - lab[2]).powi(2);
                        if best.is_none_or(|(_, b)| squared < b) {
                            best = Some((*i, squared));
                        }
                    }
                    best.map(|(i, squared)| (&group.allowed[i], squared.sqrt()))
                }),
            };
            if let Some((_, distance)) = found
                && distance <= COLOR_TOLERANCE
            {
                return None;
            }
            nearest = found.map(|(a, _)| a.clone());
        }
        (Value::Text(family), 1) => {
            let family = lower(family);
            if group
                .allowed
                .iter()
                .any(|a| matches!(&a.value, Value::Text(t) if lower(t) == family))
            {
                return None;
            }
        }
        (Value::Num(n), 2..) => {
            let mut best: Option<&Allowed> = None;
            for allowed in &group.allowed {
                let Value::Num(v) = allowed.value else {
                    continue;
                };
                let closer = match best.map(|b| &b.value) {
                    Some(Value::Num(b)) => (v - n).abs() < (b - n).abs(),
                    _ => true,
                };
                if closer {
                    best = Some(allowed);
                }
            }
            if let Some(Value::Num(b)) = best.map(|b| &b.value)
                && (b - n).abs() <= NUMBER_TOLERANCE
            {
                return None;
            }
            nearest = best.cloned();
        }
        _ => {}
    }
    Some(Violation {
        group: value.group,
        warn: !(group.enforce == "refuse" && !value.soft),
        path: value.path,
        value: value.value,
        nearest,
    })
}

/// `designViolations(rules, node)` (check.ts:134).
pub(super) fn violations(rules: &Rules, node: &SceneNode) -> R<Vec<Violation>> {
    Ok(design_values(node)?
        .into_iter()
        .filter_map(|v| judge(rules, v))
        .collect())
}

/// `designValueKey(group, value)` (values.ts:169).
fn design_value_key(group: usize, value: &Value) -> Vec<u16> {
    let text = match value {
        Value::Text(t) => lower(t),
        Value::Num(n) => match js_value::ops::to_js_string(&JsValue::Number(*n)) {
            Ok(units) => String::from_utf16_lossy(&units),
            Err(_) => n.to_string(),
        },
    };
    units(&format!("{}:{text}", GROUPS[group]))
}

/// `copiedValueKey(value)` (values.ts:177).
fn copied_value_key(value: &DesignValue) -> Vec<u16> {
    let key = design_value_key(value.group, &value.value);
    if value.soft {
        let mut soft = units("soft:");
        soft.extend(key);
        soft
    } else {
        key
    }
}

/// `DESIGN_MEMORY_LIMITS.fontLength` (scene-graph `design-memory/schema.ts:11`).
const FONT_LENGTH: usize = 100;

/// `normalizeDesignValue(group, value)` (scene-graph `design-memory/model.ts:74`).
fn normalize_value(group: usize, input: &JsValue) -> Option<Value> {
    if group == 0 {
        let JsValue::String(text) = input else {
            return None;
        };
        let trimmed = js_trim(text);
        let color = sg_color::try_parse_color(String::from_utf16(&trimmed).ok()?, None).ok()??;
        Some(Value::Text(units(&sg_color::color_to_hex(color).ok()?)))
    } else if group == 1 {
        let JsValue::String(text) = input else {
            return None;
        };
        let trimmed = js_trim(text);
        if trimmed.is_empty() || trimmed.len() > FONT_LENGTH {
            return None;
        }
        Some(Value::Text(trimmed))
    } else {
        let number = match input {
            JsValue::Number(n) => *n,
            other => js_value::ops::to_number(other).ok()?,
        };
        if number > 0.0 || (number == 0.0 && group != 2) {
            Some(Value::Num(number))
        } else {
            None
        }
    }
}

/// The nearest allowed value as a `DesignValueVerdict`'s `nearest`.
fn allowed_value(allowed: &Allowed) -> JsValue {
    let mut object = js_value::JsObject::new();
    object.insert(
        "value",
        match &allowed.value {
            Value::Text(t) => JsValue::String(t.clone()),
            Value::Num(n) => JsValue::Number(*n),
        },
    );
    object.insert(
        "name",
        allowed
            .name
            .as_ref()
            .map_or(JsValue::Null, |name| JsValue::String(name.0.clone())),
    );
    object.insert(
        "variableId",
        allowed
            .variable_id
            .as_ref()
            .map_or(JsValue::Null, |id| JsValue::String(id.0.clone())),
    );
    JsValue::Object(object)
}

/// `checkDesignValues(rules, proposal)` (check.ts:351): each proposed value judged, in group
/// order, `ok`, `warn`, `refuse` or `invalid`.
pub(super) fn design_value_verdicts(rules: &Rules, proposal: &JsValue) -> JsValue {
    let js_value::JsValue::Object(proposal) = proposal else {
        return JsValue::Array(Vec::new());
    };
    let mut out = Vec::new();
    for (group, name) in GROUPS.iter().enumerate() {
        let Some(JsValue::Array(inputs)) = proposal.get(*name) else {
            continue;
        };
        for input in inputs {
            let mut verdict = js_value::JsObject::new();
            verdict.insert("group", JsValue::string(name));
            let Some(value) = normalize_value(group, input) else {
                verdict.insert("value", input.clone());
                verdict.insert("verdict", JsValue::string("invalid"));
                verdict.insert("nearest", JsValue::Null);
                out.push(JsValue::Object(verdict));
                continue;
            };
            let judged = judge(
                rules,
                DesignValue {
                    group,
                    field: "name",
                    path: (*name).to_owned(),
                    value: value.clone(),
                    from_system: false,
                    soft: false,
                },
            );
            verdict.insert(
                "value",
                match &value {
                    Value::Text(t) => JsValue::String(t.clone()),
                    Value::Num(n) => JsValue::Number(*n),
                },
            );
            verdict.insert(
                "verdict",
                JsValue::string(match &judged {
                    None => "ok",
                    Some(violation) if violation.warn => "warn",
                    Some(_) => "refuse",
                }),
            );
            verdict.insert(
                "nearest",
                judged
                    .as_ref()
                    .and_then(|violation| violation.nearest.as_ref())
                    .map_or(JsValue::Null, allowed_value),
            );
            out.push(JsValue::Object(verdict));
        }
    }
    JsValue::Array(out)
}

/// `LISTED_VALUES` (describe.ts:12).
pub(super) const LISTED_VALUES: usize = 64;

/// `checkProposedDesignValues(graph, proposal)` (`pairdraw-api/design-memory.ts:29`): the
/// document's rules against the values, or the error its `memoryOf` throws with no memory.
pub fn design_memory_check(g: &Graph, proposal: &JsValue) -> R<JsValue> {
    let Some(memory) = g.read_design_memory() else {
        return Err(NO_MEMORY.to_owned());
    };
    let rules = design_rules(g, &memory)?;
    Ok(design_value_verdicts(&rules, proposal))
}

/// `NO_MEMORY` (`pairdraw-api/design-memory.ts:14`).
const NO_MEMORY: &str = "This document has no design memory; the person creates one in the Design panel with nothing selected.";

fn decision_text<'a>(memory: &'a JsValue, field: &str) -> Option<&'a JsValue> {
    match memory {
        JsValue::Object(o) => o.get(field),
        _ => None,
    }
}

/// `describeDesignMemory(graph, limit)` (describe.ts:40): the memory with its allowed values
/// resolved; null when the document has none.
pub fn describe_design_memory(g: &Graph, limit: usize) -> R<JsValue> {
    let Some(memory) = g.read_design_memory() else {
        return Ok(JsValue::Null);
    };
    let rules = design_rules(g, &memory)?;
    let mut groups = js_value::JsObject::new();
    for (index, name) in GROUPS.iter().enumerate() {
        let group = &rules.0[index];
        let mut allowed = Vec::new();
        for value in group.allowed.iter().take(limit) {
            let mut entry = js_value::JsObject::new();
            entry.insert(
                "value",
                match &value.value {
                    Value::Text(t) => JsValue::String(t.clone()),
                    Value::Num(n) => JsValue::Number(*n),
                },
            );
            entry.insert(
                "name",
                value
                    .name
                    .as_ref()
                    .map_or(JsValue::Null, |name| JsValue::String(name.0.clone())),
            );
            allowed.push(JsValue::Object(entry));
        }
        let mut report = js_value::JsObject::new();
        report.insert("enforce", JsValue::string(&group.enforce));
        report.insert("fromSystem", JsValue::Bool(group.from_system));
        report.insert("allowed", JsValue::Array(allowed));
        report.insert(
            "more",
            JsValue::Number(group.allowed.len().saturating_sub(limit) as f64),
        );
        groups.insert(*name, JsValue::Object(report));
    }
    let mut decisions = Vec::new();
    if let Some(JsValue::Array(items)) = decision_text(&memory, "decisions") {
        for item in items {
            let mut decision = js_value::JsObject::new();
            for field in ["id", "text", "author"] {
                decision.insert(
                    field,
                    decision_text(item, field).cloned().unwrap_or(JsValue::Null),
                );
            }
            decisions.push(JsValue::Object(decision));
        }
    }
    let mut examples = Vec::new();
    if let Some(JsValue::Array(items)) = decision_text(&memory, "examples") {
        for item in items {
            let Some(JsValue::String(node_id)) = decision_text(item, "nodeId") else {
                continue;
            };
            let node_id = JsString(node_id.clone());
            let node = g.node(&node_id);
            let page = node
                .and_then(|_| g.page_of(&node_id))
                .and_then(|id| g.node(&id));
            let mut example = js_value::JsObject::new();
            example.insert("id", JsValue::String(node_id.0.clone()));
            example.insert(
                "name",
                node.and_then(|n| n.name.value().cloned())
                    .map_or(JsValue::Null, |name| JsValue::String(name.0)),
            );
            example.insert(
                "page",
                page.and_then(|p| p.name.value().cloned())
                    .map_or(JsValue::Null, |name| JsValue::String(name.0)),
            );
            example.insert(
                "width",
                node.and_then(|n| n.width.value().copied())
                    .map_or(JsValue::Null, JsValue::Number),
            );
            example.insert(
                "height",
                node.and_then(|n| n.height.value().copied())
                    .map_or(JsValue::Null, JsValue::Number),
            );
            examples.push(JsValue::Object(example));
        }
    }
    let mut report = js_value::JsObject::new();
    report.insert("groups", JsValue::Object(groups));
    report.insert("decisions", JsValue::Array(decisions));
    report.insert("examples", JsValue::Array(examples));
    Ok(JsValue::Object(report))
}

/// `PAIRDRAW_DEFAULT_KEYS` (check.ts:89): the values Pairdraw gives a new layer of each kind, in
/// both themes, which a new layer carries at most as a warning (`defaults.ts:36`).
const DEFAULT_KEYS: [&str; 5] = [
    "fonts:inter",
    "colors:#ffffff",
    "colors:#444444",
    "colors:#d9d9d9",
    "colors:#000000",
];

/// A value's key, lowercased as `designValueKey` writes it.
fn value_key(group: usize, value: &Value) -> String {
    String::from_utf16_lossy(&design_value_key(group, value))
}

/// `provenanceKey(value)` (check.ts:241): a copied value's key with the field it sits in.
fn provenance_key(value: &DesignValue) -> String {
    format!(
        "{}|{}",
        value.field,
        String::from_utf16_lossy(&copied_value_key(value))
    )
}

/// A violation against a named owner, as an agent sees it.
#[derive(Debug)]
pub(crate) struct GuardViolation {
    pub node_id: JsString,
    pub node_name: JsString,
    pub violation: Violation,
}

/// What `checkDesignEdit` found.
#[derive(Debug, Default)]
pub(crate) struct Findings {
    pub refused: Vec<GuardViolation>,
    pub warnings: Vec<GuardViolation>,
}

impl Findings {
    pub fn refused_js(&self) -> JsValue {
        JsValue::Array(self.refused.iter().map(violation_js).collect())
    }
    pub fn warnings_js(&self) -> JsValue {
        JsValue::Array(self.warnings.iter().map(violation_js).collect())
    }
}

fn violation_js(entry: &GuardViolation) -> JsValue {
    let violation = &entry.violation;
    let mut object = js_value::JsObject::new();
    object.insert("group", JsValue::string(GROUPS[violation.group]));
    object.insert(
        "severity",
        JsValue::string(if violation.warn { "warn" } else { "refuse" }),
    );
    object.insert("nodeId", JsValue::String(entry.node_id.0.clone()));
    object.insert("nodeName", JsValue::String(entry.node_name.0.clone()));
    object.insert("path", JsValue::string(&violation.path));
    object.insert(
        "value",
        match &violation.value {
            Value::Text(t) => JsValue::String(t.clone()),
            Value::Num(n) => JsValue::Number(*n),
        },
    );
    object.insert(
        "nearest",
        violation
            .nearest
            .as_ref()
            .map_or(JsValue::Null, allowed_value),
    );
    JsValue::Object(object)
}

/// What an edit did, in the shape `checkDesignEdit` judges: layers as they are now and as they
/// were, and the variables it created or changed.
pub(crate) struct EditEntry<'a> {
    pub node: &'a SceneNode,
    pub before: Option<&'a SceneNode>,
    /// The fields the edit changed on it.
    pub changed: Vec<String>,
}

pub(crate) struct GuardEdit<'a> {
    pub created: Vec<&'a SceneNode>,
    pub updated: Vec<EditEntry<'a>>,
    pub deleted: Vec<&'a SceneNode>,
    pub variables: Vec<&'a JsString>,
}

pub(crate) struct GuardOptions {
    pub warn_only: bool,
    pub copied_from: Vec<JsString>,
    pub merged: bool,
}

/// A value a style layer or a variable gives the system.
fn system_values(values: Vec<(usize, Value)>, path: &str) -> Vec<DesignValue> {
    values
        .into_iter()
        .map(|(group, value)| DesignValue {
            group,
            field: "name",
            path: path.to_owned(),
            value,
            from_system: false,
            soft: false,
        })
        .collect()
}

/// The values an edit brought to a layer: on one it created, all of them; on one it changed, those
/// in the fields it changed that the same field did not hold before.
fn edited_values(
    g: &Graph,
    node: &SceneNode,
    before: Option<&SceneNode>,
    changed: &[String],
) -> R<Vec<DesignValue>> {
    let node_id = node.id.value().cloned().unwrap_or_default();
    let in_instance = g.find_instance_ancestor(&node_id).is_some();
    let own = |value: &DesignValue| -> R<bool> {
        if !in_instance {
            return Ok(true);
        }
        g.has_instance_override_at(&node_id, value.field)
    };
    let mut values = Vec::new();
    for value in design_values(node)? {
        if !changed.iter().any(|field| field == value.field) || !own(&value)? {
            continue;
        }
        values.push(value);
    }
    if let Some(before) = before {
        let held: Vec<String> = design_values(before)?.iter().map(provenance_key).collect();
        values.retain(|value| !held.contains(&provenance_key(value)));
    }
    Ok(values)
}

/// Whether a copied layer already had it, and only a warning for Pairdraw's own default for a new
/// layer, which the agent did not choose.
fn layer_value(value: DesignValue, copied: Option<&Vec<String>>) -> Option<DesignValue> {
    let key = provenance_key(&value);
    if copied.is_some_and(|keys| keys.contains(&key)) {
        return None;
    }
    let default = DEFAULT_KEYS.contains(&value_key(value.group, &value.value).as_str());
    Some(DesignValue {
        soft: value.soft || default,
        ..value
    })
}

/// The values an edit brought in, with whether a layer holds them.
struct Brought {
    node_id: JsString,
    node_name: JsString,
    values: Vec<DesignValue>,
    layer: bool,
}

fn brought_values(g: &Graph, edit: &GuardEdit<'_>) -> R<Vec<Brought>> {
    let mut out = Vec::new();
    let mut visit =
        |node: &SceneNode, before: Option<&SceneNode>, changed: Option<&[String]>| -> R<()> {
            let values = match changed {
                None => design_values(node)?,
                Some(changed) => edited_values(g, node, before, changed)?,
            };
            if !values.is_empty() {
                out.push(Brought {
                    node_id: node.id.value().cloned().unwrap_or_default(),
                    node_name: node.name.value().cloned().unwrap_or_default(),
                    values,
                    layer: true,
                });
            }
            if is_style_node(node) {
                let styles = system_values(style_values(node)?, "style");
                if !styles.is_empty() {
                    out.push(Brought {
                        node_id: node.id.value().cloned().unwrap_or_default(),
                        node_name: node.name.value().cloned().unwrap_or_default(),
                        values: styles,
                        layer: false,
                    });
                }
            }
            Ok(())
        };
    for node in &edit.created {
        visit(node, None, None)?;
    }
    for entry in &edit.updated {
        visit(entry.node, entry.before, Some(&entry.changed))?;
    }
    for id in &edit.variables {
        let Some(variable) = g.vars().variables().get(*id) else {
            continue;
        };
        let values = variable_values(g, variable)?;
        if values.is_empty() {
            continue;
        }
        out.push(Brought {
            node_id: (*id).clone(),
            node_name: variable.name.clone(),
            values: system_values(values, "variable"),
            layer: false,
        });
    }
    Ok(out)
}

/// The keys on the layers a copying call names, as they were before the edit; a merging call
/// vouches only for a value every named layer had in that field.
fn copied_keys(g: &Graph, edit: &GuardEdit<'_>, sources: &[JsString], merged: bool) -> Vec<String> {
    let created: Vec<JsString> = edit
        .created
        .iter()
        .filter_map(|n| n.id.value().cloned())
        .collect();
    let updated: Vec<(JsString, &SceneNode)> = edit
        .updated
        .iter()
        .filter_map(|e| Some((e.node.id.value().cloned()?, e.before?)))
        .collect();
    let snapshot = |id: &JsString| -> Option<SceneNode> {
        if created.contains(id) {
            return None;
        }
        if let Some(node) = edit.deleted.iter().find(|n| n.id.value() == Some(id)) {
            return Some((*node).clone());
        }
        let node = g.node(id)?.clone();
        match updated.iter().find(|(updated_id, _)| updated_id == id) {
            Some((_, before)) => Some((*before).clone()),
            None => Some(node),
        }
    };
    let subtree_keys = |id: &JsString| -> Vec<String> {
        let mut keys = Vec::new();
        let mut pending = vec![id.clone()];
        while let Some(current) = pending.pop() {
            let Some(node) = snapshot(&current) else {
                continue;
            };
            if let Ok(values) = design_values(&node) {
                keys.extend(values.iter().map(provenance_key));
            }
            pending.extend(
                node.child_ids
                    .value()
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .cloned(),
            );
        }
        keys
    };
    let source_keys: Vec<Vec<String>> = sources.iter().map(subtree_keys).collect();
    if !merged {
        let mut keys = Vec::new();
        for node in &edit.deleted {
            if let Ok(values) = design_values(node) {
                keys.extend(values.iter().map(provenance_key));
            }
        }
        for set in source_keys {
            keys.extend(set);
        }
        return keys;
    }
    let Some((first, rest)) = source_keys.split_first() else {
        return Vec::new();
    };
    rest.iter().fold(first.clone(), |keys, other| {
        keys.into_iter().filter(|key| other.contains(key)).collect()
    })
}

/// `checkDesignEdit(graph, edit, options)` (check.ts:312): the values the edit brought, judged
/// against the rules as they were before it; `None` when the document has no memory.
pub(crate) fn check_design_edit(
    g: &Graph,
    edit: &GuardEdit<'_>,
    rules: &Rules,
    options: &GuardOptions,
) -> R<Option<Findings>> {
    let pending = brought_values(g, edit)?;
    if pending.is_empty() {
        return Ok(Some(Findings::default()));
    }
    let copied = if options.copied_from.is_empty() {
        None
    } else {
        Some(copied_keys(g, edit, &options.copied_from, options.merged))
    };
    let mut findings = Findings::default();
    for brought in pending {
        for value in brought.values {
            let judged = if brought.layer {
                layer_value(value, copied.as_ref())
            } else if rules.0[value.group].from_system {
                Some(value)
            } else {
                None
            };
            let Some(judged) = judged else {
                continue;
            };
            let Some(violation) = judge(rules, judged) else {
                continue;
            };
            let entry = GuardViolation {
                node_id: brought.node_id.clone(),
                node_name: brought.node_name.clone(),
                violation,
            };
            if !entry.violation.warn && !options.warn_only {
                findings.refused.push(entry);
            } else {
                let GuardViolation {
                    node_id,
                    node_name,
                    violation,
                } = entry;
                findings.warnings.push(GuardViolation {
                    node_id,
                    node_name,
                    violation: Violation {
                        warn: true,
                        ..violation
                    },
                });
            }
        }
    }
    Ok(Some(findings))
}

/// `DESIGN_VALUE_NOUNS` (refusal.ts:11).
fn value_noun(group: usize) -> &'static str {
    match group {
        0 => "color",
        1 => "font",
        2 => "font size",
        3 => "spacing",
        _ => "corner radius",
    }
}

fn quote(value: &Value) -> String {
    match value {
        Value::Num(n) => match js_value::ops::to_js_string(&JsValue::Number(*n)) {
            Ok(units) => String::from_utf16_lossy(&units),
            Err(_) => n.to_string(),
        },
        Value::Text(t) => format!("\"{}\"", String::from_utf16_lossy(t)),
    }
}

fn describe_nearest(violation: &Violation) -> String {
    let Some(nearest) = &violation.nearest else {
        return String::new();
    };
    let value = match &nearest.value {
        Value::Num(n) => match js_value::ops::to_js_string(&JsValue::Number(*n)) {
            Ok(units) => String::from_utf16_lossy(&units),
            Err(_) => n.to_string(),
        },
        Value::Text(t) => String::from_utf16_lossy(t),
    };
    let named = match &nearest.name {
        Some(name) => format!("\"{}\" {value}", String::from_utf16_lossy(&name.0)),
        None => value,
    };
    let bind = match &nearest.variable_id {
        Some(id) => format!(
            " (bind variable {} to {})",
            String::from_utf16_lossy(&id.0),
            violation.path
        ),
        None => String::new(),
    };
    format!(" — nearest allowed: {named}{bind}")
}

/// `describeDesignViolation(violation, rules)` (refusal.ts:35).
pub(crate) fn describe_design_violation(entry: &GuardViolation, rules: &Rules) -> String {
    let violation = &entry.violation;
    let mut line = format!(
        "\"{}\" ({}) {} {} is not an allowed {}{}",
        String::from_utf16_lossy(&entry.node_name.0),
        String::from_utf16_lossy(&entry.node_id.0),
        violation.path,
        quote(&violation.value),
        value_noun(violation.group),
        describe_nearest(violation)
    );
    if violation.group == 1 {
        let fonts: Vec<String> = rules.0[1]
            .allowed
            .iter()
            .take(8)
            .filter_map(|allowed| match &allowed.value {
                Value::Text(t) => Some(String::from_utf16_lossy(t)),
                Value::Num(_) => None,
            })
            .collect();
        if !fonts.is_empty() {
            line.push_str(&format!(" — allowed: {}", fonts.join(", ")));
        }
    }
    line
}

fn describe_all(entries: &[GuardViolation], rules: &Rules) -> String {
    let mut lines: Vec<String> = entries
        .iter()
        .take(8)
        .map(|entry| describe_design_violation(entry, rules))
        .collect();
    if entries.len() > 8 {
        lines.push(format!("+{} more", entries.len() - 8));
    }
    lines.join("\n")
}

/// `DesignMemoryRefusalError`'s message (refusal.ts:60) and its `toResult` members.
pub(crate) fn refusal_message(entries: &[GuardViolation], rules: &Rules) -> String {
    format!(
        "Refused by the document's design memory; nothing was changed.\n{}\nUse only allowed values (get_design_memory lists them, check_design_values checks yours). To propose a new value, write it down with record_design_decision; the person adds it with Allow.",
        describe_all(entries, rules)
    )
}

/// `MEMORY_CHANGE_REFUSED` (refusal.ts:76).
#[allow(
    dead_code,
    reason = "the memory-change branch of the guard is wired when a tool can edit the memory"
)]
pub const MEMORY_CHANGE_REFUSED: &str = "Refused: agents cannot change, switch off or remove the document's design memory; nothing was changed. Write decisions down and pin examples with record_design_decision; the person changes what the memory allows.";

/// `describeDesignWarnings(violations, rules)` (refusal.ts:85).
pub(crate) fn warnings_message(entries: &[GuardViolation], rules: &Rules) -> String {
    format!(
        "The edit used values the document's design memory warns about; prefer allowed values.\n{}",
        describe_all(entries, rules)
    )
}
