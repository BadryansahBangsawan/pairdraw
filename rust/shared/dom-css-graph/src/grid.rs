//! `addGridContainer` and `addGridPlacement` (`export/grid.ts`).

use js_value::JsObject;
use scene_graph::types::{GridTrack, GridTrackSizing, SceneNode};

use crate::num;
use crate::read::{number, set};

fn track(track: &GridTrack) -> String {
    match track.sizing {
        GridTrackSizing::Fr => format!("{}fr", num::text(track.value)),
        GridTrackSizing::Fixed => format!("{}px", num::text(track.value)),
        GridTrackSizing::Auto => "auto".to_owned(),
    }
}

/// Equal `1fr` tracks use Tailwind's `grid-cols-N` form.
fn tracks(tracks: &[GridTrack]) -> String {
    if tracks
        .iter()
        .all(|t| t.sizing == GridTrackSizing::Fr && t.value == 1.0)
    {
        return format!("repeat({}, minmax(0, 1fr))", tracks.len());
    }
    tracks.iter().map(track).collect::<Vec<_>>().join(" ")
}

/// `addGridContainer(style, node, css)`.
pub fn add_grid_container(
    style: &mut JsObject,
    node: &SceneNode,
    css: &dyn Fn(&str, &str) -> String,
) {
    set(style, "display", "grid".into());
    let columns = node.grid_template_columns.value().map_or(&[][..], |v| v);
    if !columns.is_empty() {
        set(style, "grid-template-columns", tracks(columns));
    }
    let rows = node.grid_template_rows.value().map_or(&[][..], |v| v);
    if !rows.is_empty() {
        set(style, "grid-template-rows", tracks(rows));
    }
    let column_gap = number(&node.grid_column_gap);
    if column_gap > 0.0 {
        set(
            style,
            "column-gap",
            css("gridColumnGap", &format!("{}px", num::text(column_gap))),
        );
    }
    let row_gap = number(&node.grid_row_gap);
    if row_gap > 0.0 {
        set(
            style,
            "row-gap",
            css("gridRowGap", &format!("{}px", num::text(row_gap))),
        );
    }
}

/// `addGridPlacement(style, node)`: a span sets the whole placement, so the start follows it.
pub fn add_grid_placement(style: &mut JsObject, node: &SceneNode) {
    let Some(Some(position)) = node.grid_position.value() else {
        return;
    };
    if position.column_span > 1.0 {
        let span = num::text(position.column_span);
        set(style, "grid-column", format!("span {span} / span {span}"));
    }
    if position.column > 0.0 {
        set(style, "grid-column-start", num::text(position.column));
    }
    if position.row_span > 1.0 {
        let span = num::text(position.row_span);
        set(style, "grid-row", format!("span {span} / span {span}"));
    }
    if position.row > 0.0 {
        set(style, "grid-row-start", num::text(position.row));
    }
}
