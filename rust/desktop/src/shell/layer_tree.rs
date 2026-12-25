//! The pages list's dividers and the layer tree's pinned row, reveal and arrow keys
//! (`PAGE_DIVIDER_PATTERN`, `stickyTopLevelRow`, `scrollToNode`, Reka's tree keys).

use std::collections::HashSet;

use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use slint::{ComponentHandle as _, Model as _};

use super::Shell;
use super::panels::PanelState;
use crate::{LayerRowData, MainWindow, PageRowData, Panels, StickyRow};

/// A row 32 high and the 2 under it (`pitch` in `ui/layer-tree.slint`).
pub(super) const ROW_HEIGHT: f32 = 34.0;
/// The same of a page (`ui/pages.slint`).
const PAGE_HEIGHT: f32 = 36.0;
/// `divider: my-1` around `dividerLine: h-px`.
const DIVIDER_HEIGHT: f32 = 9.0;
/// `LAYER_TREE_INDENT`.
const INDENT: f32 = 14.0;

/// `PAGE_DIVIDER_PATTERN`: only dashes, asterisks and spaces.
pub(super) fn names_divider(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| matches!(c, '-' | '–' | '—' | '*') || c.is_whitespace())
}

/// `isPageDivider(page)`: an empty page with such a name.
pub(super) fn is_divider(graph: &Graph, id: &JsString, name: &str) -> bool {
    names_divider(name) && graph.get_children(id).is_empty()
}

pub(super) fn page_row_height(divider: bool) -> f32 {
    if divider { DIVIDER_HEIGHT } else { PAGE_HEIGHT }
}

/// The layers of a page whose name holds `query`, and every layer around them; `None` without a query.
pub(super) fn found_layers(graph: &Graph, page: &JsString, query: &str) -> Option<HashSet<String>> {
    fn visit(graph: &Graph, id: &JsString, query: &str, found: &mut HashSet<String>) -> bool {
        let Some(node) = graph.node(id) else {
            return false;
        };
        let named = node
            .name
            .value()
            .is_some_and(|name| name.spelled().to_lowercase().contains(query));
        let mut leads = false;
        for child in node.child_ids.value().into_iter().flatten() {
            leads |= visit(graph, child, query, found);
        }
        if named || leads {
            found.insert(id.spelled());
        }
        named || leads
    }
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return None;
    }
    let mut found = HashSet::new();
    for id in graph
        .node(page)
        .and_then(|page| page.child_ids.value())
        .into_iter()
        .flatten()
    {
        visit(graph, id, &query, &mut found);
    }
    Some(found)
}

/// The row at `y` in the pages list, and whether `y` is in its lower half.
pub(super) fn page_at(heights: &[f32], y: f64) -> Option<(usize, bool)> {
    let mut top = 0.0;
    for (index, height) in heights.iter().map(|height| f64::from(*height)).enumerate() {
        if y >= top && y < top + height {
            return Some((index, y - top >= height / 2.0));
        }
        top += height;
    }
    None
}

/// `stickyTopLevelRow(rows, scrollTop, rowHeight)` over the rows' levels: the last top-level row
/// at or above the first visible one, while its children show and it has scrolled off the top.
/// The next top-level row pushes it up.
fn sticky_row(levels: &[i32], scroll_top: f32) -> Option<(usize, f32)> {
    if levels.is_empty() || scroll_top <= 0.0 {
        return None;
    }
    let first = ((scroll_top / ROW_HEIGHT) as usize).min(levels.len() - 1);
    let index = levels[..=first].iter().rposition(|level| *level == 1)?;
    let expanded = levels.get(index + 1).is_some_and(|level| *level > 1);
    if !expanded || index as f32 * ROW_HEIGHT >= scroll_top {
        return None;
    }
    let next = levels[index + 1..]
        .iter()
        .position(|level| *level == 1)
        .map(|at| at + index + 1);
    let offset = next.map_or(0.0, |next| {
        ((next - 1) as f32 * ROW_HEIGHT - scroll_top).min(0.0)
    });
    Some((index, offset))
}

/// Once the rows are listed: how far they reach sideways, the focused row, and the row to show.
pub(super) fn show_rows(panels: &Panels<'_>, state: &mut PanelState, deepest: i32) {
    panels.set_layers_extra_width((deepest - 2).max(0) as f32 * INDENT);
    panels.set_layers_seq(panels.get_layers_seq().wrapping_add(1));
    if let Some(focused) = &state.focused_layer
        && !state.rows.contains(focused)
    {
        state.focused_layer = None;
    }
    panels.set_focused_layer(state.focused_layer.clone().unwrap_or_default().into());
    let Some(id) = state.reveal.take() else {
        return;
    };
    let Some(index) = state.rows.iter().position(|row| *row == id) else {
        return;
    };
    let Some(row) = panels.get_layers().row_data(index) else {
        return;
    };
    panels.set_reveal_index(i32::try_from(index).unwrap_or(-1));
    panels.set_reveal_level(row.level);
    panels.set_reveal_name(row.name);
    panels.set_reveal_request(panels.get_reveal_request().wrapping_add(1));
}

/// Where an arrow key goes from a row: another row, or its children open or close.
#[derive(Debug, PartialEq, Eq)]
enum Step {
    Row(usize),
    Toggle(usize),
    Pick(usize),
}

/// `useCollection` and `TreeItem.vue` of Reka: Down and Up stop at the ends, Right opens a row or
/// goes to its first child, Left closes it or goes to its parent.
fn key_step(rows: &[LayerRowData], focused: usize, key: i32) -> Option<Step> {
    let row = rows.get(focused)?;
    match key {
        0 => (focused + 1 < rows.len()).then_some(Step::Row(focused + 1)),
        1 => focused.checked_sub(1).map(Step::Row),
        2 if row.has_children && row.expanded => Some(Step::Row(focused + 1)),
        2 if row.has_children => Some(Step::Toggle(focused)),
        3 if row.has_children && row.expanded => Some(Step::Toggle(focused)),
        3 => rows[..focused]
            .iter()
            .rposition(|above| above.level == row.level - 1)
            .map(Step::Row),
        4 => Some(Step::Row(0)),
        5 => Some(Step::Row(rows.len() - 1)),
        6 => Some(Step::Pick(focused)),
        _ => None,
    }
}

impl Shell {
    /// A key while the tree has the keys. The arrows still move the selection on the canvas, as
    /// they do in the TypeScript app, so they are never taken here.
    fn layer_key(&mut self, key: i32) -> bool {
        let Some(window) = self.window() else {
            return false;
        };
        let rows: Vec<LayerRowData> = window.global::<Panels>().get_layers().iter().collect();
        let focused = self.panels_state().focused_layer.clone();
        let Some(at) = rows
            .iter()
            .position(|row| focused.as_deref() == Some(row.id.as_str()))
        else {
            return false;
        };
        match key_step(&rows, at, key) {
            Some(Step::Row(to)) => {
                let id = rows[to].id.to_string();
                {
                    let mut state = self.panels_state();
                    state.focused_layer = Some(id.clone());
                    state.reveal = Some(id);
                }
                self.refresh_panels(true);
                key > 3
            }
            Some(Step::Toggle(at)) => {
                self.layer_toggle_expand(&rows[at].id);
                false
            }
            // The layer already picked leaves Enter to the canvas, which goes into it.
            Some(Step::Pick(at)) if !rows[at].selected => {
                self.layer_click(&rows[at].id, false, false);
                true
            }
            _ => false,
        }
    }
}

pub(super) fn install(window: &MainWindow, shell: &std::rc::Rc<std::cell::RefCell<Shell>>) {
    let panels = window.global::<Panels>();
    let weak = window.as_weak();
    panels.on_sticky_row(move |scroll_top, _seq| {
        let none = StickyRow {
            index: -1,
            offset: 0.0,
        };
        let Some(window) = weak.upgrade() else {
            return none;
        };
        let levels: Vec<i32> = window
            .global::<Panels>()
            .get_layers()
            .iter()
            .map(|row| row.level)
            .collect();
        sticky_row(&levels, scroll_top).map_or(none, |(index, offset)| StickyRow {
            index: i32::try_from(index).unwrap_or(-1),
            offset,
        })
    });
    let weak = window.as_weak();
    panels.on_page_drop_line(move |y| {
        let Some(window) = weak.upgrade() else {
            return y;
        };
        let pages: Vec<PageRowData> = window.global::<Panels>().get_pages().iter().collect();
        let heights: Vec<f32> = pages.iter().map(|page| page.height).collect();
        page_at(&heights, f64::from(y)).map_or(y, |(row, after)| {
            pages[row].top + if after { pages[row].height } else { 0.0 }
        })
    });
    let weak = std::rc::Rc::downgrade(shell);
    panels.on_layer_key(move |key| {
        weak.upgrade()
            .and_then(|shell| shell.try_borrow_mut().ok().map(|mut s| s.layer_key(key)))
            .unwrap_or(false)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_top_level_row_is_pinned_while_its_children_scroll() {
        let levels = [1, 2, 2, 1, 1];
        assert_eq!(sticky_row(&levels, 0.0), None);
        assert_eq!(sticky_row(&levels, 10.0), Some((0, 0.0)));
        assert_eq!(sticky_row(&levels, 76.0), Some((0, -8.0)));
        assert_eq!(sticky_row(&levels, 102.0), None);
        assert_eq!(sticky_row(&[1, 1], 10.0), None);
    }

    #[test]
    fn an_empty_page_of_dashes_is_a_divider() {
        assert!(names_divider("---"));
        assert!(names_divider("— * —"));
        assert!(!names_divider(""));
        assert!(!names_divider("- Icons"));
    }

    #[test]
    fn a_page_lands_by_the_half_of_the_row_under_it() {
        let heights = [26.0, 9.0, 26.0];
        assert_eq!(page_at(&heights, 5.0), Some((0, false)));
        assert_eq!(page_at(&heights, 32.0), Some((1, true)));
        assert_eq!(page_at(&heights, 40.0), Some((2, false)));
        assert_eq!(page_at(&heights, 70.0), None);
    }
}
