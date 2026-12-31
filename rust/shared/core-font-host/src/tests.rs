use std::rc::Rc;

use scene_graph::scene::fields;
use scene_graph::types::{
    CharacterStyleOverride, Field, JsString, NodeField, NodeType, SceneNode,
    SceneNodeTextTruncation, Slot, StyleRun, TextAutoResize, TextCase, TextDirection, TextListType,
    TextParagraphStyle,
};

use crate::paragraph::glyph_advance;

use super::*;

fn text_node(content: &str, size: f64) -> SceneNode {
    let mut node = fields::empty_node();
    fields::set(&mut node, NodeField::Type(Slot::Value(NodeType::Text)));
    node.text = Field::Value(JsString::from(content));
    node.font_size = Field::Value(size);
    node.font_family = Field::Value(JsString::from("Inter"));
    node.font_weight = Field::Value(400.0);
    node.width = Field::Value(200.0);
    node.text_auto_resize = Field::Value(TextAutoResize::None);
    node
}

fn host() -> FontHost {
    FontHost::new().expect("the bundled fonts read")
}

#[test]
fn measures_bundled_inter_text() {
    let measured = host()
        .measure_text(&text_node("Hello", 14.0), None)
        .expect("text in a loaded face measures");
    assert!(measured.width > 0.0, "width {measured:?}");
    assert!(measured.height > 0.0, "height {measured:?}");
    // Inter's line at 14 with auto leading rounds to a whole pixel.
    assert_eq!(measured.height, measured.height.round(), "{measured:?}");
}

#[test]
fn a_family_with_no_loaded_face_keeps_the_estimate() {
    let mut unknown = text_node("Hello", 14.0);
    unknown.font_family = Field::Value(JsString::from("No Such Family"));
    assert!(
        host().measure_text(&unknown, None).is_none(),
        "a face that is not loaded measures nothing, as isNodeFontLoaded answers"
    );
}

#[test]
fn a_style_that_is_not_loaded_keeps_the_estimate_until_its_file_loads() {
    let mut bold = text_node("Hello", 14.0);
    bold.font_weight = Field::Value(700.0);
    let mut host = host();
    assert!(host.measure_text(&bold, None).is_none());
    assert!(host.load_bundled("Inter", "Bold").expect("the file reads"));
    assert!(host.measure_text(&bold, None).is_some());
}

#[test]
fn measurement_is_stable_across_builds() {
    let node = text_node("Hello", 14.0);
    let first = host().measure_text(&node, None).expect("measures");
    let second = host().measure_text(&node, None).expect("measures");
    assert_eq!(first, second);
}

#[test]
fn wraps_at_the_max_width() {
    let host = host();
    let text = "The quick brown fox jumps over the lazy dog";
    let natural = host
        .measure_text(&text_node(text, 14.0), None)
        .expect("measures");
    let narrow = host
        .measure_text(&text_node(text, 14.0), Some(50.0))
        .expect("measures");
    assert!(narrow.height > natural.height, "{narrow:?} vs {natural:?}");
    assert!(narrow.width <= 50.0, "{narrow:?}");
}

#[test]
fn lays_out_a_weight_from_the_catalog() {
    let mut host = host();
    host.load_bundled("Inter", "Bold").expect("the file reads");
    let mut bold = text_node("Hello", 14.0);
    bold.font_weight = Field::Value(700.0);
    let regular = host
        .measure_text(&text_node("Hello", 14.0), None)
        .expect("measures");
    let bold = host.measure_text(&bold, None).expect("measures");
    assert!(bold.width > regular.width, "{bold:?} vs {regular:?}");
}

#[test]
fn shaped_lines_follow_the_paragraph_lines() {
    let host = host();
    let lines = host
        .shaped_lines(&text_node("ab\ncd", 14.0))
        .expect("shapes");
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0].text_range_first, 0);
    assert!(lines[0].runs.iter().any(|run| run.glyphs.len() >= 2));
    assert!(lines[1].baseline > lines[0].baseline);
    assert_eq!(lines[1].runs[0].utf8_starts[0], 3);
}

#[test]
fn shaped_runs_carry_utf8_offsets() {
    let host = host();
    let lines = host.shaped_lines(&text_node("éa", 14.0)).expect("shapes");
    let starts: Vec<usize> = lines[0]
        .runs
        .iter()
        .flat_map(|run| run.utf8_starts.iter().copied())
        .collect();
    assert!(starts.contains(&0) && starts.contains(&2), "{starts:?}");
}

#[test]
fn cases_the_shown_text() {
    let mut node = text_node("Hello world", 14.0);
    node.text_case = Field::Value(TextCase::Upper);
    assert_eq!(shown_text(&node), "HELLO WORLD");
    node.text_case = Field::Value(TextCase::Title);
    assert_eq!(shown_text(&node), "Hello World");
    node.text_case = Field::Value(TextCase::Lower);
    assert_eq!(shown_text(&node), "hello world");
}

#[test]
fn truncates_to_the_lines_a_fixed_height_holds() {
    let mut node = text_node("one\ntwo\nthree\nfour", 14.0);
    node.text_truncation = Field::Value(SceneNodeTextTruncation::Ending);
    node.height = Field::Value(40.0);
    let measured = host().measure_text(&node, None).expect("measures");
    let single = host()
        .measure_text(&text_node("one", 14.0), None)
        .expect("measures");
    assert!(measured.height < single.height * 4.0, "{measured:?}");
}

#[test]
fn measures_a_right_to_left_text() {
    let mut node = text_node("سلام", 14.0);
    node.font_family = Field::Value(JsString::from("Noto Naskh Arabic"));
    node.text_direction = Field::Value(TextDirection::Rtl);
    let mut host = host();
    assert!(
        host.measure_text(&node, None).is_none(),
        "the Arabic face is not loaded at start"
    );
    assert!(
        host.load_bundled("Noto Naskh Arabic", "Regular")
            .expect("the file reads")
    );
    let measured = host.measure_text(&node, None).expect("measures");
    assert!(measured.width > 0.0 && measured.height > 0.0);
}

/// No font is asked for a character of no script that has a fallback, so its box stays and the text
/// takes the height of its lines, not the one its layer had before. A character that waits for the
/// font of its script leaves the text unmeasured, and the layer keeps what it has.
#[test]
fn measures_a_text_with_a_character_no_font_has() {
    let host = host();
    let height = |text: &str| {
        let mut node = text_node(text, 14.0);
        node.height = Field::Value(40.0);
        node.text_auto_resize = Field::Value(TextAutoResize::Height);
        host.measure_text(&node, None).map(|size| size.height)
    };
    let line = height("ab").expect("measures");
    assert_eq!(line, 17.0, "Inter at 14");
    assert_eq!(height("a\u{FFFD}b"), Some(line));
    assert_eq!(height("a\u{13000}b"), Some(line));
    assert_eq!(height("a\u{FFFF}\nb"), Some(line * 2.0));
    let thai = "a\u{FFFD}\u{0E01}";
    assert_eq!(height(thai), None);
    crate::know_lost_fonts(|family| family == "Noto Sans Hebrew");
    assert_eq!(height(thai), None);
    crate::know_lost_fonts(|family| family == "Noto Sans Thai");
    assert_eq!(height(thai), Some(line));
}

#[test]
fn a_non_text_layer_measures_nothing() {
    let mut node = text_node("Hello", 14.0);
    fields::set(&mut node, NodeField::Type(Slot::Value(NodeType::Frame)));
    assert!(host().measure_text(&node, None).is_none());
}

#[test]
fn empty_text_measures_nothing() {
    assert!(host().measure_text(&text_node("", 14.0), None).is_none());
}

#[test]
fn installs_as_the_layout_measurer() {
    use core_text::measure;
    let host = Rc::new(host());
    assert!(measure::current().is_none());
    let guard = host.install();
    assert!(measure::current().is_some());
    drop(guard);
    assert!(measure::current().is_none());
}

/// A list item paragraph at `level`, of `list_type`.
fn list_paragraph(list_type: TextListType, level: f64) -> TextParagraphStyle {
    TextParagraphStyle {
        indentation: level,
        list_spacing: Field::Absent,
        list_type,
        paragraph_indent: Field::Absent,
        paragraph_spacing: Field::Absent,
    }
}

fn list_node(content: &str, paragraphs: Vec<TextParagraphStyle>) -> SceneNode {
    let mut node = text_node(content, 13.0);
    node.text_paragraphs = Field::Value(paragraphs);
    node.text_auto_resize = Field::Value(TextAutoResize::Height);
    node
}

#[test]
fn paragraphs_split_at_every_newline_with_one_after_the_last() {
    let units: Vec<u16> = "one\ntwo\n".encode_utf16().collect();
    let ranges = blocks::text_paragraph_ranges(&units);
    assert_eq!(ranges.len(), 3, "{ranges:?}");
    assert_eq!((ranges[0].start, ranges[0].end), (0, 3));
    assert_eq!((ranges[1].start, ranges[1].end), (4, 7));
    assert_eq!((ranges[2].start, ranges[2].end), (8, 8));
}

#[test]
fn list_items_number_each_level_and_mark_bullets() {
    let units: Vec<u16> = "one\ntwo\nthree".encode_utf16().collect();
    let paragraphs = vec![
        list_paragraph(TextListType::Unordered, 1.0),
        list_paragraph(TextListType::Ordered, 1.0),
        list_paragraph(TextListType::Ordered, 1.0),
    ];
    let items = blocks::text_list_items(&units, &paragraphs).expect("list items");
    assert_eq!(items.len(), 3, "{items:?}");
    assert_eq!(items[0].marker, "\u{2022}");
    assert_eq!(items[1].marker, "1.");
    assert_eq!(items[2].marker, "2.");
    assert_eq!(items[0].group_start, 0.0);
    // The other list type starts a group of its own.
    assert_eq!(items[1].group_start, 1.0);
    assert_eq!(blocks::top_level_number_digits(&items), 1);
}

#[test]
fn a_plain_paragraph_between_items_restarts_the_count() {
    let units: Vec<u16> = "one\ntwo\nthree".encode_utf16().collect();
    let paragraphs = vec![
        list_paragraph(TextListType::Ordered, 1.0),
        scene_graph::text_paragraphs::PLAIN_PARAGRAPH,
        list_paragraph(TextListType::Ordered, 1.0),
    ];
    let items = blocks::text_list_items(&units, &paragraphs).expect("list items");
    assert_eq!(items.len(), 2, "{items:?}");
    assert_eq!(items[1].marker, "1.");
    assert!(items[1].starts_list);
    assert_eq!(items[1].group_start, 2.0);
}

#[test]
fn a_deeper_item_leaves_the_count_above_it_running() {
    let units: Vec<u16> = "one\ntwo\nthree".encode_utf16().collect();
    let paragraphs = vec![
        list_paragraph(TextListType::Ordered, 1.0),
        list_paragraph(TextListType::Ordered, 2.0),
        list_paragraph(TextListType::Ordered, 1.0),
    ];
    let items = blocks::text_list_items(&units, &paragraphs).expect("list items");
    assert_eq!(items[2].marker, "2.");
}

#[test]
fn a_fractional_level_counts_under_a_property_of_its_own() {
    let units: Vec<u16> = "one
two"
    .encode_utf16()
    .collect();
    let paragraphs = vec![
        list_paragraph(TextListType::Ordered, 1.5),
        list_paragraph(TextListType::Ordered, 1.5),
    ];
    // `counts[0.5]` is a property of the JS array, kept beside the elements by length changes.
    let items = blocks::text_list_items(&units, &paragraphs).expect("list items");
    assert_eq!(items.len(), 2, "{items:?}");
    assert_eq!(items[1].marker, "2.");
}

#[test]
fn lists_lay_out_one_paragraph_per_item_with_a_marker_beside_it() {
    let host = host();
    let node = list_node(
        "bullet item\nordered item",
        vec![
            list_paragraph(TextListType::Unordered, 1.0),
            list_paragraph(TextListType::Ordered, 1.0),
        ],
    );
    let mut layout = host
        .layout(&node, &ParagraphOptions::default())
        .expect("the list lays out");
    layout
        .layout(host.faces(), 210.0)
        .expect("the list lays out");
    assert_eq!(layout.blocks.len(), 2, "{:?}", layout.blocks.len());
    let first = &layout.blocks[0];
    let second = &layout.blocks[1];
    // The list's first character sets the indent: one level of 1.5 em at 13.
    assert!((first.inset - 19.5).abs() < 1e-6, "{}", first.inset);
    assert_eq!(first.space_before, 0.0);
    assert!(first.marker.is_some(), "a bullet");
    assert!(second.marker.as_ref().is_some_and(|marker| marker.number));
    let marker = first.marker.as_ref().expect("a bullet");
    assert!(marker.x < first.x, "the marker stands before the text");
    assert!(marker.paragraph.longest_line() > 0.0);
    assert!(layout.height() > 0.0);
}

#[test]
fn an_ordered_list_widens_its_indent_by_its_digits() {
    let host = host();
    let mut ordered = list_node(
        "one\ntwo\nthree",
        vec![
            list_paragraph(TextListType::Ordered, 1.0),
            list_paragraph(TextListType::Ordered, 1.0),
            list_paragraph(TextListType::Ordered, 1.0),
        ],
    );
    ordered.font_size = Field::Value(13.0);
    let layout = host
        .layout(&ordered, &ParagraphOptions::default())
        .expect("the list lays out");
    let inset = layout.blocks[0].inset;
    assert!((inset - 19.5).abs() < 1e-6, "one digit adds none: {inset}");
}

#[test]
fn a_hanging_list_moves_its_items_back_by_one_level() {
    let host = host();
    let mut node = list_node(
        "bullet item",
        vec![list_paragraph(TextListType::Unordered, 1.0)],
    );
    node.hanging_list = Field::Value(true);
    let layout = host
        .layout(&node, &ParagraphOptions::default())
        .expect("the list lays out");
    assert!(
        layout.blocks[0].inset.abs() < 1e-6,
        "{}",
        layout.blocks[0].inset
    );
}

#[test]
fn a_paragraph_spacing_lays_out_as_blocks() {
    let host = host();
    let mut node = text_node("one\ntwo", 13.0);
    node.text_auto_resize = Field::Value(TextAutoResize::Height);
    node.paragraph_spacing = Field::Value(8.0);
    let mut layout = host
        .layout(&node, &ParagraphOptions::default())
        .expect("the blocks lay out");
    layout
        .layout(host.faces(), 200.0)
        .expect("the blocks lay out");
    assert_eq!(layout.blocks.len(), 2);
    assert!((layout.blocks[1].space_before - 8.0).abs() < 1e-6);
}

#[test]
fn a_glyphs_advance_comes_from_the_loaded_face() {
    let host = host();
    let digit = glyph_advance(host.faces(), "Inter", "Regular", 48, 14.0);
    assert!(digit.is_some_and(|width| width > 0.0), "{digit:?}");
    assert!(
        glyph_advance(host.faces(), "No Such Family", "Regular", 48, 14.0).is_none(),
        "a family that is not loaded has no glyph"
    );
}

#[test]
fn the_drawn_style_key_follows_the_loaded_faces() {
    let host = host();
    assert_eq!(
        host.faces().drawn_style_key("Inter", 700.0, false, "Bold"),
        "Regular",
        "the nearest loaded weight, as loadedFace picks it"
    );
    assert_eq!(
        host.faces()
            .drawn_style_key("No Such Family", 700.0, false, "Bold"),
        "Bold",
        "the asked key when nothing is loaded"
    );
}

/// The support rules of `getTextOutlineSupport` on the bundled faces, without a paragraph.
#[test]
fn outlines_supported_text_and_refuses_what_it_cannot() {
    let face = host();
    let faces = face.faces();
    assert!(text_outline_supported(faces, &text_node("Hello", 14.0)));
    assert!(!text_outline_supported(faces, &text_node("", 14.0)));
    // A character Inter has no glyph for: missing-glyph, as the TS refuses a face's .notdef.
    assert!(!text_outline_supported(faces, &text_node("Hi 漢", 14.0)));
    // A complex script is refused before any glyph is looked up.
    assert!(!text_outline_supported(faces, &text_node("مرحبا", 14.0)));
    let mut shape = fields::empty_node();
    fields::set(
        &mut shape,
        NodeField::Type(Slot::Value(NodeType::Rectangle)),
    );
    assert!(!text_outline_supported(faces, &shape));
    // A face that is not loaded is missing-font.
    let mut unloaded = text_node("Hello", 14.0);
    unloaded.font_family = Field::Value(JsString::from("Geist"));
    assert!(!text_outline_supported(faces, &unloaded));
}

#[test]
fn reads_a_glyph_outline_and_its_coverage() {
    let face = host();
    let faces = face.faces();
    assert!(font_has_glyph(faces, "Inter", "Regular", 'A'));
    assert!(!font_has_glyph(faces, "Inter", "Regular", '漢'));
    let commands = glyph_outline(faces, "Inter", "Regular", &[], 36).expect("glyph 36 draws");
    assert!(commands.len() > 2, "{}", commands.len());
    assert!(commands.iter().any(|command| command.kind == 1), "a move");
    // The face's outline is in font units, so Inter's 2816 units per em scale it up.
    let width = faces
        .typeface("Inter", "Regular")
        .and_then(|face| face.units_per_em())
        .expect("upem");
    assert!(width > 0);
}

fn outline_text_node(content: &str) -> SceneNode {
    let mut node = text_node(content, 32.0);
    node.width = Field::Value(1000.0);
    node.height = Field::Value(100.0);
    node
}

fn outline_line_count(faces: &Faces, node: &SceneNode) -> usize {
    let layout = text_node_to_outline_layout(faces, node).expect("outline layout");
    let mut ys: Vec<u64> = layout
        .glyphs
        .iter()
        .map(|glyph| glyph.y.to_bits())
        .collect();
    ys.sort_unstable();
    ys.dedup();
    ys.len()
}

fn outline_one_line_width(faces: &Faces, mut node: SceneNode) -> f64 {
    node.text_auto_resize = Field::Value(TextAutoResize::WidthAndHeight);
    text_node_to_outline_layout(faces, &node)
        .expect("outline layout")
        .width
}

/// Ports the four cases of `packages/core/tests/text/outlines.test.ts`: wrapping without style
/// runs, kerning-aware wrapping, weight-aware wrapping, and letter-spacing wrapping.
#[test]
fn outline_layout_wraps_by_advances_kerning_weight_and_letter_spacing() {
    use scene_graph::types::{TextLength, TextLengthUnit};

    let mut host = host();
    host.load_bundled("Inter", "Bold")
        .expect("Inter Bold loads");
    let faces = host.faces();

    // 1. wraps text without style runs at its width
    let mut wrapped = outline_text_node("Hello world");
    wrapped.width = Field::Value(100.0);
    wrapped.text_auto_resize = Field::Value(TextAutoResize::Height);
    let mut unwrapped = outline_text_node("Hello world");
    unwrapped.text_auto_resize = Field::Value(TextAutoResize::WidthAndHeight);
    assert_eq!(outline_line_count(faces, &wrapped), 2);
    assert_eq!(
        text_node_to_outline_layout(faces, &wrapped)
            .expect("wrapped")
            .glyphs
            .len(),
        text_node_to_outline_layout(faces, &unwrapped)
            .expect("unwrapped")
            .glyphs
            .len()
    );

    // 2. keeps a kerned line that fits on one line
    let width = outline_one_line_width(faces, outline_text_node("AVAVAVAV"));
    let unkerned = 8.0
        * 0.5
        * (outline_one_line_width(faces, outline_text_node("AA"))
            + outline_one_line_width(faces, outline_text_node("VV")));
    assert!(unkerned > width, "{unkerned} should exceed {width}");
    let mut kerned = outline_text_node("AVAVAVAV");
    kerned.width = Field::Value(width);
    kerned.text_auto_resize = Field::Value(TextAutoResize::Height);
    assert_eq!(outline_line_count(faces, &kerned), 1);

    // 3. wraps by the advances of the text face
    let regular = outline_one_line_width(faces, outline_text_node("Hello world"));
    let mut bold_probe = outline_text_node("Hello world");
    bold_probe.font_weight = Field::Value(700.0);
    let bold = outline_one_line_width(faces, bold_probe);
    assert!(
        bold > regular,
        "bold {bold} should exceed regular {regular}"
    );
    let mid = (regular + bold) / 2.0;
    let mut reg_node = outline_text_node("Hello world");
    reg_node.width = Field::Value(mid);
    reg_node.text_auto_resize = Field::Value(TextAutoResize::Height);
    let mut bold_node = outline_text_node("Hello world");
    bold_node.font_weight = Field::Value(700.0);
    bold_node.width = Field::Value(mid);
    bold_node.text_auto_resize = Field::Value(TextAutoResize::Height);
    assert_eq!(outline_line_count(faces, &reg_node), 1);
    assert_eq!(outline_line_count(faces, &bold_node), 2);

    // 4. wraps by letter spacing
    let spaced_width = outline_one_line_width(faces, outline_text_node("Hello world")) + 4.0;
    let mut plain = outline_text_node("Hello world");
    plain.width = Field::Value(spaced_width);
    plain.text_auto_resize = Field::Value(TextAutoResize::Height);
    let mut spaced = outline_text_node("Hello world");
    spaced.width = Field::Value(spaced_width);
    spaced.text_auto_resize = Field::Value(TextAutoResize::Height);
    spaced.letter_spacing = Field::Value(TextLength {
        value: 2.0,
        unit: TextLengthUnit::Pixels,
    });
    assert_eq!(outline_line_count(faces, &plain), 1);
    assert_eq!(outline_line_count(faces, &spaced), 2);
}

#[test]
fn outline_layout_aligns_horizontally_and_vertically_across_hard_lines() {
    use scene_graph::types::{
        SceneNodeTextAlignHorizontal, TextAlignVertical, TextLength, TextLengthUnit,
    };

    let host = host();
    let faces = host.faces();
    let mut node = outline_text_node("Hi\nThere");
    node.font_size = Field::Value(20.0);
    node.line_height = Field::Value(Some(TextLength {
        value: 30.0,
        unit: TextLengthUnit::Pixels,
    }));
    node.width = Field::Value(200.0);
    node.height = Field::Value(120.0);
    node.text_auto_resize = Field::Value(TextAutoResize::WidthAndHeight);
    node.text_align_horizontal = Field::Value(SceneNodeTextAlignHorizontal::Center);
    node.text_align_vertical = Field::Value(TextAlignVertical::Center);

    let layout = text_node_to_outline_layout(faces, &node).expect("layout");
    // 2 lines * 30 px line height = 60 px content height; centered in 120 px -> yOffset = 30.
    assert_eq!(layout.height, 60.0);
    assert_eq!(layout.glyphs[0].y, 60.0);
    assert_eq!(layout.glyphs.last().expect("last glyph").y, 90.0);
    // "Hi" is narrower than 200 px, so CENTER shifts its first glyph to x > 0.
    assert!(
        layout.glyphs[0].x > 0.0,
        "centered x {}",
        layout.glyphs[0].x
    );
}

#[test]
fn measure_text_with_font_matches_glyph_advances_for_item_12() {
    let host = host();
    // InterVariable.ttf upem=2048; "Item 12" advances sum to 6866 -> 6866 * 14 / 2048 = 46.9355... -> ceil 47.
    let item12 = host
        .measure_text_with_font(&text_node("Item 12", 14.0), None)
        .expect("Inter Regular measures");
    assert_eq!(
        item12,
        TextSize {
            width: 47.0,
            height: 17.0,
        }
    );
    let hi = host
        .measure_text_with_font(&text_node("Hi", 14.0), None)
        .expect("Inter Regular measures");
    assert_eq!(
        hi,
        TextSize {
            width: 14.0,
            height: 17.0,
        }
    );
    let wrapped = host
        .measure_text_with_font(&text_node("Item 12", 14.0), Some(20.0))
        .expect("wrapping measures");
    assert_eq!(
        wrapped,
        TextSize {
            width: 20.0,
            height: 51.0,
        }
    );
    let mut missing = text_node("Item 12", 14.0);
    missing.font_family = Field::Value(JsString::from("No Such Family"));
    assert!(host.measure_text_with_font(&missing, None).is_none());
}

/// The rows of ink a layout draws at 2x on white, as (first, last) of each band.
fn ink_bands(layout: &crate::layout::TextLayout) -> Vec<(i32, i32)> {
    let (width, height) = (420, 140);
    let mut surface =
        skia_safe::surfaces::raster_n32_premul((width, height)).expect("a small surface");
    let canvas = surface.canvas();
    canvas.clear(skia_safe::Color::WHITE);
    canvas.scale((2.0, 2.0));
    layout.draw(canvas, 0.0, 0.0);
    let pixels = surface.peek_pixels().expect("raster pixels");
    let mut bands: Vec<(i32, i32)> = Vec::new();
    for y in 0..height {
        if !(0..width).any(|x| pixels.get_color((x, y)).r() < 128) {
            continue;
        }
        match bands.last_mut() {
            Some(band) if band.1 + 1 == y => band.1 = y,
            _ => bands.push((y, y)),
        }
    }
    bands
}

/// The bands are the ones TS's `TextLayout.draw` paints for the same text (CanvasKit 0.41.1, the
/// text at the origin in the grey of the recording): a heading over body text, whose lines stand
/// where they are placed.
#[test]
fn lines_of_different_heights_are_drawn_where_they_are_placed() {
    let mut host = host();
    assert!(host.load_bundled("Inter", "Bold").expect("the file reads"));
    let mut node = text_node(
        "Heading\nThe body of the text runs over two or three lines here",
        14.0,
    );
    node.height = Field::Value(120.0);
    // A new layer's own setting: Inter's display cuts at 24 are a little lower.
    node.optical_size_from_font_size = Field::Value(true);
    node.style_runs = Field::Value(vec![StyleRun {
        start: 0.0,
        length: 7.0,
        style: CharacterStyleOverride {
            font_size: Field::Value(24.0),
            font_weight: Field::Value(700.0),
            ..CharacterStyleOverride::default()
        },
    }]);
    let options = ParagraphOptions {
        half_leading: true,
        color: Some(skia_safe::Color4f::new(0.1, 0.1, 0.1, 1.0)),
        ..ParagraphOptions::default()
    };
    let layout = host.layout(&node, &options).expect("the text lays out");
    assert_eq!(ink_bands(&layout), vec![(10, 55), (60, 86), (94, 114)]);
}

#[test]
fn a_dropped_thread_state_lets_its_measurer_go() {
    struct Probe;
    impl core_text::measure::TextMeasurer for Probe {
        fn measure(&self, _: &SceneNode, _: Option<f64>) -> Option<core_text::measure::TextSize> {
            None
        }
    }
    let measurer: Rc<dyn core_text::measure::TextMeasurer> = Rc::new(Probe);
    let held = Rc::downgrade(&measurer);
    drop(SharedState {
        host: None,
        guard: Some(core_text::measure::install(measurer)),
    });
    assert!(held.upgrade().is_none());
}

#[test]
fn a_font_file_has_one_typeface() {
    let id = || {
        let host = host();
        host.faces().families[0].typefaces[0].1.unique_id()
    };
    assert_eq!(id(), id());
    let elsewhere = std::thread::scope(|scope| scope.spawn(id).join());
    assert_eq!(id(), elsewhere.expect("a typeface"), "on another thread");
}
