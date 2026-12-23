//! Open the Tour (`src/app/demo/`): the bundled demo document in a tab of its own. It follows the
//! app's theme and opens on its first chapter.
//!
//! `assets/demo.fig` is `public/demo.fig` of the TS app, which `tools/generate/demo` builds; the
//! app carries it in its binary.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use scene_graph::scene::variables::VarValue;
use scene_graph::types::JsString;
use ui_theme::theme::ResolvedTheme;

use super::{Shell, ToastTone, commands};
use crate::App;

const DEMO: &[u8] = include_bytes!("../../assets/demo.fig");
const DEMO_NAME: &str = "Demo";
/// The collections with a Dark and a Light mode; the first one's Page color is the page's
/// background (`tools/generate/demo/src/document/theme.ts`).
const COLLECTIONS: [&str; 2] = ["Theme", "App chrome"];
const PAGE_COLOR: &str = "Page";
/// The air around the first chapter, in canvas units.
const MARGIN: f64 = 80.0;

/// An open tour, until its tab shows another document.
pub struct Tour {
    app: Weak<RefCell<App>>,
    /// How far its history was: one that is behind this was replaced.
    changes: u64,
}

fn is(text: &JsString, other: &str) -> bool {
    text.0.iter().copied().eq(other.encode_utf16())
}

/// `applyTourTheme`: the tour's collections read the mode named after the theme and the page takes
/// its colour. Neither is an edit, so the tour has nothing to save.
fn apply_theme(app: &mut App, theme: ResolvedTheme) -> Result<(), String> {
    let mode_name = match theme {
        ResolvedTheme::Dark => "Dark",
        ResolvedTheme::Light => "Light",
    };
    let App {
        document, editor, ..
    } = app;
    document
        .graph_mut()
        .apply_imported_state_during(None, |graph| {
            let found: Vec<_> = graph
                .vars()
                .collections()
                .values()
                .filter(|collection| COLLECTIONS.iter().any(|name| is(&collection.name, name)))
                .cloned()
                .collect();
            for collection in found {
                let Some(mode) = collection
                    .modes
                    .iter()
                    .find(|mode| is(&mode.name, mode_name))
                else {
                    continue;
                };
                editor.set_active_mode(graph, &collection.id, &mode.mode_id)?;
                if !is(&collection.name, COLLECTIONS[0]) {
                    continue;
                }
                let page = collection
                    .variable_ids
                    .iter()
                    .find(|id| {
                        graph
                            .vars()
                            .variables()
                            .get(*id)
                            .is_some_and(|variable| is(&variable.name, PAGE_COLOR))
                    })
                    .cloned();
                let color =
                    page.and_then(|id| graph.resolve_variable(&id, Some(&mode.mode_id), None));
                if let Some(VarValue::Color(color)) = color {
                    editor.set_page_color(graph, &color)?;
                }
            }
            Ok(())
        })
}

/// `showFirstChapter`: the chapters are sections stacked on one page; the top one fills the view.
fn show_first_chapter(shell: &Shell, app: &mut App) {
    let number = |field: &scene_graph::types::Field<f64>| field.value().copied().unwrap_or(0.0);
    let first = {
        let graph = app.document.graph();
        let mut sections: Vec<(f64, f64, f64, f64)> = graph
            .get_children(&app.page_id)
            .iter()
            .filter_map(|id| graph.node(id))
            .filter(|node| {
                node.type_
                    .value()
                    .is_some_and(|kind| kind.as_str() == "SECTION")
            })
            .map(|node| {
                (
                    number(&node.x),
                    number(&node.y),
                    number(&node.width),
                    number(&node.height),
                )
            })
            .collect();
        sections.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
        sections.first().copied()
    };
    if let Some((x, y, width, height)) = first {
        commands::zoom_to_bounds(
            shell,
            app,
            x - MARGIN,
            y - MARGIN,
            x + width + MARGIN,
            y + height + MARGIN,
        );
    }
}

impl Shell {
    /// `openTour()`: the demo in a new tab, as the File menu does.
    pub(super) fn open_tour(&mut self) -> bool {
        self.leave_document();
        let opened = self.workspace.borrow_mut().open_bytes(DEMO_NAME, DEMO);
        if let Err(error) = opened {
            self.toast(&error, ToastTone::Error);
            return false;
        }
        let Some(app) = self.app() else { return false };
        let theme = self.resolved_theme();
        if let Err(error) = apply_theme(&mut app.borrow_mut(), theme) {
            self.toast(&error, ToastTone::Error);
        }
        self.tours.retain(|tour| tour.app.strong_count() > 0);
        self.tours.push(Tour {
            app: Rc::downgrade(&app),
            changes: app.borrow().editor.undo.changes(),
        });
        self.after_tab_change();
        // The window lays the new tab out first, so the view knows how much of it shows.
        show_first_chapter(self, &mut app.borrow_mut());
        self.after_panel_edit();
        true
    }

    /// `followAppTheme`: every open tour takes the app's new theme.
    pub(super) fn follow_tour_theme(&mut self, theme: ResolvedTheme) {
        self.tours.retain(|tour| {
            let Some(app) = tour.app.upgrade() else {
                return false;
            };
            let Ok(mut app) = app.try_borrow_mut() else {
                return true;
            };
            if app.editor.undo.changes() < tour.changes {
                return false;
            }
            let _ = apply_theme(&mut app, theme);
            app.dirty = true;
            true
        });
    }
}
