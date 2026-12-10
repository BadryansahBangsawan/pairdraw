//! The layout-mode actions (`editor/layout-mode.ts`): adding, switching or removing auto layout,
//! taking layers out of it, grid placements and removing a grid track, each one node preview
//! committed as one undo step.

use scene_graph::scene::Graph;
use scene_graph::types::{
    GridPosition, GridTrack, JsString, NodeField, NodePatch, Slot, decode_node_patch,
};

use super::{children_of, e, kind, mode, num};
use crate::{Editor, R, child_ids, slot, truthy_parent, undefined_read};

/// `Math.max(a, b)`: NaN wins, and +0 is larger than -0.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
    } else if a > b {
        a
    } else {
        b
    }
}

/// `Math.min(a, b)`: NaN wins, and -0 is smaller than +0.
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

/// `Math.round(x)`.
fn js_round(x: f64) -> f64 {
    if !x.is_finite() {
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

/// A patch from fixed JSON, written in this file.
fn fixed(json: &str) -> R<NodePatch> {
    decode_node_patch(json)
}

fn grid_field(position: Option<GridPosition>) -> NodePatch {
    NodePatch(vec![NodeField::Gridposition(Slot::Value(position))])
}

/// `normalizedGridPosition(position)`: whole numbers, `null` for auto placement.
fn normalized(p: &GridPosition) -> Option<GridPosition> {
    let whole = |value: f64, min: f64| js_max(min, js_round(value));
    let next = GridPosition {
        column: whole(p.column, 0.0),
        row: whole(p.row, 0.0),
        column_span: whole(p.column_span, 1.0),
        row_span: whole(p.row_span, 1.0),
    };
    let auto =
        next.column == 0.0 && next.row == 0.0 && next.column_span == 1.0 && next.row_span == 1.0;
    (!auto).then_some(next)
}

/// Every field `===` its counterpart.
fn same_fields(a: &GridPosition, b: &GridPosition) -> bool {
    a.column == b.column
        && a.row == b.row
        && a.column_span == b.column_span
        && a.row_span == b.row_span
}

/// `clampedGridPosition(position, columns, rows)`.
fn clamped(p: &GridPosition, columns: f64, rows: f64) -> GridPosition {
    let axis = |start: f64, span: f64, count: f64| {
        let next_span = js_min(span, count);
        let start = if start == 0.0 {
            0.0
        } else {
            js_max(1.0, js_min(start, count - next_span + 1.0))
        };
        (start, next_span)
    };
    let (column, column_span) = axis(p.column, p.column_span, columns);
    let (row, row_span) = axis(p.row, p.row_span, rows);
    GridPosition {
        column,
        column_span,
        row,
        row_span,
    }
}

/// The FR tracks `applyGridDefaults` gives a grid.
fn fr_tracks(count: usize) -> Vec<GridTrack> {
    (0..count)
        .map(|_| GridTrack {
            sizing: scene_graph::types::GridTrackSizing::Fr,
            value: 1.0,
        })
        .collect()
}

/// One of the `gridTemplateColumns` / `gridTemplateRows` props.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TrackProp {
    Columns,
    Rows,
}

fn tracks(g: &Graph, id: &JsString, prop: TrackProp) -> Option<Vec<GridTrack>> {
    let node = g.node(id)?;
    match prop {
        TrackProp::Columns => node.grid_template_columns.value().cloned(),
        TrackProp::Rows => node.grid_template_rows.value().cloned(),
    }
}

/// A grid placement patch: the fields the panel sets, in `GridPosition` order.
#[derive(Clone, Copy, Default)]
pub struct PlacementPatch {
    pub column: Option<f64>,
    pub row: Option<f64>,
    pub column_span: Option<f64>,
    pub row_span: Option<f64>,
}

impl Editor {
    /// `setLayoutMode(id, mode)`.
    pub fn set_layout_mode(&mut self, g: &mut Graph, id: &JsString, to: &'static str) -> R<()> {
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        if mode(node) == to {
            return Ok(());
        }
        let group = kind(node) == "GROUP";
        let label = if to == "NONE" {
            "Remove auto layout"
        } else {
            "Add auto layout"
        };
        self.begin_node_preview(g, JsString::from(label))?;
        if group && to != "NONE" {
            self.preview_update(g, id, fixed(r#"{"type":"FRAME"}"#)?)?;
        }
        let Some(node) = g.node(id).cloned() else {
            return Ok(());
        };
        let updates = self.layout_mode_updates(g, &node, to)?;
        let grid_counts = match (
            updates.0.iter().find_map(|f| match f {
                NodeField::Gridtemplatecolumns(Slot::Value(t)) => Some(t.len()),
                _ => None,
            }),
            updates.0.iter().find_map(|f| match f {
                NodeField::Gridtemplaterows(Slot::Value(t)) => Some(t.len()),
                _ => None,
            }),
        ) {
            (Some(c), Some(r)) => Some((c, r)),
            _ => None,
        };
        self.preview_update(g, id, updates)?;
        if to == "GRID"
            && let Some((columns, rows)) = grid_counts
        {
            self.clamp_grid_children(g, id, columns as f64, rows as f64)?;
        }
        self.commit_preview(g)
    }

    /// `layoutModeUpdates(ctx, node, id, mode)`.
    fn layout_mode_updates(
        &self,
        g: &Graph,
        node: &scene_graph::types::SceneNode,
        to: &str,
    ) -> R<NodePatch> {
        let mut updates = fixed(&format!(r#"{{"layoutMode":"{to}"}}"#))?;
        let current = mode(node);
        if to == "GRID" && current != "GRID" {
            let children = children_of(g, node);
            let n = children.len();
            let cols = ((n as f64).sqrt().ceil() as usize).max(2);
            let rows = n.div_ceil(cols).max(1);
            updates
                .0
                .push(NodeField::Gridtemplatecolumns(Slot::Value(fr_tracks(cols))));
            updates
                .0
                .push(NodeField::Gridtemplaterows(Slot::Value(fr_tracks(rows))));
            updates.0.extend(
                fixed(
                    r#"{"gridColumnGap":0,"gridRowGap":0,"primaryAxisSizing":"FIXED","counterAxisSizing":"FIXED"}"#,
                )?
                .0,
            );
            let hugs = e(&node.primary_axis_sizing, |m| m.as_str()) == "HUG"
                || e(&node.counter_axis_sizing, |m| m.as_str()) == "HUG";
            if hugs {
                let widest = children.iter().fold(100.0, |m, c| js_max(m, num(&c.width)));
                let tallest = children
                    .iter()
                    .fold(100.0, |m, c| js_max(m, num(&c.height)));
                updates
                    .0
                    .push(NodeField::Width(Slot::Value(widest * cols as f64)));
                updates
                    .0
                    .push(NodeField::Height(Slot::Value(tallest * rows as f64)));
            }
            updates.0.extend(
                fixed(r#"{"paddingTop":0,"paddingRight":0,"paddingBottom":0,"paddingLeft":0}"#)?.0,
            );
        } else if to == "NONE" {
            updates.0.extend(
                fixed(
                    r#"{"itemSpacing":0,"paddingTop":0,"paddingRight":0,"paddingBottom":0,"paddingLeft":0,"primaryAxisSizing":"FIXED","counterAxisSizing":"FIXED","layoutWrap":"NO_WRAP","primaryAxisAlign":"MIN","counterAxisAlign":"MIN","counterAxisSpacing":0,"layoutDirection":"AUTO"}"#,
                )?
                .0,
            );
        } else if current == "NONE" {
            updates.0.extend(
                fixed(
                    r#"{"itemSpacing":0,"paddingTop":0,"paddingRight":0,"paddingBottom":0,"paddingLeft":0,"primaryAxisSizing":"HUG","counterAxisSizing":"HUG","primaryAxisAlign":"MIN","counterAxisAlign":"MIN"}"#,
                )?
                .0,
            );
        }
        Ok(updates)
    }

    /// `clampGridChildren(ctx, preview, parent, columns, rows)`.
    fn clamp_grid_children(
        &mut self,
        g: &mut Graph,
        parent: &JsString,
        columns: f64,
        rows: f64,
    ) -> R<()> {
        let children: Vec<JsString> = g.node(parent).map(child_ids).unwrap_or(&[]).to_vec();
        for child in children {
            let Some(Some(position)) = g
                .node(&child)
                .and_then(|n| n.grid_position.value().cloned())
            else {
                continue;
            };
            let next = clamped(&position, columns, rows);
            if same_fields(&next, &position) {
                continue;
            }
            self.preview_update(g, &child, grid_field(Some(next)))?;
        }
        Ok(())
    }

    /// `setLayoutPositioning(ids, positioning)`.
    pub fn set_layout_positioning(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        positioning: &'static str,
    ) -> R<()> {
        let mut targets = Vec::new();
        for id in ids {
            let Some(node) = g.node(id) else { continue };
            let Some(parent) = truthy_parent(node).and_then(|p| g.node(p)) else {
                continue;
            };
            if mode(parent) == "NONE" {
                continue;
            }
            if e(&node.layout_positioning, |p| p.as_str()) == positioning {
                continue;
            }
            targets.push((id.clone(), slot(&node.x), slot(&node.y)));
        }
        if targets.is_empty() {
            return Ok(());
        }
        let absolute = positioning == "ABSOLUTE";
        let label = if absolute {
            "Ignore auto layout"
        } else {
            "Use auto layout"
        };
        self.begin_node_preview(g, JsString::from(label))?;
        for (id, x, y) in targets {
            let mut changes = fixed(&format!(r#"{{"layoutPositioning":"{positioning}"}}"#))?;
            if absolute {
                changes.0.push(NodeField::X(x));
                changes.0.push(NodeField::Y(y));
            }
            self.preview_update(g, &id, changes)?;
        }
        self.commit_preview(g)
    }

    /// `setGridPlacement(ids, patch)`.
    pub fn set_grid_placement(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        patch: PlacementPatch,
    ) -> R<()> {
        let mut targets = Vec::new();
        for id in ids {
            let Some(node) = g.node(id) else { continue };
            let parent = truthy_parent(node).and_then(|p| g.node(p));
            if parent.map(mode) != Some("GRID") {
                continue;
            }
            let held = node.grid_position.clone();
            let current = match &held {
                scene_graph::types::Field::Value(Some(p)) => p.clone(),
                _ => GridPosition {
                    column: 0.0,
                    row: 0.0,
                    column_span: 1.0,
                    row_span: 1.0,
                },
            };
            let next = normalized(&GridPosition {
                column: patch.column.unwrap_or(current.column),
                row: patch.row.unwrap_or(current.row),
                column_span: patch.column_span.unwrap_or(current.column_span),
                row_span: patch.row_span.unwrap_or(current.row_span),
            });
            // `sameGridPosition(node.gridPosition, next)`: `undefined` is not `null`.
            let same = match (&held, &next) {
                (scene_graph::types::Field::Value(Some(a)), Some(b)) => same_fields(a, b),
                (scene_graph::types::Field::Value(None), None) => true,
                _ => false,
            };
            if same {
                continue;
            }
            targets.push((id.clone(), next));
        }
        if targets.is_empty() {
            return Ok(());
        }
        self.begin_node_preview(g, JsString::from("Change grid placement"))?;
        for (id, next) in targets {
            self.preview_update(g, &id, grid_field(next))?;
        }
        self.commit_preview(g)
    }

    /// `removeGridTrack(id, prop, index)`.
    pub fn remove_grid_track(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        prop: TrackProp,
        index: f64,
    ) -> R<()> {
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        if mode(node) != "GRID" {
            return Ok(());
        }
        let Some(list) = tracks(g, id, prop) else {
            return Err(undefined_read("length"));
        };
        if index < 0.0 || index >= list.len() as f64 {
            return Ok(());
        }
        let remaining: Vec<GridTrack> = list
            .into_iter()
            .enumerate()
            .filter(|(at, _)| *at as f64 != index)
            .map(|(_, t)| t)
            .collect();
        let count = remaining.len();
        self.begin_node_preview(g, JsString::from("Remove grid track"))?;
        let field = match prop {
            TrackProp::Columns => NodeField::Gridtemplatecolumns(Slot::Value(remaining)),
            TrackProp::Rows => NodeField::Gridtemplaterows(Slot::Value(remaining)),
        };
        self.preview_update(g, id, NodePatch(vec![field]))?;
        if count > 0 {
            let live = |p: TrackProp| {
                tracks(g, id, p)
                    .map(|t| t.len() as f64)
                    .ok_or_else(|| undefined_read("length"))
            };
            let columns = if prop == TrackProp::Columns {
                count as f64
            } else {
                live(TrackProp::Columns)?
            };
            let rows = if prop == TrackProp::Rows {
                count as f64
            } else {
                live(TrackProp::Rows)?
            };
            self.clamp_grid_children(g, id, columns, rows)?;
        }
        self.commit_preview(g)
    }
}
