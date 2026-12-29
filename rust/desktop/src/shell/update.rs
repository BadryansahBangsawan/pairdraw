//! Software updates (`src/app/shell/updater/`): the check at the start and from the menu, and the
//! card that offers, downloads and installs a newer version and then waits for a restart.
//!
//! One update per process, on the UI thread; every window shows the same card. The work runs in
//! threads of its own and answers through a queue. A copy that nothing installed, such as an
//! unpacked archive, cannot replace itself: its card leads to the page of the release.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use app_update::{Feed, Place, Progress, Release, Rest, UpdateError};
use slint::{ComponentHandle as _, Global as _};

use super::language::native;
use super::toasts::ToastProgress;
use super::{Shell, ToastTone, text_or, windows};
use crate::services::format_bytes;
use crate::{MainWindow, StatesUi};

/// `STARTUP_UPDATE_CHECK_DELAY_MS`.
const START_DELAY: Duration = Duration::from_millis(2500);
const RELEASE_PAGE: &str = "https://github.com/BadryansahBangsawan/pairdraw/releases/tag/v";

/// Where versions come from and how one is put in place.
pub trait Versions: Send + Sync {
    /// None when the app is up to date.
    fn newer(&self) -> Result<Option<Release>, UpdateError>;
    /// Whether this copy can replace itself. Otherwise the card opens the page of the release.
    fn installs(&self) -> bool;
    /// Downloads and proves the package; `progress` answers false to stop.
    fn download(
        &self,
        release: &Release,
        progress: &mut dyn FnMut(Progress) -> bool,
    ) -> Result<Vec<u8>, UpdateError>;
    /// Puts the package in the app's place; it runs from the next start on.
    fn install(&self, package: &[u8]) -> Result<(), UpdateError>;
    /// The app ends with a version installed: opens the app again once this process is gone.
    fn open_again(&self) -> std::io::Result<()>;
    /// The app ends with a version installed, for good.
    fn leave(&self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The feed a release build is made with. The feed of `tauri.conf.json` was filled in the same
/// way: a build without one never looks for updates.
struct Published {
    feed: Feed,
    /// Looked up by the first check, in its thread: the package manager may take its time.
    place: OnceLock<Option<Place>>,
    /// What the last installation left to do.
    rest: Mutex<Option<Rest>>,
}

impl Published {
    fn of_this_build() -> Option<Self> {
        let feed = Feed::new(
            option_env!("PAIRDRAW_UPDATE_ENDPOINT"),
            option_env!("PAIRDRAW_UPDATE_PUBLIC_KEY"),
        )?;
        Some(Self {
            feed,
            place: OnceLock::new(),
            rest: Mutex::new(None),
        })
    }

    fn finish(&self, again: bool) -> std::io::Result<()> {
        let rest = self.rest.lock().unwrap_or_else(PoisonError::into_inner);
        rest.as_ref().map_or(Ok(()), |rest| rest.finish(again))
    }
}

impl Versions for Published {
    fn newer(&self) -> Result<Option<Release>, UpdateError> {
        let place = self.place.get_or_init(Place::of_this_app);
        let package = place
            .as_ref()
            .map_or_else(app_update::platform, Place::platform);
        app_update::check(&self.feed, env!("CARGO_PKG_VERSION"), &package)
    }

    fn installs(&self) -> bool {
        self.place.get().is_some_and(Option::is_some)
    }

    fn download(
        &self,
        release: &Release,
        progress: &mut dyn FnMut(Progress) -> bool,
    ) -> Result<Vec<u8>, UpdateError> {
        let package = app_update::download(&release.url, progress)?;
        app_update::prove(
            &package,
            &release.signature,
            &self.feed.public_key,
            &release.version,
        )?;
        Ok(package)
    }

    fn install(&self, package: &[u8]) -> Result<(), UpdateError> {
        let Some(place) = self.place.get().and_then(Option::as_ref) else {
            return Err(UpdateError::Install(
                "this copy cannot replace itself".to_owned(),
            ));
        };
        let rest = place.install(package)?;
        *self.rest.lock().unwrap_or_else(PoisonError::into_inner) = Some(rest);
        Ok(())
    }

    fn open_again(&self) -> std::io::Result<()> {
        self.finish(true)
    }

    fn leave(&self) -> std::io::Result<()> {
        self.finish(false)
    }
}

/// `UpdaterState`, without what only a toast tells.
#[derive(Clone, Debug, Default, PartialEq)]
enum Step {
    #[default]
    Idle,
    Available(Release),
    Downloading(Release, Progress),
    Installing(Release),
    /// On the disk; it runs once the app starts again.
    Installed(Release),
    Failed(Release, String),
}

impl Step {
    fn release(&self) -> Option<&Release> {
        match self {
            Self::Idle => None,
            Self::Available(release)
            | Self::Downloading(release, _)
            | Self::Installing(release)
            | Self::Installed(release)
            | Self::Failed(release, _) => Some(release),
        }
    }
}

enum Event {
    Checked(Result<Option<Release>, UpdateError>),
    Progress(Progress),
    Downloaded,
    Installed,
    /// The message, translated, and why.
    Failed(&'static str, UpdateError),
}

type Queue = Arc<Mutex<Vec<(u64, Event)>>>;

#[derive(Default)]
struct Updates {
    versions: Option<Arc<dyn Versions>>,
    step: Step,
    /// The card was put away; asking again shows it.
    hidden: bool,
    checking: bool,
    /// Someone asked, so the answer is told whatever it is. A check at the start stays quiet.
    asked: Option<Weak<RefCell<Shell>>>,
    asked_toast: Option<i32>,
    /// Answers of an earlier attempt are not for this one.
    attempt: u64,
    stop: Arc<AtomicBool>,
    queue: Queue,
    restart: bool,
}

thread_local! {
    static UPDATES: RefCell<Updates> = RefCell::new(Updates {
        versions: Published::of_this_build().map(|published| Arc::new(published) as _),
        ..Updates::default()
    });
}

fn with<R>(f: impl FnOnce(&mut Updates) -> R) -> R {
    UPDATES.with(|updates| f(&mut updates.borrow_mut()))
}

fn locked(queue: &Queue) -> MutexGuard<'_, Vec<(u64, Event)>> {
    queue.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts over with other `versions`, for tests and pictures.
pub fn reset(versions: Option<Arc<dyn Versions>>) {
    with(|updates| {
        *updates = Updates {
            versions,
            ..Updates::default()
        }
    });
    show_cards();
}

/// Looks once, shortly after the start, and says nothing unless there is a newer version.
pub fn check_at_start() {
    slint::Timer::single_shot(START_DELAY, || check(None));
}

fn message(key: &str) -> String {
    text_or("updates", key, "")
}

/// Runs `work` in a thread; what it reports arrives in [`deliver`] on this one.
fn run(work: impl FnOnce(&dyn Versions, &dyn Fn(Event)) + Send + 'static) {
    let Some((versions, queue, attempt)) = with(|updates| {
        updates.attempt += 1;
        let versions = updates.versions.clone()?;
        Some((versions, updates.queue.clone(), updates.attempt))
    }) else {
        return;
    };
    std::thread::spawn(move || {
        work(&*versions, &|event| {
            locked(&queue).push((attempt, event));
            // Without an event loop, in a test, the caller asks for the answers itself.
            _ = slint::invoke_from_event_loop(deliver);
        });
    });
}

fn check(asked: Option<Weak<RefCell<Shell>>>) {
    enum Now {
        Look,
        Wait,
        Show,
    }
    let now = with(|updates| {
        if asked.is_some() {
            updates.asked = asked;
        }
        if updates.checking {
            return Now::Wait;
        }
        // A download, or a version that waits for the restart, is the answer already.
        if !matches!(
            updates.step,
            Step::Idle | Step::Available(_) | Step::Failed(..)
        ) {
            updates.hidden = false;
            return Now::Show;
        }
        updates.checking = updates.versions.is_some();
        if updates.checking {
            Now::Look
        } else {
            Now::Wait
        }
    });
    match now {
        Now::Look => run(|versions, tell| tell(Event::Checked(versions.newer()))),
        Now::Wait => {}
        Now::Show => show_cards(),
    }
}

/// Takes in what the threads reported.
pub fn deliver() {
    let events = with(|updates| {
        let now = updates.attempt;
        let mut events = std::mem::take(&mut *locked(&updates.queue));
        events.retain(|(attempt, _)| *attempt == now);
        events
    });
    if events.is_empty() {
        return;
    }
    for (_, event) in events {
        take(event);
    }
    show_cards();
}

fn take(event: Event) {
    let mut told = None;
    with(|updates| {
        let release = updates.step.release().cloned();
        match (event, release) {
            (Event::Checked(answer), _) => {
                updates.checking = false;
                let asked = updates.asked.take();
                match answer {
                    Ok(Some(release)) => {
                        updates.hidden = false;
                        updates.step = Step::Available(release);
                        told = Some((asked, None));
                    }
                    Ok(None) => {
                        updates.step = Step::Idle;
                        told = Some((asked, Some((message("upToDate"), ToastTone::Done))));
                    }
                    Err(error) => {
                        let text = match error {
                            UpdateError::NoRelease => message("unavailable"),
                            error => message("checkFailed").replace("{error}", &error.to_string()),
                        };
                        told = Some((asked, Some((text, ToastTone::Warning))));
                    }
                }
            }
            (Event::Progress(progress), Some(release)) => {
                updates.step = Step::Downloading(release, progress);
            }
            (Event::Downloaded, Some(release)) => updates.step = Step::Installing(release),
            (Event::Installed, Some(release)) => updates.step = Step::Installed(release),
            // The person's own Cancel, here or in the system's question for the password.
            (Event::Failed(_, UpdateError::Cancelled), Some(release)) => {
                updates.step = Step::Available(release);
            }
            (Event::Failed(key, error), Some(release)) => {
                let text = message(key).replace("{error}", &error.to_string());
                updates.step = Step::Failed(release, text);
            }
            (_, None) => {}
        }
    });
    if let Some((Some(asked), text)) = told {
        answer(&asked, text);
    }
}

/// Tells the window that asked. A busy one is told as soon as it is free.
fn answer(asked: &Weak<RefCell<Shell>>, text: Option<(String, ToastTone)>) {
    let Some(shell) = asked.upgrade() else { return };
    let Ok(mut shell) = shell.try_borrow_mut() else {
        let asked = asked.clone();
        slint::Timer::single_shot(Duration::from_millis(50), move || answer(&asked, text));
        return;
    };
    if let Some(toast) = with(|updates| updates.asked_toast.take()) {
        shell.dismiss_toast(toast);
    }
    if let Some((text, tone)) = text {
        shell.toast(&text, tone);
    }
}

/// The card's main button.
fn act() {
    let step = with(|updates| updates.step.clone());
    match step {
        Step::Available(release) | Step::Failed(release, _) => {
            if with(|updates| updates.versions.as_ref().is_some_and(|v| v.installs())) {
                install(release);
            } else {
                super::u9::open_external_url(&format!("{RELEASE_PAGE}{}", release.version));
            }
        }
        Step::Downloading(release, _) => {
            let stopped = with(|updates| {
                // The thread took the word for itself: it installs already, and the card is about to say so.
                if updates.stop.swap(true, Ordering::SeqCst) {
                    return false;
                }
                updates.attempt += 1;
                updates.step = Step::Available(release);
                true
            });
            if stopped {
                show_cards();
            }
        }
        Step::Installed(_) => restart(),
        Step::Idle | Step::Installing(_) => {}
    }
}

fn install(release: Release) {
    let stop = Arc::new(AtomicBool::new(false));
    let asked = with(|updates| {
        // The attempt that starts here leaves a check under way without an answer.
        updates.checking = false;
        updates.asked.take()
    });
    if let Some(asked) = asked {
        answer(&asked, None);
    }
    with(|updates| {
        updates.stop = stop.clone();
        updates.step = Step::Downloading(release.clone(), Progress::default());
    });
    show_cards();
    run(move |versions, tell| {
        // A hundred steps are all the bar can show.
        let mut shown = 0;
        let package = versions.download(&release, &mut |progress| {
            let step = progress.total.unwrap_or(100 << 20).max(100) / 100;
            if progress.downloaded / step != shown {
                shown = progress.downloaded / step;
                tell(Event::Progress(progress));
            }
            !stop.load(Ordering::SeqCst)
        });
        let package = match package {
            Ok(package) => package,
            Err(error) => return tell(Event::Failed("downloadFailed", error)),
        };
        // Past this point there is no way back: a Cancel came before, or it does nothing any more.
        if stop.swap(true, Ordering::SeqCst) {
            return;
        }
        tell(Event::Downloaded);
        tell(match versions.install(&package) {
            Ok(()) => Event::Installed,
            Err(error) => Event::Failed("installFailed", error),
        });
    });
}

/// Every window agrees to close its documents, as for Quit; then the app opens again.
fn restart() {
    let Some(window) = windows::front() else {
        return;
    };
    let Ok(mut shell) = window.shell.try_borrow_mut() else {
        slint::Timer::single_shot(Duration::from_millis(50), restart);
        return;
    };
    with(|updates| updates.restart = true);
    shell.quit_app();
}

/// A window kept its documents: the app stays, and a later Quit is only a quit.
pub(super) fn stays() {
    with(|updates| updates.restart = false);
}

/// Whether the app is ending to open again.
pub fn restarts() -> bool {
    with(|updates| updates.restart)
}

/// The app ends now.
pub(super) fn ends() {
    let (versions, again, installed) = with(|updates| {
        (
            updates.versions.clone(),
            std::mem::take(&mut updates.restart),
            matches!(updates.step, Step::Installed(_)),
        )
    });
    let done = match versions {
        Some(versions) if again => versions.open_again(),
        Some(versions) if installed => versions.leave(),
        _ => return,
    };
    if let Err(error) = done {
        eprintln!("The update is not finished: {error}");
    }
}

// -- the card -----------------------------------------------------------------------------------

struct Card {
    title: String,
    detail: String,
    /// Below -1 without a bar, -1 for work that cannot be measured.
    progress: f32,
    main: String,
    failed: bool,
    closable: bool,
}

fn card(step: &Step, installs: bool) -> Option<Card> {
    let version = &step.release()?.version;
    let name = |key: &str| message(key).replace("{version}", version);
    let current = message("currentVersion").replace("{version}", env!("CARGO_PKG_VERSION"));
    let mut card = Card {
        title: name("available"),
        detail: current,
        progress: -2.0,
        main: String::new(),
        failed: false,
        closable: true,
    };
    match step {
        Step::Idle => return None,
        Step::Available(_) if installs => card.main = message("install"),
        // The other button, for the page of the release, is all there is.
        Step::Available(_) => {}
        Step::Downloading(_, progress) => {
            let downloaded = format_bytes(progress.downloaded);
            (card.progress, card.detail) = match progress.total {
                Some(total) if total > 0 => {
                    let done = progress.downloaded as f32 / total as f32;
                    let label = message("downloadProgress")
                        .replace("{percent}", &format!("{}", (done * 100.0) as u32))
                        .replace("{downloaded}", &downloaded)
                        .replace("{total}", &format_bytes(total));
                    (done, label)
                }
                _ => (
                    -1.0,
                    message("downloadProgressUnknown").replace("{downloaded}", &downloaded),
                ),
            };
            card.main = text_or("common", "cancel", "Cancel");
            card.closable = false;
        }
        Step::Installing(_) => {
            card.progress = -1.0;
            card.detail = message("installing");
            card.closable = false;
        }
        Step::Installed(_) => {
            card.title = native("updateReady").replace("{version}", version);
            card.detail = message("restartToFinish");
            card.main = native("updateRestart").to_owned();
        }
        Step::Failed(_, why) => {
            card.detail.clone_from(why);
            card.failed = true;
            card.main = message("retry");
        }
    }
    Some(card)
}

fn show_cards() {
    for window in windows::all() {
        show_card(&window.window);
    }
}

/// The card of `window`, for one that was just built or whose language changed.
pub(super) fn show_card(window: &MainWindow) {
    let card = with(|updates| {
        let installs = updates.versions.as_ref().is_some_and(|v| v.installs());
        (!updates.hidden).then(|| card(&updates.step, installs))?
    });
    let ui = StatesUi::get(window);
    let Some(card) = card else {
        ui.set_update_title("".into());
        return;
    };
    ui.set_update_detail(card.detail.into());
    ui.set_update_progress(card.progress);
    ui.set_update_main(card.main.into());
    ui.set_update_failed(card.failed);
    ui.set_update_closable(card.closable);
    ui.set_update_title(card.title.into());
}

pub(super) fn install_card(window: &MainWindow) {
    let ui = window.global::<StatesUi>();
    ui.on_update_act(act);
    ui.on_update_later(|| {
        with(|updates| updates.hidden = true);
        show_cards();
    });
    ui.on_update_news(|| {
        if let Some(version) = with(|updates| Some(updates.step.release()?.version.clone())) {
            super::u9::open_external_url(&format!("{RELEASE_PAGE}{version}"));
        }
    });
    show_card(window);
}

impl Shell {
    /// `checkForAppUpdate`: Check for Updates… in the menu.
    pub(super) fn check_for_updates(&mut self) {
        if with(|updates| updates.versions.is_none()) {
            self.toast(&message("notConfigured"), ToastTone::Default);
            return;
        }
        let asked: Weak<RefCell<Shell>> = Weak::clone(&self.self_ref);
        check(Some(asked));
        if with(|updates| updates.checking && updates.asked_toast.is_none()) {
            let toast = self.start_progress_toast(&message("checking"), ToastProgress::default());
            with(|updates| updates.asked_toast = Some(toast));
        }
    }
}

/// Runs Check for Updates… for the window in front, from the menu of the system.
pub fn check_from_menu() {
    if let Err(error) = windows::front().map_or_else(windows::show_main_window, |_| Ok(())) {
        eprintln!("Could not open a window: {error}");
    }
    let Some(shell) = windows::front().map(|window| Rc::clone(&window.shell)) else {
        return;
    };
    if let Ok(mut shell) = shell.try_borrow_mut() {
        shell.dispatch("check-updates");
    }
}
