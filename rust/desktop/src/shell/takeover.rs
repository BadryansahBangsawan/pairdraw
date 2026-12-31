//! What an earlier Pairdraw kept comes along (ADR-077): the data of the web-based 0.22.5 by
//! itself on the first start, that of the beta when the person says so. `takeover` does the work
//! and knows its rules; here it runs in a thread beside the windows, and a card says what came.
//!
//! One takeover per process, on the UI thread; every window shows the same card.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use app_documents::session::SESSION_STORAGE_KEY;
use desktop_services::{BUNDLE_IDENTIFIER, INSTALLED_IDENTIFIER};
use slint::{ComponentHandle as _, Global as _};
use takeover::{
    Beta, Brought, Earlier, From, Kind, Outcome, Own, Places, Problem, Profile, Settings, Takeover,
    Web, What, has_beta, merge, progress,
};

use super::language::{fill, native, tr, tr_count};
use super::windows::{self, when_free};
use super::{PaletteItem, ToastTone};
use crate::storage::LocalStorage;
use crate::{MainWindow, StatesUi};

type Opener = Arc<dyn Fn() -> Box<dyn Earlier> + Send + Sync>;

/// Where earlier data may be, and where it goes.
#[derive(Clone)]
pub struct Plan {
    pub places: Places,
    pub web: Option<Opener>,
    pub beta: Option<Opener>,
    /// The beta's folder, which exists only on some computers.
    pub beta_folder: PathBuf,
}

impl Plan {
    /// Only the released app takes over by itself. Another build, which has a data id of its own,
    /// does so when `PAIRDRAW_TAKEOVER_FROM` names a webview's profile or `PAIRDRAW_TAKEOVER_BETA`
    /// a beta's folder; one that is kept off the person's data never does.
    pub fn of_this_app() -> Option<Self> {
        let named = |name: &str| std::env::var_os(name).map(PathBuf::from);
        if named("PAIRDRAW_DESKTOP_RECOVERY_DIR").is_some()
            || named("PAIRDRAW_DESKTOP_STORAGE").is_some()
        {
            return None;
        }
        let released = BUNDLE_IDENTIFIER == INSTALLED_IDENTIFIER;
        let (web, beta) = (
            named("PAIRDRAW_TAKEOVER_FROM"),
            named("PAIRDRAW_TAKEOVER_BETA"),
        );
        if !released && web.is_none() && beta.is_none() {
            return None;
        }
        let places = Places::new(desktop_services::system_roots().ok()?);
        let roots = places.roots.clone();
        let beta_folder = beta.unwrap_or_else(|| takeover::beta_folder(&roots));
        let folder = beta_folder.clone();
        let from_web: Option<Opener> = (released || web.is_some()).then(|| {
            let roots = roots.clone();
            Arc::new(move || {
                let profile = match &web {
                    Some(root) => Profile::at(root.clone()),
                    None => takeover::web_profile(&roots),
                };
                Box::new(Web(profile)) as Box<dyn Earlier>
            }) as Opener
        });
        Some(Self {
            places,
            web: from_web,
            beta: Some(Arc::new(move || {
                Box::new(Beta {
                    roots: roots.clone(),
                    folder: folder.clone(),
                })
            })),
            beta_folder,
        })
    }

    fn opener(&self, from: From) -> Option<&Opener> {
        match from {
            From::Web => self.web.as_ref(),
            From::Beta => self.beta.as_ref(),
        }
    }

    fn open(&self, from: From) -> Result<Option<Takeover>, Problem> {
        let Some(opener) = self.opener(from) else {
            return Ok(None);
        };
        Takeover::open(self.places.clone(), from, opener())
            .map_err(|error| Problem::io(What::Settings, &error))
    }

    fn has_beta(&self) -> bool {
        self.beta.is_some() && has_beta(&self.beta_folder)
    }

    fn unfinished(&self, from: From) -> bool {
        self.opener(from).is_some() && !progress(&self.places, from).finished
    }

    /// What the starts gave up on is still here for the command.
    fn web_left(&self) -> bool {
        self.web.is_some() && progress(&self.places, From::Web).left()
    }
}

/// What came of a run that every window's card tells.
#[derive(Clone, Default)]
struct Told {
    brought: Brought,
    settings: bool,
    problems: Vec<Problem>,
}

#[derive(Clone, Default)]
enum Card {
    #[default]
    None,
    /// The beta's data.
    Offer,
    Works,
    Told(From, Told),
}

enum Event {
    Landed(Kind, String),
    Done(Box<Done>),
}

struct Done {
    /// None when another process has it or it could not begin.
    takeover: Option<Takeover>,
    settings: Option<Result<Settings, Problem>>,
    outcome: Outcome,
}

type Queue = Arc<Mutex<Vec<(u64, Event)>>>;

#[derive(Default)]
struct Moves {
    plan: Option<Plan>,
    card: Card,
    running: Option<From>,
    /// The person asked for it, so its end is told whatever it is.
    asked: bool,
    /// The settings came before the first window did.
    settings: bool,
    then: Option<From>,
    copies: Vec<String>,
    /// Counts the plans, so that a test's thread does not answer the next test.
    turn: u64,
    queue: Queue,
}

thread_local! {
    static MOVES: RefCell<Moves> = RefCell::default();
}

fn with<R>(f: impl FnOnce(&mut Moves) -> R) -> R {
    MOVES.with(|moves| f(&mut moves.borrow_mut()))
}

fn locked(queue: &Queue) -> MutexGuard<'_, Vec<(u64, Event)>> {
    queue.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Fills the settings file before it is read for the first time. What does not work here is tried
/// again, and told, with the documents.
pub fn settings_at_start(plan: &Plan) {
    let state = progress(&plan.places, From::Web);
    if plan.web.is_none() || state.finished || state.settings {
        return;
    }
    let file = plan.places.folder.join("local-storage.json");
    let locale = crate::workspace::unchosen_locale();
    if let Ok(Some(takeover)) = plan.open(From::Web)
        && let Ok(any) = takeover.settings_into(&file, &locale)
    {
        if any {
            super::side_layout::keep_left_closed(&mut LocalStorage::file(file));
        }
        with(|moves| moves.settings = any);
    }
}

/// Goes on with what is not finished, or offers the beta's data. `None` has nothing to bring.
pub fn start(plan: Option<Plan>) {
    with(|moves| {
        *moves = Moves {
            plan: plan.clone(),
            settings: moves.settings,
            turn: moves.turn + 1,
            ..Moves::default()
        }
    });
    if let Some(plan) = plan {
        if plan.unfinished(From::Web) {
            run(From::Web, false);
        } else {
            beta_next(&plan);
        }
    }
    show_cards();
}

/// The beta's turn: it goes on when the person wanted it, and is offered once.
fn beta_next(plan: &Plan) {
    let state = progress(&plan.places, From::Beta);
    if state.finished || !plan.has_beta() {
        return;
    }
    if state.wanted {
        run(From::Beta, false);
    } else if !state.offered {
        with(|moves| moves.card = Card::Offer);
    }
}

/// Whether there is something the person may still bring over.
pub(super) fn available() -> bool {
    with(|moves| moves.plan.clone()).is_some_and(|plan| plan.has_beta() || plan.web_left())
}

pub(super) fn palette_item() -> PaletteItem {
    PaletteItem {
        id: "import-earlier".to_owned(),
        label: native("takeoverCommand").to_owned(),
        icon: Some("folder-input".to_owned()),
        keys: Vec::new(),
        description: None,
        keywords: ["beta", "migrate", "old", "drafts", "settings"]
            .map(str::to_owned)
            .to_vec(),
        disabled: false,
        children: Vec::new(),
        search_only: false,
    }
}

/// The command: everything that is not here yet.
pub(super) fn ask() {
    let (plan, running) = with(|moves| {
        moves.asked = true;
        (moves.plan.clone(), moves.running.is_some())
    });
    if running {
        with(|moves| moves.card = Card::Works);
        show_cards();
        return;
    }
    let Some(plan) = plan else { return };
    let beta = plan.has_beta();
    if beta {
        answer(&plan, true);
    }
    if plan.web_left() {
        with(|moves| moves.then = beta.then_some(From::Beta));
        run(From::Web, true);
    } else if beta {
        run(From::Beta, true);
    }
}

/// Notes the answer to the offer. Without the note it is made again at the next start.
fn answer(plan: &Plan, wanted: bool) {
    let noted = plan
        .open(From::Beta)
        .map(|takeover| takeover.map_or(Ok(()), |takeover| takeover.answered(wanted)));
    if let Err(error) = noted.unwrap_or_else(|problem| Err(std::io::Error::other(problem.why))) {
        eprintln!("The answer about the beta's data is not kept: {error}");
    }
}

/// Runs in a thread; what it reports arrives in [`deliver`] on this one.
fn run(from: From, asked: bool) {
    let Some((plan, queue, turn)) = with(|moves| {
        moves.running = Some(from);
        moves.asked |= asked;
        moves.copies.clear();
        // Nobody waits for what they did not ask for.
        moves.card = if moves.asked { Card::Works } else { Card::None };
        Some((moves.plan.clone()?, moves.queue.clone(), moves.turn))
    }) else {
        return;
    };
    show_cards();
    std::thread::spawn(move || {
        let tell = |event| {
            locked(&queue).push((turn, event));
            // Without an event loop, in a test, the caller asks for the answers itself.
            _ = slint::invoke_from_event_loop(deliver);
        };
        let done = match plan.open(from) {
            Ok(Some(takeover)) => {
                let settings = (!takeover.progress().settings).then(|| takeover.earlier_settings());
                let outcome =
                    takeover.documents(&mut |kind, id| tell(Event::Landed(kind, id.to_owned())));
                Done {
                    takeover: Some(takeover),
                    settings,
                    outcome,
                }
            }
            Ok(None) => Done {
                takeover: None,
                settings: None,
                outcome: Outcome::default(),
            },
            Err(problem) => Done {
                takeover: None,
                settings: None,
                outcome: Outcome {
                    problems: vec![problem],
                    ..Outcome::default()
                },
            },
        };
        tell(Event::Done(Box::new(done)));
    });
}

/// Takes in what the thread reported.
pub fn deliver() {
    let events = with(|moves| {
        let mut events = std::mem::take(&mut *locked(&moves.queue));
        events.retain(|(turn, _)| *turn == moves.turn);
        events
    });
    let mut landed = false;
    for (_, event) in events {
        match event {
            Event::Landed(kind, id) => {
                landed = true;
                if kind == Kind::Recovery {
                    with(|moves| moves.copies.push(id));
                }
            }
            Event::Done(done) => finish(*done),
        }
    }
    if landed {
        for window in windows::all() {
            when_free(Rc::downgrade(&window.shell), |shell| shell.refresh_home());
        }
    }
}

fn finish(done: Done) {
    let Some(from) = with(|moves| moves.running.take()) else {
        return;
    };
    let Done {
        takeover,
        settings,
        outcome,
    } = done;
    let mut told = Told {
        brought: outcome.brought,
        settings: from == From::Web && with(|moves| std::mem::take(&mut moves.settings)),
        problems: outcome.problems,
    };
    let window = windows::all().into_iter().next().or_else(windows::parked);
    let Some(window) = window else {
        // The app is ending. What is left comes at the next start.
        return;
    };
    let mut storage = window.workspace.borrow().storage.clone();
    if let Some(takeover) = &takeover {
        let brought = (from == From::Web, outcome.entries);
        store(takeover, &mut storage, settings, brought, &mut told);
    }
    let news = match &takeover {
        Some(takeover) => takeover.close(&told.problems).unwrap_or_else(|error| {
            // It only runs again and finds everything here.
            eprintln!("The takeover is not marked as done: {error}");
            !told.problems.is_empty()
        }),
        None => !told.problems.is_empty(),
    };
    drop(takeover);
    let copies = with(|moves| std::mem::take(&mut moves.copies));
    if !copies.is_empty()
        && let Some(window) = windows::front()
    {
        when_free(Rc::downgrade(&window.shell), move |shell| {
            shell.list_brought_copies(&copies)
        });
    }
    let then = with(|moves| moves.then.take());
    let asked = with(|moves| moves.asked);
    let any = !told.brought.is_empty() || told.settings;
    let quiet = !any && !news && (!asked || told.problems.is_empty());
    with(|moves| {
        moves.card = if quiet {
            Card::None
        } else {
            Card::Told(from, told)
        };
    });
    match then {
        // One that has something to say waits for the person before the next begins.
        Some(next) if quiet => return run(next, true),
        Some(next) => with(|moves| moves.then = Some(next)),
        None if quiet => next_or_nothing(asked),
        None => {}
    }
    show_cards();
}

/// Nothing is told about the last run: what comes after it.
fn next_or_nothing(asked: bool) {
    with(|moves| moves.asked = false);
    if asked {
        if let Some(window) = windows::front() {
            when_free(Rc::downgrade(&window.shell), |shell| {
                shell.toast(native("takeoverNothing"), ToastTone::Done);
            });
        }
    } else if let Some(plan) = with(|moves| moves.plan.clone()) {
        beta_next(&plan);
    }
}

/// Puts the settings and the larger entries into the store of the running app.
fn store(
    takeover: &Takeover,
    storage: &mut LocalStorage,
    settings: Option<Result<Settings, Problem>>,
    (web, entries): (bool, Settings),
    told: &mut Told,
) {
    match settings {
        None => {}
        Some(Err(problem)) => told.problems.push(problem),
        Some(Ok(earlier)) => {
            let values: BTreeMap<String, String> = storage
                .keys()
                .into_iter()
                .filter_map(|key| Some((key.clone(), storage.get(&key)?)))
                .collect();
            let changes = merge(
                &Own {
                    values: &values,
                    unchosen_locale: &crate::workspace::unchosen_locale(),
                },
                &earlier,
            );
            let any = !changes.is_empty();
            let preferences = app_documents::preferences::STORAGE_KEY;
            let web = web && earlier.iter().any(|(key, _)| key == preferences);
            let session = changes.iter().any(|(key, _)| key == SESSION_STORAGE_KEY);
            let stored = storage
                .set_all(changes)
                .and_then(|()| takeover.settings_stored());
            match stored {
                Ok(()) => told.settings |= any,
                Err(error) => told.problems.push(Problem::io(What::Settings, &error)),
            }
            // Before anything writes what is open now over the list.
            if session && let Some(main) = windows::get(windows::MAIN_WINDOW_LABEL) {
                when_free(Rc::downgrade(&main.shell), |shell| shell.restore_session());
            }
            if any {
                let closed = web && super::side_layout::keep_left_closed(storage);
                follow_settings(storage, closed);
            }
        }
    }
    let new: Settings = entries
        .into_iter()
        .filter(|(key, _)| storage.get(key).is_none())
        .collect();
    let libraries = new.iter().filter(|(key, _)| key.ends_with("/latest"));
    let libraries = libraries.count();
    match storage.set_all(new) {
        Ok(()) => told.brought.libraries += libraries,
        Err(error) => told.problems.push(Problem::io(What::Library(None), &error)),
    }
}

/// The settings changed under the open windows.
fn follow_settings(storage: &LocalStorage, closed: bool) {
    crate::web_fonts::follow_settings(storage);
    for window in windows::all() {
        when_free(Rc::downgrade(&window.shell), move |shell| {
            shell.reload_shared_settings();
            // The preference for a closed panel is often the default, which is no change.
            if closed {
                super::commands::follow_layers_open(shell, Some(false));
            }
            shell.load_mcp_settings();
        });
    }
}

/// The card's main button.
fn act() {
    let (card, plan) = with(|moves| (std::mem::take(&mut moves.card), moves.plan.clone()));
    match (card, plan) {
        (Card::Offer, Some(plan)) => {
            answer(&plan, true);
            run(From::Beta, true);
        }
        (Card::Told(from, told), _) if !told.problems.is_empty() => run(from, true),
        (Card::Told(..), _) => {
            if let Some(window) = windows::front() {
                when_free(Rc::downgrade(&window.shell), |shell| shell.show_drafts());
            }
            go_on();
        }
        (card, _) => with(|moves| moves.card = card),
    }
    show_cards();
}

fn close() {
    let (card, plan) = with(|moves| (std::mem::take(&mut moves.card), moves.plan.clone()));
    match (card, plan) {
        (Card::Offer, Some(plan)) => answer(&plan, false),
        (Card::Told(..), _) => go_on(),
        (card, _) => with(|moves| moves.card = card),
    }
    show_cards();
}

/// The person has read about the last run.
fn go_on() {
    let (then, plan) = with(|moves| {
        moves.asked = false;
        (moves.then.take(), moves.plan.clone())
    });
    match (then, plan) {
        (Some(next), _) => run(next, true),
        (None, Some(plan)) => beta_next(&plan),
        (None, None) => {}
    }
}

// -- the card -----------------------------------------------------------------------------------

#[derive(Default)]
struct Face {
    title: String,
    detail: String,
    main: String,
    later: String,
    failed: bool,
    works: bool,
}

fn counted(key: &str, count: usize, one: &str, many: &str) -> Option<String> {
    (count > 0).then(|| tr_count("native", key, count, one, many))
}

fn face(card: &Card) -> Option<Face> {
    let told = match card {
        Card::None => return None,
        Card::Offer => {
            return Some(Face {
                title: native("takeoverOffer").to_owned(),
                detail: format!(
                    "{}\n{}",
                    native("takeoverOfferDetail"),
                    native("takeoverLater")
                ),
                main: native("takeoverImport").to_owned(),
                later: native("takeoverNotNow").to_owned(),
                ..Face::default()
            });
        }
        Card::Works => {
            return Some(Face {
                title: native("takeoverWorks").to_owned(),
                works: true,
                ..Face::default()
            });
        }
        Card::Told(_, told) => told,
    };
    let brought = &told.brought;
    let lines: Vec<String> = [
        counted(
            "takeoverDrafts",
            brought.drafts,
            "{count} draft",
            "{count} drafts",
        ),
        counted(
            "takeoverCloud",
            brought.cloud_copies,
            "{count} design that waited for its upload, now a draft",
            "{count} designs that waited for their upload, now drafts",
        ),
        counted(
            "takeoverCopies",
            brought.recovery,
            "{count} recovery copy",
            "{count} recovery copies",
        ),
        counted(
            "takeoverLibraries",
            brought.libraries,
            "{count} library",
            "{count} libraries",
        ),
        told.settings.then(|| native("takeoverSettings").to_owned()),
    ]
    .into_iter()
    .flatten()
    .collect();
    if told.problems.is_empty() {
        let drafts = brought.drafts + brought.cloud_copies > 0;
        return Some(Face {
            title: native("takeoverDone").to_owned(),
            detail: lines.join("\n"),
            main: if drafts { native("takeoverShow") } else { "" }.to_owned(),
            ..Face::default()
        });
    }
    let mut said = vec![if told.problems.iter().any(|problem| problem.space) {
        native("takeoverFull").to_owned()
    } else {
        let left = native("takeoverLeft").replace("{names}", &names(&told.problems));
        format!("{left}\n{}", native("takeoverSafe"))
    }];
    if !lines.is_empty() {
        said.push(native("takeoverCame").replace("{names}", &lines.join(" · ")));
    }
    Some(Face {
        title: native("takeoverFailed").to_owned(),
        detail: said.join("\n"),
        main: tr("notifications", "canvasTryAgain", "Try again").to_owned(),
        failed: true,
        ..Face::default()
    })
}

/// What was left, by name; more than three are counted.
fn names(problems: &[Problem]) -> String {
    const SHOWN: usize = 3;
    let mut names: Vec<String> = Vec::new();
    for problem in problems {
        let name = match &problem.what {
            What::Settings => native("takeoverAllSettings"),
            What::Documents(Kind::Recovery) => native("takeoverAllCopies"),
            What::Documents(_) => native("takeoverAllDrafts"),
            What::Document(name) if name.is_empty() => "Untitled",
            What::Library(None) => native("takeoverAllLibraries"),
            What::Document(name) | What::Library(Some(name)) => name,
        };
        if !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
    }
    let more = names.len().saturating_sub(SHOWN);
    names.truncate(SHOWN);
    let shown = names.join(", ");
    if more == 0 {
        return shown;
    }
    let text = "{names} and {count} more";
    fill(
        &tr_count("native", "takeoverMore", more, text, text),
        &[("names", &shown)],
    )
}

fn show_cards() {
    for window in windows::all() {
        show_card(&window.window);
    }
}

/// The card of `window`, for one that was just built or whose language changed.
pub(super) fn show_card(window: &MainWindow) {
    let face = with(|moves| face(&moves.card)).unwrap_or_default();
    let ui = StatesUi::get(window);
    ui.set_takeover_detail(face.detail.into());
    ui.set_takeover_main(face.main.into());
    ui.set_takeover_later(face.later.into());
    ui.set_takeover_failed(face.failed);
    ui.set_takeover_works(face.works);
    ui.set_takeover_title(face.title.into());
}

pub(super) fn install_card(window: &MainWindow) {
    let ui = window.global::<StatesUi>();
    ui.on_takeover_act(act);
    ui.on_takeover_closed(close);
    show_card(window);
}

impl super::Shell {
    fn show_drafts(&mut self) {
        self.leave_document();
        self.workspace.borrow_mut().show_home();
        self.after_tab_change();
        self.home_place_chosen(super::home_lists::DRAFTS);
    }
}
