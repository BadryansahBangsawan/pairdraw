//! The export card (`ui/export-card.slint`): one file for each selected layer, or for each frame of the page, written one
//! after the other so the window stays alive between them. A file that fails says why and can be tried again.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use scene_graph::types::JsString;
use slint::{ComponentHandle as _, Timer};

use super::dialogs::Ask;
use super::language::{export_failed, fill as fill_slots, native, tr_count};
use super::panels::{kind, name_of, num, number_text};
use super::props::is_frame;
use super::{Shell, ToastTone};
use crate::export::{ExportRequestOptions, ExportTarget, export_file_name, format_supports_scale};
use crate::{App, ExportFileData, ExportState, ExportUi, MainWindow};

/// The formats of the card, as `export.rs` names them.
const FORMATS: [&str; 7] = ["png", "jpg", "webp", "svg", "pdf", "html", "jsx"];
/// One card shows pictures of its files up to this many.
const MOST_PICTURES: usize = 12;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Step {
    Idle,
    Waiting,
    Running,
    Done,
    Failed(String),
}

#[derive(Clone, Debug)]
struct File {
    target: ExportTarget,
    name: String,
    frame: bool,
    width: f64,
    height: f64,
    picture: slint::Image,
    step: Step,
}

/// What the card holds while it is open.
#[derive(Default)]
pub struct ExportCard {
    open: bool,
    place: (f32, f32, f32),
    format: usize,
    /// 1 to 4.
    scale: usize,
    /// Set once a person chose it: 2x is the card's own.
    chosen: bool,
    solid: bool,
    files: Vec<File>,
    what: String,
    folder: Option<PathBuf>,
    /// One file saved under a name the person gave.
    path: Option<PathBuf>,
    timer: Timer,
}

impl ExportCard {
    fn format(&self) -> &'static str {
        FORMATS[self.format.min(FORMATS.len() - 1)]
    }

    fn scale(&self) -> f64 {
        if !format_supports_scale(self.format()) {
            1.0
        } else if self.chosen {
            self.scale.clamp(1, 4) as f64
        } else {
            2.0
        }
    }
}

/// The next file to write.
fn next(steps: &[Step]) -> Option<usize> {
    steps.iter().position(|step| *step == Step::Waiting)
}

/// The words of the main button: `Export 3 files`, `Exporting 2 of 3`.
fn main_label(steps: &[Step]) -> String {
    let done = steps
        .iter()
        .filter(|step| matches!(step, Step::Done | Step::Failed(_)))
        .count();
    if let Some(at) = steps
        .iter()
        .position(|step| *step == Step::Running)
        .or_else(|| next(steps))
    {
        return fill_slots(
            native("panelExportingOf"),
            &[
                ("at", &(done.max(at) + 1).min(steps.len()).to_string()),
                ("count", &steps.len().to_string()),
            ],
        );
    }
    let failed = steps
        .iter()
        .filter(|step| matches!(step, Step::Failed(_)))
        .count();
    if failed > 0 {
        return tr_count(
            "native",
            "panelExportAgain",
            failed,
            "Try {count} file again",
            "Try {count} files again",
        );
    }
    tr_count(
        "native",
        "panelExportCount",
        steps.len(),
        "Export {count} file",
        "Export {count} files",
    )
}

/// Names that repeat get a number, so no file writes over another.
fn apart(names: Vec<String>) -> Vec<String> {
    let mut taken: Vec<String> = Vec::new();
    for name in names {
        let mut free = name.clone();
        let mut count = 2;
        while taken.iter().any(|held| held.eq_ignore_ascii_case(&free)) {
            free = format!("{name} {count}");
            count += 1;
        }
        taken.push(free);
    }
    taken
}

/// A layer's name as a file can have it.
fn file_stem(name: &str) -> String {
    let kept: String = name
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    let kept = kept.trim().trim_start_matches('.');
    if kept.is_empty() {
        "Export".to_owned()
    } else {
        kept.to_owned()
    }
}

/// Where a file goes in the folder that was picked. One that is there already is somebody's: the new one takes a number.
fn free_path(folder: &Path, name: &str, format: &str, scale: f64) -> PathBuf {
    let plain = folder.join(export_file_name(name, format, scale));
    if !plain.exists() {
        return plain;
    }
    (2..)
        .map(|count| folder.join(export_file_name(&format!("{name} {count}"), format, scale)))
        .find(|path| !path.exists())
        .unwrap_or(plain)
}

/// The files for the selection, or for the frames of the page when nothing is selected.
fn files_of(app: &App) -> Vec<File> {
    let graph = app.document.graph();
    let selected = &app.editor.state.selected_ids;
    let ids: Vec<JsString> = if selected.is_empty() {
        graph
            .node(&app.editor.state.current_page_id)
            .and_then(|page| page.child_ids.value().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter(|id| {
                graph.node(id).is_some_and(|node| {
                    node.visible.value() != Some(&false) && kind(node) != "SLICE"
                })
            })
            .collect()
    } else {
        selected.clone()
    };
    let nodes: Vec<_> = ids
        .iter()
        .filter_map(|id| Some((id, graph.node(id)?)))
        .collect();
    let names = apart(
        nodes
            .iter()
            .map(|(_, node)| file_stem(&name_of(node)))
            .collect(),
    );
    let pictured = nodes.len() <= MOST_PICTURES;
    nodes
        .into_iter()
        .zip(names)
        .map(|((id, node), name)| File {
            target: ExportTarget::Selection {
                ids: vec![id.clone()],
            },
            name,
            frame: is_frame(node),
            width: num(&node.width),
            height: num(&node.height),
            picture: pictured
                .then(|| super::u9::render_node_thumbnail(graph, id, 76.0, Some(1.0)))
                .flatten()
                .unwrap_or_default(),
            step: Step::Idle,
        })
        .collect()
}

impl Shell {
    /// Opens the card under a control at `(x, y)`, for the selection or for the page.
    pub(super) fn open_export_card(&mut self, x: f32, y: f32, width: f32) {
        let Some(app) = self.app() else { return };
        let (files, what) = {
            let app = app.borrow();
            let files = files_of(&app);
            let count = files.len();
            let what = match app.editor.state.selected_ids.as_slice() {
                [_] => files
                    .first()
                    .map(|file| file.name.clone())
                    .unwrap_or_default(),
                [] if files.iter().all(|file| file.frame) => tr_count(
                    "native",
                    "panelFrameCount",
                    count,
                    "{count} frame",
                    "{count} frames",
                ),
                _ => tr_count(
                    "statuses",
                    "layerCount",
                    count,
                    "{count} layer",
                    "{count} layers",
                ),
            };
            (files, what)
        };
        let card = &mut self.export_card;
        card.files = files;
        card.what = what;
        card.place = (x, y, width);
        card.open = true;
        self.show_export_card();
    }

    /// Whether Escape closed the card, or stopped its work.
    pub(super) fn close_export_card(&mut self) -> bool {
        if !self.export_card.open {
            return false;
        }
        self.stop_export();
        self.export_card.open = false;
        self.show_export_card();
        true
    }

    fn show_export_card(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<ExportUi>();
        let card = &self.export_card;
        ui.set_open(card.open);
        if !card.open {
            return;
        }
        let (x, y, width) = card.place;
        ui.set_x(x);
        ui.set_y(y);
        ui.set_width(width);
        ui.set_what(card.what.as_str().into());
        ui.set_format(card.format as i32);
        let scale = card.scale();
        ui.set_has_scale(format_supports_scale(card.format()));
        ui.set_scale(scale as i32 - 1);
        ui.set_has_background(card.format() == "png");
        ui.set_transparent(!card.solid);
        let steps: Vec<Step> = card.files.iter().map(|file| file.step.clone()).collect();
        ui.set_running(
            steps
                .iter()
                .any(|step| matches!(step, Step::Waiting | Step::Running)),
        );
        ui.set_done(steps.iter().filter(|step| **step == Step::Done).count() as i32);
        ui.set_failed(
            steps
                .iter()
                .filter(|step| matches!(step, Step::Failed(_)))
                .count() as i32,
        );
        ui.set_main_label(main_label(&steps).into());
        let rows = card
            .files
            .iter()
            .map(|file| {
                let size = |side: f64| number_text((side * scale).round());
                ExportFileData {
                    name: export_file_name(&file.name, card.format(), scale).into(),
                    detail: match &file.step {
                        Step::Failed(error) => error.as_str().into(),
                        _ => format!("{} × {}", size(file.width), size(file.height)).into(),
                    },
                    picture: file.picture.clone(),
                    state: match file.step {
                        Step::Idle => ExportState::Idle,
                        Step::Waiting => ExportState::Waiting,
                        Step::Running => ExportState::Running,
                        Step::Done => ExportState::Done,
                        Step::Failed(_) => ExportState::Failed,
                    },
                }
            })
            .collect();
        super::panels::sync_rows(ui.get_files(), rows, |rows| ui.set_files(rows));
    }

    /// A choice that changes the files makes them new again.
    fn change_export(&mut self, change: impl FnOnce(&mut ExportCard)) {
        change(&mut self.export_card);
        for file in &mut self.export_card.files {
            file.step = Step::Idle;
        }
        self.show_export_card();
    }

    /// Asks where the files go, then writes those not done yet.
    pub(super) fn start_export(&mut self) {
        let card = &self.export_card;
        let failed = card
            .files
            .iter()
            .any(|file| matches!(file.step, Step::Failed(_)));
        if !failed {
            let (format, scale) = (card.format(), card.scale());
            let ask = match card.files.as_slice() {
                [] => return,
                [file] => Ask::Save(export_file_name(&file.name, format, scale)),
                _ => Ask::Folder,
            };
            let Some(app) = self.app() else { return };
            let one = matches!(ask, Ask::Save(_));
            return self.ask_path(ask, move |shell, path| {
                if !shell.back_to(&app) || shell.export_card.files.is_empty() {
                    return;
                }
                let card = &mut shell.export_card;
                (card.path, card.folder) = if one {
                    (Some(path.into()), None)
                } else {
                    (None, Some(path.into()))
                };
                shell.export_waiting(false);
            });
        }
        self.export_waiting(true);
    }

    /// Writes every file of the card, or those that `failed` before.
    fn export_waiting(&mut self, failed: bool) {
        for file in &mut self.export_card.files {
            if !failed || matches!(file.step, Step::Failed(_)) {
                file.step = Step::Waiting;
            }
        }
        self.export_next();
    }

    fn retry_export(&mut self, index: usize) {
        if let Some(file) = self.export_card.files.get_mut(index) {
            file.step = Step::Waiting;
            self.export_next();
        }
    }

    /// Marks the next file and writes it once the window has shown that.
    fn export_next(&mut self) {
        let steps: Vec<Step> = self
            .export_card
            .files
            .iter()
            .map(|file| file.step.clone())
            .collect();
        if steps.contains(&Step::Running) {
            return;
        }
        let Some(index) = next(&steps) else {
            self.finish_export();
            return;
        };
        self.export_card.files[index].step = Step::Running;
        self.show_export_card();
        let weak = self.self_ref.clone();
        self.export_card.timer.start(
            slint::TimerMode::SingleShot,
            Duration::from_millis(20),
            move || {
                if let Some(shell) = weak.upgrade()
                    && let Ok(mut shell) = shell.try_borrow_mut()
                {
                    shell.write_export(index);
                }
            },
        );
    }

    /// Writes one file of the card, then goes on to the next.
    pub(super) fn write_export(&mut self, index: usize) {
        let card = &self.export_card;
        let Some(file) = card
            .files
            .get(index)
            .filter(|file| file.step == Step::Running)
        else {
            return;
        };
        let (format, scale) = (card.format(), card.scale());
        let path = match (&card.path, &card.folder) {
            (Some(path), _) => path.clone(),
            (None, Some(folder)) => free_path(folder, &file.name, format, scale),
            (None, None) => return,
        };
        let options = ExportRequestOptions {
            scale,
            html: self.u6.html_settings.clone(),
            solid_background: card.solid && format == "png",
            ..ExportRequestOptions::default()
        };
        let target = file.target.clone();
        let result = self.export_to_path(&target, format, &options, Path::new(&path));
        if let Err(error) = &result {
            crate::diagnostics_events::document_failed(self, error);
        }
        if let Some(file) = self.export_card.files.get_mut(index) {
            file.step = match result {
                Ok(()) => Step::Done,
                Err(error) => Step::Failed(error),
            };
        }
        self.export_next();
    }

    /// Stops after the file being written; those written stay.
    fn stop_export(&mut self) {
        self.export_card.timer.stop();
        for file in &mut self.export_card.files {
            if matches!(file.step, Step::Waiting | Step::Running) {
                file.step = Step::Idle;
            }
        }
        self.show_export_card();
    }

    /// All files had their turn: a notice says how many were written, and the card stays when one failed.
    fn finish_export(&mut self) {
        let failure = self
            .export_card
            .files
            .iter()
            .find_map(|file| match &file.step {
                Step::Failed(error) => Some(error.clone()),
                _ => None,
            });
        let done = self
            .export_card
            .files
            .iter()
            .filter(|file| file.step == Step::Done)
            .count();
        if let Some(error) = failure {
            self.show_export_card();
            if !self.export_card.open {
                self.toast(&export_failed(&error), ToastTone::Error);
            }
            return;
        }
        self.export_card.open = false;
        self.show_export_card();
        if done > 0 {
            let message = tr_count(
                "native",
                "exportedFiles",
                done,
                "Exported {count} file",
                "Exported {count} files",
            );
            self.toast(&message, ToastTone::Default);
        }
        self.focus_canvas();
    }
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    // As in `panels.rs`: a call while the shell is busy is dropped.
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let ui = window.global::<ExportUi>();
    {
        let with = with.clone();
        ui.on_choose_format(move |index| {
            with(&|shell| shell.change_export(|card| card.format = index.max(0) as usize))
        });
    }
    {
        let with = with.clone();
        ui.on_choose_scale(move |index| {
            with(&|shell| {
                shell.change_export(|card| {
                    card.scale = index.max(0) as usize + 1;
                    card.chosen = true;
                });
            });
        });
    }
    {
        let with = with.clone();
        ui.on_set_transparent(move |on| {
            with(&|shell| shell.change_export(|card| card.solid = !on))
        });
    }
    {
        let with = with.clone();
        ui.on_start(move || with(&Shell::start_export));
    }
    {
        let with = with.clone();
        ui.on_stop(move || with(&Shell::stop_export));
    }
    {
        let with = with.clone();
        ui.on_retry(move |index| with(&|shell| shell.retry_export(index.max(0) as usize)));
    }
    {
        let with = with.clone();
        ui.on_close(move || {
            with(&|shell| {
                shell.close_export_card();
                shell.focus_canvas();
            });
        });
    }
    // The Export button of the document (`toolbar.slint`).
    window
        .global::<crate::Frame>()
        .on_export(move |x, y, width, _| with(&|shell| shell.open_export_card(x, y, width)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_written_in_order_and_the_button_counts_them() {
        let failed = Step::Failed("no room".to_owned());
        assert_eq!(next(&[Step::Done, Step::Waiting, Step::Waiting]), Some(1));
        assert_eq!(next(&[Step::Done, failed.clone()]), None);
        assert_eq!(
            main_label(&[Step::Idle, Step::Idle, Step::Idle]),
            "Export 3 files"
        );
        assert_eq!(
            main_label(&[Step::Done, Step::Running, Step::Waiting]),
            "Exporting 2 of 3"
        );
        assert_eq!(main_label(&[Step::Done, failed]), "Try 1 file again");
    }

    #[test]
    fn files_never_write_over_each_other() {
        let names = |list: &[&str]| {
            list.iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            apart(names(&["Card", "card", "Card", "Home"])),
            names(&["Card", "card 2", "Card 3", "Home"])
        );
        assert_eq!(file_stem("icons/home: 24"), "icons-home- 24");
        assert_eq!(file_stem("  ... "), "Export");
    }

    #[test]
    fn a_file_in_the_folder_is_left_alone() {
        let folder = std::env::temp_dir().join(format!("pairdraw-export-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let first = free_path(&folder, "Home", "png", 2.0);
        assert_eq!(first, folder.join("Home@2x.png"));
        std::fs::write(&first, b"mine").expect("written");
        assert_eq!(
            free_path(&folder, "Home", "png", 2.0),
            folder.join("Home 2@2x.png")
        );
        std::fs::remove_dir_all(&folder).expect("removed");
    }
}
