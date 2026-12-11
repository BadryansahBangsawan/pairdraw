//! The `describe` tool (`tools/describe/`): a semantic reading of layers straight from the graph
//! (`figma.graph`): role, visual and layout summaries, and the design issues found on each layer.

use js_json::number_to_string;
use js_value::JsValue;
use js_value::ops::is_js_space;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use super::args;
use super::host::Host;
use crate::R;
use crate::e8::value::{self, V, obj, s, units};

type U = Vec<u16>;

/// A piece of a template literal.
pub(super) enum P<'a> {
    S(&'a str),
    U(&'a [u16]),
    F(f64),
}

pub(super) fn cat(parts: &[P<'_>]) -> U {
    let mut out = U::new();
    for part in parts {
        match part {
            P::S(text) => out.extend(text.encode_utf16()),
            P::U(text) => out.extend_from_slice(text),
            P::F(n) => out.extend(number_to_string(*n).encode_utf16()),
        }
    }
    out
}

/// `Math.round`.
pub(super) fn round(x: f64) -> f64 {
    if !x.is_finite() || x == x.trunc() {
        return x;
    }
    let floor = x.floor();
    let r = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if r == 0.0 && x < 0.0 { -0.0 } else { r }
}

const BUTTON_MAX_WIDTH: f64 = 200.0;
const BUTTON_MAX_HEIGHT: f64 = 50.0;
const BUTTON_MIN_HEIGHT: f64 = 28.0;
const BUTTON_MIN_RADIUS: f64 = 2.0;
const MIN_FILL_OPACITY: f64 = 0.15;
const MIN_STROKE_OPACITY: f64 = 0.2;
const LOW_CONTRAST_THRESHOLD: f64 = 15.0;
const ICON_MAX_SIZE: f64 = 48.0;
const UPPERCASE_MAX_SIZE: f64 = 13.0;
const RADIUS_TOLERANCE: f64 = 2.0;
const SPACING_GRID: f64 = 4.0;
const WCAG_AA_CONTRAST: f64 = 4.5;
const WCAG_AA_LARGE_TEXT_CONTRAST: f64 = 3.0;

#[derive(Clone)]
struct Paint {
    visible: bool,
    kind: String,
    color: [f64; 4],
    opacity: f64,
    weight: f64,
}

#[derive(Clone)]
struct N {
    id: JsString,
    name: U,
    kind: String,
    parent: Option<JsString>,
    children: Vec<JsString>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    fills: Vec<Paint>,
    strokes: Vec<Paint>,
    effects: Vec<(bool, String)>,
    corner_radius: f64,
    clips: bool,
    layout_mode: String,
    primary_align: String,
    counter_align: String,
    item_spacing: f64,
    pad: [f64; 4],
    primary_sizing: String,
    counter_sizing: String,
    wrap: String,
    counter_spacing: f64,
    visible: bool,
    opacity: f64,
    text: U,
    font_size: f64,
    font_weight: f64,
    font_family: U,
    text_auto_resize: String,
    max_lines: V,
    align_self: String,
    grow: f64,
    positioning: String,
    bound: Vec<(U, V)>,
    runs: Vec<(Option<f64>, Option<f64>)>,
}

fn num(v: &V, key: &str) -> f64 {
    match v.get(key) {
        V::Num(n) => n,
        _ => f64::NAN,
    }
}

fn st(v: &V, key: &str) -> String {
    match v.get(key) {
        V::Str(u) => String::from_utf16_lossy(&u),
        _ => String::new(),
    }
}

fn flag(v: &V, key: &str) -> bool {
    matches!(v.get(key), V::Bool(true))
}

fn paints(v: &V) -> Vec<Paint> {
    match v {
        V::Arr(items) => items
            .iter()
            .map(|p| {
                let c = p.get("color");
                Paint {
                    visible: flag(p, "visible"),
                    kind: st(p, "type"),
                    color: [num(&c, "r"), num(&c, "g"), num(&c, "b"), num(&c, "a")],
                    opacity: num(p, "opacity"),
                    weight: num(p, "weight"),
                }
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn opt_num(v: &V) -> Option<f64> {
    match v {
        V::Num(n) => Some(*n),
        _ => None,
    }
}

fn read(g: &Graph, id: &JsString) -> Option<N> {
    let node = g.node(id)?;
    let n = value::node_object(node);
    let ids = |key: &str| -> Vec<JsString> {
        match n.get(key) {
            V::Arr(items) => items.iter().filter_map(V::as_str).collect(),
            _ => Vec::new(),
        }
    };
    Some(N {
        id: id.clone(),
        name: match n.get("name") {
            V::Str(u) => u,
            _ => U::new(),
        },
        kind: st(&n, "type"),
        parent: n.get("parentId").as_str(),
        children: ids("childIds"),
        x: num(&n, "x"),
        y: num(&n, "y"),
        width: num(&n, "width"),
        height: num(&n, "height"),
        fills: paints(&n.get("fills")),
        strokes: paints(&n.get("strokes")),
        effects: match n.get("effects") {
            V::Arr(items) => items
                .iter()
                .map(|e| (flag(e, "visible"), st(e, "type")))
                .collect(),
            _ => Vec::new(),
        },
        corner_radius: num(&n, "cornerRadius"),
        clips: flag(&n, "clipsContent"),
        layout_mode: st(&n, "layoutMode"),
        primary_align: st(&n, "primaryAxisAlign"),
        counter_align: st(&n, "counterAxisAlign"),
        item_spacing: num(&n, "itemSpacing"),
        pad: [
            num(&n, "paddingTop"),
            num(&n, "paddingRight"),
            num(&n, "paddingBottom"),
            num(&n, "paddingLeft"),
        ],
        primary_sizing: st(&n, "primaryAxisSizing"),
        counter_sizing: st(&n, "counterAxisSizing"),
        wrap: st(&n, "layoutWrap"),
        counter_spacing: num(&n, "counterAxisSpacing"),
        visible: flag(&n, "visible"),
        opacity: num(&n, "opacity"),
        text: match n.get("text") {
            V::Str(u) => u,
            _ => U::new(),
        },
        font_size: num(&n, "fontSize"),
        font_weight: num(&n, "fontWeight"),
        font_family: match n.get("fontFamily") {
            V::Str(u) => u,
            _ => U::new(),
        },
        text_auto_resize: st(&n, "textAutoResize"),
        max_lines: n.get("maxLines"),
        align_self: st(&n, "layoutAlignSelf"),
        grow: num(&n, "layoutGrow"),
        positioning: st(&n, "layoutPositioning"),
        bound: match n.get("boundVariables") {
            V::Obj(fields) => fields,
            _ => Vec::new(),
        },
        runs: match n.get("styleRuns") {
            V::Arr(items) => items
                .iter()
                .map(|run| {
                    let style = run.get("style");
                    (
                        opt_num(&style.get("fontSize")),
                        opt_num(&style.get("fontWeight")),
                    )
                })
                .collect(),
            _ => Vec::new(),
        },
    })
}

fn color_json(c: &[f64; 4]) -> serde_json::Value {
    serde_json::json!({ "r": c[0], "g": c[1], "b": c[2], "a": c[3] })
}

fn hex(c: &[f64; 4]) -> R<String> {
    sg_color::color_to_hex(color_json(c))
}

fn is_container(n: &N) -> bool {
    matches!(n.kind.as_str(), "FRAME" | "COMPONENT" | "INSTANCE")
}

fn is_shape(n: &N) -> bool {
    matches!(
        n.kind.as_str(),
        "RECTANGLE" | "ELLIPSE" | "STAR" | "POLYGON" | "LINE"
    )
}

fn visible_fill(n: &N) -> bool {
    n.fills.iter().any(|f| f.visible)
}

fn visible_stroke(n: &N) -> bool {
    n.strokes.iter().any(|f| f.visible)
}

fn solid_visible(n: &N) -> Option<&Paint> {
    n.fills.iter().find(|f| f.visible && f.kind == "SOLID")
}

fn lower(text: &[u16]) -> U {
    text.iter()
        .map(|u| if (65..=90).contains(u) { u + 32 } else { *u })
        .collect()
}

fn contains(hay: &[u16], needle: &str) -> bool {
    find_from(hay, needle, 0).is_some()
}

fn find_from(hay: &[u16], needle: &str, from: usize) -> Option<usize> {
    let n: Vec<u16> = needle.encode_utf16().collect();
    if n.len() > hay.len() {
        return None;
    }
    (from..=hay.len() - n.len()).find(|i| hay[*i..*i + n.len()] == n[..])
}

fn is_line_terminator(u: u16) -> bool {
    matches!(u, 10 | 13 | 0x2028 | 0x2029)
}

/// `/<a>.*<b>/i` on a lower-cased haystack.
fn a_then_b(hay: &[u16], a: &str, b: &str) -> bool {
    let alen = a.encode_utf16().count();
    let mut from = 0;
    while let Some(i) = find_from(hay, a, from) {
        if let Some(j) = find_from(hay, b, i + alen)
            && !hay[i + alen..j].iter().any(|u| is_line_terminator(*u))
        {
            return true;
        }
        from = i + 1;
    }
    false
}

// ---- roles.ts ----

#[derive(Clone, Copy)]
enum T {
    L(&'static str),
    /// `[-_]`
    Sep,
    /// `[-_]?`
    SepOpt,
    /// `[-_\s]`
    SepSpace,
    /// `(bar|igation)?`
    NavTail,
}

struct Pat {
    start: bool,
    end: bool,
    toks: &'static [T],
}

fn is_sep(u: u16) -> bool {
    u == 45 || u == 95
}

fn is_sep_space(u: u16) -> bool {
    is_sep(u) || char::from_u32(u32::from(u)).is_some_and(is_js_space)
}

fn match_at(toks: &[T], s: &[u16], pos: usize, end: bool) -> bool {
    let Some((first, rest)) = toks.split_first() else {
        return !end || pos == s.len();
    };
    match first {
        T::L(text) => {
            let n: Vec<u16> = text.encode_utf16().collect();
            s.len() >= pos + n.len()
                && s[pos..pos + n.len()] == n[..]
                && match_at(rest, s, pos + n.len(), end)
        }
        T::Sep => pos < s.len() && is_sep(s[pos]) && match_at(rest, s, pos + 1, end),
        T::SepSpace => pos < s.len() && is_sep_space(s[pos]) && match_at(rest, s, pos + 1, end),
        T::SepOpt => {
            (pos < s.len() && is_sep(s[pos]) && match_at(rest, s, pos + 1, end))
                || match_at(rest, s, pos, end)
        }
        T::NavTail => {
            ["bar", "igation"].iter().any(|alt| {
                let n: Vec<u16> = alt.encode_utf16().collect();
                s.len() >= pos + n.len()
                    && s[pos..pos + n.len()] == n[..]
                    && match_at(rest, s, pos + n.len(), end)
            }) || match_at(rest, s, pos, end)
        }
    }
}

fn pat_test(p: &Pat, s: &[u16]) -> bool {
    if p.start {
        match_at(p.toks, s, 0, p.end)
    } else {
        (0..=s.len()).any(|i| match_at(p.toks, s, i, p.end))
    }
}

macro_rules! pat {
    ($start:expr, $end:expr, [$($t:expr),*]) => {
        Pat { start: $start, end: $end, toks: &[$($t),*] }
    };
}

fn name_patterns() -> Vec<(Pat, &'static str)> {
    use T::{L, NavTail, Sep, SepOpt, SepSpace};
    vec![
        (pat!(true, true, [L("icon")]), "icon"),
        (pat!(true, false, [L("icon"), Sep]), "icon"),
        (pat!(true, true, [L("button")]), "button"),
        (pat!(true, false, [L("btn"), SepSpace]), "button"),
        (pat!(false, true, [SepSpace, L("btn")]), "button"),
        (pat!(true, true, [L("cta")]), "button"),
        (pat!(true, true, [L("icon"), SepOpt, L("button")]), "button"),
        (pat!(true, true, [L("link")]), "link"),
        (pat!(true, true, [L("text"), SepOpt, L("link")]), "link"),
        (pat!(true, true, [L("input")]), "textbox"),
        (pat!(true, true, [L("text"), SepOpt, L("field")]), "textbox"),
        (pat!(true, true, [L("search")]), "searchbox"),
        (pat!(true, true, [L("checkbox")]), "checkbox"),
        (pat!(true, true, [L("toggle")]), "switch"),
        (pat!(true, true, [L("switch")]), "switch"),
        (pat!(true, true, [L("radio")]), "radio"),
        (pat!(true, true, [L("select")]), "combobox"),
        (pat!(true, true, [L("dropdown")]), "combobox"),
        (pat!(true, true, [L("slider")]), "slider"),
        (pat!(true, true, [L("tab")]), "tab"),
        (pat!(true, true, [L("tabs")]), "tablist"),
        (pat!(true, true, [L("nav"), NavTail]), "navigation"),
        (pat!(true, true, [L("header")]), "banner"),
        (pat!(true, true, [L("footer")]), "contentinfo"),
        (pat!(true, true, [L("sidebar")]), "complementary"),
        (pat!(true, true, [L("modal")]), "dialog"),
        (pat!(true, true, [L("dialog")]), "dialog"),
        (pat!(true, true, [L("tooltip")]), "tooltip"),
        (pat!(true, true, [L("card")]), "article"),
        (pat!(true, true, [L("avatar")]), "img"),
        (pat!(true, true, [L("badge")]), "status"),
        (pat!(true, true, [L("toast")]), "alert"),
        (pat!(true, true, [L("alert")]), "alert"),
        (pat!(true, true, [L("list")]), "list"),
        (pat!(true, true, [L("menu")]), "menu"),
        (pat!(true, false, [L("breadcrumb")]), "navigation"),
        (pat!(true, true, [L("progress")]), "progressbar"),
        (pat!(true, true, [L("spinner")]), "progressbar"),
        (pat!(true, true, [L("divider")]), "separator"),
        (pat!(true, true, [L("separator")]), "separator"),
    ]
}

fn trim(text: &[u16]) -> U {
    let space = |u: &u16| char::from_u32(u32::from(*u)).is_some_and(is_js_space);
    let start = text.iter().position(|u| !space(u)).unwrap_or(text.len());
    let end = text
        .iter()
        .rposition(|u| !space(u))
        .map_or(start, |i| i + 1);
    text[start..end].to_vec()
}

fn role_from_name(name: &[u16]) -> Option<&'static str> {
    let cut = name
        .iter()
        .position(|u| matches!(*u, 47 | 44 | 61))
        .unwrap_or(name.len());
    let base = lower(&trim(&name[..cut]));
    let whole = lower(name);
    name_patterns()
        .into_iter()
        .find(|(p, _)| pat_test(p, &base) || pat_test(p, &whole))
        .map(|(_, role)| role)
}

fn looks_like_button(n: &N) -> bool {
    if !is_container(n) {
        return false;
    }
    if n.width > BUTTON_MAX_WIDTH || n.height > BUTTON_MAX_HEIGHT || n.height < BUTTON_MIN_HEIGHT {
        return false;
    }
    if n.fills.is_empty() && n.strokes.is_empty() {
        return false;
    }
    if n.corner_radius < BUTTON_MIN_RADIUS {
        return false;
    }
    !n.children.is_empty()
}

fn looks_like_separator(n: &N) -> bool {
    if n.width <= 2.0 && n.height > 10.0 {
        return true;
    }
    if n.height <= 2.0 && n.width > 10.0 {
        return true;
    }
    let ratio = n.width.max(n.height) / 1.0_f64.max(n.width.min(n.height));
    ratio > 10.0 && n.width.min(n.height) <= 4.0
}

fn detect_role(n: &N) -> U {
    if let Some(role) = role_from_name(&n.name) {
        return units(role);
    }
    if n.kind == "TEXT" {
        let level = if n.font_size >= 32.0 {
            Some(1)
        } else if n.font_size >= 24.0 {
            Some(2)
        } else if n.font_size >= 20.0 {
            Some(3)
        } else if n.font_size >= 18.0 {
            Some(4)
        } else {
            None
        };
        return level.map_or_else(|| units("StaticText"), |l| units(&format!("heading({l})")));
    }
    if looks_like_separator(n) {
        return units("separator");
    }
    if looks_like_button(n) {
        return units("button");
    }
    units("generic")
}

// ---- summaries.ts ----

fn bound_fill_suffix(g: &Graph, n: &N, index: usize) -> U {
    let key = units(&format!("fills/{index}/color"));
    let Some((_, id)) = n.bound.iter().find(|(k, _)| *k == key) else {
        return U::new();
    };
    if !id.truthy() {
        return U::new();
    }
    if let V::Str(id) = id
        && let Some(variable) = g.vars().variables().get(&JsString(id.clone()))
    {
        return cat(&[P::S(" (bound: "), P::U(&variable.name.0), P::S(")")]);
    }
    units(" (bound: variable)")
}

fn solid_index(n: &N) -> Option<usize> {
    n.fills.iter().position(|f| f.kind == "SOLID" && f.visible)
}

fn stroke_summary(n: &N) -> R<Option<String>> {
    let Some(stroke) = n.strokes.iter().find(|s| s.visible) else {
        return Ok(None);
    };
    let weight = round(stroke.weight * 100.0) / 100.0;
    Ok(Some(format!(
        "{} {}px stroke",
        hex(&stroke.color)?,
        number_to_string(weight)
    )))
}

fn describe_visual(g: &Graph, n: &N) -> R<U> {
    let mut parts: Vec<U> = Vec::new();
    if let Some(i) = solid_index(n) {
        let h = hex(&n.fills[i].color)?;
        parts.push(cat(&[
            P::S(&h),
            P::U(&bound_fill_suffix(g, n, i)),
            P::S(" fill"),
        ]));
    }
    if let Some(stroke) = stroke_summary(n)? {
        parts.push(units(&stroke));
    }
    if n.corner_radius > 0.0 {
        parts.push(units("rounded"));
    }
    if n.clips {
        parts.push(units("clipped"));
    }
    for (visible, kind) in &n.effects {
        if !visible {
            continue;
        }
        parts.push(units(match kind.as_str() {
            "DROP_SHADOW" => "drop shadow",
            "INNER_SHADOW" => "inner shadow",
            "LAYER_BLUR" | "FOREGROUND_BLUR" => "blurred",
            _ => "backdrop blur",
        }));
    }
    if parts.is_empty() {
        return Ok(units("no visual styles"));
    }
    Ok(join(&parts, ", "))
}

fn join(parts: &[U], sep: &str) -> U {
    let mut out = U::new();
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            out.extend(sep.encode_utf16());
        }
        out.extend_from_slice(part);
    }
    out
}

fn describe_layout(n: &N) -> Option<U> {
    if n.layout_mode == "NONE" {
        return None;
    }
    let direction = if n.layout_mode == "HORIZONTAL" {
        "horizontal"
    } else {
        "vertical"
    };
    let mut parts = vec![units(direction)];
    if n.primary_align != "MIN" {
        let label = match n.primary_align.as_str() {
            "MIN" => "start",
            "CENTER" => "center",
            "MAX" => "end",
            "SPACE_BETWEEN" => "between",
            "SPACE_AROUND" => "around",
            other => other,
        };
        parts.push(units(&format!("justify={label}")));
    }
    if n.counter_align != "MIN" {
        let label = match n.counter_align.as_str() {
            "MIN" => "start",
            "CENTER" => "center",
            "MAX" => "end",
            "STRETCH" => "stretch",
            "BASELINE" => "baseline",
            other => other,
        };
        parts.push(units(&format!("items={label}")));
    }
    if n.item_spacing > 0.0 {
        parts.push(units(&format!(
            "{}px gap",
            number_to_string(n.item_spacing)
        )));
    }
    let first = n.pad[0];
    let all_same = n.pad.iter().all(|v| *v == first);
    if all_same && first > 0.0 {
        parts.push(units(&format!("{}px padding", number_to_string(first))));
    } else if n.pad.iter().any(|v| *v > 0.0) {
        let list: Vec<String> = n.pad.iter().map(|v| number_to_string(*v)).collect();
        parts.push(units(&format!("padding {}", list.join("/"))));
    }
    if n.primary_sizing != "FIXED" {
        parts.push(units(&format!("{} main", n.primary_sizing.to_lowercase())));
    }
    if n.counter_sizing != "FIXED" {
        parts.push(units(&format!("{} cross", n.counter_sizing.to_lowercase())));
    }
    if n.wrap == "WRAP" {
        parts.push(units("wrap"));
    }
    Some(join(&parts, ", "))
}

fn size_text(n: &N) -> U {
    cat(&[P::F(n.width), P::S("\u{d7}"), P::F(n.height)])
}

fn summarize_container(g: &Graph, n: &N) -> R<U> {
    let mut parts = vec![size_text(n)];
    if let Some(i) = solid_index(n) {
        let h = hex(&n.fills[i].color)?;
        parts.push(cat(&[P::S(&h), P::U(&bound_fill_suffix(g, n, i))]));
    }
    if let Some(stroke) = stroke_summary(n)? {
        parts.push(units(&stroke));
    }
    if n.corner_radius > 0.0 {
        parts.push(units("rounded"));
    }
    if let Some(layout) = describe_layout(n) {
        parts.push(layout);
    }
    Ok(join(&parts, ", "))
}

fn summarize_text(g: &Graph, n: &N) -> R<U> {
    let text = &n.text[..n.text.len().min(60)];
    let mut summary = cat(&[
        P::S("\""),
        P::U(text),
        P::S("\" "),
        P::F(n.font_size),
        P::S("px "),
        P::U(&n.font_family),
    ]);
    if n.font_weight >= 700.0 {
        summary.extend(" bold".encode_utf16());
    } else if n.font_weight >= 500.0 {
        summary.extend(" medium".encode_utf16());
    }
    if let Some(i) = solid_index(n) {
        let h = hex(&n.fills[i].color)?;
        summary.extend(cat(&[
            P::S(", "),
            P::S(&h),
            P::U(&bound_fill_suffix(g, n, i)),
        ]));
    }
    if n.text_auto_resize == "HEIGHT" {
        summary.extend(", wraps".encode_utf16());
    } else if n.text_auto_resize == "NONE" {
        summary.extend(", fixed-size".encode_utf16());
    }
    if let V::Num(lines) = &n.max_lines
        && *lines > 0.0
    {
        summary.extend(cat(&[P::S(", max "), P::F(*lines), P::S(" lines")]));
    }
    Ok(summary)
}

// ---- issues.ts, layout-issues.ts ----

struct Issue {
    message: U,
    suggestion: Option<U>,
}

type Issues = Vec<Issue>;

fn issue(issues: &mut Issues, message: U, suggestion: Option<U>) {
    issues.push(Issue {
        message,
        suggestion,
    });
}

fn sug(text: &str) -> Option<U> {
    Some(units(text))
}

fn find_ancestor_background(g: &Graph, n: &N) -> Option<[f64; 4]> {
    let mut current = n.parent.as_ref().and_then(|p| read(g, p));
    while let Some(c) = current {
        if let Some(f) = c
            .fills
            .iter()
            .find(|f| f.visible && f.kind == "SOLID" && f.opacity > 0.5)
        {
            return Some(f.color);
        }
        current = c.parent.as_ref().and_then(|p| read(g, p));
    }
    None
}

fn child_nodes(g: &Graph, n: &N) -> Vec<N> {
    n.children.iter().filter_map(|id| read(g, id)).collect()
}

fn visible_children(g: &Graph, n: &N) -> Vec<N> {
    child_nodes(g, n)
        .into_iter()
        .filter(|c| c.visible)
        .collect()
}

fn flow_children(g: &Graph, n: &N) -> Vec<N> {
    visible_children(g, n)
        .into_iter()
        .filter(|c| c.positioning != "ABSOLUTE")
        .collect()
}

fn has_image_fill(c: &N) -> bool {
    c.visible && c.fills.iter().any(|f| f.visible && f.kind == "IMAGE")
}

fn check_empty_icon(g: &Graph, n: &N, issues: &mut Issues) {
    if !is_container(n) {
        return;
    }
    if n.width > ICON_MAX_SIZE || n.height > ICON_MAX_SIZE || n.children.is_empty() {
        return;
    }
    if visible_fill(n) || visible_stroke(n) {
        return;
    }
    let has_visible_child = child_nodes(g, n)
        .iter()
        .any(|c| c.visible && (visible_fill(c) || visible_stroke(c) || c.kind == "TEXT"));
    if !has_visible_child {
        issue(
            issues,
            cat(&[
                P::S("Icon-sized frame \""),
                P::U(&n.name),
                P::S("\" ("),
                P::U(&size_text(n)),
                P::S(") has no visible content"),
            ]),
            sug("Add bg=\"#hex\" or stroke=\"#hex\""),
        );
    }
}

fn detect_structural(g: &Graph, n: &N, grid: f64, issues: &mut Issues) -> R<()> {
    if n.x % 1.0 != 0.0 || n.y % 1.0 != 0.0 {
        issue(
            issues,
            cat(&[
                P::S("Subpixel position ("),
                P::F(n.x),
                P::S(", "),
                P::F(n.y),
                P::S(")"),
            ]),
            Some(cat(&[
                P::S("("),
                P::F(round(n.x)),
                P::S(", "),
                P::F(round(n.y)),
                P::S(")"),
            ])),
        );
    }
    if is_container(n) && n.fills.is_empty() && n.children.is_empty() {
        issue(issues, units("Empty frame with no fill"), None);
    }
    if is_shape(n) && !visible_fill(n) && !visible_stroke(n) {
        issue(
            issues,
            cat(&[
                P::S(&n.kind),
                P::S(" \""),
                P::U(&n.name),
                P::S("\" has no fill and no stroke \u{2014} invisible"),
            ]),
            sug("Add bg=\"#hex\" or stroke=\"#hex\""),
        );
    }
    check_empty_icon(g, n, issues);
    if looks_like_button(n) && n.width < 44.0 {
        issue(
            issues,
            cat(&[
                P::S("Touch target too small ("),
                P::U(&size_text(n)),
                P::S(")"),
            ]),
            sug("Min 44\u{d7}44"),
        );
    }
    if n.item_spacing > 0.0 && n.item_spacing % grid != 0.0 {
        let nearest = round(n.item_spacing / grid) * grid;
        issue(
            issues,
            cat(&[
                P::S("Gap "),
                P::F(n.item_spacing),
                P::S(" not on "),
                P::F(grid),
                P::S("px grid"),
            ]),
            Some(cat(&[P::F(nearest)])),
        );
    }
    check_stroke_mismatch(n, issues);
    check_rounded_without_clip(g, n, issues);
    check_excessive_nesting(g, n, issues);
    check_same_fill_as_parent(g, n, issues)?;
    check_image_placeholder(g, n, issues);
    Ok(())
}

fn check_stroke_mismatch(n: &N, issues: &mut Issues) {
    let has_color = visible_stroke(n);
    let has_weight = n.strokes.iter().any(|s| s.weight > 0.0);
    if has_color && !has_weight {
        issue(
            issues,
            cat(&[
                P::S("\""),
                P::U(&n.name),
                P::S("\" has stroke color but zero weight"),
            ]),
            sug("Set strokeWidth={1} or remove stroke"),
        );
    }
    if !has_color && has_weight && !n.strokes.is_empty() {
        issue(
            issues,
            cat(&[
                P::S("\""),
                P::U(&n.name),
                P::S("\" has stroke weight but no visible stroke"),
            ]),
            sug("Add stroke=\"#hex\" or remove strokeWidth"),
        );
    }
}

fn check_rounded_without_clip(g: &Graph, n: &N, issues: &mut Issues) {
    if !is_container(n) {
        return;
    }
    if n.corner_radius <= 0.0 || n.clips {
        return;
    }
    let min_dim = n.width.min(n.height);
    if n.corner_radius < min_dim / 2.0 - 1.0 {
        return;
    }
    if child_nodes(g, n).iter().any(has_image_fill) {
        issue(
            issues,
            cat(&[
                P::S("\""),
                P::U(&n.name),
                P::S(
                    "\" is circular/pill but not clipping \u{2014} image children will overflow rounded corners",
                ),
            ]),
            sug("Add overflow=\"hidden\""),
        );
    }
}

fn check_excessive_nesting(g: &Graph, n: &N, issues: &mut Issues) {
    if !is_container(n) {
        return;
    }
    let mut depth = 0.0;
    let mut current = n.clone();
    while is_container(&current) && current.children.len() == 1 {
        let Some(child) = read(g, &current.children[0]) else {
            break;
        };
        if !is_container(&child) {
            break;
        }
        if visible_fill(&current) || current.corner_radius > 0.0 {
            break;
        }
        depth += 1.0;
        current = child;
    }
    if depth >= 3.0 {
        issue(
            issues,
            cat(&[
                P::F(depth),
                P::S(" levels of single-child wrapper frames starting at \""),
                P::U(&n.name),
                P::S("\""),
            ]),
            sug("Flatten \u{2014} apply styles directly to the inner content"),
        );
    }
}

fn check_same_fill_as_parent(g: &Graph, n: &N, issues: &mut Issues) -> R<()> {
    if n.kind == "TEXT" {
        return Ok(());
    }
    let Some(parent_id) = &n.parent else {
        return Ok(());
    };
    let Some(node_fill) = solid_visible(n) else {
        return Ok(());
    };
    let Some(parent) = read(g, parent_id) else {
        return Ok(());
    };
    let Some(parent_fill) = solid_visible(&parent) else {
        return Ok(());
    };
    let distance =
        sg_color::color_distance(color_json(&node_fill.color), color_json(&parent_fill.color))?;
    if distance < 3.0 {
        issue(
            issues,
            cat(&[
                P::S("\""),
                P::U(&n.name),
                P::S("\" fill "),
                P::S(&hex(&node_fill.color)?),
                P::S(" matches parent \""),
                P::U(&parent.name),
                P::S("\" \u{2014} invisible border"),
            ]),
            sug("Use a different fill color or remove fill"),
        );
    }
    Ok(())
}

fn check_image_placeholder(g: &Graph, n: &N, issues: &mut Issues) {
    if !is_container(n) || !n.clips {
        return;
    }
    let name = lower(&n.name);
    if ![
        "poster", "avatar", "image", "thumb", "photo", "cover", "banner",
    ]
    .iter()
    .any(|w| contains(&name, w))
    {
        return;
    }
    if n.fills.iter().any(|f| f.visible && f.kind == "IMAGE") {
        return;
    }
    let child_has_image = child_nodes(g, n).iter().any(has_image_fill);
    if !child_has_image && !visible_fill(n) {
        issue(
            issues,
            cat(&[
                P::S("\""),
                P::U(&n.name),
                P::S("\" looks like an image container but has no image or placeholder fill"),
            ]),
            sug("Add bg=\"#hex\" as placeholder color"),
        );
    }
}

fn check_nested_text(g: &Graph, n: &N, issues: &mut Issues) {
    if n.kind != "TEXT" {
        return;
    }
    for child in child_nodes(g, n) {
        if child.kind == "TEXT" {
            issue(
                issues,
                cat(&[
                    P::S("Nested Text \""),
                    P::U(&child.text[..child.text.len().min(20)]),
                    P::S("\" inside \""),
                    P::U(&n.text[..n.text.len().min(20)]),
                    P::S("\" \u{2014} causes overflow"),
                ]),
                sug("Split into separate <Text> elements in a flex=\"row\" wrapper"),
            );
        }
    }
}

fn check_zero_padding(g: &Graph, n: &N, issues: &mut Issues) {
    if !is_container(n) || n.layout_mode == "NONE" || n.children.len() < 3 {
        return;
    }
    let all = n.pad[0] + n.pad[1] + n.pad[2] + n.pad[3];
    if all > 0.0 {
        return;
    }
    let has_text = child_nodes(g, n)
        .iter()
        .any(|c| c.kind == "TEXT" && c.visible);
    if has_text && visible_fill(n) {
        issue(
            issues,
            cat(&[
                P::S("\""),
                P::U(&n.name),
                P::S("\" has text content with fill but no padding"),
            ]),
            sug("Add p={16} or px={16} py={12}"),
        );
    }
}

fn check_button_padding(n: &N, issues: &mut Issues) {
    if !looks_like_button(n) || n.layout_mode == "NONE" {
        return;
    }
    let h = n.pad[3] + n.pad[1];
    if h == 0.0 && !n.children.is_empty() {
        issue(
            issues,
            cat(&[
                P::S("Button \""),
                P::U(&n.name),
                P::S("\" has no horizontal padding"),
            ]),
            sug("Add px={16} or px={12}"),
        );
    }
}

fn check_flex_alignment(g: &Graph, n: &N, issues: &mut Issues) {
    if !is_container(n) || n.layout_mode == "NONE" || n.children.is_empty() {
        return;
    }
    let is_row = n.layout_mode == "HORIZONTAL";
    if is_row && n.counter_align == "MIN" && n.height > 60.0 {
        let pad = n.pad[0] + n.pad[2];
        let content = n.height - pad;
        if content > 50.0 && n.children.len() <= 5 {
            let mut max_h = 0.0_f64;
            for id in &n.children {
                if let Some(c) = read(g, id)
                    && c.visible
                {
                    max_h = if max_h > c.height || c.height.is_nan() {
                        max_h
                    } else {
                        c.height
                    };
                }
            }
            if max_h > 0.0 && max_h < content * 0.6 {
                issue(
                    issues,
                    cat(&[
                        P::S("\""),
                        P::U(&n.name),
                        P::S("\" row children top-aligned with large empty space below"),
                    ]),
                    sug("Add items=\"center\" to vertically center content"),
                );
            }
        }
    }
}

fn percent(x: f64) -> f64 {
    round(x * 100.0)
}

fn detect_visibility(g: &Graph, n: &N, issues: &mut Issues) -> R<()> {
    for fill in &n.fills {
        if !fill.visible || fill.kind != "SOLID" {
            continue;
        }
        if fill.opacity < MIN_FILL_OPACITY {
            issue(
                issues,
                cat(&[
                    P::S("Near-invisible fill "),
                    P::S(&hex(&fill.color)?),
                    P::S(" at "),
                    P::F(percent(fill.opacity)),
                    P::S("%"),
                ]),
                Some(cat(&[
                    P::S("Increase to \u{2265}"),
                    P::F(percent(MIN_FILL_OPACITY)),
                    P::S("%"),
                ])),
            );
        }
    }
    for stroke in &n.strokes {
        if !stroke.visible || stroke.opacity >= MIN_STROKE_OPACITY {
            continue;
        }
        issue(
            issues,
            cat(&[
                P::S("Near-invisible stroke at "),
                P::F(percent(stroke.opacity)),
                P::S("%"),
            ]),
            Some(cat(&[
                P::S("Increase to \u{2265}"),
                P::F(percent(MIN_STROKE_OPACITY)),
                P::S("%"),
            ])),
        );
    }
    if n.kind != "TEXT" || n.parent.is_none() {
        return Ok(());
    }
    let Some(text_fill) = solid_visible(n) else {
        return Ok(());
    };
    let Some(bg) = find_ancestor_background(g, n) else {
        return Ok(());
    };
    let dist = sg_color::color_distance(color_json(&text_fill.color), color_json(&bg))?;
    if dist < LOW_CONTRAST_THRESHOLD {
        issue(
            issues,
            cat(&[
                P::S("Low contrast: text "),
                P::S(&hex(&text_fill.color)?),
                P::S(" on "),
                P::S(&hex(&bg)?),
                P::S(" (distance "),
                P::F(round(dist)),
                P::S(")"),
            ]),
            sug("Increase color difference"),
        );
    }
    Ok(())
}

fn detect_radius(g: &Graph, n: &N, issues: &mut Issues) {
    if n.corner_radius <= 0.0 || n.layout_mode == "NONE" {
        return;
    }
    let min_pad = n.pad.iter().copied().fold(f64::INFINITY, f64::min);
    if min_pad <= 0.0 {
        return;
    }
    let expected = 0.0_f64.max(n.corner_radius - min_pad);
    for child in child_nodes(g, n) {
        if !child.visible || child.corner_radius <= 0.0 || child.positioning == "ABSOLUTE" {
            continue;
        }
        if child.corner_radius > n.corner_radius + RADIUS_TOLERANCE {
            issue(
                issues,
                cat(&[
                    P::S("\""),
                    P::U(&child.name),
                    P::S("\" radius "),
                    P::F(child.corner_radius),
                    P::S(" > parent "),
                    P::F(n.corner_radius),
                ]),
                Some(cat(&[P::S("Use rounded={"), P::F(expected), P::S("}")])),
            );
        } else if child.corner_radius > expected + RADIUS_TOLERANCE && expected < n.corner_radius {
            issue(
                issues,
                cat(&[
                    P::S("\""),
                    P::U(&child.name),
                    P::S("\" radius "),
                    P::F(child.corner_radius),
                    P::S(" should be "),
                    P::F(expected),
                    P::S(" (parent "),
                    P::F(n.corner_radius),
                    P::S(" \u{2212} padding "),
                    P::F(min_pad),
                    P::S(")"),
                ]),
                Some(cat(&[P::S("Use rounded={"), P::F(expected), P::S("}")])),
            );
        }
    }
}

/// `String.prototype.toUpperCase` on UTF-16 units; a lone surrogate stays.
fn upper(text: &[u16]) -> U {
    let mut out = U::new();
    for unit in char::decode_utf16(text.iter().copied()) {
        match unit {
            Ok(c) => {
                let mut buf = [0u16; 2];
                for u in c.to_uppercase() {
                    out.extend_from_slice(u.encode_utf16(&mut buf));
                }
            }
            Err(e) => out.push(e.unpaired_surrogate()),
        }
    }
    out
}

fn detect_typography(g: &Graph, n: &N, issues: &mut Issues) {
    for child in child_nodes(g, n) {
        if child.kind != "TEXT" || !child.visible {
            continue;
        }
        let text = &child.text;
        let letter = text
            .iter()
            .any(|u| (65..=90).contains(u) || (0x410..=0x42f).contains(u) || *u == 0x401);
        if upper(text) == *text && text.len() > 1 && letter && child.font_size > UPPERCASE_MAX_SIZE
        {
            issue(
                issues,
                cat(&[
                    P::S("\""),
                    P::U(&text[..text.len().min(30)]),
                    P::S("\" is uppercase at "),
                    P::F(child.font_size),
                    P::S("px \u{2014} only for small labels \u{2264}"),
                    P::F(UPPERCASE_MAX_SIZE),
                    P::S("px"),
                ]),
                sug("Reduce size or use mixed case"),
            );
        }
    }
}

/// `new Set(values).size` for numbers (`SameValueZero`).
fn distinct(values: &[f64]) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for v in values {
        if !out.iter().any(|o| o == v || (o.is_nan() && v.is_nan())) {
            out.push(*v);
        }
    }
    out
}

fn join_nums(values: &[f64]) -> String {
    values
        .iter()
        .map(|v| number_to_string(*v))
        .collect::<Vec<_>>()
        .join(", ")
}

fn detect_spacing(g: &Graph, n: &N, issues: &mut Issues) {
    if n.layout_mode == "NONE" {
        return;
    }
    let children = flow_children(g, n);
    let min_pad = n.pad.iter().copied().fold(f64::INFINITY, f64::min);
    if n.item_spacing > 0.0 && min_pad > 0.0 && n.item_spacing > min_pad * 2.0 {
        issue(
            issues,
            cat(&[
                P::S("Gap "),
                P::F(n.item_spacing),
                P::S(" >> padding "),
                P::F(min_pad),
                P::S(" in \""),
                P::U(&n.name),
                P::S("\""),
            ]),
            sug("Gap should usually be \u{2264} padding"),
        );
    }
    let values = [n.item_spacing, n.pad[0], n.pad[1], n.pad[2], n.pad[3]];
    for v in values.iter().filter(|v| **v > 0.0) {
        if v % SPACING_GRID != 0.0 {
            issue(
                issues,
                cat(&[
                    P::S("Spacing "),
                    P::F(*v),
                    P::S(" in \""),
                    P::U(&n.name),
                    P::S("\" off "),
                    P::F(SPACING_GRID),
                    P::S("px grid"),
                ]),
                Some(cat(&[
                    P::S("Use "),
                    P::F(round(v / SPACING_GRID) * SPACING_GRID),
                ])),
            );
            break;
        }
    }
    let flex: Vec<&N> = children
        .iter()
        .filter(|c| c.layout_mode != "NONE")
        .collect();
    if flex.len() >= 3 {
        let paddings: Vec<f64> = flex
            .iter()
            .map(|c| c.pad[0] + c.pad[1] + c.pad[2] + c.pad[3])
            .collect();
        let gaps: Vec<f64> = flex.iter().map(|c| c.item_spacing).collect();
        if distinct(&paddings).len() > 2 {
            issue(
                issues,
                cat(&[
                    P::S("Inconsistent padding across siblings in \""),
                    P::U(&n.name),
                    P::S("\" ("),
                    P::S(&join_nums(&distinct(&paddings))),
                    P::S(")"),
                ]),
                sug("Use same padding for similar containers"),
            );
        }
        let positive: Vec<f64> = gaps.into_iter().filter(|g| *g > 0.0).collect();
        let unique = distinct(&positive);
        if unique.len() > 2 {
            issue(
                issues,
                cat(&[
                    P::S("Inconsistent gaps across siblings in \""),
                    P::U(&n.name),
                    P::S("\" ("),
                    P::S(&join_nums(&unique)),
                    P::S(")"),
                ]),
                sug("Use same gap for similar containers"),
            );
        }
    }
}

// layout-issues.ts

struct Ctx<'a> {
    g: &'a Graph,
    n: &'a N,
    is_row: bool,
    children: Vec<N>,
}

fn dim(n: &N, is_row: bool) -> f64 {
    if is_row { n.width } else { n.height }
}

fn is_effectively_filling(g: &Graph, n: &N, is_row: bool) -> bool {
    let Some(parent) = n.parent.as_ref().and_then(|p| read(g, p)) else {
        return false;
    };
    let parent_dim = dim(&parent, is_row);
    let node_dim = dim(n, is_row);
    parent_dim > 0.0 && (node_dim - parent_dim).abs() < 2.0
}

fn will_get_concrete_size(g: &Graph, n: &N, is_row: bool) -> bool {
    n.grow > 0.0 || n.align_self == "STRETCH" || is_effectively_filling(g, n, is_row)
}

fn is_large_size(size: f64, weight: f64) -> bool {
    size >= 24.0 || (size >= 56.0 / 3.0 && weight >= 700.0)
}

fn is_large_text(n: &N) -> bool {
    if !is_large_size(n.font_size, n.font_weight) {
        return false;
    }
    n.runs.iter().all(|(size, weight)| {
        is_large_size(size.unwrap_or(n.font_size), weight.unwrap_or(n.font_weight))
    })
}

fn check_alignment(ctx: &Ctx<'_>, issues: &mut Issues) {
    let (n, is_row, children) = (ctx.n, ctx.is_row, &ctx.children);
    if n.primary_align == "SPACE_BETWEEN" && children.len() < 2 {
        issue(
            issues,
            cat(&[
                P::S("justify=\"between\" on \""),
                P::U(&n.name),
                P::S("\" but only "),
                P::F(children.len() as f64),
                P::S(" child \u{2014} needs \u{2265}2"),
            ]),
            sug("Use justify=\"center\" or \"start\""),
        );
    }
    let distribution = match n.primary_align.as_str() {
        "SPACE_BETWEEN" => Some("between"),
        "SPACE_AROUND" => Some("around"),
        _ => None,
    };
    if let Some(distribution) = distribution
        && n.primary_sizing == "HUG"
        && !is_effectively_filling(ctx.g, n, is_row)
    {
        issue(
            issues,
            cat(&[
                P::S("justify=\""),
                P::S(distribution),
                P::S("\" on \""),
                P::U(&n.name),
                P::S("\" with HUG sizing \u{2014} no effect when parent shrinks to fit"),
            ]),
            sug("Set a fixed size or use w=\"fill\""),
        );
    }
    if n.counter_align == "STRETCH" {
        let all_fixed = !children.is_empty()
            && children.iter().all(|c| {
                c.align_self == "AUTO"
                    && (if is_row {
                        c.height > 0.0
                    } else {
                        c.width > 0.0
                    })
            });
        if all_fixed {
            let axis = if is_row { "height" } else { "width" };
            issue(
                issues,
                cat(&[
                    P::S("items=\"stretch\" on \""),
                    P::U(&n.name),
                    P::S("\" but all children have fixed "),
                    P::S(axis),
                    P::S(" \u{2014} stretch ignored"),
                ]),
                sug("Remove fixed sizes or change items to \"center\"/\"start\""),
            );
        }
    }
    let all_same = children.len() >= 3
        && children
            .iter()
            .all(|c| (dim(c, is_row) - dim(&children[0], is_row)).abs() < 2.0);
    if all_same && n.primary_align == "MIN" && n.item_spacing == 0.0 {
        let total: f64 = children.iter().map(|c| dim(c, is_row)).sum();
        let pad = if is_row {
            n.pad[3] + n.pad[1]
        } else {
            n.pad[0] + n.pad[2]
        };
        if total < (dim(n, is_row) - pad) * 0.7 {
            issue(
                issues,
                cat(&[
                    P::F(children.len() as f64),
                    P::S(" equal children packed at start with no gap in \""),
                    P::U(&n.name),
                    P::S("\""),
                ]),
                sug("Add justify=\"between\" or gap={N}"),
            );
        }
    }
}

fn check_divider_orientation(ctx: &Ctx<'_>, issues: &mut Issues) {
    for child in &ctx.children {
        if child.kind != "RECTANGLE" {
            continue;
        }
        if child.width <= 2.0 && child.height > 10.0 && !ctx.is_row {
            issue(
                issues,
                cat(&[
                    P::S("Vertical divider \""),
                    P::U(&child.name),
                    P::S("\" inside column layout"),
                ]),
                sug("Move to a flex=\"row\" container or change to horizontal divider"),
            );
        }
        if child.height <= 2.0 && child.width > 10.0 && ctx.is_row {
            issue(
                issues,
                cat(&[
                    P::S("Horizontal divider \""),
                    P::U(&child.name),
                    P::S("\" inside row layout"),
                ]),
                sug("Move to a flex=\"col\" container"),
            );
        }
    }
}

fn check_grow_in_hug(ctx: &Ctx<'_>, issues: &mut Issues) {
    let n = ctx.n;
    if n.primary_sizing != "HUG" || will_get_concrete_size(ctx.g, n, ctx.is_row) {
        return;
    }
    for child in &ctx.children {
        if child.grow > 0.0 {
            issue(
                issues,
                cat(&[
                    P::S("\""),
                    P::U(&child.name),
                    P::S("\" grow="),
                    P::F(child.grow),
                    P::S(" inside HUG parent \""),
                    P::U(&n.name),
                    P::S("\""),
                ]),
                sug("Set parent to fixed size, or remove grow"),
            );
        }
    }
}

fn check_grow_size_conflict(ctx: &Ctx<'_>, issues: &mut Issues) {
    for child in &ctx.children {
        if child.grow > 0.0 && child.layout_mode == "NONE" {
            let fixed = dim(child, ctx.is_row);
            if fixed > 0.0 && fixed != 100.0 {
                issue(
                    issues,
                    cat(&[
                        P::S("\""),
                        P::U(&child.name),
                        P::S("\" has fixed "),
                        P::S(if ctx.is_row { "width" } else { "height" }),
                        P::S("="),
                        P::F(fixed),
                        P::S(" and grow="),
                        P::F(child.grow),
                        P::S(" \u{2014} grow overrides"),
                    ]),
                    sug("Remove the fixed size or remove grow"),
                );
            }
        }
    }
}

fn check_child_overflow(ctx: &Ctx<'_>, issues: &mut Issues) {
    let (n, is_row) = (ctx.n, ctx.is_row);
    for child in &ctx.children {
        if child.positioning == "ABSOLUTE" {
            continue;
        }
        for gid in &child.children {
            let Some(gc) = read(ctx.g, gid) else { continue };
            if !gc.visible {
                continue;
            }
            let gc_dim = dim(&gc, is_row);
            let parent_dim = dim(child, is_row);
            if gc_dim > parent_dim + 1.0 && !child.clips && parent_dim > 0.0 {
                issue(
                    issues,
                    cat(&[
                        P::S("\""),
                        P::U(&gc.name),
                        P::S("\" ("),
                        P::F(round(gc_dim)),
                        P::S("px) overflows \""),
                        P::U(&child.name),
                        P::S("\" ("),
                        P::F(round(parent_dim)),
                        P::S("px)"),
                    ]),
                    Some(cat(&[
                        P::S("Reduce size or add overflow=\"hidden\" on \""),
                        P::U(&child.name),
                        P::S("\""),
                    ])),
                );
            }
        }
    }
    if n.primary_sizing == "FIXED" && !n.clips {
        let pad = if is_row {
            n.pad[3] + n.pad[1]
        } else {
            n.pad[0] + n.pad[2]
        };
        let spacing = if ctx.children.len() > 1 {
            (ctx.children.len() - 1) as f64 * n.item_spacing
        } else {
            0.0
        };
        let available = dim(n, is_row) - pad - spacing;
        let mut total = 0.0;
        for child in &ctx.children {
            total += dim(child, is_row);
        }
        if total > available + 1.0 {
            issue(
                issues,
                cat(&[
                    P::S("Children total "),
                    P::F(round(total)),
                    P::S("px > available "),
                    P::F(round(available)),
                    P::S("px on "),
                    P::S(if is_row { "horizontal" } else { "vertical" }),
                    P::S(" axis"),
                ]),
                sug("Use grow/fill, reduce sizes, or set overflow=\"hidden\""),
            );
        }
    }
}

fn check_hug_collapse(ctx: &Ctx<'_>, issues: &mut Issues) {
    let (n, is_row, children) = (ctx.n, ctx.is_row, &ctx.children);
    if children.is_empty() {
        return;
    }
    if n.primary_sizing == "HUG"
        && !will_get_concrete_size(ctx.g, n, is_row)
        && children.iter().all(|c| c.grow > 0.0)
    {
        issue(
            issues,
            cat(&[
                P::S("\""),
                P::U(&n.name),
                P::S("\" is HUG but all children use grow \u{2014} collapses to zero"),
            ]),
            sug("Give at least one child a fixed size, or set parent to fixed"),
        );
    }
    if n.counter_sizing == "HUG" {
        let all_stretch = children.iter().all(|c| {
            c.align_self == "STRETCH" || (n.counter_align == "STRETCH" && c.align_self == "AUTO")
        });
        let no_concrete = children
            .iter()
            .all(|c| (if is_row { c.height } else { c.width }) <= 0.0);
        if all_stretch && no_concrete {
            issue(
                issues,
                cat(&[
                    P::S("\""),
                    P::U(&n.name),
                    P::S("\" is HUG on cross axis but all children stretch \u{2014} collapses"),
                ]),
                sug("Give at least one child a fixed cross-axis size"),
            );
        }
    }
}

fn label(child: &N) -> U {
    if !child.name.is_empty() {
        return child.name.clone();
    }
    let text = child.text[..child.text.len().min(20)].to_vec();
    if !text.is_empty() {
        return text;
    }
    units("Text")
}

fn format_ratio(ratio: f64) -> String {
    crate::e7::lint::to_fixed2((ratio * 100.0).floor() / 100.0)
}

fn check_text_visibility(ctx: &Ctx<'_>, issues: &mut Issues) -> R<()> {
    let n = ctx.n;
    for child in child_nodes(ctx.g, n) {
        if !child.visible || child.kind != "TEXT" {
            continue;
        }
        let Some(index) = child
            .fills
            .iter()
            .position(|f| f.visible && f.kind == "SOLID")
        else {
            issue(
                issues,
                cat(&[
                    P::S("\""),
                    P::U(&label(&child)),
                    P::S("\" has no color \u{2014} invisible"),
                ]),
                sug("Add color=\"#hex\""),
            );
            continue;
        };
        let fill = &child.fills[index];
        let key = units(&format!("fills/{index}/color"));
        if child.bound.iter().any(|(k, v)| *k == key && v.truthy()) {
            continue;
        }
        let Some(bg) = find_ancestor_background(ctx.g, &child) else {
            continue;
        };
        let alpha = fill.opacity * fill.color[3] * child.opacity;
        let blended = sg_color::composite_over(
            color_json(&fill.color),
            color_json(&bg),
            serde_json::json!(alpha),
        )?;
        let ratio = sg_color::contrast_ratio(blended, color_json(&bg))?;
        let required = if is_large_text(&child) {
            WCAG_AA_LARGE_TEXT_CONTRAST
        } else {
            WCAG_AA_CONTRAST
        };
        if ratio < required {
            issue(
                issues,
                cat(&[
                    P::S("\""),
                    P::U(&label(&child)),
                    P::S("\" contrast "),
                    P::S(&format_ratio(ratio)),
                    P::S(":1 is below WCAG AA "),
                    P::F(required),
                    P::S(":1 ("),
                    P::S(&hex(&fill.color)?),
                    P::S(" on "),
                    P::S(&hex(&bg)?),
                    P::S(")"),
                ]),
                sug("Increase contrast between text and background"),
            );
        }
    }
    Ok(())
}

fn check_text_overflow(ctx: &Ctx<'_>, issues: &mut Issues) {
    let n = ctx.n;
    let available = n.width - n.pad[3] - n.pad[1];
    for child in &ctx.children {
        if child.kind != "TEXT" || !child.visible {
            continue;
        }
        if child.text_auto_resize == "WIDTH_AND_HEIGHT" && child.width > available + 1.0 {
            issue(
                issues,
                cat(&[
                    P::S("Text \""),
                    P::U(&child.text[..child.text.len().min(25)]),
                    P::S("\u{2026}\" is "),
                    P::F(round(child.width)),
                    P::S("px wide, parent has "),
                    P::F(round(available)),
                    P::S("px"),
                ]),
                sug("Use w=\"fill\" or constrain width"),
            );
        }
        if child.text_auto_resize == "HEIGHT"
            && child.height > child.font_size * 1.8
            && matches!(child.max_lines, V::Num(m) if m == 0.0)
        {
            let lines = round(child.height / (child.font_size * 1.3));
            issue(
                issues,
                cat(&[
                    P::S("Text \""),
                    P::U(&child.text[..child.text.len().min(25)]),
                    P::S("\" wraps to ~"),
                    P::F(lines),
                    P::S(" lines in "),
                    P::F(round(child.width)),
                    P::S("px"),
                ]),
                sug("Widen container, use maxLines={1}, or shorten text"),
            );
        }
    }
}

fn check_sibling_height(ctx: &Ctx<'_>, issues: &mut Issues) {
    let (n, is_row) = (ctx.n, ctx.is_row);
    if n.counter_align == "CENTER" {
        return;
    }
    let containers: Vec<&N> = ctx.children.iter().filter(|c| is_container(c)).collect();
    if containers.len() < 2 {
        return;
    }
    let pick = |c: &N| if is_row { c.height } else { c.width };
    let name = if is_row { "height" } else { "width" };
    let mut sizes: Vec<f64> = containers.iter().map(|c| pick(c)).collect();
    sizes.sort_by(f64::total_cmp);
    let majority = sizes[sizes.len() / 2];
    for c in containers {
        if (pick(c) - majority).abs() > 2.0 {
            issue(
                issues,
                cat(&[
                    P::S("\""),
                    P::U(&c.name),
                    P::S("\" is "),
                    P::F(round(pick(c))),
                    P::S("px "),
                    P::S(name),
                    P::S(" while siblings are ~"),
                    P::F(round(majority)),
                    P::S("px"),
                ]),
                Some(cat(&[
                    P::S("Check text overflow inside \""),
                    P::U(&c.name),
                    P::S("\""),
                ])),
            );
        }
    }
}

fn check_child_undersize(ctx: &Ctx<'_>, issues: &mut Issues) {
    let n = ctx.n;
    if n.layout_mode != "NONE" {
        return;
    }
    for child in visible_children(ctx.g, n) {
        if child.width > 0.0
            && n.width > 0.0
            && child.width < n.width * 0.3
            && child.height >= n.height * 0.5
        {
            issue(
                issues,
                cat(&[
                    P::S("\""),
                    P::U(&child.name),
                    P::S("\" is "),
                    P::F(round(child.width)),
                    P::S("px wide inside "),
                    P::F(round(n.width)),
                    P::S("px \""),
                    P::U(&n.name),
                    P::S("\" (no auto-layout)"),
                ]),
                Some(cat(&[
                    P::S("Add flex=\"col\" to \""),
                    P::U(&n.name),
                    P::S("\" and w=\"fill\" to \""),
                    P::U(&child.name),
                    P::S("\""),
                ])),
            );
        }
    }
}

fn check_cross_axis_overflow(ctx: &Ctx<'_>, issues: &mut Issues) {
    let (n, is_row) = (ctx.n, ctx.is_row);
    if n.clips {
        return;
    }
    let cross_pad = if is_row {
        n.pad[0] + n.pad[2]
    } else {
        n.pad[3] + n.pad[1]
    };
    let available = (if is_row { n.height } else { n.width }) - cross_pad;
    for child in &ctx.children {
        let cross = if is_row { child.height } else { child.width };
        if cross > available + 1.0 && child.align_self != "STRETCH" {
            issue(
                issues,
                cat(&[
                    P::S("\""),
                    P::U(&child.name),
                    P::S("\" "),
                    P::F(round(cross)),
                    P::S("px on cross axis, parent has "),
                    P::F(round(available)),
                    P::S("px"),
                ]),
                sug("Reduce size, use fill, or set overflow=\"hidden\""),
            );
        }
    }
}

fn check_fill_without_flex(ctx: &Ctx<'_>, issues: &mut Issues) {
    let n = ctx.n;
    if n.layout_mode != "NONE" {
        return;
    }
    for child in visible_children(ctx.g, n) {
        if !is_container(&child) {
            continue;
        }
        if child.grow > 0.0 || child.align_self == "STRETCH" {
            issue(
                issues,
                cat(&[
                    P::S("\""),
                    P::U(&child.name),
                    P::S("\" uses fill sizing but parent \""),
                    P::U(&n.name),
                    P::S("\" has no auto-layout"),
                ]),
                sug("Add flex=\"col\" or flex=\"row\" to the parent"),
            );
        }
    }
}

fn child_needs_fill(child: &N, parent: &N, is_row: bool) -> bool {
    if child.layout_mode == "NONE" || child.grow > 0.0 {
        return false;
    }
    let main_dim = dim(child, is_row);
    if main_dim <= 0.0 {
        return false;
    }
    let main_sizing = if is_row {
        &child.primary_sizing
    } else {
        &child.counter_sizing
    };
    if main_sizing == "FIXED" {
        return false;
    }
    let child_cross = if is_row { child.height } else { child.width };
    let parent_cross = if is_row {
        parent.height - parent.pad[0] - parent.pad[2]
    } else {
        parent.width - parent.pad[3] - parent.pad[1]
    };
    if (child_cross - parent_cross).abs() < 2.0 {
        return false;
    }
    if child.children.is_empty() {
        return false;
    }
    if is_row {
        child.width < parent.width * 0.3
    } else {
        child.height < parent.height * 0.3
    }
}

fn check_nested_flex(ctx: &Ctx<'_>, issues: &mut Issues) {
    let (n, is_row, children) = (ctx.n, ctx.is_row, &ctx.children);
    if n.layout_mode == "NONE" || n.primary_align != "MIN" || n.wrap == "WRAP" {
        return;
    }
    for (i, child) in children.iter().enumerate() {
        if !child_needs_fill(child, n, is_row) {
            continue;
        }
        if children
            .iter()
            .enumerate()
            .any(|(j, c)| j != i && c.grow > 0.0)
        {
            continue;
        }
        issue(
            issues,
            cat(&[
                P::S("Nested flex \""),
                P::U(&child.name),
                P::S("\" may collapse \u{2014} no fill or grow in \""),
                P::U(&n.name),
                P::S("\""),
            ]),
            sug("Add w=\"fill\" or grow={1}"),
        );
    }
}

fn check_duplicate_names(ctx: &Ctx<'_>, issues: &mut Issues) {
    let n = ctx.n;
    let mut counts: Vec<(U, f64)> = Vec::new();
    for child in visible_children(ctx.g, n) {
        match counts.iter_mut().find(|(name, _)| *name == child.name) {
            Some(slot) => slot.1 += 1.0,
            None => counts.push((child.name.clone(), 1.0)),
        }
    }
    for (name, count) in counts {
        if count > 1.0 && name != units("path") {
            issue(
                issues,
                cat(&[
                    P::F(count),
                    P::S(" children named \""),
                    P::U(&name),
                    P::S("\" in \""),
                    P::U(&n.name),
                    P::S("\" \u{2014} ambiguous for node operations"),
                ]),
                sug("Give unique names to distinguish siblings"),
            );
        }
    }
}

fn detect_layout(g: &Graph, n: &N, issues: &mut Issues) -> R<()> {
    if !is_container(n) {
        return Ok(());
    }
    let is_row = n.layout_mode == "HORIZONTAL";
    let ctx = Ctx {
        g,
        n,
        is_row,
        children: flow_children(g, n),
    };
    check_text_visibility(&ctx, issues)?;
    check_duplicate_names(&ctx, issues);
    check_fill_without_flex(&ctx, issues);
    check_child_undersize(&ctx, issues);
    if n.layout_mode == "NONE" {
        return Ok(());
    }
    if n.wrap == "WRAP" && n.counter_spacing <= 0.0 && ctx.children.len() > 1 {
        issue(
            issues,
            cat(&[
                P::S("\""),
                P::U(&n.name),
                P::S("\" uses wrap but no rowGap \u{2014} rows stick together"),
            ]),
            sug("Add rowGap={8}"),
        );
    }
    check_alignment(&ctx, issues);
    check_divider_orientation(&ctx, issues);
    check_grow_in_hug(&ctx, issues);
    check_grow_size_conflict(&ctx, issues);
    check_child_overflow(&ctx, issues);
    check_hug_collapse(&ctx, issues);
    check_text_overflow(&ctx, issues);
    check_cross_axis_overflow(&ctx, issues);
    check_sibling_height(&ctx, issues);
    check_nested_flex(&ctx, issues);
    Ok(())
}

fn severity(message: &[u16]) -> &'static str {
    let m = lower(message);
    let error = [
        "overflow",
        "invisible",
        "no color",
        "collapses",
        "no fill and no stroke",
        "below wcag aa",
        "touch target too small",
        "nested text",
    ];
    if error.iter().any(|p| contains(&m, p)) {
        return "error";
    }
    let info = contains(&m, "children named")
        || contains(&m, "uppercase at")
        || a_then_b(&m, "fill", "matches parent")
        || a_then_b(&m, "radius", "should be")
        || contains(&m, "width while siblings")
        || contains(&m, "height while siblings")
        || a_then_b(&m, "icon", "width");
    if info { "info" } else { "warning" }
}

fn detect_issues(g: &Graph, n: &N, grid: f64) -> R<V> {
    let mut issues = Issues::new();
    detect_structural(g, n, grid, &mut issues)?;
    detect_visibility(g, n, &mut issues)?;
    detect_layout(g, n, &mut issues)?;
    detect_radius(g, n, &mut issues);
    detect_typography(g, n, &mut issues);
    detect_spacing(g, n, &mut issues);
    check_nested_text(g, n, &mut issues);
    check_zero_padding(g, n, &mut issues);
    check_button_padding(n, &mut issues);
    check_flex_alignment(g, n, &mut issues);
    Ok(V::Arr(
        issues
            .into_iter()
            .map(|i| {
                let mut fields = vec![("message", V::Str(i.message.clone()))];
                if let Some(s) = i.suggestion {
                    fields.push(("suggestion", V::Str(s)));
                }
                fields.push(("severity", s(severity(&i.message))));
                obj(fields)
            })
            .collect(),
    ))
}

// tree.ts

fn describe_child(g: &Graph, n: &N, depth: f64, grid: f64) -> R<V> {
    let role = detect_role(n);
    let summary = if n.kind == "TEXT" {
        summarize_text(g, n)?
    } else {
        summarize_container(g, n)?
    };
    let mut fields = vec![
        ("role", V::Str(role)),
        ("name", V::Str(n.name.clone())),
        ("summary", V::Str(summary)),
        ("id", V::Str(n.id.0.clone())),
    ];
    let issues = detect_issues(g, n, grid)?;
    if matches!(&issues, V::Arr(list) if !list.is_empty()) {
        fields.push(("issues", issues));
    }
    if depth > 0.0 && !n.children.is_empty() {
        let mut kids = Vec::new();
        for id in &n.children {
            let Some(child) = read(g, id) else { continue };
            if !child.visible {
                continue;
            }
            kids.push(describe_child(g, &child, depth - 1.0, grid)?);
        }
        if !kids.is_empty() {
            fields.push(("children", V::Arr(kids)));
        }
    }
    Ok(obj(fields))
}

fn describe_one(g: &Graph, id: &JsString, depth: f64, grid: f64) -> R<V> {
    let Some(raw) = read(g, id) else {
        let mut message = units("Node \"");
        message.extend(&id.0);
        message.extend(units("\" not found"));
        return Ok(obj(vec![
            ("id", V::Str(id.0.clone())),
            ("error", V::Str(message)),
        ]));
    };
    let role = detect_role(&raw);
    let visual = describe_visual(g, &raw)?;
    let layout = describe_layout(&raw);
    let issues = detect_issues(g, &raw, grid)?;
    let mut children = Vec::new();
    for child_id in &raw.children {
        let Some(child) = read(g, child_id) else {
            continue;
        };
        if !child.visible {
            continue;
        }
        children.push(describe_child(g, &child, depth - 1.0, grid)?);
    }
    let mut fields = vec![
        ("id", V::Str(raw.id.0.clone())),
        ("name", V::Str(raw.name.clone())),
        ("type", s(&raw.kind)),
        ("role", V::Str(role)),
        ("size", V::Str(size_text(&raw))),
        ("visual", V::Str(visual)),
    ];
    if let Some(layout) = layout {
        fields.push(("layout", V::Str(layout)));
    }
    if !children.is_empty() {
        fields.push(("children", V::Arr(children)));
    }
    if matches!(&issues, V::Arr(list) if !list.is_empty()) {
        fields.push(("issues", issues));
    }
    Ok(obj(fields))
}

fn count_descendants(g: &Graph, id: &JsString) -> f64 {
    let Some(n) = read(g, id) else { return 0.0 };
    n.children
        .iter()
        .map(|c| 1.0 + count_descendants(g, c))
        .sum()
}

fn auto_depth(g: &Graph, id: &JsString) -> f64 {
    let size = count_descendants(g, id);
    if size <= 15.0 {
        4.0
    } else if size <= 40.0 {
        3.0
    } else if size <= 100.0 {
        2.0
    } else {
        1.0
    }
}

fn capped(depth: f64) -> f64 {
    if depth.is_nan() {
        depth
    } else {
        depth.min(5.0)
    }
}

pub fn describe(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let grid = args::num(input, "grid").unwrap_or(8.0);
    let depth = args::num(input, "depth");
    if let Some(ids) = args::texts(input, "ids") {
        host.fresh()?;
        let mut nodes = Vec::new();
        for id in ids {
            let id = JsString(id);
            let d = capped(depth.unwrap_or_else(|| auto_depth(host.g, &id)));
            nodes.push(describe_one(host.g, &id, d, grid)?);
        }
        return Ok(obj(vec![("nodes", V::Arr(nodes))]));
    }
    let id = args::text(input, "id").unwrap_or_default();
    if id.is_empty() {
        return Ok(obj(vec![(
            "error",
            s("Provide id (string) or ids (string[])"),
        )]));
    }
    host.fresh()?;
    let id = JsString(id);
    let d = capped(depth.unwrap_or_else(|| auto_depth(host.g, &id)));
    describe_one(host.g, &id, d, grid)
}
