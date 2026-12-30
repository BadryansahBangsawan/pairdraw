//! What Home does with a file besides opening it: a copy beside it, a pin, its folder, the Trash, finding one that
//! moved; the examples of the first screen, and the cards of the design systems.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use scene_graph::scene::Graph;
use scene_graph::scene::variables::VarValue;
use slint::{ComponentHandle as _, ModelRc, VecModel};

use super::alert::{Question, QuestionKind};
use super::dialogs::Ask;
use super::home::fill;
use super::language::{native, tr, tr_count};
use super::panels::sync_rows;
use super::settings::SettingsPage;
use super::{Shell, ToastTone, text_or};
use crate::{HomeSample, HomeSystem, HomeUi};

const PINNED_KEY: &str = "pairdraw:home:pinned";

/// The sizes the dock offers, as its buttons number them.
const SIZES: [(f64, f64); 4] = [
    (390.0, 844.0),
    (1440.0, 900.0),
    (1080.0, 1528.0),
    (1080.0, 1080.0),
];

/// A document the app carries, for the first screen.
pub(super) struct Sample {
    pub id: &'static str,
    pub name: &'static str,
    pub text: &'static str,
}

const SAMPLES: [Sample; 3] = [
    Sample {
        id: "sample:kopi-senja",
        name: "Kopi Senja.pen",
        text: include_str!("../../assets/samples/kopi-senja.pen"),
    },
    Sample {
        id: "sample:pasar-malam",
        name: "Pasar Malam.pen",
        text: include_str!("../../assets/samples/pasar-malam.pen"),
    },
    Sample {
        id: "sample:island-icons",
        name: "Island icons.pen",
        text: include_str!("../../assets/samples/island-icons.pen"),
    },
];

pub(super) fn sample(id: &str) -> Option<&'static Sample> {
    SAMPLES.iter().find(|sample| sample.id == id)
}

/// A name nobody has yet beside `path`: `Poster copy.fig`, `Poster copy 2.fig`.
fn copy_path(path: &Path, word: &str, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ending = path
        .extension()
        .map(|ending| format!(".{}", ending.to_string_lossy()))
        .unwrap_or_default();
    let named = |count: usize| {
        let number = if count == 1 {
            String::new()
        } else {
            format!(" {count}")
        };
        path.with_file_name(format!("{stem} {word}{number}{ending}"))
    };
    let mut count = 1;
    while taken(&named(count)) {
        count += 1;
    }
    named(count)
}

/// Shows the file in the system's file manager.
pub(super) fn reveal(path: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        // Explorer wants the quotes around the path alone, and no name holds one.
        std::process::Command::new("explorer")
            .raw_arg(format!("/select,\"{path}\""))
            .spawn()
            .map(drop)
    }
    #[cfg(not(windows))]
    let mut command = if cfg!(target_os = "macos") {
        let mut command = std::process::Command::new("open");
        command.arg("-R").arg(path);
        command
    } else {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(Path::new(path).parent().unwrap_or(Path::new("/")));
        command
    };
    #[cfg(not(windows))]
    command.spawn().map(drop)
}

/// Whether this system has a Trash the app can put a file in.
pub(super) const HAS_TRASH: bool = cfg!(any(target_os = "macos", target_os = "linux", windows));

#[cfg(target_os = "macos")]
fn trash(path: &str) -> Result<(), String> {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::{NSError, NSString, NSURL};

    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    let mut error: *mut NSError = std::ptr::null_mut();
    // SAFETY: `defaultManager` never answers nil, and the selector takes a file URL and two places to write to, of
    // which the first may be null; `error` is autoreleased and read before the pool goes.
    let (done, why) = unsafe {
        let manager: *mut AnyObject = msg_send![class!(NSFileManager), defaultManager];
        let done: bool = msg_send![
            manager,
            trashItemAtURL: &*url,
            resultingItemURL: std::ptr::null_mut::<*mut NSURL>(),
            error: &raw mut error
        ];
        (
            done,
            error
                .as_ref()
                .map(|error| error.localizedDescription().to_string()),
        )
    };
    if done {
        Ok(())
    } else {
        Err(why.unwrap_or_default())
    }
}

#[cfg(not(target_os = "macos"))]
fn trash(path: &str) -> Result<(), String> {
    trash::delete(path).map_err(|error| error.to_string())
}

/// The colours and the text faces a design system holds.
#[derive(Default)]
pub(super) struct SystemLook {
    colours: Vec<slint::Color>,
    fonts: Vec<String>,
}

/// What each published version of a system looks like, by its library and revision.
pub(super) type SystemLooks = HashMap<(String, String), SystemLook>;

fn system_look(graph: &Graph) -> SystemLook {
    let mut colours: Vec<slint::Color> = Vec::new();
    for (id, _) in graph.vars().variables().iter() {
        if let Some(VarValue::Color(color)) = graph.resolve_variable(id, None, None) {
            let color = slint::Color::from_argb_f32(
                color.a as f32,
                color.r as f32,
                color.g as f32,
                color.b as f32,
            );
            if !colours.contains(&color) {
                colours.push(color);
            }
        }
    }
    let mut fonts: Vec<String> = Vec::new();
    for page in graph.get_pages(false) {
        let mut waiting = graph.get_children(&page);
        while let Some(id) = waiting.pop() {
            if let Some(font) = graph
                .node(&id)
                .filter(|node| {
                    node.type_
                        .value()
                        .is_some_and(|kind| kind.as_str() == "TEXT")
                })
                .and_then(|node| node.font_family.value())
                .map(ToString::to_string)
                && !fonts.contains(&font)
            {
                fonts.push(font);
            }
            waiting.extend(graph.get_children(&id));
        }
    }
    SystemLook { colours, fonts }
}

fn brightness(color: slint::Color) -> f32 {
    let part = |value: u8| f32::from(value) / 255.0;
    0.2126 * part(color.red()) + 0.7152 * part(color.green()) + 0.0722 * part(color.blue())
}

/// The ground of a card, its darkest or richest colour, and an ink that reads on it.
fn ground_and_ink(colours: &[slint::Color]) -> (slint::Color, slint::Color) {
    let paper = slint::Color::from_rgb_u8(0xF6, 0xEF, 0xE2);
    let night = slint::Color::from_rgb_u8(0x14, 0x15, 0x12);
    let ground = colours
        .iter()
        .copied()
        .filter(|color| color.alpha() == 255)
        .min_by(|a, b| brightness(*a).total_cmp(&brightness(*b)))
        .unwrap_or(slint::Color::from_rgb_u8(0x2B, 0x2C, 0x26));
    let ink = if brightness(ground) < 0.4 {
        paper
    } else {
        night
    };
    (ground, ink)
}

impl Shell {
    // -- pins -------------------------------------------------------------------------------------

    pub(super) fn pinned_files(&self) -> Vec<String> {
        self.workspace
            .borrow()
            .stored(PINNED_KEY)
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub(super) fn toggle_pin(&mut self, id: &str) {
        let mut pinned = self.pinned_files();
        if pinned.iter().any(|pinned| pinned == id) {
            pinned.retain(|pinned| pinned != id);
        } else {
            pinned.push(id.to_owned());
        }
        self.workspace
            .borrow_mut()
            .store(PINNED_KEY, &serde_json::json!(pinned).to_string());
        self.refresh_home();
    }

    // -- copies -----------------------------------------------------------------------------------

    pub(super) fn duplicate_home_files(&mut self, ids: &[String]) {
        for id in ids {
            if let Err(error) = self.duplicate_home_file(id) {
                self.toast(&error, ToastTone::Error);
            }
        }
        self.refresh_workspace();
    }

    fn duplicate_home_file(&mut self, id: &str) -> Result<(), String> {
        let word = native("copyWord");
        if let Some((_, path)) = self.recent_path(id) {
            let target = copy_path(Path::new(&path), word, Path::exists);
            std::fs::copy(&path, &target).map_err(|error| error.to_string())?;
            self.workspace
                .borrow_mut()
                .remember_recent(&target.to_string_lossy());
            return Ok(());
        }
        let (name, bytes) = self.read_draft(id)?;
        let Some(store) = self.workspace.borrow().drafts.clone() else {
            return Ok(());
        };
        let written = store
            .borrow_mut()
            .write(desktop_services::drafts::DraftWriteInput {
                id: crate::services::new_draft_id(),
                name: format!("{name} {word}"),
                fig_bytes: bytes,
            });
        written.map(drop).map_err(|error| error.to_string())
    }

    // -- the folder, the Trash, a file that moved -------------------------------------------------

    pub(super) fn reveal_home_file(&mut self, id: &str) {
        if let Some((_, path)) = self.recent_path(id)
            && let Err(error) = reveal(&path)
        {
            self.toast(&error.to_string(), ToastTone::Error);
        }
    }

    /// Asks before a file goes to the Trash.
    pub fn ask_trash(&mut self, id: &str) {
        let Some((name, path)) = self.recent_path(id) else {
            return;
        };
        let name = super::home_place::shown_name(&name).to_owned();
        self.home_trash = Some((id.to_owned(), path.clone()));
        self.ask(Question {
            kind: QuestionKind::TrashFile,
            heading: fill(native("trashNamed"), "name", &name),
            description: Path::new(&path)
                .parent()
                .and_then(Path::file_name)
                .map(|folder| folder.to_string_lossy().into_owned())
                .unwrap_or_default(),
            aside: String::new(),
            cancel: tr("common", "cancel", "Cancel").to_owned(),
            confirm: native("moveToTrash").to_owned(),
            danger: true,
            close_like: false,
        });
    }

    pub(super) fn answer_trash(&mut self, confirmed: bool) {
        let Some((id, path)) = self.home_trash.take().filter(|_| confirmed) else {
            self.home_trash = None;
            return;
        };
        match trash(&path) {
            Ok(()) => {
                self.workspace.borrow_mut().forget_recent(&[id]);
                self.refresh_workspace();
            }
            Err(error) => {
                let message = text_or(
                    "notifications",
                    "operationFailed",
                    "Operation failed: {error}",
                );
                self.toast(&fill(&message, "error", &error), ToastTone::Error);
            }
        }
    }

    /// The person shows where the file went: that one takes its place in the list and opens.
    pub(super) fn find_missing_file(&mut self, id: &str) {
        let id = id.to_owned();
        self.ask_path(Ask::Document, move |shell, path| {
            shell.workspace.borrow_mut().forget_recent(&[id]);
            shell.open_path(&path);
            shell.refresh_home();
        });
    }

    pub(super) fn home_quick(&mut self, id: &str, action: i32) {
        match action {
            0 => self.duplicate_home_files(&[id.to_owned()]),
            1 => self.toggle_pin(id),
            2 => self.find_missing_file(id),
            3 => {
                self.workspace.borrow_mut().forget_recent(&[id.to_owned()]);
                self.refresh_home();
            }
            _ => {}
        }
    }

    pub(super) fn open_in_new_window(&mut self, id: &str) {
        let Some((_, path)) = self.recent_path(id) else {
            return;
        };
        let opened = super::windows::open_window().and_then(|label| {
            let window = super::windows::get(&label).ok_or_else(String::new)?;
            let mut shell = window
                .shell
                .try_borrow_mut()
                .map_err(|error| error.to_string())?;
            shell.open_path(&path);
            Ok(())
        });
        if let Err(error) = opened {
            self.toast(&error, ToastTone::Error);
        }
    }

    // -- a new design -----------------------------------------------------------------------------

    /// A design that starts with one frame of a size of the dock, in the middle of the window.
    pub fn new_design_with_frame(&mut self, size: usize) {
        let Some((width, height)) = SIZES.get(size).copied() else {
            return;
        };
        self.new_design();
        let Some(app) = self.app() else { return };
        let made = {
            let mut app = app.borrow_mut();
            let crate::App {
                document,
                editor,
                dirty,
                ..
            } = &mut *app;
            let graph = document.graph_mut();
            let made = editor
                .create_shape(graph, "FRAME", 0.0, 0.0, width, height, None, None)
                .and_then(|id| editor.select(graph, &[id], false));
            *dirty = true;
            made
        };
        match made {
            Ok(()) => {
                self.dispatch("view.zoomFit");
                self.refresh_workspace();
                self.refresh_panels(true);
                (self.redraw)();
            }
            Err(error) => self.toast(&error, ToastTone::Error),
        }
    }

    /// The ways in of the first screen: 0 plug in an agent, 1 paste what is on the clipboard.
    pub(super) fn home_start(&mut self, way: i32) {
        if way == 0 {
            self.open_settings_at(SettingsPage::Assistants);
        } else {
            self.new_design();
            self.dispatch("paste");
        }
    }

    pub(super) fn open_sample(&mut self, id: &str) {
        let Some(sample) = sample(id) else { return };
        self.leave_document();
        let opened = self
            .workspace
            .borrow_mut()
            .open_pen_text(super::home_place::shown_name(sample.name), sample.text);
        match opened {
            Ok(_) => self.after_tab_change(),
            Err(error) => self.toast(&error, ToastTone::Error),
        }
    }

    /// The examples, once their pictures are drawn.
    pub(super) fn refresh_home_samples(&self, ui: &HomeUi) {
        let keys: Vec<(String, String)> = SAMPLES
            .iter()
            .map(|sample| (sample.id.to_owned(), String::new()))
            .collect();
        self.load_home_looks(&keys, keys.len());
        let samples: Vec<HomeSample> = SAMPLES
            .iter()
            .zip(&keys)
            .filter_map(|(sample, key)| {
                Some(HomeSample {
                    id: sample.id.into(),
                    name: super::home_place::shown_name(sample.name).into(),
                    picture: self.home_look(key)?.frames.first()?.2.clone(),
                })
            })
            .collect();
        sync_rows(ui.get_samples(), samples, |samples| ui.set_samples(samples));
    }

    // -- design systems ---------------------------------------------------------------------------

    /// The cards, each in its own colours. A system is read once for each published version.
    pub(super) fn refresh_home_systems(&mut self, query: &str, entries: &[crate::RecentEntry]) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<HomeUi>();
        let front = self
            .workspace
            .borrow()
            .document_tabs()
            .last()
            .map(|(_, name, _)| super::home_place::shown_name(name).to_owned())
            .unwrap_or_default();
        ui.set_front_file(front.into());
        let matches = |id: &str| entries.iter().any(|entry| entry.id == id);
        let cards: Vec<HomeSystem> = self
            .home_systems()
            .into_iter()
            .map(|system| {
                let key = (system.library_id.clone(), system.latest_revision_id.clone());
                if !self.home_system_looks.contains_key(&key) {
                    let look = self
                        .u9
                        .borrow_mut()
                        .service
                        .get_revision(&system.library_id, Some(&system.latest_revision_id))
                        .map(|revision| system_look(&revision.graph))
                        .unwrap_or_default();
                    self.home_system_looks.insert(key.clone(), look);
                }
                let look = &self.home_system_looks[&key];
                let (colours, fonts) = (look.colours.clone(), &look.fonts);
                let colour_count = colours.len();
                let (ground, ink) = ground_and_ink(&colours);
                let count = |key: &str, count: usize, one: &str, many: &str| {
                    tr_count("native", key, count, one, many)
                };
                let mut facts = Vec::new();
                if colour_count > 0 {
                    facts.push(count(
                        "colourCount",
                        colour_count,
                        "{count} colour",
                        "{count} colours",
                    ));
                }
                if !fonts.is_empty() {
                    facts.push(count(
                        "fontCount",
                        fonts.len(),
                        "{count} font",
                        "{count} fonts",
                    ));
                }
                facts.push(count(
                    "componentCount",
                    system.asset_count as usize,
                    "{count} component",
                    "{count} components",
                ));
                let published = super::dates::relative_time(
                    &system.published_at,
                    chrono::Utc::now(),
                    &super::locale(),
                );
                HomeSystem {
                    label: fill(
                        &text_or("files", "newDesignWith", "New design with {name}"),
                        "name",
                        &system.name,
                    )
                    .into(),
                    detail: facts.join(", ").into(),
                    published: if published.is_empty() {
                        native("builtInSystem").into()
                    } else {
                        fill(native("publishedAgo"), "time", &published).into()
                    },
                    ground,
                    ink,
                    font: fonts
                        .first()
                        .map_or("Bricolage Grotesque", String::as_str)
                        .into(),
                    colours: ModelRc::new(VecModel::from(
                        colours.into_iter().take(5).collect::<Vec<_>>(),
                    )),
                    dim: !query.is_empty() && !matches(&system.library_id),
                    id: system.library_id.into(),
                    name: system.name.into(),
                    ..HomeSystem::default()
                }
            })
            .collect();
        let found = cards
            .iter()
            .position(|card| !query.is_empty() && !card.dim)
            .map(|at| (at, cards[at].id.clone()));
        sync_rows(ui.get_systems(), cards, |cards| ui.set_systems(cards));
        self.go_to_system(&ui, found.as_ref().map(|(at, id)| (*at, id.as_str())));
    }

    /// The website opens in the browser beside a new design, to be taken over from there.
    pub(super) fn system_from_site(&mut self, address: &str) {
        self.new_design();
        self.browser_toggle_toolbar();
        self.browser_submit_address(address);
    }

    /// The design tokens of a folder come into a new design.
    pub(super) fn system_from_folder(&mut self) {
        self.new_design();
        self.variables_action("import-folder", "");
    }

    /// Publishes the design in the tab last opened.
    pub(super) fn system_from_file(&mut self) {
        let tab = self
            .workspace
            .borrow()
            .document_tabs()
            .last()
            .map(|(tab, _, _)| tab.clone());
        if let Some(tab) = tab {
            self.select_tab(&tab);
            self.open_publish_dialog();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_gets_a_name_of_its_own() {
        let path = Path::new("/a/Poster.fig");
        assert_eq!(
            copy_path(path, "copy", |_| false),
            Path::new("/a/Poster copy.fig")
        );
        let taken = |path: &Path| path != Path::new("/a/Poster copy 3.fig");
        assert_eq!(
            copy_path(path, "copy", taken),
            Path::new("/a/Poster copy 3.fig")
        );
    }

    #[test]
    fn every_sample_opens_and_shows_its_frames() {
        for sample in &SAMPLES {
            let document = crate::document::Document::open_pen(sample.name, sample.text);
            let document = document.unwrap_or_else(|error| panic!("{}: {error}", sample.name));
            let page = document.first_page().expect("page");
            assert!(
                !document.graph().get_children(&page).is_empty(),
                "{}",
                sample.name
            );
        }
    }

    #[test]
    fn a_card_takes_the_deepest_colour_and_an_ink_that_reads() {
        let green = slint::Color::from_rgb_u8(0x1F, 0x3D, 0x2E);
        let cream = slint::Color::from_rgb_u8(0xF6, 0xEF, 0xE2);
        assert_eq!(ground_and_ink(&[cream, green]), (green, cream));
        let (ground, ink) = ground_and_ink(&[cream]);
        assert!(brightness(ground) > 0.8 && brightness(ink) < 0.1);
    }
}
