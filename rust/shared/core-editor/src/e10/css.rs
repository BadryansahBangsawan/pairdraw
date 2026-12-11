//! The `get_css` tool (`tools/read/css.ts`): a subtree as compact CSS-shaped lines, with the
//! gradient spellings of `dom-css/src/export/css.ts` (`gradientFillToCSS`, `diamondFillToCSS`).

use ferrigura_jsmath::node::{atan2, hypot};
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use sg_gradient::{GradientTransform, gradient_point};

use super::args;
use super::describe::{P, cat, round};
use super::host::Host;
use crate::R;
use crate::e8::value::{self, V, obj, s};

type U = Vec<u16>;

const DEFAULT_MAX_BYTES: f64 = 6000.0;
const HARD_MAX_BYTES: f64 = 20_000.0;

fn num(v: &V) -> f64 {
    match v {
        V::Num(n) => *n,
        _ => f64::NAN,
    }
}

fn str_of(v: &V) -> String {
    match v {
        V::Str(u) => String::from_utf16_lossy(u),
        _ => String::new(),
    }
}

fn flag(v: &V) -> bool {
    match v {
        V::Bool(b) => *b,
        V::Num(n) => *n != 0.0 && !n.is_nan(),
        V::Str(u) => !u.is_empty(),
        V::Undef | V::Null => false,
        _ => true,
    }
}

fn list(v: &V) -> Vec<V> {
    match v {
        V::Arr(items) => items.clone(),
        _ => Vec::new(),
    }
}

/// `Math.round(value * 100) / 100` as text.
fn rounded2(value: f64) -> U {
    cat(&[P::F(round(value * 100.0) / 100.0)])
}

/// `px(value)`: a length as CSS writes it.
fn px(value: f64) -> U {
    cat(&[P::U(&rounded2(value)), P::S("px")])
}

fn join(parts: &[U], separator: &str) -> U {
    let mut out = U::new();
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            out.extend(separator.encode_utf16());
        }
        out.extend_from_slice(part);
    }
    out
}

fn text(value: &str) -> U {
    value.encode_utf16().collect()
}

/// `cssNumber`: six decimals, no trailing zeros or negative zero.
fn css_number(value: f64) -> U {
    let rounded = if value.is_finite() && value.abs() < 1e21 {
        format!("{value:.6}").parse::<f64>().unwrap_or(value)
    } else {
        value
    };
    cat(&[P::F(if rounded == 0.0 { 0.0 } else { rounded })])
}

fn color_json(c: &V, alpha: f64) -> serde_json::Value {
    let channel = |key: &str| serde_json::Number::from_f64(num(&c.get(key)));
    serde_json::json!({
        "r": channel("r"), "g": channel("g"), "b": channel("b"),
        "a": serde_json::Number::from_f64(num(&c.get("a")) * alpha),
    })
}

/// `cssColor(color, opacity, profile)`: the colour with its alpha folded with `opacity`.
fn css_color(c: &V, opacity: f64, profile: &str) -> R<U> {
    sg_color::color_to_document_css(color_json(c, opacity), Some(profile.to_owned()))
        .map(|css| text(&css))
}

fn stop_css(stop: &V, opacity: f64, profile: &str) -> R<U> {
    let color = css_color(&stop.get("color"), opacity, profile)?;
    Ok(cat(&[
        P::U(&color),
        P::S(" "),
        P::U(&css_number(num(&stop.get("position")) * 100.0)),
        P::S("%"),
    ]))
}

fn stops_css(fill: &V, profile: &str) -> R<Vec<U>> {
    let opacity = num(&fill.get("opacity"));
    list(&fill.get("gradientStops"))
        .iter()
        .map(|stop| stop_css(stop, opacity, profile))
        .collect()
}

/// `diamondFillToCSS`.
fn diamond_css(fill: &V, profile: &str) -> R<Option<U>> {
    if str_of(&fill.get("type")) != "GRADIENT_DIAMOND" || !flag(&fill.get("visible")) {
        return Ok(None);
    }
    let stops = stops_css(fill, profile)?;
    if stops.is_empty() {
        return Ok(None);
    }
    Ok(Some(cat(&[
        P::S("diamond-gradient("),
        P::U(&join(&stops, ", ")),
        P::S(")"),
    ])))
}

/// The stored transform as the matrix the geometry reads (`gradientTransformMatrix`).
fn transform_of(v: &V) -> Option<GradientTransform> {
    match v {
        V::Obj(_) => Some([
            num(&v.get("m00")),
            num(&v.get("m01")),
            num(&v.get("m02")),
            num(&v.get("m10")),
            num(&v.get("m11")),
            num(&v.get("m12")),
        ]),
        V::Arr(rows) if rows.len() >= 2 => {
            let (a, b) = (list(&rows[0]), list(&rows[1]));
            let at = |row: &[V], i: usize| row.get(i).map_or(f64::NAN, num);
            Some([
                at(&a, 0),
                at(&a, 1),
                at(&a, 2),
                at(&b, 0),
                at(&b, 1),
                at(&b, 2),
            ])
        }
        _ => None,
    }
}

/// `gradientFillToCSS`.
fn gradient_css(fill: &V, width: f64, height: f64, profile: &str) -> R<Option<U>> {
    let transform = transform_of(&fill.get("gradientTransform"));
    let has_stops = !list(&fill.get("gradientStops")).is_empty();
    let Some(t) = transform else {
        return Ok(None);
    };
    if !flag(&fill.get("visible")) || !has_stops || width <= 0.0 || height <= 0.0 {
        return Ok(None);
    }
    // width/height NaN fails `<= 0` in JS as well, so the checks above match.
    let painted = join(&stops_css(fill, profile)?, ", ");
    let kind = str_of(&fill.get("type"));
    if kind == "GRADIENT_LINEAR" {
        let start = gradient_point(t, (0.0, 0.5));
        let end = gradient_point(t, (1.0, 0.5));
        let dx = (end.0 - start.0) * width;
        let dy = (end.1 - start.1) * height;
        if dx == 0.0 && dy == 0.0 {
            return Ok(None);
        }
        let degrees = (atan2(dx, -dy) * 180.0) / std::f64::consts::PI;
        return Ok(Some(cat(&[
            P::S("linear-gradient("),
            P::U(&css_number(degrees)),
            P::S("deg, "),
            P::U(&painted),
            P::S(")"),
        ])));
    }
    if kind != "GRADIENT_RADIAL" && kind != "GRADIENT_ANGULAR" {
        return Ok(None);
    }
    let center = gradient_point(t, (0.5, 0.5));
    let edge_x = gradient_point(t, (1.0, 0.5));
    let edge_y = gradient_point(t, (0.5, 1.0));
    let rx = hypot(
        (edge_x.0 - center.0) * width,
        (edge_x.1 - center.1) * height,
    );
    let ry = hypot(
        (edge_y.0 - center.0) * width,
        (edge_y.1 - center.1) * height,
    );
    if rx <= 0.0 || ry <= 0.0 {
        return Ok(None);
    }
    let at = cat(&[
        P::S("at "),
        P::U(&css_number(center.0 * 100.0)),
        P::S("% "),
        P::U(&css_number(center.1 * 100.0)),
        P::S("%"),
    ]);
    if kind == "GRADIENT_RADIAL" {
        let shape = if (rx - ry).abs() < 1e-6 {
            cat(&[P::S("circle "), P::U(&css_number(rx)), P::S("px")])
        } else {
            cat(&[
                P::S("ellipse "),
                P::U(&css_number(rx)),
                P::S("px "),
                P::U(&css_number(ry)),
                P::S("px"),
            ])
        };
        return Ok(Some(cat(&[
            P::S("radial-gradient("),
            P::U(&shape),
            P::S(" "),
            P::U(&at),
            P::S(", "),
            P::U(&painted),
            P::S(")"),
        ])));
    }
    let degrees = (atan2(
        (edge_x.1 - center.1) * height,
        (edge_x.0 - center.0) * width,
    ) * 180.0)
        / std::f64::consts::PI
        + 90.0;
    Ok(Some(cat(&[
        P::S("conic-gradient(from "),
        P::U(&css_number(degrees)),
        P::S("deg "),
        P::U(&at),
        P::S(", "),
        P::U(&painted),
        P::S(")"),
    ])))
}

/// One layer and the graph facts a line reads.
struct Ctx<'a> {
    g: &'a Graph,
    profile: String,
}

fn bound_name(cx: &Ctx<'_>, node: &V, field: &str) -> Option<U> {
    let V::Str(id) = node.get("boundVariables").get(field) else {
        return None;
    };
    if id.is_empty() {
        return None;
    }
    cx.g.vars()
        .variables()
        .get(&JsString(id))
        .map(|variable| variable.name.0.clone())
}

fn paint_of(cx: &Ctx<'_>, node: &V, field: &str, paint: U) -> U {
    match bound_name(cx, node, field) {
        Some(name) if !name.is_empty() => cat(&[
            P::S("var(--"),
            P::U(&name),
            P::S(", "),
            P::U(&paint),
            P::S(")"),
        ]),
        _ => paint,
    }
}

/// The first visible solid fill and its index.
fn solid_fill(node: &V) -> Option<(usize, V)> {
    list(&node.get("fills"))
        .into_iter()
        .enumerate()
        .find(|(_, f)| str_of(&f.get("type")) == "SOLID" && flag(&f.get("visible")))
}

fn background(cx: &Ctx<'_>, node: &V) -> R<Option<U>> {
    if let Some((index, fill)) = solid_fill(node) {
        let paint = css_color(&fill.get("color"), num(&fill.get("opacity")), &cx.profile)?;
        let field = format!("fills/{index}/color");
        return Ok(Some(paint_of(cx, node, &field, paint)));
    }
    let Some(other) = list(&node.get("fills"))
        .into_iter()
        .find(|f| flag(&f.get("visible")))
    else {
        return Ok(None);
    };
    let kind = str_of(&other.get("type"));
    Ok(Some(match kind.as_str() {
        "GRADIENT_DIAMOND" => diamond_css(&other, &cx.profile)?.unwrap_or_else(|| text("gradient")),
        "GRADIENT_LINEAR" | "GRADIENT_RADIAL" | "GRADIENT_ANGULAR" => gradient_css(
            &other,
            num(&node.get("width")),
            num(&node.get("height")),
            &cx.profile,
        )?
        .unwrap_or_else(|| text("gradient")),
        "IMAGE" => match other.get("imageScaleMode") {
            V::Undef | V::Null => text("image(FILL)"),
            mode => cat(&[P::S("image("), P::U(&display(&mode)), P::S(")")]),
        },
        _ => text("image"),
    }))
}

/// A value as a template literal prints it.
fn display(v: &V) -> U {
    match v {
        V::Str(u) => u.clone(),
        V::Num(n) => cat(&[P::F(*n)]),
        V::Bool(b) => text(if *b { "true" } else { "false" }),
        V::Null => text("null"),
        V::Undef => text("undefined"),
        _ => text("[object Object]"),
    }
}

fn border(cx: &Ctx<'_>, node: &V) -> R<Option<U>> {
    let Some((index, stroke)) = list(&node.get("strokes"))
        .into_iter()
        .enumerate()
        .find(|(_, st)| flag(&st.get("visible")))
    else {
        return Ok(None);
    };
    let paint = css_color(
        &stroke.get("color"),
        num(&stroke.get("opacity")),
        &cx.profile,
    )?;
    let field = format!("strokes/{index}/color");
    Ok(Some(cat(&[
        P::U(&px(num(&stroke.get("weight")))),
        P::S(" "),
        P::U(&paint_of(cx, node, &field, paint)),
    ])))
}

fn padding(node: &V) -> Option<U> {
    let top = num(&node.get("paddingTop"));
    let right = num(&node.get("paddingRight"));
    let bottom = num(&node.get("paddingBottom"));
    let left = num(&node.get("paddingLeft"));
    if top == 0.0 && right == 0.0 && bottom == 0.0 && left == 0.0 {
        return None;
    }
    if top == right && right == bottom && bottom == left {
        return Some(px(top));
    }
    if top == bottom && right == left {
        return Some(join(&[px(top), px(right)], " "));
    }
    Some(join(&[px(top), px(right), px(bottom), px(left)], " "))
}

fn radius_of(node: &V) -> Option<U> {
    if flag(&node.get("independentCorners")) {
        let corners = [
            num(&node.get("topLeftRadius")),
            num(&node.get("topRightRadius")),
            num(&node.get("bottomRightRadius")),
            num(&node.get("bottomLeftRadius")),
        ];
        if corners.iter().all(|c| *c == corners[0]) {
            return (corners[0] > 0.0).then(|| px(corners[0]));
        }
        let parts: Vec<U> = corners
            .iter()
            .map(|c| if *c == 0.0 { text("0") } else { px(*c) })
            .collect();
        return Some(join(&parts, " "));
    }
    let radius = num(&node.get("cornerRadius"));
    (radius > 0.0).then(|| px(radius))
}

fn shadow_of(prefix: &str, effect: &V, profile: &str) -> R<U> {
    let offset = effect.get("offset");
    Ok(cat(&[
        P::S(prefix),
        P::S(":"),
        P::U(&px(num(&offset.get("x")))),
        P::S(" "),
        P::U(&px(num(&offset.get("y")))),
        P::S(" "),
        P::U(&px(num(&effect.get("radius")))),
        P::S(" "),
        P::U(&css_color(&effect.get("color"), 1.0, profile)?),
    ]))
}

fn effects(node: &V, profile: &str) -> R<Vec<U>> {
    let mut out = Vec::new();
    for effect in list(&node.get("effects")) {
        if !flag(&effect.get("visible")) {
            continue;
        }
        match str_of(&effect.get("type")).as_str() {
            "DROP_SHADOW" => out.push(shadow_of("shadow", &effect, profile)?),
            "INNER_SHADOW" => out.push(shadow_of("inner-shadow", &effect, profile)?),
            "LAYER_BLUR" | "FOREGROUND_BLUR" => {
                out.push(cat(&[P::S("blur:"), P::U(&px(num(&effect.get("radius"))))]))
            }
            _ => out.push(text("backdrop-blur")),
        }
    }
    Ok(out)
}

fn axis_justify(value: &str) -> Option<&'static str> {
    match value {
        "CENTER" => Some("center"),
        "MAX" => Some("end"),
        "SPACE_BETWEEN" => Some("space-between"),
        "SPACE_AROUND" => Some("space-around"),
        _ => None,
    }
}

fn axis_items(value: &str) -> Option<&'static str> {
    match value {
        "CENTER" => Some("center"),
        "MAX" => Some("end"),
        "STRETCH" => Some("stretch"),
        "BASELINE" => Some("baseline"),
        _ => None,
    }
}

fn layout_decls(node: &V) -> Vec<U> {
    let mode = str_of(&node.get("layoutMode"));
    if mode == "NONE" {
        return Vec::new();
    }
    let mut out = vec![text(if mode == "HORIZONTAL" {
        "flex:row"
    } else {
        "flex:column"
    })];
    let spacing = num(&node.get("itemSpacing"));
    let wrap = str_of(&node.get("layoutWrap")) == "WRAP";
    let counter = num(&node.get("counterAxisSpacing"));
    if spacing > 0.0 {
        out.push(if wrap && counter > 0.0 {
            cat(&[
                P::S("gap:"),
                P::U(&px(spacing)),
                P::S(" "),
                P::U(&px(counter)),
            ])
        } else {
            cat(&[P::S("gap:"), P::U(&px(spacing))])
        });
    }
    if let Some(value) = padding(node) {
        out.push(cat(&[P::S("padding:"), P::U(&value)]));
    }
    if let Some(justify) = axis_justify(&str_of(&node.get("primaryAxisAlign"))) {
        out.push(text(&format!("justify:{justify}")));
    }
    if let Some(items) = axis_items(&str_of(&node.get("counterAxisAlign"))) {
        out.push(text(&format!("items:{items}")));
    }
    if wrap {
        out.push(text("wrap"));
    }
    if str_of(&node.get("primaryAxisSizing")) == "HUG" {
        out.push(text("hug:main"));
    }
    if str_of(&node.get("counterAxisSizing")) == "HUG" {
        out.push(text("hug:cross"));
    }
    out
}

fn limit(out: &mut Vec<U>, label: &str, v: V) {
    if !matches!(v, V::Null) {
        out.push(cat(&[P::S(label), P::S(":"), P::U(&px(num(&v)))]));
    }
}

fn box_decls(cx: &Ctx<'_>, node: &V) -> R<Vec<U>> {
    let mut out = Vec::new();
    if str_of(&node.get("layoutAlignSelf")) == "STRETCH" {
        out.push(text("stretch"));
    }
    let grow = num(&node.get("layoutGrow"));
    if grow > 0.0 {
        out.push(cat(&[P::S("grow:"), P::U(&rounded2(grow))]));
    }
    if let Some(bg) = background(cx, node)? {
        out.push(cat(&[P::S("bg:"), P::U(&bg)]));
    }
    if let Some(stroke) = border(cx, node)? {
        out.push(cat(&[P::S("border:"), P::U(&stroke)]));
    }
    if let Some(radius) = radius_of(node) {
        out.push(cat(&[P::S("radius:"), P::U(&radius)]));
    }
    limit(&mut out, "min-w", node.get("minWidth"));
    limit(&mut out, "max-w", node.get("maxWidth"));
    limit(&mut out, "min-h", node.get("minHeight"));
    limit(&mut out, "max-h", node.get("maxHeight"));
    out.extend(effects(node, &cx.profile)?);
    let opacity = num(&node.get("opacity"));
    if opacity != 1.0 {
        out.push(cat(&[P::S("opacity:"), P::U(&rounded2(opacity))]));
    }
    if flag(&node.get("clipsContent")) {
        out.push(text("clip"));
    }
    Ok(out)
}

fn line_height_of(node: &V) -> U {
    let line_height = node.get("lineHeight");
    if !flag(&line_height) {
        return text("auto");
    }
    let value = num(&line_height.get("value"));
    if str_of(&line_height.get("unit")) == "PERCENT" {
        cat(&[P::U(&rounded2(value)), P::S("%")])
    } else {
        px(value)
    }
}

fn text_decls(cx: &Ctx<'_>, node: &V) -> R<Vec<U>> {
    let family = match node.get("fontFamily") {
        V::Str(u) => u,
        other => display(&other),
    };
    let mut out = vec![cat(&[
        P::S("font:"),
        P::U(&display(&node.get("fontWeight"))),
        P::S(" "),
        P::U(&px(num(&node.get("fontSize")))),
        P::S("/"),
        P::U(&line_height_of(node)),
        P::S(" "),
        P::U(&family),
    ])];
    let bg = background(cx, node)?;
    if let Some(bg) = bg
        && solid_fill(node).is_some()
    {
        out.push(cat(&[P::S("color:"), P::U(&bg)]));
    }
    let align = display(&node.get("textAlignHorizontal"));
    if align != text("LEFT") {
        let lower = String::from_utf16_lossy(&align).to_lowercase();
        out.push(text(&format!("text-align:{lower}")));
    }
    if let V::Num(lines) = node.get("maxLines")
        && lines > 0.0
    {
        out.push(cat(&[P::S("max-lines:"), P::F(lines)]));
    }
    if str_of(&node.get("textAutoResize")) == "NONE" {
        out.push(text("fixed"));
    }
    Ok(out)
}

/// `"…"` for a text layer: the first 40 units with backslash, quote and newline escaped.
fn text_label(node: &V) -> U {
    let full = match node.get("text") {
        V::Str(u) => u,
        _ => U::new(),
    };
    let mut out: U = vec![u16::from(b'"')];
    for unit in full.iter().take(40) {
        match *unit {
            0x5c => out.extend([0x5c, 0x5c]),
            0x22 => out.extend([0x5c, 0x22]),
            0x0a => out.extend([0x5c, u16::from(b'n')]),
            other => out.push(other),
        }
    }
    out.push(u16::from(b'"'));
    out
}

fn line_of(cx: &Ctx<'_>, node: &V) -> R<U> {
    let is_text = str_of(&node.get("type")) == "TEXT";
    let decls = if is_text {
        text_decls(cx, node)?
    } else {
        let mut all = layout_decls(node);
        all.extend(box_decls(cx, node)?);
        all
    };
    let label = if is_text {
        text_label(node)
    } else {
        display(&node.get("name"))
    };
    let body = if decls.is_empty() {
        U::new()
    } else {
        cat(&[P::S(" {"), P::U(&join(&decls, ";")), P::S("}")])
    };
    Ok(cat(&[
        P::U(&label),
        P::S("#"),
        P::U(&display(&node.get("id"))),
        P::S(" "),
        P::F(round(num(&node.get("width")))),
        P::S("\u{d7}"),
        P::F(round(num(&node.get("height")))),
        P::U(&body),
    ]))
}

/// UTF-8 bytes, counted per UTF-16 unit as the tool does.
fn utf8_length(units: &[u16]) -> f64 {
    let mut bytes = 0.0;
    for unit in units {
        bytes += if *unit < 0x80 {
            1.0
        } else if *unit < 0x800 {
            2.0
        } else if *unit < 0xd800 || *unit >= 0xe000 {
            3.0
        } else {
            4.0
        };
    }
    bytes
}

struct Budget {
    bytes: f64,
    limit: f64,
    truncated: bool,
}

fn node_of(cx: &Ctx<'_>, id: &JsString) -> Option<V> {
    cx.g.node(id).map(value::node_object)
}

fn child_ids(node: &V) -> Vec<JsString> {
    list(&node.get("childIds"))
        .iter()
        .filter_map(V::as_str)
        .collect()
}

fn count_visible(cx: &Ctx<'_>, id: &JsString) -> f64 {
    let Some(node) = node_of(cx, id) else {
        return 0.0;
    };
    if !flag(&node.get("visible")) {
        return 0.0;
    }
    1.0 + child_ids(&node)
        .iter()
        .map(|child| count_visible(cx, child))
        .sum::<f64>()
}

fn truncation_tail(omitted: f64) -> U {
    cat(&[
        P::S("\u{2026} +"),
        P::F(omitted),
        P::S(" node"),
        P::S(if omitted == 1.0 { "" } else { "s" }),
        P::S(" (raise max_bytes or narrow with depth)"),
    ])
}

fn collect(
    cx: &Ctx<'_>,
    id: &JsString,
    depth: f64,
    indent: &U,
    lines: &mut Vec<U>,
    budget: &mut Budget,
) -> R<()> {
    let Some(node) = node_of(cx, id) else {
        return Ok(());
    };
    if !flag(&node.get("visible")) || budget.truncated {
        return Ok(());
    }
    let mut line = indent.clone();
    line.extend(line_of(cx, &node)?);
    let size = utf8_length(&line);
    // `budget.bytes + size + 1 <= budget.limit`, false for a NaN limit.
    let fits = (budget.bytes + size + 1.0)
        .partial_cmp(&budget.limit)
        .is_some_and(std::cmp::Ordering::is_le);
    if !fits {
        budget.truncated = true;
        return Ok(());
    }
    budget.bytes += size + 1.0;
    lines.push(line);
    if depth > 0.0 {
        let mut deeper = indent.clone();
        deeper.extend([0x20, 0x20]);
        for child in child_ids(&node) {
            collect(cx, &child, depth - 1.0, &deeper, lines, budget)?;
        }
    }
    Ok(())
}

struct Block {
    css: U,
    truncated: bool,
    omitted: Option<f64>,
}

fn block_for(cx: &Ctx<'_>, id: &JsString, depth: f64, max_bytes: f64) -> R<Block> {
    let mut lines = Vec::new();
    let mut budget = Budget {
        bytes: 0.0,
        limit: max_bytes,
        truncated: false,
    };
    collect(cx, id, depth, &U::new(), &mut lines, &mut budget)?;
    let joined = |lines: &[U]| join(lines, "\n");
    if !budget.truncated {
        return Ok(Block {
            css: joined(&lines),
            truncated: false,
            omitted: None,
        });
    }
    let total = count_visible(cx, id);
    let mut omitted = total - lines.len() as f64;
    while lines.len() > 1
        && budget.bytes + 1.0 + utf8_length(&truncation_tail(omitted)) > budget.limit
    {
        let Some(last) = lines.pop() else { break };
        budget.bytes -= utf8_length(&last) + 1.0;
        omitted = total - lines.len() as f64;
    }
    if lines.is_empty() {
        return Ok(Block {
            css: U::new(),
            truncated: true,
            omitted: Some(total),
        });
    }
    let head = joined(&lines);
    if budget.bytes + 1.0 + utf8_length(&truncation_tail(omitted)) > budget.limit {
        return Ok(Block {
            css: head,
            truncated: true,
            omitted: Some(omitted),
        });
    }
    let mut css = head;
    css.push(0x0a);
    css.extend(truncation_tail(omitted));
    Ok(Block {
        css,
        truncated: true,
        omitted: Some(omitted),
    })
}

fn not_found(id: &[u16]) -> V {
    obj(vec![(
        "error",
        V::Str(cat(&[P::S("Node \""), P::U(id), P::S("\" not found")])),
    )])
}

/// `Math.min(a, b)`.
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

pub fn get_css(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let max_bytes = js_min(
        args::num(input, "max_bytes").unwrap_or(DEFAULT_MAX_BYTES),
        HARD_MAX_BYTES,
    );
    let depth = args::num(input, "depth").unwrap_or(100.0);

    if let Some(ids) = args::texts(input, "ids") {
        let mut blocks: Vec<U> = Vec::new();
        let mut omitted = 0.0;
        let mut truncated = false;
        let mut used = 0.0;
        for id in &ids {
            host.fresh()?;
            let cx = Ctx {
                g: host.g,
                profile: host.g.document_color_space.to_rust().unwrap_or_default(),
            };
            if cx.g.node(&JsString(id.clone())).is_none() {
                return Ok(not_found(id));
            }
            let separator = if blocks.is_empty() { 0.0 } else { 1.0 };
            let block = block_for(
                &cx,
                &JsString(id.clone()),
                depth,
                max_bytes - used - separator,
            )?;
            omitted += block.omitted.unwrap_or(0.0);
            truncated = truncated || block.truncated;
            if block.css.is_empty() {
                continue;
            }
            used += utf8_length(&block.css) + separator;
            blocks.push(block.css);
        }
        let css = join(&blocks, "\n");
        let echoed = V::Arr(ids.into_iter().map(V::Str).collect());
        let mut fields = vec![("ids", echoed), ("css", V::Str(css))];
        if truncated {
            fields.push(("truncated", V::Bool(true)));
            fields.push(("omitted", V::Num(omitted)));
        }
        return Ok(obj(fields));
    }

    let Some(id) = args::text(input, "id").filter(|id| !id.is_empty()) else {
        return Ok(obj(vec![(
            "error",
            s("Provide id (string) or ids (string[])"),
        )]));
    };
    host.fresh()?;
    let cx = Ctx {
        g: host.g,
        profile: host.g.document_color_space.to_rust().unwrap_or_default(),
    };
    let key = JsString(id.clone());
    if cx.g.node(&key).is_none() {
        return Ok(not_found(&id));
    }
    let block = block_for(&cx, &key, depth, max_bytes)?;
    let mut fields = vec![("id", V::Str(id)), ("css", V::Str(block.css))];
    if block.truncated {
        fields.push(("truncated", V::Bool(true)));
        if let Some(omitted) = block.omitted {
            fields.push(("omitted", V::Num(omitted)));
        }
    }
    Ok(obj(fields))
}
