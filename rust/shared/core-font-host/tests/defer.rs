//! A thread that defers its downloads makes no request, says what it needs, and draws in the
//! face once it is handed over.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use core_font_host::{
    FetchError, FetchInit, FetchResponse, FontHost, ProviderId, RecordedFontFetch, WantedFont,
    WebFontFetch, WebFontManager, defer_downloads, download_here, keep_catalog,
};
use core_web_font::WebFontResolver;

struct Counted(RecordedFontFetch, Rc<Cell<usize>>);

impl WebFontFetch for Counted {
    fn fetch(&mut self, url: &str, init: &FetchInit) -> Result<FetchResponse, FetchError> {
        self.1.set(self.1.get() + 1);
        self.0.fetch(url, init)
    }
}

fn recording() -> RecordedFontFetch {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../parity/fonts/responses");
    RecordedFontFetch::new(root).expect("the recording")
}

fn host() -> (FontHost, Rc<Cell<usize>>) {
    let requests = Rc::new(Cell::new(0));
    let mut manager = WebFontManager::new().expect("fonts");
    manager.set_online_font_providers(&[(ProviderId::Google, true)]);
    manager.set_web_font_fetch(Some(Box::new(Counted(recording(), requests.clone()))));
    (FontHost::from_manager(manager), requests)
}

fn download(wanted: &WantedFont) -> core_font_host::ResolvedWebFont {
    let mut resolver = WebFontResolver::new();
    resolver.keep_text();
    resolver.set_remote_fetch(Some(Box::new(recording())));
    resolver
        .fetch_font(
            std::slice::from_ref(&wanted.family),
            &wanted.style,
            &wanted.characters,
        )
        .expect("Geist is recorded")
}

#[test]
fn a_deferred_font_is_asked_for_and_drawn_once_it_is_here() {
    let (mut host, requests) = host();
    let asked: Rc<RefCell<Vec<WantedFont>>> = Rc::default();
    let hears = asked.clone();
    defer_downloads(move |wanted| hears.borrow_mut().push(wanted));

    assert_eq!(host.load_font("Geist", "Regular", "abc"), Ok(false));
    assert_eq!(requests.get(), 0, "nothing downloads on this thread");
    let wanted = asked.borrow_mut().remove(0);
    assert_eq!(
        (wanted.family.as_str(), wanted.characters.as_str()),
        ("Geist", "abc")
    );
    assert!(host.accept_web_font(&wanted, download(&wanted)));
    assert_eq!(host.load_font("Geist", "Regular", "abc"), Ok(true));
    assert_eq!(host.load_font("Geist", "Regular", "xyz é"), Ok(true));
    // The variable file draws the family's other weights too.
    assert_eq!(host.load_font("Geist", "Bold", "abc"), Ok(true));
    assert!(asked.borrow().is_empty(), "the file holds all of this");

    assert_eq!(host.load_font("Geist", "Regular", "Ж"), Ok(true));
    let more = asked.borrow_mut().remove(0);
    assert!(more.characters.contains('Ж') && more.characters.contains('a'));
    assert!(host.accept_web_font(&more, download(&more)));
    assert_eq!(host.shard_data("Geist", "Regular").len(), 1);
    assert_eq!(host.load_font("Geist", "Regular", "Ж"), Ok(true));
    assert!(asked.borrow().is_empty());

    // Lists take the catalog that was handed over.
    keep_catalog(ProviderId::Google, vec!["Kept Family".to_owned()]);
    assert!(
        host.list_families()
            .iter()
            .any(|name| name == "Kept Family")
    );
    assert_eq!(requests.get(), 0);

    // An agent's call answers with the font: it downloads here.
    {
        let _here = download_here();
        assert_eq!(host.load_font("Galada", "Regular", ""), Ok(true));
    }
    assert!(requests.get() > 0);
    assert_eq!(host.load_font("JetBrains Mono", "Regular", "a"), Ok(false));
    assert_eq!(asked.borrow().len(), 1, "and defers again after it");
}

#[test]
fn a_provider_that_is_off_is_not_asked() {
    let (mut host, requests) = host();
    host.set_online_font_providers(&[]);
    let asked: Rc<Cell<usize>> = Rc::default();
    let hears = asked.clone();
    defer_downloads(move |_| hears.set(hears.get() + 1));
    assert_eq!(host.load_font("Geist", "Regular", "abc"), Ok(false));
    assert_eq!((asked.get(), requests.get()), (0, 0));
}
