//! Downloads for a thread that must not wait for them. The app's own thread draws, types and
//! saves; there a font from the web is asked for and drawn once it is here, as the web app's
//! `demandFace` does. A call that has to answer with the font, an agent's, downloads as before
//! while it holds [`download_here`].

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use core_web_font::ProviderId;

/// A face a text needs from the web, and the characters it draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WantedFont {
    pub family: String,
    pub style: String,
    pub characters: String,
}

/// Told of every face this thread would have downloaded. The font host is borrowed meanwhile.
type Ask = Rc<dyn Fn(WantedFont)>;

/// Whether the font of a family that stands in for a script is known not to come.
type Lost = Rc<dyn Fn(&str) -> bool>;

thread_local! {
    static ASK: RefCell<Option<Ask>> = const { RefCell::new(None) };
    static LOST: RefCell<Option<Lost>> = const { RefCell::new(None) };
    static HERE: Cell<usize> = const { Cell::new(0) };
    static KEPT: Cell<bool> = const { Cell::new(false) };
    static CATALOGS: RefCell<HashMap<ProviderId, Vec<String>>> = RefCell::default();
}

/// From here on this thread downloads no font: `ask` is told of it, and what arrives comes back
/// through [`crate::FontHost::accept_web_font`].
pub fn defer_downloads(ask: impl Fn(WantedFont) + 'static) {
    ASK.with(|held| *held.borrow_mut() = Some(Rc::new(ask)));
}

/// Whether the app keeps what was downloaded: it is then asked for a face while no provider is
/// allowed too, as the web app reads its cache before it looks at the providers.
pub fn keep_asking(kept: bool) {
    KEPT.with(|held| held.set(kept));
}

pub(crate) fn keeps() -> bool {
    KEPT.with(Cell::get)
}

/// A text whose script waits for a font has no size yet. Once `lost` says that none will come, it
/// is measured with the boxes that stand for its characters, as the web app's `substituted` text.
pub fn know_lost_fonts(lost: impl Fn(&str) -> bool + 'static) {
    LOST.with(|held| *held.borrow_mut() = Some(Rc::new(lost)));
}

pub(crate) fn is_lost(family: &str) -> bool {
    let lost = LOST.with(|held| held.borrow().clone());
    lost.is_some_and(|lost| lost(family))
}

/// Downloads on this thread again until it drops.
#[must_use]
pub struct DownloadHere(());

pub fn download_here() -> DownloadHere {
    HERE.with(|here| here.set(here.get() + 1));
    DownloadHere(())
}

impl Drop for DownloadHere {
    fn drop(&mut self) {
        HERE.with(|here| here.set(here.get() - 1));
    }
}

/// The families of a provider, for the lists this thread makes without asking the provider.
pub fn keep_catalog(provider: ProviderId, families: Vec<String>) {
    CATALOGS.with(|catalogs| catalogs.borrow_mut().insert(provider, families));
}

pub(crate) fn kept_catalog(provider: ProviderId) -> Vec<String> {
    CATALOGS.with(|catalogs| {
        catalogs
            .borrow()
            .get(&provider)
            .cloned()
            .unwrap_or_default()
    })
}

/// Who to ask instead of downloading, when this thread defers.
pub(crate) fn asker() -> Option<Ask> {
    if HERE.with(Cell::get) > 0 {
        return None;
    }
    ASK.with(|held| held.borrow().clone())
}
