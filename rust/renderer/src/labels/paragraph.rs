//! The label paragraphs of `canvas/labels/paragraph-cache.ts`: one line, an ellipsis past the
//! label's width, left-aligned with the node's text direction, drawn as SkParagraph lays it out.

use core_font_host::{DEFAULT_FONT_FAMILY, EMOJI_METRICS_FAMILY, Faces, SECTION_TITLE_FONT_FAMILY};
use skia_safe::Color4f;
use skia_safe::font_style::{FontStyle, Slant, Weight, Width};
use skia_safe::textlayout::{
    Paragraph, ParagraphBuilder, ParagraphStyle, TextAlign, TextDirection, TextStyle,
};

use core_text::detect_text_direction;

/// `ELLIPSIS` (`core/src/text/ellipsis.ts`).
pub const ELLIPSIS: &str = "…";

/// A label laid out at its own width, ready to draw.
pub struct LabelParagraph {
    pub paragraph: Paragraph,
    pub width: f64,
    pub height: f64,
}

/// `faceLoadKey(weight)` (`scene-graph/src/font-style.ts`): the style key a weight names.
fn face_load_key(weight: f64) -> &'static str {
    match weight.round() as i64 {
        100 => "Thin",
        200 => "ExtraLight",
        300 => "Light",
        500 => "Medium",
        600 => "SemiBold",
        700 => "Bold",
        800 => "ExtraBold",
        900 => "Black",
        _ => "Regular",
    }
}

/// `labelFontFamilies(weight)` (`paragraph-cache.ts:24`): semibold labels ask for the section
/// titles' face first, the rest for Inter.
fn label_font_families(faces: &Faces, weight: f64) -> Vec<String> {
    // `resolveParagraphFontFamilies(DEFAULT_FONT_FAMILY, ...)`: the family CanvasKit is asked
    // for, then the emoji metrics face.
    let mut families = vec![
        faces.render_family(DEFAULT_FONT_FAMILY, face_load_key(weight)),
        EMOJI_METRICS_FAMILY.to_owned(),
    ];
    let mut seen: Vec<String> = Vec::new();
    families.retain(|family| {
        if seen.contains(family) {
            return false;
        }
        seen.push(family.clone());
        true
    });
    if weight >= 600.0 {
        let mut with_title = vec![SECTION_TITLE_FONT_FAMILY.to_owned()];
        with_title.extend(families);
        with_title
    } else {
        families
    }
}

/// `buildEntry`/`use` (`paragraph-cache.ts:46`): the label's paragraph laid out at
/// `max(1, maxWidth)`, its visible width `min(longestLine, width)` and its height.
pub fn build_label_paragraph(
    faces: &Faces,
    units: &[u16],
    font_size: f64,
    max_width: f64,
    color: Color4f,
    weight: f64,
) -> Result<LabelParagraph, String> {
    let text = String::from_utf16(units)
        .map_err(|error| format!("the label holds a lone surrogate: {error}"))?;
    let families = label_font_families(faces, weight);
    let mut text_style = TextStyle::new();
    // CanvasKit rounds a paragraph colour to 8 bits (`SkColor4f::toSkColor`); `to_color` truncates.
    text_style.set_color(crate::color4f_to_sk_color(color));
    text_style.set_font_size(font_size as f32);
    text_style.set_font_style(FontStyle::new(
        Weight::from(weight.round() as i32),
        Width::NORMAL,
        Slant::Upright,
    ));
    text_style.set_font_families(&families);
    let mut style = ParagraphStyle::new();
    style.set_max_lines(1usize);
    style.set_ellipsis(ELLIPSIS);
    style.set_text_direction(if detect_text_direction(units) == "RTL" {
        TextDirection::RTL
    } else {
        TextDirection::LTR
    });
    style.set_text_align(TextAlign::Left);
    style.set_text_style(&text_style);
    let mut builder = ParagraphBuilder::new(&style, faces.collection(false));
    builder.push_style(&text_style);
    builder.add_text(&text);
    let mut paragraph = builder.build();
    let width = max_width.max(1.0);
    paragraph.layout(width as f32);
    let longest = f64::from(paragraph.longest_line());
    Ok(LabelParagraph {
        width: longest.min(width),
        height: f64::from(paragraph.height()),
        paragraph,
    })
}

/// `canvas.drawParagraph(paragraph, x, y)`.
pub fn draw_label_paragraph(paragraph: &Paragraph, canvas: &skia_safe::Canvas, x: f64, y: f64) {
    paragraph.paint(canvas, skia_safe::Point::new(x as f32, y as f32));
}
