//! The icon picker (`src/components/icon-picker/`), Insert icon and the Design panel's Icon section
//! (`src/components/properties/IconSection.vue`, `packages/vue/src/controls/icon/`). The search,
//! grouping and guard rules are `app-icons`, the sets are `core_editor::icons` and the edits are
//! `core_editor::e7::icons`; this module fetches off the UI thread and fills the `Icons` global.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::{Rc, Weak};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app_design_extras::text::{format_number, ui_count};
use app_icons::history::{ICON_SET_STORAGE_KEY, IconHistory, RECENT_ICONS_STORAGE_KEY};
use app_icons::picker::{
    ALL_SETS, EmptyLabel, FooterSummary, PickerGroup, PickerItem, SetOption, chosen_set,
    empty_label, footer_summary, highlight_details, picker_items, set_options,
};
use app_icons::search::{IconSearch, IconSearchRequest, SEARCH_DEBOUNCE_MS};
use app_icons::section::IconSection;
use core_editor::e7::IconData;
use core_editor::e7::icons::{ICON_SIZE, parse_icon_name};
use core_editor::icons::{
    FetchError, FetchInit, FetchResponse, IconCollection, IconOption, IconProvider,
    IconSearchOptions, IconSearchResult, IconSetSource, IconSetsProvider, IconifyProvider,
    MATERIAL_SYMBOLS_PREFIXES, MaterialSymbolsProvider, WebFontFetch,
};
use desktop_media::http::HttpRequest;
use indexmap::IndexMap;
use js_value::{JsObject, JsValue};
use pairdraw_mcp_host::HttpClientSource;
use scene_graph::types::{Color, JsString};
use slint::{ComponentHandle as _, Image, ModelRc, SharedString, Timer, TimerMode, VecModel};

use super::panels::{hex, parse_hex, slint_color, sync_rows, typed};
use super::{LOCALE, Shell, ToastTone, text_or};
use crate::fuzzy::{Record, fuzzy_search};
use crate::{
    App, IconCellData, IconGroupData, IconRangeData, IconSetRowData, IconToggleData, Icons,
    MainWindow,
};

/// `WEB_FONT_FETCH_TIMEOUT` (`packages/core/src/text/web-font`).
const FETCH_TIMEOUT_MS: u64 = 10_000;
const MAX_BYTES: usize = 64 * 1024 * 1024;
/// The threads that ask for icons: a set always goes to the same one, which keeps what it loaded.
const SET_WORKERS: usize = 4;
/// Searches take turns, so a slow one does not hold up the next.
const SEARCH_WORKERS: usize = 2;
/// The grid of `icons.slint`: four cells of 46 px with 6 between them.
const COLUMNS: usize = 4;
const CELL: f32 = 52.0;
const CELL_SPACE: f32 = 6.0;
/// A group's label (`pt-1 pb-1 text-[10px]`) and the space between it and the grid.
const GROUP_LABEL: f32 = 23.0;
const GROUP_GAP: f32 = 8.0;
const COLOR_BATCH: &str = "Change icon color";

// -- fetching -------------------------------------------------------------------------------------

/// The app's HTTP client as the icon providers' fetch.
struct IconFetch(Arc<dyn HttpClientSource>);

impl WebFontFetch for IconFetch {
    fn fetch(&mut self, url: &str, init: &FetchInit) -> Result<FetchResponse, FetchError> {
        let mut request =
            HttpRequest::new("GET", url).limits(FETCH_TIMEOUT_MS, MAX_BYTES, MAX_BYTES);
        for (name, value) in &init.headers {
            request = request.header(name.as_str(), value.as_str());
        }
        let failed = |error: String| FetchError(error);
        let mut response = self
            .0
            .client()
            .fetch(&request)
            .map_err(|error| failed(format!("{error:?}")))?;
        let body = response
            .body
            .read_bounded(MAX_BYTES)
            .map_err(|error| failed(format!("{error:?}")))?;
        Ok(FetchResponse {
            status: response.status,
            headers: response.headers,
            body,
        })
    }
}

/// `iconProvider` (`src/app/editor/icons/provider.ts`): Material Symbols from its variable fonts,
/// every other set from Iconify.
fn provider(http: &Arc<dyn HttpClientSource>) -> IconSetsProvider {
    let fetch = || Box::new(IconFetch(Arc::clone(http)));
    IconSetsProvider::new(
        vec![IconSetSource {
            prefixes: MATERIAL_SYMBOLS_PREFIXES
                .iter()
                .map(|prefix| (*prefix).to_owned())
                .collect(),
            provider: Box::new(MaterialSymbolsProvider::with_fetcher(fetch())),
        }],
        Box::new(IconifyProvider::with_fetcher(fetch())),
        // Iconify draws these as fixed glyphs; the variable fonts replace them.
        vec![
            "material-symbols".to_owned(),
            "material-symbols-light".to_owned(),
        ],
    )
}

/// The picker a search belongs to: the tool rail's, or the Icon section's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Which {
    Insert,
    Swap,
}

enum Job {
    Search(Which, IconSearchRequest),
    Previews(Which, Vec<String>),
    Collections,
    /// The selected icon's preview.
    Selected(String),
    Glyph {
        token: u64,
        name: String,
        size: f64,
        options: Option<JsValue>,
    },
}

enum Answer {
    Search(Which, IconSearchRequest, Result<IconSearchResult, String>),
    Browse(Which, IconSearchRequest, Result<Vec<String>, String>),
    Previews(Which, Vec<String>, Result<IndexMap<String, String>, String>),
    Collections(Result<Vec<IconCollection>, String>),
    Selected(String, Option<String>),
    Glyph(u64, Result<IconData, String>),
}

fn prefix_of(name: &str) -> &str {
    name.split_once(':').map_or(name, |(prefix, _)| prefix)
}

fn run(provider: &mut dyn IconProvider, job: Job) -> Answer {
    match job {
        Job::Search(which, request) => match &request {
            IconSearchRequest::Search {
                query,
                prefix,
                limit,
                ..
            } => {
                let options = IconSearchOptions {
                    limit: Some(*limit as f64),
                    prefix: prefix.clone(),
                };
                let found = provider.search(query, &options);
                Answer::Search(which, request, found)
            }
            IconSearchRequest::Browse { prefix, .. } => {
                let names = provider.browse(prefix);
                Answer::Browse(which, request, names)
            }
        },
        Job::Previews(which, names) => {
            let drawn = provider.previews(&names);
            Answer::Previews(which, names, drawn)
        }
        Job::Collections => Answer::Collections(provider.collections()),
        Job::Selected(name) => {
            let svg = provider
                .previews(std::slice::from_ref(&name))
                .ok()
                .and_then(|mut drawn| drawn.shift_remove(&name));
            Answer::Selected(name, svg)
        }
        Job::Glyph {
            token,
            name,
            size,
            options,
        } => {
            let icon = provider
                .icons(std::slice::from_ref(&name), size, options.as_ref())
                .and_then(|mut icons| {
                    icons
                        .shift_remove(&name)
                        .filter(IconData::has_paths)
                        .ok_or_else(|| format!("Icon \"{name}\" not found"))
                });
            Answer::Glyph(token, icon)
        }
    }
}

type Answers = Arc<Mutex<VecDeque<Answer>>>;

/// The threads the icon services are asked on. They end when the shell drops their senders.
#[derive(Default)]
struct Workers {
    lanes: Vec<Option<Sender<Job>>>,
    turn: usize,
}

impl Workers {
    fn lane_of(&mut self, job: &Job) -> usize {
        let by_set = |name: &str| {
            let sum: usize = prefix_of(name).bytes().map(usize::from).sum();
            sum % SET_WORKERS
        };
        match job {
            // Always the same one, which keeps the list it loaded.
            Job::Collections => SET_WORKERS,
            Job::Search(..) => {
                self.turn = (self.turn + 1) % SEARCH_WORKERS;
                SET_WORKERS + self.turn
            }
            Job::Previews(_, names) => names.first().map_or(0, |name| by_set(name)),
            Job::Selected(name) | Job::Glyph { name, .. } => by_set(name),
        }
    }

    fn send(
        &mut self,
        job: Job,
        http: &Arc<dyn HttpClientSource>,
        answers: &Answers,
        window: &slint::Weak<MainWindow>,
    ) {
        let lane = self.lane_of(&job);
        self.lanes
            .resize_with(SET_WORKERS + SEARCH_WORKERS, || None);
        let Some(slot) = self.lanes.get_mut(lane) else {
            return;
        };
        let sender = slot.get_or_insert_with(|| {
            let (sender, jobs) = channel::<Job>();
            let (http, answers, window) = (Arc::clone(http), Arc::clone(answers), window.clone());
            std::thread::spawn(move || {
                let mut provider = provider(&http);
                for job in jobs {
                    let answer = run(&mut provider, job);
                    if let Ok(mut answers) = answers.lock() {
                        answers.push_back(answer);
                    }
                    let window = window.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(window) = window.upgrade() {
                            window.global::<Icons>().invoke_answers_ready();
                        }
                    });
                }
            });
            sender
        });
        let _ = sender.send(job);
    }
}

// -- state ----------------------------------------------------------------------------------------

/// What an icon on its way is for.
enum Purpose {
    Insert,
    Swap,
    Reset,
    Options,
}

/// An icon being fetched for an edit, and the document the edit is of.
struct Pending {
    purpose: Purpose,
    app: Weak<RefCell<App>>,
    /// How far the document's history was; one that is behind this was replaced from disk.
    changes: u64,
    frame: Option<JsString>,
}

/// A change that draws an edited icon again, waiting for the edits to be given up.
#[derive(Clone, Debug, PartialEq)]
enum PendingChange {
    Swap(String),
    Option(String, JsValue),
}

/// What the Icon section waits for: the icon's preview, and the sets to name its set from. Both
/// come before either shows; one that failed is empty.
struct Watched {
    name: String,
    preview: Option<Option<String>>,
    sets: Option<Vec<IconCollection>>,
}

#[derive(Default)]
struct Picker {
    search: IconSearch,
    placed: Vec<String>,
    /// The set restored from the last visit, as opposed to one the caller asked for.
    remembered: Option<String>,
    items: Vec<PickerItem>,
}

/// The picker's and the section's state (`shell/icons.rs`).
#[derive(Default)]
pub struct IconUiState {
    insert: Picker,
    swap: Picker,
    open: Option<Which>,
    /// The document the picker opened over.
    opened_over: Option<Weak<RefCell<App>>>,
    highlighted: Option<usize>,
    highlight_shown: bool,
    sets_open: bool,
    sets_query: String,
    set_rows: Vec<Option<String>>,
    set_highlighted: Option<usize>,
    glyphs: HashMap<String, Image>,
    section: IconSection,
    /// The selected icon whose preview and set are on their way.
    watching: Option<Watched>,
    preview: Option<Image>,
    asking: Option<PendingChange>,
    asked_of: Option<JsString>,
    pending: HashMap<u64, Pending>,
    next_token: u64,
    color_batch: Option<Weak<RefCell<App>>>,
    debounce: Timer,
    answers: Answers,
    workers: Workers,
    local: Option<IconSetsProvider>,
    /// Without a network: a headless session reaches the icon services only through an HTTP
    /// source it was given.
    pub(crate) offline: bool,
}

impl IconUiState {
    fn picker(&mut self, which: Which) -> &mut Picker {
        match which {
            Which::Insert => &mut self.insert,
            Which::Swap => &mut self.swap,
        }
    }

    /// The HTTP source changed: what was loaded through the old one goes.
    pub(super) fn reset_sources(&mut self) {
        self.workers = Workers::default();
        self.local = None;
        self.offline = false;
    }

    fn glyph(&mut self, name: &str, svg: &str) -> Option<Image> {
        if let Some(image) = self.glyphs.get(name) {
            return Some(image.clone());
        }
        let image = Image::load_from_svg_data(svg.as_bytes()).ok()?;
        self.glyphs.insert(name.to_owned(), image.clone());
        Some(image)
    }
}

fn label(key: &str, fallback: &str) -> String {
    text_or("panels", key, fallback)
}

fn number(value: f64) -> String {
    LOCALE.with(|locale| format_number(value, &locale.borrow()))
}

/// A text in two lines of about the same length, broken at a space (`text-balance`).
fn balanced(text: &str) -> (&str, &str) {
    let length = |text: &str| text.chars().count();
    text.match_indices(' ')
        .map(|(at, _)| (&text[..at], &text[at + 1..]))
        .min_by_key(|(first, rest)| length(first).max(length(rest)))
        .unwrap_or((text, ""))
}

fn joined(parts: &[Option<String>]) -> String {
    parts
        .iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" · ")
}

fn group_label(group: &PickerGroup) -> String {
    match group {
        PickerGroup::IconsInFile => label("iconsInFile", "In this file"),
        PickerGroup::RecentIcons => label("recentIcons", "Recent"),
        PickerGroup::Set(name) => name.clone(),
    }
}

/// An option's name (`OPTION_LABELS`); a set this app does not know keeps the name it gives.
fn option_label(option: &IconOption) -> String {
    let key = match option.key() {
        "wght" | "weight" => "iconWeight",
        "FILL" => "iconFill",
        "GRAD" => "iconGrade",
        "opsz" => "iconOpticalSize",
        "scale" => "iconScale",
        "rendering" => "iconRendering",
        _ => return option.name().to_owned(),
    };
    label(key, option.name())
}

fn placed_icons(app: &App) -> Vec<String> {
    scene_graph::scene::icons::icon_names(app.document.graph().nodes())
        .iter()
        .filter_map(|name| match name {
            JsValue::String(units) => Some(String::from_utf16_lossy(units)),
            _ => None,
        })
        .collect()
}

impl Shell {
    // -- the services --------------------------------------------------------------------------

    /// Asks the icon services: on a worker, or at once in a session with synchronous media.
    fn ask_icons(&self, job: Job) {
        let sync = self.u8.borrow().sync_io;
        let mut state = self.icons.borrow_mut();
        if state.offline {
            return;
        }
        if sync {
            let http = Arc::clone(&self.media_http);
            let mut local = state.local.take().unwrap_or_else(|| provider(&http));
            drop(state);
            let answer = run(&mut local, job);
            self.icons.borrow_mut().local = Some(local);
            self.icon_answer(answer);
            return;
        }
        let Some(window) = self.window() else { return };
        let state = &mut *state;
        state
            .workers
            .send(job, &self.media_http, &state.answers, &window.as_weak());
    }

    /// The answers the workers left for the UI thread.
    fn icon_answers(&mut self) {
        loop {
            let answers = Arc::clone(&self.icons.borrow().answers);
            let Some(answer) = answers.lock().ok().and_then(|mut queue| queue.pop_front()) else {
                return;
            };
            self.icon_answer(answer);
        }
    }

    fn icon_answer(&self, answer: Answer) {
        match answer {
            Answer::Search(which, request, found) => {
                let shown = self
                    .icons
                    .borrow_mut()
                    .picker(which)
                    .search
                    .finish_search(&request, &found);
                if shown {
                    self.icon_results(which);
                }
            }
            Answer::Browse(which, request, names) => {
                let shown = {
                    let mut state = self.icons.borrow_mut();
                    let search = &mut state.picker(which).search;
                    match names {
                        Ok(names) => search.finish_browse(&request, &names),
                        Err(_) => search.fail_request(request.version()),
                    }
                };
                if shown {
                    self.icon_results(which);
                }
            }
            Answer::Previews(which, names, drawn) => {
                self.icons
                    .borrow_mut()
                    .picker(which)
                    .search
                    .finish_previews(&names, drawn);
                self.show_icon_cells();
            }
            Answer::Collections(sets) => {
                {
                    let mut state = self.icons.borrow_mut();
                    for which in [Which::Insert, Which::Swap] {
                        let search = &mut state.picker(which).search;
                        if search.sets_loading {
                            search.finish_load_sets(&sets);
                        }
                    }
                    if let Some(watched) = &mut state.watching {
                        watched.sets = Some(sets.unwrap_or_default());
                    }
                }
                self.finish_icon_watch();
                self.icon_items_changed();
            }
            Answer::Selected(name, svg) => {
                {
                    let mut state = self.icons.borrow_mut();
                    if let Some(watched) = &mut state.watching
                        && watched.name == name
                    {
                        watched.preview = Some(svg);
                    }
                }
                self.finish_icon_watch();
            }
            Answer::Glyph(token, icon) => self.icon_arrived(token, icon),
        }
    }

    // -- the picker ----------------------------------------------------------------------------

    /// The Insert Icon command (`store.state.iconPickerOpen = true`).
    pub(super) fn open_icon_picker(&mut self) -> bool {
        self.open_icons(Which::Insert, None);
        true
    }

    fn toggle_insert_picker(&mut self) {
        if self.icons.borrow().open == Some(Which::Insert) {
            self.close_icon_picker();
        } else {
            self.open_icon_picker();
        }
    }

    fn toggle_swap_picker(&mut self, y: f32) {
        if self.icons.borrow().open == Some(Which::Swap) {
            self.close_icon_picker();
            return;
        }
        let Some(name) = self.icons.borrow().section.name.clone() else {
            return;
        };
        if let Some(window) = self.window() {
            window.global::<Icons>().set_swap_y(y);
        }
        let prefix = prefix_of(&name).to_owned();
        self.open_icons(Which::Swap, Some(prefix));
    }

    /// `watch(open)`: the catalogue, the set and the icons shown before a search.
    fn open_icons(&mut self, which: Which, set: Option<String>) {
        let (Some(window), Some(app)) = (self.window(), self.app()) else {
            return;
        };
        self.close_icon_picker();
        let history = self.icon_history();
        let placed = placed_icons(&app.borrow());
        let (sets, request, previews) = {
            let state = &mut *self.icons.borrow_mut();
            state.open = Some(which);
            state.opened_over = Some(Rc::downgrade(&app));
            let picker = match which {
                Which::Insert => &mut state.insert,
                Which::Swap => &mut state.swap,
            };
            let sets = picker.search.begin_load_sets();
            picker.remembered = match set {
                Some(_) => None,
                None => history.remembered_set().map(str::to_owned),
            };
            let set = set.or_else(|| picker.remembered.clone());
            let request = picker
                .search
                .set_set(set.as_deref())
                .then(|| picker.search.begin_request())
                .flatten();
            let mut wanted = placed.clone();
            wanted.extend(history.recent.iter().cloned());
            picker.placed = placed;
            (sets, request, picker.search.want(&wanted))
        };
        let ui = window.global::<Icons>();
        ui.set_query(SharedString::new());
        ui.set_heading(match which {
            Which::Insert => label("insertIcon", "Insert icon").into(),
            Which::Swap => label("swapIcon", "Swap icon").into(),
        });
        ui.set_scroll(0.0);
        self.fill_icon_items();
        {
            // The list opens on its first icon.
            let mut state = self.icons.borrow_mut();
            let any = !state.picker(which).items.is_empty();
            state.highlighted = any.then_some(0);
            state.highlight_shown = any;
        }
        self.show_icon_picker();
        ui.set_inserting(which == Which::Insert);
        ui.set_swapping(which == Which::Swap);
        if sets {
            self.ask_icons(Job::Collections);
        }
        if let Some(request) = request {
            self.ask_icons(Job::Search(which, request));
        }
        self.ask_icon_previews(which, previews);
    }

    /// Previews by set, so that a slow set does not hold up the others.
    fn ask_icon_previews(&self, which: Which, names: Vec<String>) {
        let mut by_set: IndexMap<String, Vec<String>> = IndexMap::new();
        for name in names {
            by_set
                .entry(prefix_of(&name).to_owned())
                .or_default()
                .push(name);
        }
        for (_, names) in by_set {
            self.ask_icons(Job::Previews(which, names));
        }
    }

    /// Closes the picker, which reopens unfiltered.
    pub(super) fn close_icon_picker(&mut self) {
        let Some(which) = self.icons.borrow_mut().open.take() else {
            return;
        };
        if let Some(window) = self.window() {
            let ui = window.global::<Icons>();
            ui.set_inserting(false);
            ui.set_swapping(false);
            ui.set_sets_open(false);
            ui.set_query(SharedString::new());
        }
        self.icons.borrow_mut().sets_open = false;
        self.icon_query(which, "");
        self.focus_canvas();
    }

    fn icon_query_edited(&mut self, query: &str) {
        let Some(which) = self.icons.borrow().open else {
            return;
        };
        self.icon_query(which, query);
        self.fill_icon_items();
        {
            // A keystroke marks the first of the icons still shown.
            let mut state = self.icons.borrow_mut();
            let any = !state.picker(which).items.is_empty();
            state.highlighted = any.then_some(0);
            state.highlight_shown = any;
        }
        self.show_icon_picker();
    }

    fn icon_query(&mut self, which: Which, query: &str) {
        let changed = self
            .icons
            .borrow_mut()
            .picker(which)
            .search
            .set_query(query);
        if !changed {
            return;
        }
        let shell = self.self_ref.clone();
        self.icons.borrow().debounce.start(
            TimerMode::SingleShot,
            Duration::from_millis(SEARCH_DEBOUNCE_MS as u64),
            move || {
                let Some(shell) = shell.upgrade() else { return };
                let Ok(shell) = shell.try_borrow() else {
                    return;
                };
                for which in [Which::Insert, Which::Swap] {
                    let request = shell
                        .icons
                        .borrow_mut()
                        .picker(which)
                        .search
                        .take_debounced_request();
                    if let Some(request) = request {
                        shell.ask_icons(Job::Search(which, request));
                    }
                }
                shell.icon_items_changed();
            },
        );
    }

    /// Results, or the failure that stands for them, are in.
    fn icon_results(&self, which: Which) {
        // A remembered set that no longer loads gives way to every set.
        let gone = {
            let mut state = self.icons.borrow_mut();
            let picker = state.picker(which);
            let gone = picker.search.failed
                && picker.remembered.is_some()
                && picker.search.query.trim().is_empty()
                && picker.search.set == picker.remembered;
            if gone {
                picker.remembered = None;
                picker.search.set_set(None);
            }
            gone
        };
        if gone {
            self.store_icon_set(None);
        }
        let previews = self.icons.borrow_mut().picker(which).search.want_visible();
        if self.icons.borrow().open == Some(which)
            && let Some(window) = self.window()
        {
            window.global::<Icons>().set_scroll(0.0);
        }
        self.icon_items_changed();
        self.ask_icon_previews(which, previews);
    }

    /// The list changed under the highlight, which goes.
    fn icon_items_changed(&self) {
        if self.icons.borrow().open.is_none() {
            return;
        }
        self.fill_icon_items();
        {
            let mut state = self.icons.borrow_mut();
            state.highlighted = None;
            state.highlight_shown = false;
        }
        self.show_icon_picker();
    }

    fn load_more_icons(&mut self) {
        let Some(which) = self.icons.borrow().open else {
            return;
        };
        let previews = {
            let mut state = self.icons.borrow_mut();
            let search = &mut state.picker(which).search;
            if !search.has_more() {
                return;
            }
            search.load_more();
            search.want_visible()
        };
        self.icon_items_changed();
        self.ask_icon_previews(which, previews);
    }

    /// The icons the open picker lists now. The rows of a group are together, as the TS list
    /// gathers its items by group.
    fn fill_icon_items(&self) {
        let recent = self.icon_history().recent;
        let mut state = self.icons.borrow_mut();
        let Some(which) = state.open else { return };
        let picker = state.picker(which);
        let visible = picker.search.visible();
        picker.items = picker_items(&picker.search, &picker.placed, &recent, &visible);
    }

    /// The grid's cells and groups, each at its place.
    fn show_icon_cells(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Icons>();
        let state = &mut *self.icons.borrow_mut();
        let Some(which) = state.open else { return };
        let selected = (which == Which::Swap)
            .then(|| state.section.name.clone())
            .flatten();
        let picker = match which {
            Which::Insert => &state.insert,
            Which::Swap => &state.swap,
        };
        let mut cells = Vec::with_capacity(picker.items.len());
        let mut groups = Vec::new();
        let (mut y, mut column) = (0.0_f32, 0_usize);
        let mut last: Option<&Option<PickerGroup>> = None;
        for item in &picker.items {
            if last != Some(&item.group) {
                if last.is_some() {
                    y += if column > 0 { CELL } else { 0.0 } - CELL_SPACE + GROUP_GAP;
                }
                column = 0;
                if let Some(group) = &item.group {
                    groups.push(IconGroupData {
                        label: group_label(group).into(),
                        y: y + 4.0,
                    });
                    y += GROUP_LABEL + 2.0;
                }
                last = Some(&item.group);
            } else if column == COLUMNS {
                column = 0;
                y += CELL;
            }
            let glyph = match state.glyphs.get(&item.value) {
                Some(image) => Some(image.clone()),
                None => picker
                    .search
                    .previews
                    .get(&item.value)
                    .and_then(|svg| Image::load_from_svg_data(svg.as_bytes()).ok())
                    .inspect(|image| {
                        state.glyphs.insert(item.value.clone(), image.clone());
                    }),
            };
            cells.push(IconCellData {
                name: item.value.as_str().into(),
                label: item.label.as_str().into(),
                set: item.description.as_str().into(),
                drawn: glyph.is_some(),
                glyph: glyph.unwrap_or_default(),
                selected: selected.as_deref() == Some(item.value.as_str()),
                x: 8.0 + column as f32 * CELL,
                y,
            });
            column += 1;
        }
        if column > 0 {
            y += CELL - CELL_SPACE;
        }
        ui.set_grid_height(y + 8.0);
        sync_rows(ui.get_groups(), groups, |rows| ui.set_groups(rows));
        sync_rows(ui.get_cells(), cells, |rows| ui.set_cells(rows));
    }

    /// Everything the picker shows apart from its set list.
    fn show_icon_picker(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Icons>();
        self.show_icon_cells();
        {
            let state = &mut *self.icons.borrow_mut();
            let Some(which) = state.open else { return };
            let search = &state.picker(which).search;
            ui.set_loading(search.loading);
            let empty = match empty_label(search) {
                EmptyLabel::SearchFailed => label(
                    "iconSearchFailed",
                    "Icons could not be loaded. Check your connection.",
                ),
                EmptyLabel::SearchingIcons => label("searchingIcons", "Searching…"),
                EmptyLabel::LoadingIcons => label("loadingIcons", "Loading icons…"),
                EmptyLabel::NoIconsFound => label("noIconsFound", "No icons found"),
                EmptyLabel::SearchHint => label(
                    "iconSearchHint",
                    "Type to search over 200,000 open-source icons",
                ),
            };
            let (first, rest) = balanced(&empty);
            ui.set_empty_first(first.into());
            ui.set_empty_rest(rest.into());
            ui.set_empty_label(empty.into());
            ui.set_footer_summary(
                match footer_summary(search) {
                    FooterSummary::Blank => String::new(),
                    FooterSummary::ResultCount(count) => {
                        let locale = LOCALE.with(|locale| locale.borrow().clone());
                        ui_count("panels", "iconResultCount", &locale, count as f64)
                            .unwrap_or_default()
                    }
                    FooterSummary::ResultCountCapped(count) => {
                        label("iconResultCountCapped", "{count}+ results")
                            .replace("{count}", &count.to_string())
                    }
                    FooterSummary::SetInfo {
                        name,
                        license,
                        total,
                    } => joined(&[Some(name), license, Some(number(total))]),
                    FooterSummary::SearchHint => label(
                        "iconSearchHint",
                        "Type to search over 200,000 open-source icons",
                    ),
                }
                .into(),
            );
            let set_name = match &search.set {
                None => label("allIconSets", "All icon sets"),
                Some(prefix) => search
                    .sets
                    .iter()
                    .find(|info| info.prefix == *prefix)
                    .map_or_else(|| prefix.clone(), |info| info.name.clone()),
            };
            ui.set_set_name(set_name.into());
        }
        self.show_icon_highlight(false);
        if self.icons.borrow().sets_open {
            self.show_icon_sets();
        }
    }

    /// The marked icon and the footer that names it; `reveal` scrolls it into the list.
    fn show_icon_highlight(&self, reveal: bool) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Icons>();
        let state = &mut *self.icons.borrow_mut();
        let Some(which) = state.open else { return };
        let (highlighted, shown) = (state.highlighted, state.highlight_shown);
        let picker = state.picker(which);
        let item = highlighted.and_then(|index| picker.items.get(index));
        ui.set_highlighted(item.and(highlighted).map_or(-1, |index| index as i32));
        ui.set_highlight_shown(shown);
        let (name, details) = item.map_or_else(Default::default, |item| {
            let details = highlight_details(&picker.search, &item.value);
            (
                item.label.clone(),
                joined(&[Some(details.set_name), details.license]),
            )
        });
        ui.set_footer_label(name.into());
        ui.set_footer_details(details.into());
        if reveal && let Some(index) = item.and(highlighted) {
            use slint::Model as _;
            if let Some(cell) = ui.get_cells().row_data(index) {
                let height = 384.0 - 80.0 - 29.0;
                let top = -ui.get_scroll();
                if cell.y < top {
                    ui.set_scroll(-cell.y);
                } else if cell.y + CELL - CELL_SPACE > top + height {
                    ui.set_scroll(height - (cell.y + CELL - CELL_SPACE));
                }
            }
        }
    }

    fn hover_icon(&mut self, index: usize) {
        {
            let mut state = self.icons.borrow_mut();
            if state.highlighted == Some(index) && state.highlight_shown {
                return;
            }
            state.highlighted = Some(index);
            state.highlight_shown = true;
        }
        self.show_icon_highlight(false);
    }

    /// The pointer left the list: nothing is marked, and the footer keeps the last name.
    fn leave_icons(&mut self) {
        self.icons.borrow_mut().highlight_shown = false;
        self.show_icon_highlight(false);
    }

    /// The keys: a row up or down from the marked icon, or either end. With nothing marked they
    /// start at the first icon.
    fn move_icon(&mut self, step: i32) {
        {
            let mut state = self.icons.borrow_mut();
            let Some(which) = state.open else { return };
            let count = state.picker(which).items.len();
            if count == 0 {
                return;
            }
            let ends = step.unsigned_abs() > 999;
            let target = match state.highlighted {
                None if !ends || step < 0 => 0,
                None => count - 1,
                Some(at) => at.saturating_add_signed(step as isize).min(count - 1),
            };
            state.highlighted = Some(target);
            state.highlight_shown = true;
        }
        self.show_icon_highlight(true);
    }

    fn pick_highlighted_icon(&mut self) {
        let index = {
            let state = self.icons.borrow();
            state.highlighted.filter(|_| state.highlight_shown)
        };
        if let Some(index) = index {
            self.pick_icon(index);
        }
    }

    /// `select` then `pick`: the picker closes, the icon is remembered, then inserted or swapped.
    fn pick_icon(&mut self, index: usize) {
        let picked = {
            let mut state = self.icons.borrow_mut();
            let Some(which) = state.open else { return };
            let name = state.picker(which).items.get(index);
            name.map(|item| (which, item.value.clone()))
        };
        let Some((which, name)) = picked else { return };
        self.close_icon_picker();
        let mut history = self.icon_history();
        history.remember(&name);
        self.workspace
            .borrow_mut()
            .storage
            .set(RECENT_ICONS_STORAGE_KEY, &history.recent_json());
        match which {
            Which::Insert => self.fetch_glyph(Purpose::Insert, None, &name, ICON_SIZE, None),
            Which::Swap => self.request_icon_change(PendingChange::Swap(name)),
        }
    }

    fn icon_history(&self) -> IconHistory {
        let workspace = self.workspace.borrow();
        let recent = workspace.storage.get(RECENT_ICONS_STORAGE_KEY);
        let set = workspace.storage.get(ICON_SET_STORAGE_KEY);
        IconHistory::from_storage(recent.as_deref(), set.as_deref())
    }

    fn store_icon_set(&self, prefix: Option<&str>) {
        self.workspace
            .borrow_mut()
            .storage
            .set(ICON_SET_STORAGE_KEY, prefix.unwrap_or_default());
    }

    // -- the set list --------------------------------------------------------------------------

    fn toggle_icon_sets(&mut self) {
        let open = {
            let mut state = self.icons.borrow_mut();
            state.sets_open = !state.sets_open;
            state.sets_query.clear();
            state.highlight_shown = false;
            state.sets_open
        };
        self.show_icon_highlight(false);
        if open {
            self.show_icon_sets();
            // The list opens on the chosen set.
            let chosen = {
                let mut state = self.icons.borrow_mut();
                let set = state
                    .open
                    .and_then(|which| state.picker(which).search.set.clone())
                    .unwrap_or_else(|| ALL_SETS.to_owned());
                state
                    .set_rows
                    .iter()
                    .position(|row| row.as_deref() == Some(set.as_str()))
            };
            self.mark_icon_set(chosen, true);
        }
        if let Some(window) = self.window() {
            window.global::<Icons>().set_sets_open(open);
        }
    }

    fn close_icon_sets(&mut self) {
        self.icons.borrow_mut().sets_open = false;
        if let Some(window) = self.window() {
            window.global::<Icons>().set_sets_open(false);
        }
    }

    fn icon_sets_query(&mut self, query: &str) {
        self.icons.borrow_mut().sets_query = query.to_owned();
        self.show_icon_sets();
        if let Some(window) = self.window() {
            window.global::<Icons>().set_sets_scroll(0.0);
        }
        let first = self
            .icons
            .borrow()
            .set_rows
            .iter()
            .position(Option::is_some);
        self.mark_icon_set(first, false);
    }

    /// The sets the search field leaves, by category (`groupedOptions`).
    fn show_icon_sets(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Icons>();
        let state = &mut *self.icons.borrow_mut();
        let Some(which) = state.open else { return };
        let query = state.sets_query.trim().to_owned();
        let search = &state.picker(which).search;
        let chosen = search.set.clone().unwrap_or_else(|| ALL_SETS.to_owned());
        ui.set_sets_empty(
            if search.sets_loading {
                label("loadingIconSets", "Loading icon sets…")
            } else {
                label("noIconSetsFound", "No icon sets found")
            }
            .into(),
        );
        let options: Vec<(SetOption, String, String)> = set_options(&search.sets)
            .into_iter()
            .map(|mut option| {
                let category = if option.value == ALL_SETS {
                    option.label = label("allIconSets", "All icon sets");
                    String::new()
                } else {
                    option
                        .category
                        .clone()
                        .unwrap_or_else(|| label("otherIconSets", "Other"))
                };
                let total = option.total.map(number).unwrap_or_default();
                (option, category, total)
            })
            .collect();
        let order: Vec<usize> = if query.is_empty() {
            (0..options.len()).collect()
        } else {
            let records: Vec<Record<'_>> = options
                .iter()
                .map(|(option, _, total)| Record {
                    fields: vec![
                        vec![option.label.as_str()],
                        vec![option.value.as_str()],
                        Vec::new(),
                        vec![total.as_str()],
                    ],
                })
                .collect();
            fuzzy_search(&records, &query)
        };
        let mut groups: IndexMap<&str, Vec<usize>> = IndexMap::new();
        for index in order {
            groups
                .entry(options[index].1.as_str())
                .or_default()
                .push(index);
        }
        let (mut rows, mut values, mut y) = (Vec::new(), Vec::new(), 0.0_f32);
        for (group, members) in groups {
            if !group.is_empty() {
                rows.push(IconSetRowData {
                    heading: true,
                    label: group.into(),
                    y,
                    ..Default::default()
                });
                values.push(None);
                y += 22.0;
            }
            for index in members {
                let (option, _, total) = &options[index];
                rows.push(IconSetRowData {
                    heading: false,
                    value: option.value.as_str().into(),
                    label: option.label.as_str().into(),
                    total: total.as_str().into(),
                    chosen: option.value == chosen,
                    y,
                });
                values.push(Some(option.value.clone()));
                y += 32.0;
            }
        }
        state.set_rows = values;
        ui.set_sets_height(y);
        sync_rows(ui.get_set_rows(), rows, |rows| ui.set_set_rows(rows));
    }

    fn mark_icon_set(&self, index: Option<usize>, reveal: bool) {
        self.icons.borrow_mut().set_highlighted = index;
        let Some(window) = self.window() else { return };
        let ui = window.global::<Icons>();
        ui.set_set_highlighted(index.map_or(-1, |index| index as i32));
        if reveal && let Some(index) = index {
            use slint::Model as _;
            if let Some(row) = ui.get_set_rows().row_data(index) {
                let height = 248.0_f32.min(ui.get_sets_height());
                let top = -ui.get_sets_scroll();
                if row.y < top {
                    ui.set_sets_scroll(-row.y);
                } else if row.y + 32.0 > top + height {
                    ui.set_sets_scroll(height - row.y - 32.0);
                }
            }
        }
    }

    fn move_icon_set(&mut self, step: i32) {
        let target = {
            let state = self.icons.borrow();
            let rows: Vec<usize> = state
                .set_rows
                .iter()
                .enumerate()
                .filter_map(|(index, row)| row.as_ref().map(|_| index))
                .collect();
            let at = state
                .set_highlighted
                .and_then(|marked| rows.iter().position(|row| *row == marked));
            let next = match at {
                Some(at) => at.saturating_add_signed(step as isize),
                None if step > 0 && step < 999 => 0,
                None if step < -999 => 0,
                None => rows.len().saturating_sub(1),
            };
            rows.get(next.min(rows.len().saturating_sub(1))).copied()
        };
        if target.is_some() {
            self.mark_icon_set(target, true);
        }
    }

    /// `chosenSet`: the person's choice, kept for the next visit.
    fn pick_icon_set(&mut self, index: usize) {
        let picked = {
            let state = self.icons.borrow();
            let value = state.set_rows.get(index).cloned().flatten();
            state.open.zip(value)
        };
        let Some((which, value)) = picked else { return };
        let prefix = chosen_set(&value);
        self.store_icon_set(prefix.as_deref());
        let request = {
            let mut state = self.icons.borrow_mut();
            let picker = state.picker(which);
            picker.remembered = None;
            picker
                .search
                .set_set(prefix.as_deref())
                .then(|| picker.search.begin_request())
                .flatten()
        };
        self.close_icon_sets();
        self.icon_items_changed();
        if let Some(request) = request {
            self.ask_icons(Job::Search(which, request));
        }
    }

    fn pick_highlighted_icon_set(&mut self) {
        let index = self.icons.borrow().set_highlighted;
        if let Some(index) = index {
            self.pick_icon_set(index);
        }
    }

    // -- edits ---------------------------------------------------------------------------------

    /// Fetches the icon an edit draws; the edit runs once it is here.
    fn fetch_glyph(
        &mut self,
        purpose: Purpose,
        frame: Option<JsString>,
        name: &str,
        size: f64,
        options: Option<JsValue>,
    ) {
        let Some(app) = self.app() else { return };
        self.flush_icon_color();
        let token = {
            let mut state = self.icons.borrow_mut();
            state.next_token += 1;
            let token = state.next_token;
            state.pending.insert(
                token,
                Pending {
                    purpose,
                    changes: app.borrow().editor.undo.changes(),
                    app: Rc::downgrade(&app),
                    frame,
                },
            );
            token
        };
        self.ask_icons(Job::Glyph {
            token,
            name: name.to_owned(),
            size,
            options,
        });
    }

    fn icon_arrived(&self, token: u64, icon: Result<IconData, String>) {
        let Some(pending) = self.icons.borrow_mut().pending.remove(&token) else {
            return;
        };
        // The edit needs the shell for itself; an answer read inside a call waits for its end.
        let shell = self.self_ref.clone();
        Timer::single_shot(Duration::ZERO, move || {
            if let Some(shell) = shell.upgrade()
                && let Ok(mut shell) = shell.try_borrow_mut()
            {
                shell.finish_icon_edit(pending, icon);
            }
        });
    }

    fn finish_icon_edit(&mut self, pending: Pending, icon: Result<IconData, String>) {
        // A closed document leaves nothing to draw the icon in.
        let Some(app) = pending.app.upgrade() else {
            return;
        };
        let insert = matches!(pending.purpose, Purpose::Insert);
        let done = icon.and_then(|icon| {
            let app = &mut *app.borrow_mut();
            // Another document took this one's place while the icon loaded.
            if app.editor.undo.changes() < pending.changes {
                return Ok(());
            }
            app.sync_view();
            app.editor
                .set_viewport_size(app.viewport.width, app.viewport.height);
            let App {
                document, editor, ..
            } = app;
            let graph = document.graph_mut();
            match (&pending.purpose, &pending.frame) {
                (Purpose::Insert, _) => editor
                    .insert_icon(
                        graph,
                        &icon,
                        &Color {
                            r: 0.0,
                            g: 0.0,
                            b: 0.0,
                            a: 1.0,
                        },
                    )
                    .map(|_| ()),
                (Purpose::Swap, Some(frame)) => editor.swap_icon_glyph(graph, frame, &icon),
                (Purpose::Reset, Some(frame)) => editor.reset_icon(graph, frame, &icon),
                (Purpose::Options, Some(frame)) => editor.set_icon_options(graph, frame, &icon),
                (_, None) => Ok(()),
            }
        });
        if let Err(error) = done {
            if insert {
                let message = label("insertIconFailed", "The icon could not be inserted.");
                self.toast(&message, ToastTone::Error);
            } else {
                // An uncaught error: its own message, once.
                let message = error.strip_prefix("Error: ").unwrap_or(&error).to_owned();
                let shown = self
                    .toasts
                    .iter()
                    .any(|toast| toast.message == message && toast.tone == ToastTone::Error);
                if !shown {
                    self.toast(&message, ToastTone::Error);
                }
            }
        }
        if self.app().is_some_and(|front| Rc::ptr_eq(&front, &app)) {
            self.after_panel_edit();
        } else {
            app.borrow_mut().dirty = true;
            self.refresh_workspace();
        }
    }

    /// `request(change)`: an edited icon asks before its edits go.
    fn request_icon_change(&mut self, change: PendingChange) {
        let modified = {
            let mut state = self.icons.borrow_mut();
            if state.section.modified {
                state.asked_of = state.section.frame_id.clone();
                state.asking = Some(change.clone());
            }
            state.section.modified
        };
        if modified {
            self.show_icon_question();
        } else {
            self.apply_icon_change(change);
        }
    }

    fn apply_icon_change(&mut self, change: PendingChange) {
        let Some(app) = self.app() else { return };
        let request = {
            let state = self.icons.borrow();
            let section = &state.section;
            let app = app.borrow();
            let graph = app.document.graph();
            let Some((frame, name)) = section.frame_id.clone().zip(section.name.clone()) else {
                return;
            };
            let Some(size) = section.refetch_size(graph) else {
                return;
            };
            match change {
                PendingChange::Swap(next) => {
                    if !section.should_swap(&next) {
                        return;
                    }
                    let options = section.swap_options(graph, &next);
                    (Purpose::Swap, frame, next, size, options)
                }
                PendingChange::Option(key, value) => {
                    if !section.should_set_option(&key, &value) {
                        return;
                    }
                    let mut over = JsObject::new();
                    over.insert(key.as_str(), value);
                    let options =
                        app.editor
                            .merged_icon_options(graph, &frame, &JsValue::Object(over));
                    (Purpose::Options, frame, name, size, options)
                }
            }
        };
        let (purpose, frame, name, size, options) = request;
        self.fetch_glyph(purpose, Some(frame), &name, size, options);
    }

    fn show_icon_question(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Icons>();
        let state = self.icons.borrow();
        if let Some(change) = &state.asking {
            let (description, confirm) = match change {
                PendingChange::Swap(name) => (
                    label(
                        "swapEditedIconDescription",
                        "Swapping draws {name} in place of this icon and discards the changes made to its paths.",
                    )
                    .replace("{name}", parse_icon_name(name).map_or(name, |(_, short)| short)),
                    label("swapIcon", "Swap icon"),
                ),
                PendingChange::Option(..) => (
                    label("changeEditedIconDescription", ""),
                    label("redrawIcon", "Redraw icon"),
                ),
            };
            ui.set_ask_heading(label("swapEditedIconHeading", "Discard your edits?").into());
            ui.set_ask_description(description.into());
            ui.set_ask_confirm(confirm.into());
            ui.set_ask_cancel(text_or("common", "cancel", "Cancel").into());
        }
        ui.set_asking(state.asking.is_some());
    }

    fn answer_icon_question(&mut self, confirmed: bool) {
        let change = self.icons.borrow_mut().asking.take();
        self.show_icon_question();
        self.focus_canvas();
        if confirmed && let Some(change) = change {
            self.apply_icon_change(change);
        }
    }

    fn reset_icon(&mut self) {
        let Some(app) = self.app() else { return };
        let request = {
            let state = self.icons.borrow();
            let app = app.borrow();
            let graph = app.document.graph();
            state.section.reset_frame().and_then(|frame| {
                let name = state.section.name.clone()?;
                let size = state.section.refetch_size(graph)?;
                let options = app.editor.icon_options(graph, &frame);
                Some((frame, name, size, options))
            })
        };
        if let Some((frame, name, size, options)) = request {
            self.fetch_glyph(Purpose::Reset, Some(frame), &name, size, options);
        }
    }

    fn detach_icon(&mut self) {
        let Some(frame) = self.icons.borrow().section.detach_frame() else {
            return;
        };
        self.flush_icon_color();
        self.with_app(|app| {
            let App {
                document, editor, ..
            } = app;
            let _ = editor.detach_icon(document.graph_mut(), &frame);
        });
        self.after_panel_edit();
    }

    /// A field of the section: an option's number, or the colour's code.
    pub(super) fn commit_icon_field(&mut self, id: &str, text: &str) -> bool {
        if id == "icon-color" {
            let state = self.icons.borrow();
            let color = state.section.color.clone();
            drop(state);
            if let (Some(current), Some(typed)) = (color, parse_hex(text)) {
                let next = Color {
                    a: current.a,
                    ..typed
                };
                self.with_app(|app| {
                    let _ = set_icon_color(app, &next);
                });
            }
            self.after_panel_edit();
            return true;
        }
        let Some(key) = id.strip_prefix("icon-option:") else {
            return false;
        };
        let value = {
            let state = self.icons.borrow();
            let range = state
                .section
                .option_controls
                .iter()
                .find_map(|option| match option {
                    IconOption::Range {
                        key: k, min, max, ..
                    } if k == key => Some((*min, *max)),
                    _ => None,
                });
            range.and_then(|(min, max)| {
                let current = option_number(&state.section, key);
                typed(text, &number_text(current)).map(|value| value.clamp(min, max))
            })
        };
        // The field shows the icon's own value until the redrawn icon arrives.
        self.refresh_icons();
        if let Some(value) = value
            && self
                .icons
                .borrow()
                .section
                .should_set_option(key, &JsValue::Number(value))
        {
            self.request_icon_change(PendingChange::Option(
                key.to_owned(),
                JsValue::Number(value),
            ));
        }
        true
    }

    /// The colours of an open picker's drag are one step, until the picker closes.
    pub(super) fn flush_icon_color(&self) {
        let app = self.icons.borrow_mut().color_batch.take();
        if let Some(app) = app.and_then(|app| app.upgrade()) {
            app.borrow_mut().editor.undo.commit_batch();
        }
    }

    /// A colour picked in the open picker (`setColor` while `picking`).
    pub(super) fn pick_icon_color(&self, color: &Color) {
        let Some(app) = self.app() else { return };
        let mut state = self.icons.borrow_mut();
        let app_ref = &mut *app.borrow_mut();
        if state.color_batch.is_none() {
            let key = state.section.frame_id.as_ref().map(|id| {
                let mut key: Vec<u16> = "icon-color:".encode_utf16().collect();
                key.extend(&id.0);
                JsString(key)
            });
            app_ref
                .editor
                .undo
                .begin_batch(JsString::from(COLOR_BATCH), key);
            state.color_batch = Some(Rc::downgrade(&app));
        }
        let _ = set_icon_color(app_ref, color);
    }

    // -- the section ---------------------------------------------------------------------------

    /// Follows the selection: the section's values, and the preview and set of a newly selected
    /// icon.
    pub(super) fn refresh_icons(&self) {
        let Some(window) = self.window() else { return };
        let Some(app) = self.app() else {
            window.global::<Icons>().set_show_section(false);
            return;
        };
        let (watch, moved, left) = {
            let Ok(app_ref) = app.try_borrow() else {
                return;
            };
            let mut state = self.icons.borrow_mut();
            let previous = state.section.name.clone();
            let name = state
                .section
                .begin_watch(&app_ref.editor, app_ref.document.graph());
            let changed = name != previous;
            if changed {
                state.preview = None;
                state.watching = name.clone().map(|name| Watched {
                    name,
                    preview: None,
                    sets: None,
                });
            }
            let moved = state.asking.is_some() && state.asked_of != state.section.frame_id;
            if moved {
                state.asking = None;
            }
            let front = Rc::downgrade(&app);
            let left = state.open.is_some()
                && state
                    .opened_over
                    .as_ref()
                    .is_some_and(|over| !over.ptr_eq(&front));
            let gone = state.open == Some(Which::Swap) && state.section.name.is_none();
            (name.filter(|_| changed), moved, left || gone)
        };
        if moved {
            window.global::<Icons>().set_asking(false);
        }
        if left {
            let mut state = self.icons.borrow_mut();
            state.open = None;
            state.sets_open = false;
            let ui = window.global::<Icons>();
            ui.set_inserting(false);
            ui.set_swapping(false);
            ui.set_sets_open(false);
        }
        self.show_icon_section();
        if let Some(name) = watch {
            self.ask_icons(Job::Collections);
            self.ask_icons(Job::Selected(name));
        }
    }

    /// The section takes the preview and the sets of the selected icon once both are in.
    fn finish_icon_watch(&self) {
        let Some(app) = self.app() else { return };
        {
            let Ok(app) = app.try_borrow() else { return };
            let state = &mut *self.icons.borrow_mut();
            let Some(Watched {
                name,
                preview: Some(preview),
                sets: Some(sets),
            }) = &state.watching
            else {
                return;
            };
            state.section.finish_watch(
                name,
                &app.editor,
                app.document.graph(),
                preview.clone(),
                sets,
            );
            if let Some(Watched {
                name,
                preview: Some(preview),
                ..
            }) = state.watching.take()
            {
                state.preview = preview.and_then(|svg| state.glyph(&name, &svg));
            }
        }
        self.show_icon_section();
    }

    fn show_icon_section(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Icons>();
        let state = self.icons.borrow();
        let section = &state.section;
        let Some(name) = &section.name else {
            ui.set_show_section(false);
            return;
        };
        ui.set_modified(section.modified);
        ui.set_name(
            parse_icon_name(name)
                .map_or(name.as_str(), |(_, short)| short)
                .into(),
        );
        ui.set_set(
            section
                .set_name
                .as_deref()
                .unwrap_or(prefix_of(name))
                .into(),
        );
        ui.set_preview_drawn(state.preview.is_some());
        ui.set_preview(state.preview.clone().unwrap_or_default());
        let (mut ranges, mut toggles) = (Vec::new(), Vec::new());
        for option in &section.option_controls {
            let IconOption::Range {
                key,
                min,
                max,
                step,
                ..
            } = option
            else {
                continue;
            };
            let value = option_number(section, key);
            if (*min, *max, *step) == (0.0, 1.0, 1.0) {
                toggles.push(IconToggleData {
                    key: key.as_str().into(),
                    label: option_label(option).into(),
                    on: value == 1.0,
                });
            } else {
                ranges.push(IconRangeData {
                    key: key.as_str().into(),
                    label: option_label(option).into(),
                    value: number_text(value).into(),
                });
            }
        }
        // Two to a row; the rows are rebuilt only when a value in them changed.
        let shown: Vec<Vec<IconRangeData>> = {
            use slint::Model as _;
            ui.get_ranges()
                .iter()
                .map(|row| row.iter().collect())
                .collect()
        };
        let rows: Vec<Vec<IconRangeData>> = ranges.chunks(2).map(<[_]>::to_vec).collect();
        if rows != shown {
            let rows: Vec<ModelRc<IconRangeData>> = rows
                .into_iter()
                .map(|row| ModelRc::new(VecModel::from(row)))
                .collect();
            ui.set_ranges(ModelRc::new(VecModel::from(rows)));
        }
        sync_rows(ui.get_toggles(), toggles, |rows| ui.set_toggles(rows));
        ui.set_has_color(section.color.is_some());
        if let Some(color) = &section.color {
            ui.set_color(slint_color(color, 1.0));
            ui.set_color_hex(hex(color).into());
        }
        ui.set_show_section(true);
    }

    /// Escape: the question, the set list or the picker goes.
    pub(super) fn escape_icon_overlay(&mut self) -> bool {
        let (asking, sets, open) = {
            let state = self.icons.borrow();
            (
                state.asking.is_some(),
                state.sets_open,
                state.open.is_some(),
            )
        };
        if asking {
            self.answer_icon_question(false);
        } else if sets {
            self.close_icon_sets();
        } else if open {
            self.close_icon_picker();
        }
        asking || sets || open
    }
}

fn option_number(section: &IconSection, key: &str) -> f64 {
    match section.options.get(key) {
        Some(JsValue::Number(value)) => *value,
        _ => section
            .option_controls
            .iter()
            .find(|option| option.key() == key)
            .and_then(|option| match option {
                IconOption::Range { default, .. } => Some(*default),
                IconOption::Choice { .. } => None,
            })
            .unwrap_or(0.0),
    }
}

fn number_text(value: f64) -> String {
    js_json::number_to_string(core_editor::panel::normalize_number_value(value))
}

fn selected_icon(app: &App) -> Option<JsString> {
    match app.editor.state.selected_ids.as_slice() {
        [id] => Some(id.clone()),
        _ => None,
    }
}

/// `setColor(next)`: the selected icon's tinted paths.
fn set_icon_color(app: &mut App, color: &Color) -> Result<(), String> {
    let Some(frame) = selected_icon(app) else {
        return Ok(());
    };
    let App {
        document, editor, ..
    } = app;
    editor.set_icon_color(document.graph_mut(), &frame, color)
}

/// The colour the colour picker opens on for the section's swatch.
pub(super) fn icon_color(app: &App) -> Option<Color> {
    let graph = app.document.graph();
    let node = graph.node(&selected_icon(app)?)?;
    core_editor::e7::icons::frame_icon_color(graph, node)
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    pairdraw_mcp_host::install_material_symbols_hooks();
    let weak = Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let ui = window.global::<Icons>();
    macro_rules! on {
        ($hook:ident, |$shell:ident $(, $arg:ident)*| $body:expr) => {{
            let with = with.clone();
            ui.$hook(move |$($arg),*| with(&|$shell| $body));
        }};
    }
    on!(on_toggle_insert, |shell| shell.toggle_insert_picker());
    on!(on_toggle_swap, |shell, y| shell.toggle_swap_picker(y));
    on!(on_close, |shell| shell.close_icon_picker());
    on!(on_query_edited, |shell, query| shell
        .icon_query_edited(&query));
    on!(on_hover, |shell, index| shell
        .hover_icon(index.max(0) as usize));
    on!(on_leave, |shell| shell.leave_icons());
    on!(on_move, |shell, step| shell.move_icon(step));
    on!(on_pick, |shell, index| shell
        .pick_icon(index.max(0) as usize));
    on!(on_pick_highlighted, |shell| shell.pick_highlighted_icon());
    on!(on_load_more, |shell| shell.load_more_icons());
    on!(on_toggle_sets, |shell| shell.toggle_icon_sets());
    on!(on_close_sets, |shell| shell.close_icon_sets());
    on!(on_sets_query_edited, |shell, query| shell
        .icon_sets_query(&query));
    on!(on_sets_move, |shell, step| shell.move_icon_set(step));
    on!(on_set_hover, |shell, index| {
        shell.mark_icon_set(usize::try_from(index).ok(), false)
    });
    on!(on_set_pick, |shell, index| shell
        .pick_icon_set(index.max(0) as usize));
    on!(on_set_pick_highlighted, |shell| shell
        .pick_highlighted_icon_set());
    on!(on_answers_ready, |shell| shell.icon_answers());
    on!(on_reset, |shell| shell.reset_icon());
    on!(on_detach, |shell| shell.detach_icon());
    on!(on_toggle_option, |shell, key, on| {
        shell.request_icon_change(PendingChange::Option(
            key.to_string(),
            JsValue::Number(if on { 1.0 } else { 0.0 }),
        ))
    });
    on!(on_confirm, |shell| shell.answer_icon_question(true));
    on!(on_cancel, |shell| shell.answer_icon_question(false));
}

/// The texts that stay the same while the app runs.
pub(super) fn apply_labels(window: &MainWindow) {
    let ui = window.global::<Icons>();
    let set = |key: &str, fallback: &str| -> SharedString { label(key, fallback).into() };
    ui.set_heading_insert(set("insertIcon", "Insert icon"));
    ui.set_search_label(set("searchIcons", "Search icons..."));
    ui.set_close_label(text_or("common", "close", "Close").into());
    ui.set_set_label(set("iconSet", "Icon set"));
    ui.set_sets_search_label(set("searchIconSets", "Search icon sets..."));
    ui.set_title(set("icon", "Icon"));
    ui.set_modified_label(set("iconModified", "Modified"));
    ui.set_reset_label(set("resetIcon", "Reset to the original icon"));
    ui.set_detach_label(set("detachIcon", "Detach icon"));
    ui.set_swap_label(set("swapIcon", "Swap icon"));
    ui.set_color_label(set("iconColor", "Icon color"));
    ui.set_edit_color_label(set("editColor", "Edit color"));
}
