//! `packages/core/src/io/formats/svg/text/{export,lines}.ts` and `text/case.ts` (headless).

use icu_properties::CodePointMapData;
use icu_properties::props::GeneralCategory;
use scene_graph::types::{
    CharacterStyleOverride, Color, FillType, SceneNode, SceneNodeStrokeAlign,
    SceneNodeTextAlignHorizontal, TextCase, TextDecoration, TextDirection, TextLength,
    TextLengthUnit,
};

use crate::defs::{
    RenderColorSpace, SvgCharacterEdges, SvgExportContext, SvgFallbackFace, SvgTextLine,
    format_color, format_solid_color,
};
use crate::node::{AttrVal, SvgChild, SvgNode, svg};
use crate::paths::{js_round, round2};

fn is_letter(c: char) -> bool {
    let cat = CodePointMapData::<GeneralCategory>::new().get(c);
    matches!(
        cat,
        GeneralCategory::UppercaseLetter
            | GeneralCategory::LowercaseLetter
            | GeneralCategory::TitlecaseLetter
            | GeneralCategory::ModifierLetter
            | GeneralCategory::OtherLetter
    )
}

fn is_mark(c: char) -> bool {
    let cat = CodePointMapData::<GeneralCategory>::new().get(c);
    matches!(
        cat,
        GeneralCategory::NonspacingMark
            | GeneralCategory::SpacingMark
            | GeneralCategory::EnclosingMark
    )
}

fn is_number(c: char) -> bool {
    let cat = CodePointMapData::<GeneralCategory>::new().get(c);
    matches!(
        cat,
        GeneralCategory::DecimalNumber
            | GeneralCategory::LetterNumber
            | GeneralCategory::OtherNumber
    )
}

fn is_word_start(c: char) -> bool {
    is_letter(c) || is_number(c)
}

fn is_word_cont(c: char) -> bool {
    is_letter(c) || is_mark(c) || is_number(c)
}

fn transform_text_case(text: &str, text_case: TextCase, continues: bool) -> String {
    match text_case {
        TextCase::Upper => text.to_uppercase(),
        TextCase::Lower => text.to_lowercase(),
        TextCase::Title => {
            let mut out = String::with_capacity(text.len());
            let mut chars = text.char_indices().peekable();
            if continues {
                let mut rest_end = 0;
                while let Some(&(idx, c)) = chars.peek() {
                    if is_word_cont(c) {
                        rest_end = idx + c.len_utf8();
                        chars.next();
                    } else {
                        break;
                    }
                }
                if rest_end > 0 {
                    out.push_str(&text[..rest_end].to_lowercase());
                }
            }
            while let Some((idx, c)) = chars.next() {
                if is_word_start(c) {
                    for uc in c.to_uppercase() {
                        out.push(uc);
                    }
                    let tail_start = idx + c.len_utf8();
                    let mut tail_end = tail_start;
                    while let Some(&(nidx, nc)) = chars.peek() {
                        if is_word_cont(nc) {
                            tail_end = nidx + nc.len_utf8();
                            chars.next();
                        } else {
                            break;
                        }
                    }
                    if tail_end > tail_start {
                        out.push_str(&text[tail_start..tail_end].to_lowercase());
                    }
                } else {
                    out.push(c);
                }
            }
            out
        }
        TextCase::Original => text.to_owned(),
    }
}

fn continues_word(units: &[u16], index: usize) -> bool {
    if index == 0 {
        return false;
    }
    let start = index.saturating_sub(2);
    let s = String::from_utf16_lossy(&units[start..index]);
    s.chars().next_back().is_some_and(is_word_cont)
}

struct CaseSeg {
    start: usize,
    end: usize,
    text_case: TextCase,
}

fn text_case_segments(node: &SceneNode) -> Vec<CaseSeg> {
    let text_units = node.text.value().map_or(&[][..], |s| &s.0);
    let base_case = node
        .text_case
        .value()
        .copied()
        .unwrap_or(TextCase::Original);
    let mut segments: Vec<CaseSeg> = Vec::new();
    let mut add = |start: usize, end: usize, tc: TextCase| {
        if end <= start {
            return;
        }
        if let Some(prev) = segments.last_mut()
            && prev.end == start
            && prev.text_case == tc
        {
            prev.end = end;
        } else {
            segments.push(CaseSeg {
                start,
                end,
                text_case: tc,
            });
        }
    };
    let mut runs = node.style_runs.value().cloned().unwrap_or_default();
    runs.sort_by(|a, b| {
        a.start
            .partial_cmp(&b.start)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut at = 0usize;
    for run in &runs {
        let r_start = run.start.max(0.0) as usize;
        let r_end = (run.start + run.length).max(0.0) as usize;
        let start = at.max(r_start);
        let end = text_units.len().min(r_end);
        add(at, start, base_case);
        add(
            start,
            end,
            run.style.text_case.value().copied().unwrap_or(base_case),
        );
        at = at.max(end);
    }
    add(at, text_units.len(), base_case);
    segments
}

pub fn shown_text_slice(node: &SceneNode, start: usize, end: usize) -> String {
    let text_units = node.text.value().map_or(&[][..], |s| &s.0);
    // `String.prototype.slice` clamps a range past the text; a style run may start past it.
    let start = start.min(text_units.len());
    let end = end.min(text_units.len());
    let mut shown = String::new();
    for seg in text_case_segments(node) {
        let from = start.max(seg.start);
        let to = end.min(seg.end);
        if to <= from {
            continue;
        }
        let slice = String::from_utf16_lossy(&text_units[from..to]);
        shown.push_str(&transform_text_case(
            &slice,
            seg.text_case,
            continues_word(text_units, from),
        ));
    }
    shown
}

pub fn shown_text(node: &SceneNode) -> String {
    let text_units = node.text.value().map_or(&[][..], |s| &s.0);
    let no_run_case = node
        .style_runs
        .value()
        .is_none_or(|runs| runs.iter().all(|r| r.style.text_case.value().is_none()));
    if no_run_case {
        let base_case = node
            .text_case
            .value()
            .copied()
            .unwrap_or(TextCase::Original);
        return transform_text_case(&String::from_utf16_lossy(text_units), base_case, false);
    }
    shown_text_slice(node, 0, text_units.len())
}

fn text_length_pixels(length: &TextLength, font_size: f64) -> f64 {
    match length.unit {
        TextLengthUnit::Pixels => length.value,
        TextLengthUnit::Percent => (length.value / 100.0) * font_size,
    }
}

fn line_height_pixels(line_height: Option<&TextLength>, font_size: f64) -> Option<f64> {
    line_height.map(|lh| text_length_pixels(lh, font_size))
}

fn resolved_line_height(font_size: f64, line_height: Option<f64>) -> f64 {
    match line_height {
        Some(v) if v != 0.0 => v,
        _ => font_size * 1.2,
    }
}

struct TextPiece {
    from: usize,
    to: usize,
    style: Option<CharacterStyleOverride>,
}

fn text_pieces(node: &SceneNode) -> Vec<TextPiece> {
    let text_len = node.text.value().map_or(0, |s| s.0.len());
    let mut runs = node.style_runs.value().cloned().unwrap_or_default();
    runs.sort_by(|a, b| {
        a.start
            .partial_cmp(&b.start)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut pieces = Vec::new();
    let mut cursor = 0usize;
    for run in runs {
        let r_start = run.start.max(0.0) as usize;
        let r_end = (run.start + run.length).max(0.0) as usize;
        if r_start > cursor {
            pieces.push(TextPiece {
                from: cursor,
                to: r_start,
                style: None,
            });
        }
        let from = cursor.max(r_start);
        let to = r_end.min(text_len);
        if to > from {
            pieces.push(TextPiece {
                from,
                to,
                style: Some(run.style),
            });
        }
        cursor = cursor.max(to);
    }
    if cursor < text_len {
        pieces.push(TextPiece {
            from: cursor,
            to: text_len,
            style: None,
        });
    }
    pieces
}

fn style_override_attrs(
    style: &CharacterStyleOverride,
    color_space: RenderColorSpace,
    document_space: &str,
    parent_fill_opacity: Option<f64>,
    node: &SceneNode,
) -> Vec<(String, AttrVal)> {
    let mut attrs: Vec<(String, AttrVal)> = Vec::new();
    if let Some(fam) = style.font_family.value()
        && !fam.0.is_empty()
    {
        let fam_str = String::from_utf16_lossy(&fam.0);
        let formatted = sg_css::format_css_font_family(fam_str.clone()).unwrap_or(fam_str);
        attrs.push(("font-family".into(), AttrVal::Str(formatted)));
    }
    if let Some(&fs) = style.font_size.value()
        && fs != 0.0
    {
        attrs.push(("font-size".into(), AttrVal::Num(fs)));
    }
    if let Some(&fw) = style.font_weight.value()
        && fw != 0.0
    {
        attrs.push(("font-weight".into(), AttrVal::Num(fw)));
    }
    if style.italic.value().copied() == Some(true) {
        attrs.push(("font-style".into(), AttrVal::Str("italic".into())));
    }
    let node_ls = node.letter_spacing.value().cloned().unwrap_or(TextLength {
        value: 0.0,
        unit: TextLengthUnit::Percent,
    });
    let inherited = if style.font_size.value().is_some()
        && node_ls.unit == TextLengthUnit::Percent
        && node_ls.value != 0.0
    {
        Some(node_ls)
    } else {
        None
    };
    if let Some(spacing) = style.letter_spacing.value().cloned().or(inherited) {
        let fs = style
            .font_size
            .value()
            .copied()
            .unwrap_or_else(|| node.font_size.value().copied().unwrap_or(14.0));
        attrs.push((
            "letter-spacing".into(),
            AttrVal::Num(round2(text_length_pixels(&spacing, fs))),
        ));
    }
    match style.text_decoration.value().copied() {
        Some(TextDecoration::Underline) => {
            attrs.push(("text-decoration".into(), AttrVal::Str("underline".into())));
        }
        Some(TextDecoration::Strikethrough) => {
            attrs.push((
                "text-decoration".into(),
                AttrVal::Str("line-through".into()),
            ));
        }
        _ => {}
    }
    if let Some(fills) = style.fills.value()
        && let Some(visible_fill) = fills
            .iter()
            .find(|f| f.visible && f.type_ == FillType::Solid)
    {
        let alpha = round2(visible_fill.color.a * visible_fill.opacity);
        if color_space == RenderColorSpace::DisplayP3 {
            let opaque = Color {
                a: 1.0,
                ..visible_fill.color
            };
            attrs.push((
                "fill".into(),
                AttrVal::Str(format_color(&opaque, alpha, color_space, document_space)),
            ));
        } else {
            attrs.push((
                "fill".into(),
                AttrVal::Str(format_color(
                    &visible_fill.color,
                    1.0,
                    color_space,
                    document_space,
                )),
            ));
            if alpha < 1.0 {
                attrs.push(("fill-opacity".into(), AttrVal::Num(alpha)));
            }
        }
        if alpha >= 1.0 && parent_fill_opacity.is_some() {
            attrs.push(("fill-opacity".into(), AttrVal::Num(1.0)));
        }
    }
    attrs
}

fn text_stroke_attrs(
    node: &SceneNode,
    color_space: RenderColorSpace,
    document_space: &str,
) -> Vec<(String, AttrVal)> {
    let Some(stroke) = node
        .strokes
        .value()
        .and_then(|list| list.iter().find(|s| s.visible))
    else {
        return Vec::new();
    };
    let mut attrs = vec![
        (
            "stroke".into(),
            AttrVal::Str(format_solid_color(
                &stroke.color,
                1.0,
                color_space,
                document_space,
            )),
        ),
        (
            "stroke-width".into(),
            AttrVal::Num(round2(
                stroke.weight
                    * if stroke.align == SceneNodeStrokeAlign::Outside {
                        2.0
                    } else {
                        1.0
                    },
            )),
        ),
    ];
    if stroke.opacity < 1.0 {
        attrs.push((
            "stroke-opacity".into(),
            AttrVal::Num(round2(stroke.opacity)),
        ));
    }
    if stroke.align == SceneNodeStrokeAlign::Outside {
        attrs.push(("paint-order".into(), AttrVal::Str("stroke".into())));
    }
    attrs
}

fn resolve_direction(node: &SceneNode) -> TextDirection {
    node.text_direction
        .value()
        .copied()
        .filter(|&d| d != TextDirection::Auto)
        .unwrap_or(TextDirection::Ltr)
}

fn is_logical_end(node: &SceneNode, dir: TextDirection) -> bool {
    let align = node
        .text_align_horizontal
        .value()
        .copied()
        .unwrap_or(SceneNodeTextAlignHorizontal::Left);
    (dir == TextDirection::Ltr && align == SceneNodeTextAlignHorizontal::Right)
        || (dir == TextDirection::Rtl && align == SceneNodeTextAlignHorizontal::Left)
}

fn text_anchor(node: &SceneNode, dir: TextDirection) -> Option<&'static str> {
    if node.text_align_horizontal.value().copied() == Some(SceneNodeTextAlignHorizontal::Center) {
        return Some("middle");
    }
    if is_logical_end(node, dir) {
        return Some("end");
    }
    None
}

fn text_x(node: &SceneNode, dir: TextDirection) -> f64 {
    let w = node.width.value().copied().unwrap_or(0.0);
    if node.text_align_horizontal.value().copied() == Some(SceneNodeTextAlignHorizontal::Center) {
        return round2(w / 2.0);
    }
    if is_logical_end(node, dir) {
        return round2(w);
    }
    0.0
}

struct LineSpec {
    start: usize,
    end: usize,
    x: f64,
    y: f64,
}

fn run_line_height(node: &SceneNode, style: Option<&CharacterStyleOverride>) -> f64 {
    let fs = style
        .and_then(|s| s.font_size.value().copied())
        .unwrap_or_else(|| node.font_size.value().copied().unwrap_or(14.0));
    let lh = match style.and_then(|s| s.line_height.value().and_then(|v| v.as_ref())) {
        Some(lh) => Some(lh),
        None => node.line_height.value().and_then(|v| v.as_ref()),
    };
    resolved_line_height(fs, line_height_pixels(lh, fs))
}

fn line_height_span(units: &[u16], start: usize, end: usize) -> (usize, usize) {
    if end > start && units.get(end - 1) == Some(&u16::from(b'\n')) {
        let mut content_end = end - 1;
        if content_end > start && units.get(content_end - 1) == Some(&u16::from(b'\r')) {
            content_end -= 1;
        }
        if content_end > start {
            return (start, content_end);
        }
        return (end - 1, end);
    }
    if end > start {
        return (start, end);
    }
    (start.saturating_sub(1), start)
}

fn explicit_line_height(node: &SceneNode, pieces: &[TextPiece], start: usize, end: usize) -> f64 {
    let units = node.text.value().map_or(&[][..], |s| &s.0);
    let (from, to) = line_height_span(units, start, end);
    let mut height = 0.0_f64;
    let mut covered = false;
    for piece in pieces {
        let p_from = piece.from.max(from);
        let p_to = piece.to.min(to);
        if p_to <= p_from {
            continue;
        }
        covered = true;
        height = height.max(run_line_height(node, piece.style.as_ref()));
    }
    if covered {
        height
    } else {
        let fs = node.font_size.value().copied().unwrap_or(14.0);
        let lh = node.line_height.value().and_then(|v| v.as_ref());
        resolved_line_height(fs, line_height_pixels(lh, fs))
    }
}

fn explicit_newline_lines(node: &SceneNode, x: f64, first_baseline: f64) -> Option<Vec<LineSpec>> {
    let units = node.text.value().map_or(&[][..], |s| &s.0);
    let lf = u16::from(b'\n');
    if !units.contains(&lf) {
        return None;
    }
    let pieces = text_pieces(node);
    let mut lines = Vec::new();
    let mut start = 0usize;
    let mut y = first_baseline;
    let parts: Vec<&[u16]> = units.split(|&u| u == lf).collect();
    for (index, part) in parts.iter().enumerate() {
        let ends_with_break = index + 1 < parts.len();
        let end = start + part.len() + usize::from(ends_with_break);
        if index > 0 {
            y += explicit_line_height(node, &pieces, start, end);
        }
        lines.push(LineSpec { start, end, x, y });
        start = end;
    }
    Some(lines)
}

/// The left and right edges of the characters from `from` to `to` that have glyphs.
fn span_edges(line: &SvgTextLine, from: usize, to: usize) -> Option<SvgCharacterEdges> {
    let mut left = f64::INFINITY;
    let mut right = f64::NEG_INFINITY;
    for index in from..to {
        let Some(edges) = line.character(index) else {
            continue;
        };
        left = left.min(edges.left);
        right = right.max(edges.right);
    }
    (left <= right).then_some(SvgCharacterEdges { left, right })
}

/// `sameFace`: whether two fallback faces name the same family, style and file.
fn same_face(a: Option<&SvgFallbackFace>, b: Option<&SvgFallbackFace>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.family == b.family && a.style == b.style && a.file == b.file,
        _ => false,
    }
}

/// The characters of `[from, to)` cut where the face that draws them changes.
fn fallback_segments(
    line: &SvgTextLine,
    from: usize,
    to: usize,
) -> Vec<(usize, usize, Option<SvgFallbackFace>)> {
    if line.fallbacks.is_empty() {
        return vec![(from, to, None)];
    }
    let mut segments: Vec<(usize, usize, Option<SvgFallbackFace>)> = Vec::new();
    for index in from..to {
        // A character with no glyph of its own, such as the second half of a surrogate pair, goes
        // with the one before it.
        let previous = segments.last().and_then(|(_, _, face)| face.clone());
        let fallback = line.fallback(index).cloned().or_else(|| {
            if !line.has_character(index) {
                previous
            } else {
                None
            }
        });
        match segments.last_mut() {
            Some(last) if same_face(last.2.as_ref(), fallback.as_ref()) => last.1 = index + 1,
            _ => segments.push((index, index + 1, fallback)),
        }
    }
    segments
}

/// The attributes a span of `style`, drawn by `fallback` where it is not the run's own face.
fn span_attrs(
    node: &SceneNode,
    style: Option<&CharacterStyleOverride>,
    fallback: Option<&SvgFallbackFace>,
    ctx: &SvgExportContext<'_>,
    fill_opacity: Option<f64>,
) -> Vec<(String, AttrVal)> {
    let mut attrs = style.map_or_else(Vec::new, |style| {
        style_override_attrs(
            style,
            ctx.color_space,
            &ctx.document_color_space,
            fill_opacity,
            node,
        )
    });
    if let Some(face) = fallback {
        let formatted = sg_css::format_css_font_family(face.family.clone())
            .unwrap_or_else(|_| face.family.clone());
        // A spread replaces the value of a key it already names and appends the rest.
        match attrs.iter_mut().find(|(key, _)| key == "font-family") {
            Some((_, value)) => *value = AttrVal::Str(formatted),
            None => attrs.push(("font-family".into(), AttrVal::Str(formatted))),
        }
    }
    attrs
}

/// One `tspan` per style run on a laid-out line, the first span of a line at its own left edge
/// and baseline.
fn line_spans(
    node: &SceneNode,
    pieces: &[TextPiece],
    line: &SvgTextLine,
    ctx: &SvgExportContext<'_>,
    fill_opacity: Option<f64>,
) -> Vec<Option<SvgChild>> {
    let units = node.text.value().map_or(&[][..], |s| &s.0);
    // The newline that ends a line is not drawn. A CR is dropped only with that LF, so a literal
    // trailing CR stays.
    let mut end = line.end;
    if end > line.start && units.get(end - 1) == Some(&u16::from(b'\n')) {
        end -= 1;
        if end > line.start && units.get(end - 1) == Some(&u16::from(b'\r')) {
            end -= 1;
        }
    }
    let y = round2(line.y);
    let mut spans: Vec<Option<SvgChild>> = Vec::new();
    for piece in pieces {
        let from = piece.from.max(line.start);
        let to = piece.to.min(end);
        for (seg_from, seg_to, fallback) in fallback_segments(line, from, to) {
            if seg_to <= seg_from {
                continue;
            }
            let mut tspan = svg(
                "tspan",
                Vec::new(),
                vec![Some(SvgChild::Text(shown_text_slice(
                    node, seg_from, seg_to,
                )))],
            );
            // Every span starts at its left edge, in either direction, since renderers disagree
            // on which side `text-anchor` and `direction` place. Without character edges the
            // first span of a line starts at the line's left edge, and the rest follow on from it.
            let left = span_edges(line, seg_from, seg_to)
                .map(|edges| edges.left)
                .or(if spans.is_empty() { Some(line.x) } else { None });
            if let Some(left) = left {
                tspan.set_attr("x", AttrVal::Num(round2(left)));
                tspan.set_attr("y", AttrVal::Num(y));
            }
            if piece.style.is_some() || fallback.is_some() {
                for (key, value) in span_attrs(
                    node,
                    piece.style.as_ref(),
                    fallback.as_ref(),
                    ctx,
                    fill_opacity,
                ) {
                    tspan.set_attr(&key, value);
                }
            }
            spans.push(Some(SvgChild::Node(tspan)));
        }
    }
    spans
}

/// One `tspan` per style run on each laid-out line.
fn laid_out_text_spans(
    node: &SceneNode,
    lines: &[SvgTextLine],
    ctx: &SvgExportContext<'_>,
    fill_opacity: Option<f64>,
) -> Vec<Option<SvgChild>> {
    let pieces = text_pieces(node);
    let mut spans = Vec::new();
    for line in lines {
        spans.extend(line_spans(node, &pieces, line, ctx, fill_opacity));
    }
    spans
}

pub fn render_text_node(
    node: &SceneNode,
    fill_attr: Option<String>,
    ctx: &SvgExportContext<'_>,
    fill_opacity: Option<f64>,
) -> SvgNode {
    let dir = resolve_direction(node);
    // Measured lines, when the host shapes the text; without them only explicit newlines start a
    // new baseline.
    let lines = ctx.text_layout.and_then(|layout| layout(node));
    let laid_out = lines.filter(|lines| !lines.is_empty());
    let measured = laid_out.as_deref();
    let fs = node.font_size.value().copied().unwrap_or(0.0);
    let fw = node.font_weight.value().copied().unwrap_or(400.0);
    let italic = node.italic.value().copied().unwrap_or(false);
    let ls = node.letter_spacing.value().cloned().unwrap_or(TextLength {
        value: 0.0,
        unit: TextLengthUnit::Percent,
    });
    let letter_spacing = text_length_pixels(&ls, fs);

    let mut attrs: Vec<(&str, Option<AttrVal>)> = Vec::new();
    if let Some(fam) = node.font_family.value()
        && !fam.0.is_empty()
    {
        let fam_str = String::from_utf16_lossy(&fam.0);
        let formatted = sg_css::format_css_font_family(fam_str.clone()).unwrap_or(fam_str);
        attrs.push(("font-family", Some(AttrVal::Str(formatted))));
    }
    if fs != 0.0 {
        attrs.push(("font-size", Some(AttrVal::Num(fs))));
    }
    if fw != 400.0 {
        attrs.push(("font-weight", Some(AttrVal::Num(fw))));
    }
    if italic {
        attrs.push(("font-style", Some(AttrVal::Str("italic".into()))));
    }
    if let Some(fa) = fill_attr {
        attrs.push(("fill", Some(AttrVal::Str(fa))));
    }
    if let Some(fo) = fill_opacity {
        attrs.push(("fill-opacity", Some(AttrVal::Num(fo))));
    }
    // Laid-out spans each start at their own left edge, so they take no direction or anchor.
    if measured.is_none() {
        if dir == TextDirection::Rtl {
            attrs.push(("direction", Some(AttrVal::Str("rtl".into()))));
        }
        if let Some(anchor) = text_anchor(node, dir) {
            attrs.push(("text-anchor", Some(AttrVal::Str(anchor.into()))));
        }
    }
    match node.text_decoration.value().copied() {
        Some(TextDecoration::Underline) => {
            attrs.push(("text-decoration", Some(AttrVal::Str("underline".into()))));
        }
        Some(TextDecoration::Strikethrough) => {
            attrs.push(("text-decoration", Some(AttrVal::Str("line-through".into()))));
        }
        _ => {}
    }
    if letter_spacing != 0.0 {
        attrs.push(("letter-spacing", Some(AttrVal::Num(round2(letter_spacing)))));
    }

    let stroke_attrs = text_stroke_attrs(node, ctx.color_space, &ctx.document_color_space);
    let x = text_x(node, dir);
    let y = if fs != 0.0 { fs } else { 14.0 };

    let make_text_node = |mut extra_attrs: Vec<(&str, Option<AttrVal>)>,
                          children: Vec<Option<SvgChild>>| {
        // The source appends `xml:space` after every other attribute, stroke ones included.
        let space = extra_attrs
            .iter()
            .position(|(k, _)| *k == "xml:space")
            .map(|at| extra_attrs.remove(at));
        let mut t = svg("text", extra_attrs, children);
        for (k, v) in &stroke_attrs {
            t.set_attr(k, v.clone());
        }
        if let Some((k, Some(v))) = space {
            t.set_attr(k, v);
        }
        t
    };

    if let Some(lines) = measured {
        // Laid-out spans sit where the editor draws them, which keeps every space it draws.
        attrs.push(("xml:space", Some(AttrVal::Str("preserve".into()))));
        return make_text_node(attrs, laid_out_text_spans(node, lines, ctx, fill_opacity));
    }

    if let Some(lines) = explicit_newline_lines(node, x, y) {
        let pieces = text_pieces(node);
        let units = node.text.value().map_or(&[][..], |s| &s.0);
        let mut children = Vec::new();
        for line in &lines {
            let mut end = line.end;
            if end > line.start && units.get(end - 1) == Some(&u16::from(b'\n')) {
                end -= 1;
                if end > line.start && units.get(end - 1) == Some(&u16::from(b'\r')) {
                    end -= 1;
                }
            }
            let ly = round2(line.y);
            let mut first_span = true;
            for piece in &pieces {
                let from = piece.from.max(line.start);
                let to = piece.to.min(end);
                if to <= from {
                    continue;
                }
                let mut tspan = svg(
                    "tspan",
                    if first_span {
                        first_span = false;
                        vec![
                            ("x", Some(AttrVal::Num(round2(line.x)))),
                            ("y", Some(AttrVal::Num(ly))),
                        ]
                    } else {
                        Vec::new()
                    },
                    vec![Some(SvgChild::Text(shown_text_slice(node, from, to)))],
                );
                if let Some(ref style) = piece.style {
                    for (k, v) in style_override_attrs(
                        style,
                        ctx.color_space,
                        &ctx.document_color_space,
                        fill_opacity,
                        node,
                    ) {
                        tspan.set_attr(&k, v);
                    }
                }
                children.push(Some(SvgChild::Node(tspan)));
            }
            let _ = js_round;
        }
        attrs.push(("xml:space", Some(AttrVal::Str("preserve".into()))));
        return make_text_node(attrs, children);
    }

    if node.style_runs.value().is_some_and(|runs| !runs.is_empty()) {
        let pieces = text_pieces(node);
        let children: Vec<Option<SvgChild>> = pieces
            .iter()
            .map(|piece| {
                let mut tspan = svg(
                    "tspan",
                    Vec::new(),
                    vec![Some(SvgChild::Text(shown_text_slice(
                        node, piece.from, piece.to,
                    )))],
                );
                if let Some(ref style) = piece.style {
                    for (k, v) in style_override_attrs(
                        style,
                        ctx.color_space,
                        &ctx.document_color_space,
                        fill_opacity,
                        node,
                    ) {
                        tspan.set_attr(&k, v);
                    }
                }
                Some(SvgChild::Node(tspan))
            })
            .collect();
        let mut full_attrs = vec![("x", Some(AttrVal::Num(x))), ("y", Some(AttrVal::Num(y)))];
        full_attrs.extend(attrs);
        full_attrs.push(("xml:space", Some(AttrVal::Str("preserve".into()))));
        return make_text_node(full_attrs, children);
    }

    let mut full_attrs = vec![("x", Some(AttrVal::Num(x))), ("y", Some(AttrVal::Num(y)))];
    full_attrs.extend(attrs);
    make_text_node(full_attrs, vec![Some(SvgChild::Text(shown_text(node)))])
}
