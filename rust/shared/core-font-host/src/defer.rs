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

thread_local! {
    static ASK: RefCell<Option<Ask>> = const { RefCell::new(None) };
    static HERE: Cell<usize> = const { Cell::new(0) };
    static CATALOGS: RefCell<HashMap<ProviderId, Vec<String>>> = RefCell::default();
}

/// From here on this thread downloads no font: `ask` is told of it, and what arrives comes back
/// through [`crate::FontHost::accept_web_font`].
pub fn defer_downloads(ask: impl Fn(WantedFont) + 'static) {
    ASK.with(|held| *held.borrow_mut() = Some(Rc::new(ask)));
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
