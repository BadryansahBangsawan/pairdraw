//! `applyGridPlacement`, `applyContainerLayout`, `applyWrappedAlignContent` and `applyFlowSizing`
//! (`import/flow.ts`): how CSS lays an element and its children out, mapped onto auto layout.
//! Each writes the layer's fields in place, silently, as the TS functions do.

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::types::{
    AxisSizingMode, GridPosition, GridTrack, GridTrackSizing, JsString, LayoutAlign,
    LayoutAlignSelf, LayoutCounterAlign, LayoutMode, LayoutWrap, NodeField, NodePatch, NodeType,
    SceneNode, SceneNodeCounterAxisAlignContent, SceneNodeLayoutPositioning, Slot, TextAutoResize,
};
use sg_css::{
    parse_css_align_items, parse_css_flex_direction, parse_css_justify_content, parse_css_number,
    split_css_value,
};

use crate::js;
use crate::read::R;

/// `FlowKind`.
#[derive(Clone, Copy, PartialEq)]
pub enum Flow {
    Block,
    Flex,
    Grid,
    Inline,
}

impl Flow {
    pub fn parse(text: &str) -> Option<Flow> {
        match text {
            "block" => Some(Flow::Block),
            "flex" => Some(Flow::Flex),
            "grid" => Some(Flow::Grid),
            "inline" => Some(Flow::Inline),
            _ => None,
        }
    }
}

/// `ParentFlow`: a flow, or none at the top of the page.
#[derive(Clone, Copy, PartialEq)]
pub enum ParentFlow {
    None,
    Of(Flow),
}

/// `pickStyle(style, property)`.
fn pick(style: &JsObject, property: &str) -> Option<String> {
    match style.get(property) {
        Some(JsValue::String(units)) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

/// `parseCSSNumber(value)`.
fn css_number(value: Option<String>) -> Option<f64> {
    parse_css_number(value).ok().flatten()
}

/// `node.<field> = value` and `Object.assign(node, ...)`: silent, at once.
fn write(g: &mut Graph, id: &JsString, fields: Vec<NodeField>) -> R<()> {
    g.assign_in_place(id, &NodePatch(fields))
}

fn node_of<'a>(g: &'a Graph, id: &JsString) -> R<&'a SceneNode> {
    g.node(id)
        .ok_or_else(|| format!("TypeError: no node {id} to write"))
}

// ---- grid ----

/// The most tracks a `repeat()` may expand to.
const MAX_GRID_TRACKS: f64 = 24.0;

fn fixed(value: f64) -> GridTrack {
    GridTrack {
        sizing: GridTrackSizing::Fixed,
        value,
    }
}

/// `/^[\d.]+$/` on `text`.
fn is_number_chars(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit() || b == b'.')
}

/// One column or row track of a grid, as CSS sizes it.
fn grid_track(token: &str) -> Option<GridTrack> {
    let value = js::trim(token).to_lowercase();
    if matches!(value.as_str(), "auto" | "min-content" | "max-content")
        || value.starts_with("fit-content(")
    {
        return Some(GridTrack {
            sizing: GridTrackSizing::Auto,
            value: 0.0,
        });
    }
    if value.starts_with("minmax(") {
        // `value.slice('minmax('.length, -1).split(',')`, then the second bound, else the first.
        let units: Vec<u16> = value.encode_utf16().collect();
        let end = units.len().saturating_sub(1);
        let inner = String::from_utf16_lossy(units.get(7..end).unwrap_or_default());
        let bounds: Vec<&str> = inner.split(',').collect();
        return grid_track(bounds.get(1).or(bounds.first()).copied().unwrap_or(""));
    }
    if let Some(number) = value.strip_suffix("fr")
        && is_number_chars(number)
    {
        return Some(GridTrack {
            sizing: GridTrackSizing::Fr,
            value: js::number(number),
        });
    }
    for unit in ["px", "rem", "em"] {
        if let Some(number) = value.strip_suffix(unit) {
            let digits = number.strip_prefix('-').unwrap_or(number);
            if is_number_chars(digits) {
                return Some(fixed(js::number(number)));
            }
        }
    }
    let digits = value.strip_prefix('-').unwrap_or(&value);
    is_number_chars(digits).then(|| fixed(js::number(&value)))
}

/// `/^repeat\(\s*([^,]+),\s*(.+)\)$/i`: the count text and the inner value of a `repeat()`. A
/// token the pattern does not take is no track either, so every failure is `None`.
fn repeat_parts(token: &str) -> Option<(String, String)> {
    let prefix: String = token
        .chars()
        .take(7)
        .collect::<String>()
        .to_ascii_lowercase();
    if prefix != "repeat(" {
        return None;
    }
    let body = token[7..].strip_suffix(')')?;
    let (count, after) = body.split_once(',')?;
    let count = count.trim_start_matches(js::is_space);
    let inner = after.trim_start_matches(js::is_space);
    if count.is_empty() || inner.is_empty() || inner.contains(['\n', '\r', '\u{2028}', '\u{2029}'])
    {
        return None;
    }
    Some((count.to_owned(), inner.to_owned()))
}

/// `gridTracks(value)`: the tracks a `grid-template-columns` or `-rows` value names.
pub fn grid_tracks(value: Option<&str>) -> Option<Vec<GridTrack>> {
    let trimmed = js::trim(value?);
    if trimmed.is_empty() || trimmed == "none" || trimmed == "subgrid" {
        return None;
    }
    let mut tracks: Vec<GridTrack> = Vec::new();
    for token in split_css_value(trimmed.to_owned()).ok()? {
        if let Some((count, inner)) = repeat_parts(&token) {
            let count = js::number(&count);
            if count.fract() != 0.0
                || !count.is_finite()
                || !(1.0..=MAX_GRID_TRACKS).contains(&count)
            {
                return None;
            }
            let inner = grid_tracks(Some(&inner))?;
            if inner.is_empty() {
                return None;
            }
            for _ in 0..count as usize {
                tracks.extend(inner.iter().cloned());
            }
            continue;
        }
        tracks.push(grid_track(&token)?);
    }
    (!tracks.is_empty() && tracks.len() as f64 <= MAX_GRID_TRACKS).then_some(tracks)
}

/// `gridLines(value)`: a start line and a span, or a bare span.
fn grid_lines(value: Option<&str>) -> Option<(f64, f64)> {
    let trimmed = js::trim(value?).to_lowercase();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix("span")
        && rest.starts_with(js::is_space)
    {
        let digits = rest.trim_start_matches(js::is_space);
        if js::is_digits(digits) {
            return Some((0.0, js::number(digits)));
        }
    }
    let (start, rest) = trimmed.split_once('/')?;
    let start = start.trim_end_matches(js::is_space);
    let mut rest = rest.trim_start_matches(js::is_space);
    if let Some(after) = rest.strip_prefix("span")
        && after.starts_with(js::is_space)
    {
        rest = after.trim_start_matches(js::is_space);
    }
    if !js::is_digits(start) || !js::is_digits(rest) {
        return None;
    }
    let (start, end) = (js::number(start), js::number(rest));
    Some((start, f64::max(1.0, end - start)))
}

/// `gridAreaLines(style)`: `(startRow, startColumn, endRow, endColumn)` of `grid-area`.
fn grid_area_lines(style: &JsObject) -> Option<(String, String, String, String)> {
    let area = pick(style, "grid-area")?;
    let parts: Vec<&str> = js::trim(&area).split('/').map(js::trim).collect();
    if parts.len() < 2 {
        return None;
    }
    let start_row = parts[0].to_owned();
    let start_column = parts[1].to_owned();
    Some((
        start_row.clone(),
        start_column.clone(),
        parts.get(2).map_or(start_row, |p| (*p).to_owned()),
        parts.get(3).map_or(start_column, |p| (*p).to_owned()),
    ))
}

/// `applyGridPlacement(node, style)`: where a grid places a child.
pub fn apply_grid_placement(g: &mut Graph, id: &JsString, style: &JsObject) -> R<()> {
    node_of(g, id)?;
    let column_text = pick(style, "grid-column")
        .or_else(|| grid_area_lines(style).map(|(_, start, _, end)| format!("{start} / {end}")));
    let row_text = pick(style, "grid-row")
        .or_else(|| grid_area_lines(style).map(|(start, _, end, _)| format!("{start} / {end}")));
    let column = grid_lines(column_text.as_deref());
    let row = grid_lines(row_text.as_deref());
    if column.is_none() && row.is_none() {
        return Ok(());
    }
    let position = GridPosition {
        column: column.map_or(0.0, |c| c.0),
        row: row.map_or(0.0, |r| r.0),
        column_span: f64::max(1.0, column.map_or(1.0, |c| c.1)),
        row_span: f64::max(1.0, row.map_or(1.0, |r| r.1)),
    };
    write(
        g,
        id,
        vec![NodeField::Gridposition(Slot::Value(Some(position)))],
    )
}

// ---- container layout ----

fn is_button(tag: &str) -> bool {
    tag.to_lowercase() == "button"
}

fn align(text: Option<String>) -> Option<LayoutAlign> {
    LayoutAlign::from_units(&js_value::units(&text?))
}

fn counter_align(text: Option<String>) -> Option<LayoutCounterAlign> {
    LayoutCounterAlign::from_units(&js_value::units(&text?))
}

/// `textAlignAxis(element, style)`.
fn text_align_axis(tag: &str, style: &JsObject) -> LayoutAlign {
    let align = pick(style, "text-align").map(|a| js::trim(&a).to_lowercase());
    match align.as_deref() {
        Some("center") => LayoutAlign::Center,
        Some("right" | "end") => LayoutAlign::Max,
        Some(a) if !a.is_empty() => LayoutAlign::Min,
        _ if is_button(tag) => LayoutAlign::Center,
        _ => LayoutAlign::Min,
    }
}

/// `applyContainerLayout(node, element, style, flow)`: the auto layout an element's own flow
/// gives its children.
pub fn apply_container_layout(
    g: &mut Graph,
    id: &JsString,
    tag: &str,
    style: &JsObject,
    flow: Flow,
) -> R<()> {
    node_of(g, id)?;
    if flow == Flow::Flex {
        let mode = parse_css_flex_direction(pick(style, "flex-direction"))
            .ok()
            .flatten()
            .and_then(|m| LayoutMode::from_units(&js_value::units(&m)))
            .unwrap_or(LayoutMode::Horizontal);
        let primary = align(
            parse_css_justify_content(pick(style, "justify-content"))
                .ok()
                .flatten(),
        )
        .unwrap_or(LayoutAlign::Min);
        let counter = counter_align(
            parse_css_align_items(pick(style, "align-items"))
                .ok()
                .flatten(),
        )
        .unwrap_or(LayoutCounterAlign::Stretch);
        let wrap = if pick(style, "flex-wrap").as_deref() == Some("wrap") {
            LayoutWrap::Wrap
        } else {
            LayoutWrap::NoWrap
        };
        return write(
            g,
            id,
            vec![
                NodeField::Layoutmode(Slot::Value(mode)),
                NodeField::Primaryaxisalign(Slot::Value(primary)),
                NodeField::Counteraxisalign(Slot::Value(counter)),
                NodeField::Layoutwrap(Slot::Value(wrap)),
            ],
        );
    }
    if flow == Flow::Grid {
        let columns = grid_tracks(pick(style, "grid-template-columns").as_deref());
        // Tracks the document cannot place keep the content in block flow.
        if let Some(columns) = columns {
            write(
                g,
                id,
                vec![
                    NodeField::Layoutmode(Slot::Value(LayoutMode::Grid)),
                    NodeField::Gridtemplatecolumns(Slot::Value(columns)),
                ],
            )?;
            if let Some(rows) = grid_tracks(pick(style, "grid-template-rows").as_deref()) {
                write(g, id, vec![NodeField::Gridtemplaterows(Slot::Value(rows))])?;
            }
            return Ok(());
        }
    }
    if flow == Flow::Grid || flow == Flow::Block {
        write(
            g,
            id,
            vec![NodeField::Layoutmode(Slot::Value(LayoutMode::Vertical))],
        )?;
        // Browsers center a button's content both ways.
        if is_button(tag) {
            write(
                g,
                id,
                vec![
                    NodeField::Primaryaxisalign(Slot::Value(LayoutAlign::Center)),
                    NodeField::Counteraxisalign(Slot::Value(LayoutCounterAlign::Center)),
                ],
            )?;
        }
        return Ok(());
    }
    // Inline content runs in a line, aligned by `text-align`.
    write(
        g,
        id,
        vec![
            NodeField::Layoutmode(Slot::Value(LayoutMode::Horizontal)),
            NodeField::Primaryaxisalign(Slot::Value(text_align_axis(tag, style))),
            NodeField::Counteraxisalign(Slot::Value(LayoutCounterAlign::Center)),
        ],
    )
}

// ---- wrapped lines ----

/// What `wrappedLinesAlign` returns: a `counterAxisAlign`, or `SPACE_BETWEEN`.
#[derive(Clone, Copy, PartialEq)]
enum Lines {
    Align(LayoutCounterAlign),
    SpaceBetween,
}

/// `alignContentKeyword(value)`.
fn align_content_keyword(value: Option<String>) -> Option<String> {
    let value = value?;
    let trimmed = js::trim(&value).to_lowercase();
    if trimmed.is_empty() {
        return None;
    }
    let mut words: Vec<&str> = trimmed
        .split(js::is_space)
        .filter(|w| !w.is_empty())
        .collect();
    if matches!(words.first(), Some(&"safe" | &"unsafe")) {
        words.remove(0);
    }
    (words.len() == 1).then(|| words[0].to_owned())
}

/// `crossGap(node, style)`: the gap between a flex container's wrapped lines.
fn cross_gap(node: &SceneNode, style: &JsObject) -> f64 {
    let property = if node.layout_mode.value() == Some(&LayoutMode::Vertical) {
        "column-gap"
    } else {
        "row-gap"
    };
    css_number(pick(style, property))
        .or_else(|| css_number(pick(style, "gap")))
        .unwrap_or(0.0)
}

/// `wrappedLinesAlign(node, style)`.
fn wrapped_lines_align(node: &SceneNode, style: &JsObject) -> Option<Lines> {
    if node.layout_wrap.value() != Some(&LayoutWrap::Wrap) {
        return None;
    }
    let cross = if node.layout_mode.value() == Some(&LayoutMode::Vertical) {
        "width"
    } else {
        "height"
    };
    css_number(pick(style, cross))?;
    let keyword = align_content_keyword(pick(style, "align-content"))?;
    // In a flex container `stretch` behaves as `normal`.
    if keyword == "normal" || keyword == "stretch" {
        return None;
    }
    if keyword == "space-between" {
        return (cross_gap(node, style) == 0.0).then_some(Lines::SpaceBetween);
    }
    match keyword.as_str() {
        "start" | "flex-start" => Some(Lines::Align(LayoutCounterAlign::Min)),
        "center" => Some(Lines::Align(LayoutCounterAlign::Center)),
        "end" | "flex-end" => Some(Lines::Align(LayoutCounterAlign::Max)),
        _ => None,
    }
}

/// `applyWrappedAlignContent(graph, node, style)`.
pub fn apply_wrapped_align_content(g: &mut Graph, id: &JsString, style: &JsObject) -> R<()> {
    let node = node_of(g, id)?;
    let Some(lines) = wrapped_lines_align(node, style) else {
        return Ok(());
    };
    let item_align = node.counter_axis_align.value().copied();
    if let (Lines::Align(a), Some(b)) = (lines, item_align)
        && a == b
    {
        return Ok(());
    }
    let items: Vec<JsString> = g
        .get_children(id)
        .into_iter()
        .filter(|child| {
            g.node(child).is_some_and(|n| {
                n.layout_positioning.value() != Some(&SceneNodeLayoutPositioning::Absolute)
            })
        })
        .collect();
    let aligns: Vec<(JsString, Option<LayoutAlignSelf>)> = items
        .into_iter()
        .map(|item| {
            let own = g
                .node(&item)
                .and_then(|n| n.layout_align_self.value().copied());
            (item, own)
        })
        .collect();
    let stretches = aligns.iter().any(|(_, own)| {
        *own == Some(LayoutAlignSelf::Stretch)
            || (*own == Some(LayoutAlignSelf::Auto)
                && item_align == Some(LayoutCounterAlign::Stretch))
    });
    // A stretching item would fill its line and the space after it under SPACE_BETWEEN.
    let Lines::Align(lines) = lines else {
        if !stretches {
            write(
                g,
                id,
                vec![NodeField::Counteraxisaligncontent(Slot::Value(
                    SceneNodeCounterAxisAlignContent::SpaceBetween,
                ))],
            )?;
        }
        return Ok(());
    };
    if lines != LayoutCounterAlign::Min && stretches {
        return Ok(());
    }
    for (item, own) in &aligns {
        if *own == Some(LayoutAlignSelf::Auto) {
            let value = item_align
                .and_then(|a| LayoutAlignSelf::from_units(&js_value::units(a.as_str())))
                .unwrap_or(LayoutAlignSelf::Auto);
            write(
                g,
                item,
                vec![NodeField::Layoutalignself(Slot::Value(value))],
            )?;
        }
    }
    write(g, id, vec![NodeField::Counteraxisalign(Slot::Value(lines))])
}

// ---- sizing ----

/// `grows(style)`.
fn grows(style: &JsObject) -> bool {
    if let Some(grow) = css_number(pick(style, "flex-grow")) {
        return grow > 0.0;
    }
    let flex = pick(style, "flex").map(|f| js::first_word(js::trim(&f)).to_owned());
    if flex.as_deref() == Some("auto") {
        return true;
    }
    css_number(flex).is_some_and(|n| n > 0.0)
}

/// `isFullSize(style, property)`.
fn is_full_size(style: &JsObject, property: &str) -> bool {
    pick(style, property).is_some_and(|v| js::trim(&v) == "100%")
}

/// `staysOnItsLines(style)`.
fn stays_on_its_lines(style: &JsObject) -> bool {
    let white_space = pick(style, "white-space");
    let white_space = white_space.as_deref().map(js::trim);
    let align = pick(style, "text-align");
    let align = align.as_deref().map_or("start", js::trim);
    matches!(white_space, Some("nowrap" | "pre")) && matches!(align, "start" | "left")
}

#[derive(Clone, Copy)]
struct BoxSize {
    fixed_width: bool,
    fixed_height: bool,
}

/// The node's parent, when it has one the graph holds (`node.parentId ? graph.getNode(...)`).
fn parent_of(g: &Graph, node: &SceneNode) -> Option<JsString> {
    let id = node
        .parent_id
        .value()?
        .as_ref()
        .filter(|p| !p.0.is_empty())?;
    g.node(id).map(|_| id.clone())
}

/// `hasDefiniteWidth(graph, node)`.
fn has_definite_width(g: &Graph, id: &JsString) -> bool {
    g.node(id)
        .is_some_and(|n| g.layout_sizing(n, "HORIZONTAL") != "HUG")
}

/// `fill(axis)` of `applyParentFill`: `Object.assign(node, fillSizingFields(parentLayout, axis))`.
fn fill(g: &mut Graph, id: &JsString, parent_layout: LayoutMode, horizontal: bool) -> R<()> {
    let primary_horizontal = parent_layout != LayoutMode::Vertical;
    let field = if horizontal == primary_horizontal {
        NodeField::Layoutgrow(Slot::Value(1.0))
    } else {
        NodeField::Layoutalignself(Slot::Value(LayoutAlignSelf::Stretch))
    };
    write(g, id, vec![field])
}

/// `applyParentFill(...)`: fill from the parent's flow.
fn apply_parent_fill(
    g: &mut Graph,
    id: &JsString,
    style: &JsObject,
    display: &str,
    parent_flow: ParentFlow,
    size: BoxSize,
) -> R<()> {
    let node = node_of(g, id)?;
    let Some(parent_id) = parent_of(g, node) else {
        return Ok(());
    };
    let absolute = node.layout_positioning.value() == Some(&SceneNodeLayoutPositioning::Absolute);
    let parent_layout = node_of(g, &parent_id)?
        .layout_mode
        .value()
        .copied()
        .unwrap_or(LayoutMode::None);
    if parent_layout == LayoutMode::None || absolute {
        return Ok(());
    }
    let main_horizontal = parent_layout != LayoutMode::Vertical;
    // A box sized to its content has no width of its own for block children to fill.
    let block = parent_flow == ParentFlow::Of(Flow::Block)
        && !display.starts_with("inline")
        && !size.fixed_width;
    if block && has_definite_width(g, &parent_id) {
        fill(g, id, parent_layout, true)?;
    }
    // A grid item sits in its cell at its own size; only an explicit 100% fills it.
    if parent_flow == ParentFlow::Of(Flow::Flex) && grows(style) {
        fill(g, id, parent_layout, main_horizontal)?;
    }
    if is_full_size(style, "width") {
        fill(g, id, parent_layout, true)?;
    }
    if is_full_size(style, "height") {
        fill(g, id, parent_layout, false)?;
    }
    if parent_flow == ParentFlow::Of(Flow::Flex) {
        // An item with its own cross size keeps it in a stretching flex container.
        let cross_fixed = if main_horizontal {
            size.fixed_height
        } else {
            size.fixed_width
        };
        let inherits_stretch = node_of(g, id)?.layout_align_self.value()
            == Some(&LayoutAlignSelf::Auto)
            && node_of(g, &parent_id)?.counter_axis_align.value()
                == Some(&LayoutCounterAlign::Stretch);
        if cross_fixed && inherits_stretch {
            write(
                g,
                id,
                vec![NodeField::Layoutalignself(Slot::Value(
                    LayoutAlignSelf::Min,
                ))],
            )?;
        }
    }
    Ok(())
}

/// `textAutoResizeFor(hugsWidth, hugsHeight)`.
fn text_auto_resize_for(hugs_width: bool, hugs_height: bool) -> TextAutoResize {
    if hugs_width && hugs_height {
        TextAutoResize::WidthAndHeight
    } else if hugs_height {
        TextAutoResize::Height
    } else {
        TextAutoResize::None
    }
}

/// `applyTextSizing(graph, node, size)`.
fn apply_text_sizing(g: &mut Graph, id: &JsString, size: BoxSize) -> R<()> {
    let node = node_of(g, id)?;
    let fills_width = parent_of(g, node).is_some_and(|parent| {
        has_definite_width(g, &parent)
            && g.node(id)
                .is_some_and(|n| g.layout_sizing(n, "HORIZONTAL") == "FILL")
    });
    let wraps = size.fixed_width || fills_width;
    let resize = if wraps {
        text_auto_resize_for(false, !size.fixed_height)
    } else {
        TextAutoResize::WidthAndHeight
    };
    write(g, id, vec![NodeField::Textautoresize(Slot::Value(resize))])?;
    // Wrapping text starts at its content's width.
    if !size.fixed_width {
        write(g, id, vec![NodeField::Width(Slot::Value(0.0))])?;
    }
    if !size.fixed_height {
        write(g, id, vec![NodeField::Height(Slot::Value(0.0))])?;
    }
    Ok(())
}

/// `applyFlowSizing(graph, node, style, display, parentFlow)`.
pub fn apply_flow_sizing(
    g: &mut Graph,
    id: &JsString,
    style: &JsObject,
    display: &str,
    parent_flow: ParentFlow,
) -> R<()> {
    let node = node_of(g, id)?;
    let size = BoxSize {
        fixed_width: css_number(pick(style, "width")).is_some(),
        fixed_height: css_number(pick(style, "height")).is_some(),
    };
    let mode = node.layout_mode.value().copied();
    if mode != Some(LayoutMode::None) {
        let own = |fixed: bool| {
            if fixed {
                AxisSizingMode::Fixed
            } else {
                AxisSizingMode::Hug
            }
        };
        // A grid frame sizes itself like a row.
        let horizontal = mode != Some(LayoutMode::Vertical);
        let (primary, counter) = if horizontal {
            (own(size.fixed_width), own(size.fixed_height))
        } else {
            (own(size.fixed_height), own(size.fixed_width))
        };
        write(
            g,
            id,
            vec![
                NodeField::Primaryaxissizing(Slot::Value(primary)),
                NodeField::Counteraxissizing(Slot::Value(counter)),
            ],
        )?;
    }
    let is_text = node_of(g, id)?.type_.value() == Some(&NodeType::Text);
    if is_text && stays_on_its_lines(style) {
        return apply_text_sizing(
            g,
            id,
            BoxSize {
                fixed_width: false,
                fixed_height: size.fixed_height,
            },
        );
    }
    apply_parent_fill(g, id, style, display, parent_flow, size)?;
    if is_text {
        apply_text_sizing(g, id, size)?;
    }
    Ok(())
}
