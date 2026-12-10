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
pub(super) enum Value {
    Text(Vec<u16>),
    Num(f64),
}

/// `AllowedValue` (rules.ts:15).
#[derive(Clone, Debug)]
pub(super) struct Allowed {
    pub value: Value,
    pub name: Option<JsString>,
    pub variable_id: Option<JsString>,
}

/// `DesignGroupRules` (rules.ts:24), with its colours in OKLab (`pointsOf`).
#[derive(Debug)]
pub(super) struct GroupRules {
    pub enforce: String,
    from_system: bool,
    allowed: Vec<Allowed>,
    points: Vec<(usize, [f64; 3])>,
}

/// `DesignRules` (rules.ts:31): the groups in `GROUPS` order.
#[derive(Debug)]
pub(super) struct Rules(pub Vec<GroupRules>);

/// `DesignViolation` (check.ts:30) as lint lists it.
#[derive(Debug)]
pub(super) struct Violation {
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
pub(super) fn design_rules(g: &Graph, memory: &JsValue) -> R<Rules> {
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
        if *kind == "SOLID" {
            out.push(DesignValue {
                group: 0,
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
                path: format!("styleRuns/{index}/fontFamily"),
                value: Value::Text(family.0.clone()),
                from_system: run_styled || run_bound("fontFamily"),
                soft: false,
            });
        }
        if let Some(size) = style.font_size.value() {
            out.push(DesignValue {
                group: 2,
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
