//! Gives the files of Home their places, their own frames and what the search found in them, and writes that into
//! `HomeUi`. What is listed at all is decided in `home.rs` and `home_lists.rs`.

use chrono::{DateTime, Local};
use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};

use super::home::fill;
use super::home_layout::{self as layout, Area, Layout, Shape};
use super::home_looks::Look;
use super::language::{native, tr_count};
use super::panels::sync_rows;
use super::thumbnails::Key;
use super::{Shell, home_dates, text_or};
use crate::{HomeFile, HomeFrame, HomeMark, HomeRing, HomeUi};

pub(super) const FILES: i32 = 0;
const LAYERS: i32 = 1;

/// Where the files lie and what the search looks for, beside its words.
pub(super) struct HomePlaces {
    pub area: Area,
    /// Small tiles, or few large files; none until the person chose.
    pub tiles: Option<bool>,
    pub searching: bool,
    pub scope: i32,
    /// Which of the found layers the arrow is at.
    pub found: usize,
    /// The found layers in order: the file, and the layer's id in it.
    pub hits: Vec<(String, String)>,
    /// What the search last went to, so that a second look at the same find leaves the view alone.
    went_to: Option<(String, String)>,
}

impl Default for HomePlaces {
    fn default() -> Self {
        Self {
            area: Area {
                width: 1280.0,
                height: 800.0,
            },
            tiles: None,
            searching: false,
            scope: FILES,
            found: 0,
            hits: Vec::new(),
            went_to: None,
        }
    }
}

/// What the search goes to: a file or a layer in it, and its place on Home.
struct Found {
    file: String,
    layer: String,
    place: [f32; 4],
}

impl Found {
    fn at(file: &str, layer: &str, place: layout::Rect) -> Self {
        Self {
            file: file.to_owned(),
            layer: layer.to_owned(),
            place: [place.x, place.y, place.width, place.height],
        }
    }
}

/// A file before it has its place.
#[derive(Clone, Default)]
pub(super) struct Listed {
    pub id: String,
    pub name: String,
    pub label: String,
    pub date: String,
    pub actions_label: String,
    pub used: Option<DateTime<Local>>,
    /// Its file and when it was used, for its frames.
    pub key: Option<Key>,
    pub preview: Option<slint::Image>,
    /// The search for files found it.
    pub matches: bool,
    pub pinned: bool,
}

/// `Kopi Senja` for `Kopi Senja.fig`: the ending is of no use in a large name.
pub(super) fn shown_name(name: &str) -> &str {
    ["fig", "pen", "jam"]
        .iter()
        .find_map(|ending| {
            let stem = name.len().checked_sub(ending.len() + 1)?;
            let tail = name.get(stem..)?;
            (stem > 0 && tail[1..].eq_ignore_ascii_case(ending) && tail.starts_with('.'))
                .then(|| &name[..stem])
        })
        .unwrap_or(name)
}

impl Shell {
    /// Writes the files Home shows. `drafts` lie on a wall, the recent ones on a time line or as tiles.
    pub(super) fn place_home_files(&mut self, mut listed: Vec<Listed>, drafts: bool, grid: bool) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<HomeUi>();
        listed.sort_by_key(|file| !file.pinned);
        let places = &self.home_places;
        let words = self.home_query.trim().to_lowercase();
        let inside = places.searching && places.scope != FILES && !words.is_empty();
        let tiles =
            !drafts && !inside && places.tiles.unwrap_or(!grid || listed.len() > layout::MANY);
        let keys: Vec<Key> = listed.iter().filter_map(|file| file.key.clone()).collect();
        // The first one lies there large, with three frames.
        self.load_home_looks(&keys, 1);
        let looks: Vec<Option<std::rc::Rc<Look>>> = listed
            .iter()
            .map(|file| file.key.as_ref().and_then(|key| self.home_look(key)))
            .collect();

        let now = Local::now();
        let locale = super::locale();
        let shapes: Vec<Shape> = listed
            .iter()
            .zip(&looks)
            .map(|(file, look)| Shape {
                frames: match look {
                    Some(look) if !look.frames.is_empty() => {
                        look.frames.iter().map(|(w, h, _)| (*w, *h)).collect()
                    }
                    _ => file
                        .preview
                        .iter()
                        .map(|preview| {
                            let size = preview.size();
                            (size.width as f32, size.height as f32)
                        })
                        .collect(),
                },
                day: if file.pinned && !tiles {
                    native("pinned").to_owned()
                } else if file.used.is_none() {
                    // By name: the letters take the place of the days.
                    file.name
                        .chars()
                        .take(1)
                        .flat_map(char::to_uppercase)
                        .collect()
                } else if tiles {
                    home_dates::period(file.used, now, &locale)
                } else {
                    home_dates::day(file.used, now, &locale)
                },
                missing: look.as_ref().is_some_and(|look| look.missing),
            })
            .collect();
        let area = self.home_places.area;
        let laid: Layout = if tiles {
            layout::tiles(&shapes, area)
        } else if drafts {
            layout::wall(&shapes, area)
        } else {
            layout::timeline(&shapes, area)
        };

        let scope = self.home_places.scope;
        let mut hits = Vec::new();
        let mut found_files = 0;
        let mut rows: Vec<HomeFile> = Vec::with_capacity(listed.len());
        let mut at: Option<(f32, f32, String)> = None;
        // What the search goes to: the first file it found, or the layer the arrow is at.
        let mut go_to: Option<Found> = None;
        let current = self.home_places.found;
        for (((file, look), shape), place) in
            listed.iter().zip(&looks).zip(&shapes).zip(&laid.places)
        {
            let mut rings = Vec::new();
            let mut count = 0;
            if !inside && !words.is_empty() && file.matches && go_to.is_none() {
                go_to = Some(Found::at(&file.id, "", place.all));
            }
            if let (true, Some(look)) = (inside, look) {
                for word in look.words.iter().filter(|word| {
                    word.note != (scope == LAYERS) && word.text.to_lowercase().contains(&words)
                }) {
                    let here = hits.len() == current;
                    let frame = place.frames.get(word.frame);
                    if let Some(frame) = frame {
                        // A tall frame shows its top, as wide as its place.
                        let (w, h) = shape.frames[word.frame];
                        let full = (frame.width * h / w).max(frame.height);
                        let ring = HomeRing {
                            x: frame.x + word.place.x * frame.width,
                            y: frame.y + word.place.y * full,
                            width: word.place.width * frame.width,
                            height: word.place.height * full,
                            current: here,
                        };
                        if ring.y < frame.y + frame.height {
                            if here {
                                let (x, y) = (place.all.x + ring.x, place.all.y + ring.y);
                                at = Some((x, y, word.text.clone()));
                                go_to = Some(Found {
                                    file: file.id.clone(),
                                    layer: word.id.clone(),
                                    place: [x, y, ring.width.max(1.0), ring.height],
                                });
                            }
                            rings.push(ring);
                        }
                    }
                    if here && at.is_none() {
                        at = Some((place.all.x, place.all.y, word.text.clone()));
                        go_to = Some(Found::at(&file.id, &word.id, place.all));
                    }
                    hits.push((file.id.clone(), word.id.clone()));
                    count += 1;
                }
            }
            found_files += usize::from(count > 0);
            let missing = shape.missing;
            let pictures: Vec<HomeFrame> = place
                .frames
                .iter()
                .enumerate()
                .map(|(index, frame)| HomeFrame {
                    picture: look
                        .as_ref()
                        .and_then(|look| look.frames.get(index).map(|(_, _, image)| image.clone()))
                        .or_else(|| file.preview.clone().filter(|_| index == 0))
                        .unwrap_or_default(),
                    x: frame.x,
                    y: frame.y,
                    width: frame.width,
                    height: frame.height,
                })
                .collect();
            let detail = if missing {
                file.key.as_ref().map_or_else(String::new, |(path, _)| {
                    fill(native("lastSeenIn"), "folder", &folder_name(path))
                })
            } else if count > 0 {
                let what = if scope == LAYERS {
                    (
                        "layersCalled",
                        "{count} layer called {query}",
                        "{count} layers called {query}",
                    )
                } else {
                    (
                        "notesWith",
                        "{count} note with {query}",
                        "{count} notes with {query}",
                    )
                };
                fill(
                    &tr_count("native", what.0, count, what.1, what.2),
                    "query",
                    self.home_query.trim(),
                )
            } else {
                match look {
                    Some(look) if look.count > 0 => tr_count(
                        "native",
                        "frameCount",
                        look.count,
                        "{count} frame",
                        "{count} frames",
                    ),
                    _ => file.date.clone(),
                }
            };
            let (agent, at_work) = file
                .key
                .as_ref()
                .and_then(|(path, _)| self.agent_on_file(path))
                .unwrap_or_default();
            rows.push(HomeFile {
                agent: agent.into(),
                at_work: at_work.into(),
                id: file.id.as_str().into(),
                name: shown_name(&file.name).into(),
                detail: detail.into(),
                label: file.label.as_str().into(),
                date: file.date.as_str().into(),
                actions_label: file.actions_label.as_str().into(),
                x: place.all.x,
                y: place.all.y,
                width: place.all.width,
                height: place.all.height,
                large: place.large,
                tile: tiles,
                named_below: drafts,
                frames: ModelRc::new(VecModel::from(pictures)),
                rings: ModelRc::new(VecModel::from(rings)),
                selected: self.home_entry_selected(&file.id),
                dim: if inside { count == 0 } else { !file.matches },
                missing,
                pinned: file.pinned,
            });
        }
        let total = hits.len();
        self.home_places.hits = hits;
        let reading = inside && self.home_looks_reading();
        let matching = listed.iter().filter(|file| file.matches).count();
        let (news, news_agent) = self.agents_news().unwrap_or_default();
        ui.set_news(news.into());
        ui.set_news_agent(news_agent.into());
        ui.set_still_reading(reading);
        ui.set_found_text(
            if inside {
                fill(
                    &tr_count(
                        "native",
                        "foundInFiles",
                        found_files,
                        "{found} in {count} file",
                        "{found} in {count} files",
                    ),
                    "found",
                    &total.to_string(),
                )
            } else if words.is_empty() {
                String::new()
            } else {
                matching.to_string()
            }
            .into(),
        );
        let (x, y, name) = at.unwrap_or_default();
        ui.set_found_name(name.into());
        ui.set_found_place(
            fill(
                &fill(
                    super::language::tr("diagnostics", "showingEvents", "{shown} of {total}"),
                    "shown",
                    &(current + 1).to_string(),
                ),
                "total",
                &total.to_string(),
            )
            .into(),
        );
        ui.set_found_x(x);
        ui.set_found_y(y);
        let nothing =
            !words.is_empty() && !reading && if inside { total == 0 } else { matching == 0 };
        let nearest = nothing
            .then(|| layout::nearest(&words, listed.iter().map(|file| file.name.as_str())))
            .flatten();
        ui.set_nearest(nearest.map(shown_name).unwrap_or_default().into());
        if inside {
            window.set_home_no_match(if nothing {
                fill(native("notAnywhere"), "query", self.home_query.trim()).into()
            } else {
                SharedString::default()
            });
        }

        let marks: Vec<HomeMark> = laid
            .marks
            .iter()
            .map(|mark| HomeMark {
                x: mark.x,
                text: mark.text.as_str().into(),
                detail: files_text(mark.count).into(),
            })
            .collect();
        sync_rows(ui.get_marks(), marks, |marks| ui.set_marks(marks));
        ui.set_wide(laid.width);
        let lowest = laid
            .places
            .iter()
            .map(|place| place.all.y + place.all.height)
            .fold(0.0, f32::max);
        ui.set_high(if drafts { lowest + 150.0 } else { 0.0 });
        ui.set_tiles(tiles);
        ui.set_zooms(super::windows::available());
        ui.set_count_text(files_text(listed.len()).into());
        ui.set_first_use(!drafts && listed.is_empty());
        ui.set_selected_title(self.home_selected_title(listed.len(), drafts).into());
        sync_rows(ui.get_files(), rows, |files| ui.set_files(files));
        ui.set_go_to_system(-1);
        self.go_to_found(&ui, go_to);
    }

    /// Shows what the search found, once: after that the view is the person's again.
    fn go_to_found(&mut self, ui: &HomeUi<'_>, found: Option<Found>) {
        let (which, [x, y, width, height]) = found.map_or((None, [0.0; 4]), |found| {
            (Some((found.file, found.layer)), found.place)
        });
        ui.set_go_to_x(x);
        ui.set_go_to_y(y);
        ui.set_go_to_width(width);
        ui.set_go_to_height(height);
        if which != self.home_places.went_to {
            if which.is_some() {
                ui.set_go_request(ui.get_go_request().wrapping_add(1));
            }
            self.home_places.went_to = which;
        }
    }

    /// The same for the design systems, which stand side by side.
    pub(super) fn go_to_system(&mut self, ui: &HomeUi<'_>, found: Option<(usize, &str)>) {
        ui.set_go_to_system(found.map_or(-1, |(at, _)| at as i32));
        let which = found.map(|(_, id)| Found {
            file: id.to_owned(),
            layer: String::new(),
            place: [0.0; 4],
        });
        self.go_to_found(ui, which);
    }

    /// The first page of a file Home already drew.
    pub(super) fn known_picture(&self, path: Option<&str>) -> Option<slint::Image> {
        let path = path?;
        let documents = self.workspace.borrow().recent_documents();
        let used = documents
            .iter()
            .find(|document| document.path() == Some(path))?
            .updated_at();
        self.home_look(&(path.to_owned(), used.to_owned()))
            .and_then(|look| look.frames.first().map(|(_, _, picture)| picture.clone()))
            .or_else(|| self.recent_thumbnail(path, used))
    }

    fn home_selected_title(&self, all: usize, drafts: bool) -> String {
        let picked = self.home_selection().len().to_string();
        let text = if drafts {
            native("someOfDrafts")
        } else {
            native("someOfFiles")
        };
        fill(&fill(text, "count", &picked), "total", &all.to_string())
    }

    pub(super) fn home_resized(&mut self, width: f32, height: f32) {
        let area = Area { width, height };
        if width < 1.0 || height < 1.0 || self.home_places.area == area {
            return;
        }
        self.home_places.area = area;
        self.refresh_home();
    }

    /// Files, layers or notes: what the search looks through.
    pub fn home_scope_chosen(&mut self, scope: i32) {
        self.home_places.searching = true;
        self.home_places.scope = scope;
        self.home_places.found = 0;
        if let Some(window) = self.window() {
            window.global::<HomeUi>().set_scope(scope);
        }
        self.refresh_home();
    }

    pub(super) fn home_search_closed(&mut self) {
        self.home_places.searching = false;
        self.home_places.scope = FILES;
        self.home_places.found = 0;
        if let Some(window) = self.window() {
            window.global::<HomeUi>().set_scope(FILES);
        }
        self.refresh_home();
    }

    pub(super) fn home_next_found(&mut self) {
        let all = self.home_places.hits.len();
        if all > 0 {
            self.home_places.found = (self.home_places.found + 1) % all;
            self.refresh_home();
        }
    }

    /// Opens the file of the found layer, at that layer.
    pub(super) fn home_open_found(&mut self) {
        let Some((file, layer)) = self.home_places.hits.get(self.home_places.found).cloned() else {
            return;
        };
        self.open_home_entry(&file);
        let Some(app) = self.app() else { return };
        let there = {
            let mut app = app.borrow_mut();
            let crate::App {
                document, editor, ..
            } = &mut *app;
            let id = super::u4::js_str(&layer);
            document.graph().node(&id).is_some()
                && editor.select(document.graph(), &[id], false).is_ok()
        };
        if there {
            self.dispatch("view.zoomSelection");
        }
    }

    /// The nearest name takes the place of what was typed.
    pub(super) fn home_take_nearest(&mut self) {
        let Some(window) = self.window() else { return };
        let nearest = window.global::<HomeUi>().get_nearest();
        self.home_search_closed();
        self.home_places.searching = true;
        window.set_home_query(nearest.clone());
        self.home_query_edited(&nearest);
    }
}

/// `46 files`.
fn files_text(count: usize) -> String {
    tr_count(
        "native",
        "fileCount",
        count,
        "{count} file",
        "{count} files",
    )
}

fn folder_name(path: &str) -> String {
    std::path::Path::new(path)
        .parent()
        .and_then(std::path::Path::file_name)
        .map_or_else(
            || text_or("files", "home", "Home"),
            |name| name.to_string_lossy().into_owned(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_shows_without_its_ending() {
        assert_eq!(shown_name("Kopi Senja.fig"), "Kopi Senja");
        assert_eq!(shown_name("Poster.PEN"), "Poster");
        assert_eq!(shown_name("v1.2 final"), "v1.2 final");
        assert_eq!(shown_name(".fig"), ".fig");
        assert_eq!(shown_name("日本.fig"), "日本");
    }

    #[test]
    fn a_missing_file_names_its_folder() {
        assert_eq!(folder_name("/Users/a/Downloads/Menu lama.fig"), "Downloads");
    }
}
