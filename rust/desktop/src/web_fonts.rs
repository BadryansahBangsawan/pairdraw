//! Fonts from the web for the documents on screen (`editor/fonts/index.ts`,
//! `editor/text/pending-layout.ts`): what a text needs and the computer lacks is downloaded on
//! threads of its own, a few families at a time, and the texts are laid out again when it is here.
//! The app's thread never waits for it, and no request holds a character of a document.
//!
//! The font host tells what it lacks ([`core_font_host::defer_downloads`]). An agent's call, whose
//! answer depends on the font, runs again when it is here ([`core_editor::later`]).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use core_editor::later;
use core_font_host::{FontHost, WantedFont, process_host};
use core_web_font::{
    FamilyFace, FetchError, FetchInit, FetchResponse, ProviderId, ResolvedWebFont, WebFontFetch,
    WebFontResolver, process_web_font_fetch, process_web_fonts_online,
};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodeType, SceneNode};

use crate::App;
use crate::font_cache;
use crate::shell::windows;

/// How soon answers are looked at again when a document or a dialog holds the app.
const ASK_AGAIN: Duration = Duration::from_millis(50);

/// How many are downloaded at a time.
const DOWNLOADS: usize = 4;

type Providers = Vec<(ProviderId, bool)>;
type Face = (String, String);

enum Ask {
    Faces(String),
    Catalog(ProviderId),
    Font(WantedFont),
}

enum Found {
    Faces(String, Vec<FamilyFace>),
    Catalog(ProviderId, Vec<String>),
    Font(WantedFont, Option<ResolvedWebFont>),
}

struct Job {
    ask: Ask,
    providers: Providers,
    /// Where downloads are kept.
    folder: Option<PathBuf>,
    generation: u64,
}

type Answers = Arc<Mutex<VecDeque<(u64, Found)>>>;

#[derive(Default)]
struct Online {
    providers: Providers,
    /// Where downloads are kept and looked for first; none in a program that names no folder.
    folder: Option<PathBuf>,
    /// Goes up when the switches change or everything is tried again: what was asked before that
    /// is not asked any more, and its answers are dropped.
    generation: Arc<AtomicU64>,
    waiting: VecDeque<WantedFont>,
    in_flight: Vec<WantedFont>,
    /// Families of which one style came and does not draw the others, or none came: their other
    /// styles are files of their own.
    apart: HashSet<String>,
    /// Faces no provider had, with the characters a face that is loaded was asked for.
    failed: HashMap<Face, Option<String>>,
    faces: HashMap<String, Vec<FamilyFace>>,
    faces_asked: HashSet<String>,
    catalogs_asked: HashSet<ProviderId>,
    /// The providers that answered the last time, with a list or without one.
    catalogs_heard: HashSet<ProviderId>,
    worker: Option<Sender<Job>>,
    answers: Answers,
}

thread_local! {
    static ONLINE: RefCell<Online> = RefCell::default();
}

impl Online {
    fn now(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }

    fn is_on(&self) -> bool {
        process_web_fonts_online() && self.providers.iter().any(|(_, enabled)| *enabled)
    }

    fn start_over(&mut self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
        self.waiting.clear();
        self.in_flight.clear();
        self.apart.clear();
        self.failed.clear();
        self.faces.clear();
        self.faces_asked.clear();
        self.catalogs_asked.clear();
        self.catalogs_heard.clear();
    }

    fn send(&mut self, ask: Ask) {
        let job = Job {
            ask,
            providers: self.providers.clone(),
            folder: self.folder.clone(),
            generation: self.now(),
        };
        let sender = self.worker.get_or_insert_with(|| {
            let (sender, jobs) = channel();
            let (jobs, lists) = (Arc::new(Mutex::new(jobs)), Lists::default());
            for _ in 0..DOWNLOADS {
                let (jobs, lists) = (Arc::clone(&jobs), Arc::clone(&lists));
                let (answers, current) = (Arc::clone(&self.answers), Arc::clone(&self.generation));
                std::thread::spawn(move || work(&jobs, &lists, &answers, &current));
            }
            sender
        });
        let _ = sender.send(job);
    }

    fn want(&mut self, wanted: WantedFont) {
        // What is kept is drawn with the switches off too: no request is made for it.
        if !self.is_on() && self.folder.is_none() {
            return;
        }
        let failed = self
            .failed
            .get(&(wanted.family.clone(), wanted.style.clone()));
        let hopeless = failed.is_some_and(|asked| {
            asked.as_ref().is_none_or(|asked| {
                wanted
                    .characters
                    .chars()
                    .all(|character| asked.contains(character))
            })
        });
        if hopeless {
            return;
        }
        let (family, style) = (wanted.family.clone(), wanted.style.clone());
        later::wait_for(format!("font {family} {style}"), move || {
            !awaits(&family, Some(&style))
        });
        let same =
            |other: &WantedFont| other.family == wanted.family && other.style == wanted.style;
        // The texts are looked at again when it arrives, for what they need more.
        if self.in_flight.iter().any(same) {
            return;
        }
        match self.waiting.iter_mut().find(|other| same(other)) {
            Some(other) => {
                for character in wanted.characters.chars() {
                    if !other.characters.contains(character) {
                        other.characters.push(character);
                    }
                }
            }
            None => self.waiting.push_back(wanted),
        }
        self.send_next();
    }

    fn send_next(&mut self) {
        while self.in_flight.len() < DOWNLOADS {
            // A variable font draws all styles of its family, so the first one comes by itself.
            let next = self.waiting.iter().position(|next| {
                self.apart.contains(&next.family)
                    || !self.in_flight.iter().any(|one| one.family == next.family)
            });
            let Some(next) = next.and_then(|next| self.waiting.remove(next)) else {
                return;
            };
            self.in_flight.push(next.clone());
            self.send(Ask::Font(next));
        }
    }

    fn awaited(&self) -> impl Iterator<Item = &WantedFont> {
        self.in_flight.iter().chain(&self.waiting)
    }
}

// -- the threads that download ----------------------------------------------------------------------

/// The lists of the providers: each thread reads them, and one of them downloads them.
type Lists = Arc<Mutex<HashMap<(u64, String), Arc<Mutex<Option<FetchResponse>>>>>>;

fn is_font_file(body: &[u8]) -> bool {
    [
        &b"wOF2"[..],
        b"wOFF",
        b"OTTO",
        b"ttcf",
        b"true",
        b"\0\x01\0\0",
    ]
    .iter()
    .any(|start| body.starts_with(start))
}

/// Stops asking as soon as the switches change.
struct WhileCurrent {
    inner: Box<dyn WebFontFetch>,
    generation: u64,
    current: Arc<AtomicU64>,
    lists: Lists,
    /// A request got no answer: what the resolver remembers of it says nothing of the fonts.
    broken: Arc<AtomicBool>,
}

impl WebFontFetch for WhileCurrent {
    fn fetch(&mut self, url: &str, init: &FetchInit) -> Result<FetchResponse, FetchError> {
        if self.current.load(Ordering::Relaxed) != self.generation {
            return Err(FetchError("The online fonts changed".to_owned()));
        }
        let key = (self.generation, format!("{url} {:?}", init.headers));
        let list = Arc::clone(
            self.lists
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(key.clone())
                .or_default(),
        );
        // Whoever asks for the same waits here for the first one's answer.
        let mut list = list.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(answer) = &*list {
            return Ok(answer.clone());
        }
        let answer = self.inner.fetch(url, init);
        match &answer {
            Ok(answer) if answer.ok() && !is_font_file(&answer.body) => {
                *list = Some(answer.clone());
            }
            _ => {
                self.lists
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&key);
            }
        }
        if answer.is_err() {
            self.broken.store(true, Ordering::Relaxed);
        }
        answer
    }

    fn set_download_deadline(&mut self, deadline: Option<Instant>) {
        self.inner.set_download_deadline(deadline);
    }
}

fn resolver(
    providers: &Providers,
    generation: u64,
    current: &Arc<AtomicU64>,
    lists: &Lists,
    broken: &Arc<AtomicBool>,
) -> WebFontResolver {
    let mut resolver = WebFontResolver::new();
    resolver.keep_text();
    resolver.set_enabled(providers);
    resolver.set_remote_fetch(process_web_font_fetch().map(|inner| {
        Box::new(WhileCurrent {
            inner,
            generation,
            current: Arc::clone(current),
            lists: Arc::clone(lists),
            broken: Arc::clone(broken),
        }) as Box<dyn WebFontFetch>
    }));
    resolver
}

fn work(jobs: &Mutex<Receiver<Job>>, lists: &Lists, answers: &Answers, current: &Arc<AtomicU64>) {
    let mut made: Option<(u64, WebFontResolver)> = None;
    let broken = Arc::new(AtomicBool::new(false));
    loop {
        let job = jobs.lock().unwrap_or_else(PoisonError::into_inner).recv();
        let Ok(job) = job else {
            return;
        };
        if job.generation != current.load(Ordering::Relaxed) {
            continue;
        }
        if made.as_ref().is_none_or(|(of, _)| *of != job.generation) {
            lists
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .retain(|(of, _), _| *of == job.generation);
            made = Some((
                job.generation,
                resolver(&job.providers, job.generation, current, lists, &broken),
            ));
        }
        let Some((_, resolver)) = made.as_mut() else {
            continue;
        };
        let found = match job.ask {
            Ask::Faces(family) => {
                let faces = resolver.family_faces(&family);
                Found::Faces(family, faces)
            }
            Ask::Catalog(provider) => Found::Catalog(provider, resolver.list_families(provider)),
            Ask::Font(wanted) => {
                let folder = job.folder.as_deref();
                let resolved = kept_font(folder, &job.providers, &wanted).or_else(|| {
                    let name = sg_font_style::normalize_font_family(&wanted.family);
                    let mut names = vec![wanted.family.clone()];
                    if name != wanted.family {
                        names.push(name);
                    }
                    let resolved = resolver.fetch_font(&names, &wanted.style, &wanted.characters);
                    if let (Some(folder), Some(resolved)) = (folder, &resolved) {
                        // Without room for it, it is drawn now and downloaded again next time.
                        let _ = font_cache::keep(
                            folder,
                            &wanted.family,
                            &wanted.style,
                            &wanted.characters,
                            &resolved.buffers,
                        );
                    }
                    resolved
                });
                Found::Font(wanted, resolved)
            }
        };
        // A list that could not be read is asked for anew the next time.
        let unread = matches!(&found, Found::Catalog(_, families) if families.is_empty());
        if unread {
            lists.lock().unwrap_or_else(PoisonError::into_inner).clear();
        }
        if broken.swap(false, Ordering::Relaxed) || unread {
            made = None;
        }
        if let Ok(mut answers) = answers.lock() {
            answers.push_back((job.generation, found));
        }
        let _ = slint::invoke_from_event_loop(deliver);
    }
}

fn kept_font(
    folder: Option<&Path>,
    providers: &Providers,
    wanted: &WantedFont,
) -> Option<ResolvedWebFont> {
    let buffers = font_cache::read(folder?, &wanted.family, &wanted.style, &wanted.characters)?;
    // Which provider it came from is not kept.
    let provider = providers
        .iter()
        .find(|(_, enabled)| *enabled)
        .map_or(ProviderId::Google, |(provider, _)| *provider);
    Some(ResolvedWebFont { buffers, provider })
}

// -- what the shell asks ----------------------------------------------------------------------------

/// Keeps downloads in `folder` from here on, and looks there before the web.
pub fn keep_downloads_in(folder: Option<PathBuf>) {
    core_font_host::keep_asking(folder.is_some());
    ONLINE.with(|online| online.borrow_mut().folder = folder);
}

/// The folder of the downloaded fonts.
pub(crate) fn folder() -> Option<PathBuf> {
    ONLINE.with(|online| online.borrow().folder.clone())
}

/// Whether the switches allow any download.
pub(crate) fn may_download() -> bool {
    ONLINE.with(|online| online.borrow().is_on())
}

/// Downloads the fallback packs whole and keeps them, on a thread of their own; `done` is told
/// there whether all of them came.
pub(crate) fn download_packs(folder: PathBuf, done: impl FnOnce(bool) + Send + 'static) {
    let (providers, generation, current) = ONLINE.with(|online| {
        let online = online.borrow();
        (
            online.providers.clone(),
            online.now(),
            Arc::clone(&online.generation),
        )
    });
    std::thread::spawn(move || {
        let mut resolver = resolver(
            &providers,
            generation,
            &current,
            &Arc::default(),
            &Arc::default(),
        );
        let all = font_cache::PACK.iter().all(|(family, sample)| {
            let sample = sample.to_string();
            resolver
                .fetch_font(&[(*family).to_owned()], "Regular", "")
                // A provider that sends only its Latin files for a family has not sent the pack.
                .filter(|got| {
                    got.buffers
                        .iter()
                        .any(|font| font_cache::draws(font, &sample))
                })
                .is_some_and(|got| {
                    font_cache::keep(&folder, family, "Regular", "", &got.buffers).is_ok()
                })
        });
        done(all);
    });
}

/// The app's thread downloads nothing from here on, and only the providers the settings allow are
/// asked. Before a document opens, so that its fonts follow the switches too.
pub(crate) fn start(storage: &crate::storage::LocalStorage) {
    core_font_host::defer_downloads(|wanted| {
        ONLINE.with(|online| online.borrow_mut().want(wanted));
    });
    core_font_host::know_lost_fonts(|family| {
        ONLINE.with(|online| {
            online.try_borrow().is_ok_and(|online| {
                !online.is_on()
                    || online
                        .failed
                        .contains_key(&(family.to_owned(), "Regular".to_owned()))
            })
        })
    });
    follow_settings(storage);
}

/// `watch([onlineFontsEnabled, fontProviderSettings])`.
pub(crate) fn follow_settings(storage: &crate::storage::LocalStorage) {
    let providers = crate::shell::online_font_settings(storage);
    FontHost::choose_online_font_providers(&providers);
    let changed = ONLINE.with(|online| {
        let mut online = online.borrow_mut();
        let changed = online.providers != providers;
        if changed {
            online.start_over();
            online.providers = providers;
        }
        changed
    });
    if changed && !windows::all().is_empty() {
        // The shell that changed the switch is still at work.
        slint::Timer::single_shot(Duration::ZERO, look_again);
    }
}

/// `resetWebFontFailures`: what was not found may be there now, so every document asks again.
pub(crate) fn forget_failures() {
    ONLINE.with(|online| online.borrow_mut().start_over());
    slint::Timer::single_shot(Duration::ZERO, look_again);
}

/// The state an app starts with, for tests that change the web.
#[doc(hidden)]
pub fn reset_for_tests() {
    ONLINE.with(|online| {
        let mut online = online.borrow_mut();
        online.start_over();
        online.providers.clear();
        online.folder = None;
        core_font_host::keep_asking(false);
    });
    for provider in ProviderId::ALL {
        core_font_host::keep_catalog(provider, Vec::new());
    }
}

/// The faces a provider has of `family`, once it answered.
pub(crate) fn faces(family: &str) -> Option<Vec<FamilyFace>> {
    ONLINE.with(|online| online.borrow().faces.get(family).cloned())
}

/// Asks which faces `family` has; `now` waits for the answer.
pub(crate) fn ask_faces(family: &str, now: bool) {
    ONLINE.with(|online| {
        let mut online = online.borrow_mut();
        if family.is_empty() || !online.is_on() || !online.faces_asked.insert(family.to_owned()) {
            return;
        }
        if now {
            let mut resolver = resolver(
                &online.providers,
                online.now(),
                &online.generation,
                &Arc::default(),
                &Arc::default(),
            );
            let faces = resolver.family_faces(family);
            online.faces.insert(family.to_owned(), faces);
        } else {
            online.send(Ask::Faces(family.to_owned()));
        }
    });
}

/// Whether the faces of `family` were asked for and are not known yet.
pub(crate) fn awaits_faces(family: &str) -> bool {
    ONLINE.with(|online| {
        let online = online.borrow();
        online.faces_asked.contains(family) && !online.faces.contains_key(family)
    })
}

/// Asks the providers for their families, for the font list.
pub(crate) fn ask_catalogs() {
    ONLINE.with(|online| {
        let mut online = online.borrow_mut();
        if !online.is_on() {
            return;
        }
        for (provider, enabled) in online.providers.clone() {
            if enabled && online.catalogs_asked.insert(provider) {
                online.send(Ask::Catalog(provider));
            }
        }
    });
}

/// An agent's call reads the families of the providers. It waits for their first answer; a list that did not come is
/// asked for again meanwhile.
pub(crate) fn wait_for_catalogs() {
    if !later::can_wait() {
        return;
    }
    ask_catalogs();
    if awaits_catalogs() {
        later::wait_for("font lists".to_owned(), || !awaits_catalogs());
    }
}

fn awaits_catalogs() -> bool {
    ONLINE.with(|online| {
        let online = online.borrow();
        online
            .catalogs_asked
            .difference(&online.catalogs_heard)
            .next()
            .is_some()
    })
}

/// The faces on their way.
pub(crate) fn awaited() -> Vec<WantedFont> {
    ONLINE.with(|online| online.borrow().awaited().cloned().collect())
}

/// Whether a face of `family` is on its way: all of them, or the one of this style.
pub(crate) fn awaits(family: &str, style: Option<&str>) -> bool {
    ONLINE.with(|online| {
        online.borrow().awaited().any(|wanted| {
            wanted.family == family && style.is_none_or(|style| wanted.style == style)
        })
    })
}

/// Whether a font of the page in front of `app` is on its way.
pub(crate) fn page_awaits(app: &App) -> bool {
    let graph = app.document.graph();
    texts_of(graph, &app.page_id).iter().any(|id| {
        graph.node(id).is_some_and(|node| {
            faces_of(node)
                .iter()
                .any(|(family, style)| awaits(family, Some(style)))
        })
    })
}

/// Downloads what the person has just chosen before the rest.
pub(crate) fn hurry(family: &str) {
    ONLINE.with(|online| {
        let waiting = &mut online.borrow_mut().waiting;
        waiting
            .make_contiguous()
            .sort_by_key(|wanted| wanted.family != family);
    });
}

// -- what arrived -------------------------------------------------------------------------------------

/// Every open document, once however many windows show it.
fn documents() -> Vec<Rc<RefCell<App>>> {
    let mut found: Vec<Rc<RefCell<App>>> = Vec::new();
    for window in windows::all() {
        for (_, _, app) in window.workspace.borrow().document_tabs() {
            if !found.iter().any(|known| Rc::ptr_eq(known, &app)) {
                found.push(app);
            }
        }
    }
    found
}

/// Whether something further up the stack is at work on a window or a document, such as a file
/// dialog that runs the event loop.
pub(crate) fn busy() -> bool {
    windows::all().iter().any(|window| {
        window.shell.try_borrow_mut().is_err() || window.workspace.try_borrow_mut().is_err()
    }) || documents().iter().any(|app| app.try_borrow_mut().is_err())
}

/// Every document asks for its fonts again.
pub(crate) fn look_again() {
    if busy() {
        slint::Timer::single_shot(ASK_AGAIN, look_again);
        return;
    }
    for app in documents() {
        let mut app = app.borrow_mut();
        let App {
            document,
            render,
            page_id,
            ..
        } = &mut *app;
        let _ = render.prepare(document.graph(), page_id);
    }
    tell_windows();
}

fn tell_windows() {
    for window in windows::all() {
        window.shell.borrow_mut().web_fonts_answered();
    }
}

/// Takes what the download thread found: registers the fonts, lays out the texts that waited for
/// them and tells the windows. Not an edit: no undo step and nothing to save.
pub fn deliver() {
    if busy() {
        slint::Timer::single_shot(ASK_AGAIN, deliver);
        return;
    }
    let (now, answers) = ONLINE.with(|online| {
        let online = online.borrow();
        let answers: Vec<(u64, Found)> = online
            .answers
            .lock()
            .map(|mut answers| answers.drain(..).collect())
            .unwrap_or_default();
        (online.now(), answers)
    });
    let mut arrived: HashSet<String> = HashSet::new();
    let mut heard = false;
    for (generation, found) in answers {
        if generation != now {
            continue;
        }
        heard = true;
        match found {
            Found::Faces(family, faces) => ONLINE.with(|online| {
                online.borrow_mut().faces.insert(family, faces);
            }),
            Found::Catalog(provider, families) => {
                ONLINE.with(|online| {
                    let mut online = online.borrow_mut();
                    online.catalogs_heard.insert(provider);
                    if families.is_empty() {
                        online.catalogs_asked.remove(&provider);
                    }
                });
                if !families.is_empty() {
                    core_font_host::keep_catalog(provider, families);
                }
            }
            Found::Font(wanted, resolved) => {
                // A text that waited for the font of a script is measured without it once that font
                // is known not to come.
                if take_font(&wanted, resolved) || stands_in(&wanted.family) {
                    arrived.insert(wanted.family);
                }
            }
        }
    }
    if !heard {
        return;
    }
    if !arrived.is_empty() {
        for app in documents() {
            lay_out_again(&mut app.borrow_mut(), &arrived);
        }
    }
    tell_windows();
}

/// Registers a font that came, or remembers that none did, and sends for the next one.
fn take_font(wanted: &WantedFont, resolved: Option<ResolvedWebFont>) -> bool {
    let Ok(host) = process_host() else {
        return false;
    };
    let accepted =
        resolved.is_some_and(|resolved| host.borrow_mut().accept_web_font(wanted, resolved));
    let loaded = host.borrow().is_style_loaded(&wanted.family, &wanted.style);
    let others = ONLINE.with(|online| {
        let mut online = online.borrow_mut();
        online
            .in_flight
            .retain(|other| other.family != wanted.family || other.style != wanted.style);
        online.apart.insert(wanted.family.clone());
        if !accepted {
            online.failed.insert(
                (wanted.family.clone(), wanted.style.clone()),
                loaded.then(|| wanted.characters.clone()),
            );
            return VecDeque::new();
        }
        let (others, waiting) = std::mem::take(&mut online.waiting)
            .into_iter()
            .partition(|other| other.family == wanted.family);
        online.waiting = waiting;
        others
    });
    // A variable font draws the other styles too; what it does not draw is asked for again.
    for other in others {
        let _ = host
            .borrow_mut()
            .load_font(&other.family, &other.style, &other.characters);
    }
    ONLINE.with(|online| online.borrow_mut().send_next());
    accepted
}

// -- layout -------------------------------------------------------------------------------------------

pub(crate) fn texts_of(graph: &Graph, page: &JsString) -> Vec<JsString> {
    let mut texts = Vec::new();
    let mut stack = vec![page.clone()];
    while let Some(id) = stack.pop() {
        let Some(node) = graph.node(&id) else {
            continue;
        };
        stack.extend(node.child_ids.value().into_iter().flatten().cloned());
        if node.type_.value() == Some(&NodeType::Text) {
            texts.push(id);
        }
    }
    texts
}

/// The faces a text is drawn in, each once.
pub(crate) fn faces_of(node: &SceneNode) -> Vec<Face> {
    let mut faces = vec![core_font_host::text_font_face(node, None)];
    for run in node.style_runs.value().into_iter().flatten() {
        let face = core_font_host::text_font_face(node, Some(&run.style));
        if !faces.contains(&face) {
            faces.push(face);
        }
    }
    faces
}

/// Whether a family stands in for a script or emoji. Those are Noto's; no text names them.
fn stands_in(family: &str) -> bool {
    family.starts_with("Noto ")
}

/// `relayoutSubstituted`: the texts that were drawn in a substitute take the size they have in
/// their own font, and the page is laid out as when it opened.
fn lay_out_again(app: &mut App, arrived: &HashSet<String>) {
    let mut pages = vec![app.page_id.clone()];
    pages.extend(
        app.recent_pages
            .iter()
            .filter(|page| **page != app.page_id)
            .cloned(),
    );
    let any_text = arrived.iter().any(|family| stands_in(family));
    let graph = app.document.graph();
    let affected: Vec<(JsString, Vec<JsString>)> = pages
        .into_iter()
        .filter_map(|page| {
            let texts: Vec<JsString> = texts_of(graph, &page)
                .into_iter()
                .filter(|id| {
                    any_text
                        || graph.node(id).is_some_and(|node| {
                            faces_of(node)
                                .iter()
                                .any(|(family, _)| arrived.contains(family))
                        })
                })
                .collect();
            (!texts.is_empty()).then_some((page, texts))
        })
        .collect();
    if affected.is_empty() {
        return;
    }
    let App {
        document,
        render,
        editor,
        page_id,
        dirty,
        ..
    } = app;
    let _ = render.prepare(document.graph(), page_id);
    let Some(host) = render.font_host() else {
        return;
    };
    let _measurer = host.install();
    document.graph_mut().apply_derived_layout_during(|graph| {
        for (page, texts) in &affected {
            for id in texts {
                let ready = graph.node(id).is_some_and(|node| {
                    // An imported text that keeps its own glyphs keeps its size.
                    !matches!(node.derived_text_glyphs.value(), Some(Some(_)))
                        && faces_of(node)
                            .iter()
                            .all(|(family, style)| host.is_style_loaded(family, style))
                });
                if ready {
                    let _ = core_editor::e6::size_auto_resizing_text(graph, id, false);
                }
            }
            let _ = core_editor::layout::compute_all_layouts(&mut editor.layout, graph, Some(page));
        }
    });
    *dirty = true;
}
