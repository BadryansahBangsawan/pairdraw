//! Settings > Fonts and the downloaded fonts: what a download brings is kept in the folder, drawn
//! from there without a request, counted, and cleared; the fallback packs come with one button.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use core_web_font::{FetchError, FetchInit, FetchResponse, RecordedFontFetch, WebFontFetch};
use i_slint_backend_testing::{AccessibleRole, ElementHandle, mock_elapsed_time};
use pairdraw_desktop::shell::settings::{SettingsPage, deliver_downloaded};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    MainWindow, SettingsUi, headless_shell, headless_window, open_headless_session, web_fonts,
};
use slint::ComponentHandle as _;

// -- the web --------------------------------------------------------------------------------------

/// The recorded providers, and made fallback families of two files each. Every request is
/// counted, a door can be shut and a cable pulled.
#[derive(Default)]
struct Net {
    asked: AtomicUsize,
    shut: Mutex<bool>,
    opened: Condvar,
    broken: AtomicBool,
}

impl Net {
    fn shut(&self, shut: bool) {
        *self.shut.lock().expect("door") = shut;
        self.opened.notify_all();
    }

    fn asked(&self) -> usize {
        self.asked.load(Ordering::Relaxed)
    }
}

struct Line {
    net: Arc<Net>,
    recording: RecordedFontFetch,
}

const PACKS: [&str; 6] = [
    "Noto Naskh Arabic",
    "Noto Sans Arabic",
    "Noto Sans SC",
    "Noto Sans TC",
    "Noto Sans JP",
    "Noto Sans KR",
];

const ASSETS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../shared/bundled-fonts/assets"
);

/// The bundled Arabic font, drawing one of its letters for a character of each pack too.
fn pack_font() -> Vec<u8> {
    let mut font =
        std::fs::read(format!("{ASSETS}/NotoNaskhArabic-Regular.ttf")).expect("the Arabic font");
    let number = |bytes: &[u8]| u32::from_be_bytes(bytes[..4].try_into().expect("four bytes"));
    let mut table = Vec::new();
    for word in [0_u16, 1, 3, 10] {
        table.extend(word.to_be_bytes());
    }
    table.extend(12_u32.to_be_bytes());
    let mut points: Vec<u32> = "ا的の한".chars().map(u32::from).collect();
    points.sort_unstable();
    table.extend([0, 12, 0, 0]);
    table.extend((16 + 12 * points.len() as u32).to_be_bytes());
    table.extend(0_u32.to_be_bytes());
    table.extend((points.len() as u32).to_be_bytes());
    for point in points {
        for word in [point, point, 5] {
            table.extend(word.to_be_bytes());
        }
    }
    let tables = u16::from_be_bytes([font[4], font[5]]);
    let record = (0..usize::from(tables))
        .map(|index| 12 + 16 * index)
        .find(|at| &font[*at..at + 4] == b"cmap")
        .expect("cmap");
    while !font.len().is_multiple_of(4) {
        font.push(0);
    }
    let at = font.len() as u32;
    font[record + 8..record + 12].copy_from_slice(&at.to_be_bytes());
    font[record + 12..record + 16].copy_from_slice(&(table.len() as u32).to_be_bytes());
    assert_eq!(number(&font[record + 8..]), at);
    font.extend(table);
    font
}

fn made(url: &str) -> Option<Vec<u8>> {
    if url == "https://fonts.google.com/metadata/fonts" {
        let families: Vec<String> = PACKS
            .iter()
            .chain(&["Geist"])
            .map(|family| {
                format!(r#"{{"family":"{family}","subsets":[],"axes":[],"fonts":{{"400":{{}}}}}}"#)
            })
            .collect();
        return Some(format!(r#"{{"familyMetadataList":[{}]}}"#, families.join(",")).into_bytes());
    }
    let pack = |name: &str| PACKS.iter().position(|family| name.starts_with(family));
    if let Some(family) = url.strip_prefix("https://fonts.googleapis.com/css2?family=") {
        let at = pack(family)?;
        let face = |part: u8, range: &str| {
            format!(
                "/* [{part}] */\n@font-face {{ font-family: '{}'; font-style: normal; font-weight: 400; \
                 src: url(https://fonts.gstatic.com/made/{at}/{part}.ttf) format('truetype'); \
                 unicode-range: {range}; }}\n",
                PACKS[at]
            )
        };
        let css = face(0, "U+0600-06FF, U+3040-9FFF, U+AC00-D7AF") + &face(1, "U+0000-00FF");
        return Some(css.into_bytes());
    }
    let file = url.strip_prefix("https://fonts.gstatic.com/made/")?;
    Some(if file.ends_with("/0.ttf") {
        pack_font()
    } else {
        std::fs::read(format!("{ASSETS}/InterVariable.ttf")).expect("Inter")
    })
}

impl WebFontFetch for Line {
    fn fetch(&mut self, url: &str, init: &FetchInit) -> Result<FetchResponse, FetchError> {
        self.net.asked.fetch_add(1, Ordering::Relaxed);
        let mut shut = self.net.shut.lock().expect("door");
        while *shut {
            shut = self.net.opened.wait(shut).expect("door");
        }
        drop(shut);
        if self.net.broken.load(Ordering::Relaxed) {
            return Err(FetchError("no network".to_owned()));
        }
        // Geist is a recorded family; the packs, and the list that names them, are made.
        if !url.contains("Geist")
            && !url.contains("geist")
            && let Some(body) = made(url)
        {
            return Ok(FetchResponse::new(200, body));
        }
        self.recording.fetch(url, init)
    }
}

/// A new web and an app that has loaded no font, which keeps its downloads in `folder`.
fn start(folder: &Path, storage: LocalStorage, document: Option<&Path>) -> Arc<Net> {
    core_font_host::reset_web_font_config_for_tests();
    core_font_host::reset_process_fonts();
    web_fonts::reset_for_tests();
    let net = Arc::new(Net::default());
    let line = Arc::clone(&net);
    core_web_font::configure_process_fetch_made(move || {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/fonts/responses");
        Box::new(Line {
            net: Arc::clone(&line),
            recording: RecordedFontFetch::new(root).expect("the recording"),
        })
    });
    core_font_host::FontHost::choose_online_font_providers(&[]);
    web_fonts::keep_downloads_in(Some(folder.to_owned()));
    open_headless_session(
        document.map(|path| path.to_str().expect("path")),
        1280.0,
        900.0,
        ui_theme::theme::AppTheme::Dark,
        storage,
    )
    .expect("session");
    net
}

/// Runs the app until `done`, as its event loop does.
fn until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(30), "never: {what}");
        std::thread::sleep(Duration::from_millis(5));
        web_fonts::deliver();
        deliver_downloaded();
        mock_elapsed_time(Duration::from_millis(5));
    }
}

// -- the page -------------------------------------------------------------------------------------

fn window() -> Rc<MainWindow> {
    headless_window().expect("window")
}

fn open_page() {
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .open_settings_at(SettingsPage::Fonts);
    mock_elapsed_time(Duration::from_millis(100));
}

/// The page is taller than the window: what is looked for is scrolled to.
fn found(label: &str, role: AccessibleRole) -> Option<ElementHandle> {
    let scroll = |by: f32| {
        window()
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(900.0, 400.0),
                delta_x: 0.0,
                delta_y: by,
            });
        mock_elapsed_time(Duration::from_millis(100));
    };
    for by in [5000.0].into_iter().chain([-200.0; 8]) {
        scroll(by);
        let here = ElementHandle::find_by_accessible_label(&*window(), label)
            .find(|element| element.accessible_role() == Some(role));
        if here.is_some() {
            return here;
        }
    }
    None
}

fn says(text: &str) -> bool {
    found(text, AccessibleRole::Text).is_some()
}

fn button(name: &str) -> ElementHandle {
    found(name, AccessibleRole::Button).unwrap_or_else(|| panic!("no button {name:?}"))
}

fn can(name: &str) -> bool {
    button(name).accessible_enabled() == Some(true)
}

const CLEAR: &str = "Clear cache";
const DOWNLOAD: &str = "Download: Fallback packs";

/// The label of the row that counts the fonts.
fn counted() -> String {
    let groups = window().global::<SettingsUi>().get_groups();
    slint::Model::iter(&groups)
        .flat_map(|group| slint::Model::iter(&group.rows).collect::<Vec<_>>())
        .find(|row| row.id == "fonts.cache.clear")
        .map(|row| row.label.to_string())
        .unwrap_or_default()
}

fn loaded(family: &str) -> bool {
    let host = core_font_host::process_host().expect("fonts");
    let host = host.borrow();
    host.is_family_loaded(family)
}

fn kept(folder: &Path) -> usize {
    std::fs::read_dir(folder.join("font-cache/v1/files")).map_or(0, |files| files.count())
}

fn temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("pairdraw-font-cache-{}", std::process::id()))
}

fn document(name: &str, family: &str, text: &str) -> PathBuf {
    let path = temp_dir().join(format!("{name}.pen"));
    let text = format!(
        r##"{{"version":"2.8","children":[{{"type":"text","id":"T","name":"T","x":100,"y":100,"content":"{text}","fontFamily":"{family}","fontWeight":"400","fontSize":40,"fill":"#000000"}}]}}"##
    );
    std::fs::write(&path, text).expect("write");
    path
}

// -- the scenes -----------------------------------------------------------------------------------

/// What a document brought is drawn the next time without asking anyone, with the switches off too.
fn a_download_is_kept_and_drawn_from_the_folder(folder: &Path) {
    let geist = document("geist", "Geist", "Hamburgefonstiv");
    let net = start(folder, LocalStorage::memory(), Some(&geist));
    until("Geist", || loaded("Geist"));
    assert!(net.asked() > 0);
    assert!(kept(folder) > 0, "kept");

    let mut storage = LocalStorage::memory();
    storage.set("pairdraw:online-fonts-enabled", "false");
    let net = start(folder, storage, Some(&geist));
    until("Geist from the folder", || loaded("Geist"));
    assert_eq!(net.asked(), 0, "no request");

    open_page();
    until("counted", || {
        counted().starts_with("1 font · ") && can(CLEAR)
    });
    assert!(
        !can(DOWNLOAD),
        "nothing is downloaded with the switches off"
    );
}

fn an_empty_folder_and_a_download_that_fails(folder: &Path) {
    let net = start(folder, LocalStorage::memory(), None);
    open_page();
    // The button is off while the folder is read.
    until("read", || counted() == "0 fonts · 0 MB" && can(DOWNLOAD));
    assert!(says("Downloaded cache"));
    assert!(says("Last updated: Never"));
    assert!(!can(CLEAR), "nothing to clear");
    assert!(can(DOWNLOAD));

    net.broken.store(true, Ordering::Relaxed);
    button(DOWNLOAD).invoke_accessible_default_action();
    until("failed", || says("Could not download fallback fonts."));
    assert!(can(DOWNLOAD), "it can be tried again");
    assert_eq!(counted(), "0 fonts · 0 MB");
}

fn the_packs_come_beside_the_window(folder: &Path) {
    let net = start(folder, LocalStorage::memory(), None);
    open_page();
    // The button is off while the folder is read.
    until("read", || counted() == "0 fonts · 0 MB" && can(DOWNLOAD));
    net.shut(true);
    let pressed = Instant::now();
    button(DOWNLOAD).invoke_accessible_default_action();
    assert!(
        pressed.elapsed() < Duration::from_secs(5),
        "the window waited"
    );
    assert!(!can(DOWNLOAD), "busy");
    assert!(!can(CLEAR), "busy");
    assert!(!says("Fallback fonts downloaded."));
    net.shut(false);
    until("downloaded", || says("Fallback fonts downloaded."));
    assert!(counted().starts_with("6 fonts · "), "{}", counted());
    assert_eq!(kept(folder), 12);
    assert!(can(DOWNLOAD) && can(CLEAR));
}

/// A pack serves a text without a network; clearing removes it, and the document stays as drawn.
fn clear_removes_the_downloads_and_the_document_stays(folder: &Path) {
    let other = folder.join("other");
    std::fs::write(&other, "not a font").expect("write");
    let chinese = document("chinese", "Noto Sans SC", "的");
    let mut storage = LocalStorage::memory();
    storage.set("pairdraw:online-fonts-enabled", "false");
    let net = start(folder, storage, Some(&chinese));
    until("the pack", || loaded("Noto Sans SC"));
    assert_eq!(net.asked(), 0);
    let drawn = pairdraw_desktop::render_viewport_png().expect("canvas");

    open_page();
    until("read", || counted().starts_with("6 fonts · ") && can(CLEAR));
    button(CLEAR).invoke_accessible_default_action();
    until("cleared", || says("Downloaded font cache cleared."));
    assert_eq!(counted(), "0 fonts · 0 MB");
    assert!(!folder.join("font-cache/v1").exists());
    assert!(other.exists(), "only the fonts went");
    assert!(loaded("Noto Sans SC"));
    assert_eq!(
        pairdraw_desktop::render_viewport_png().expect("canvas"),
        drawn
    );

    // Refresh reads what is there now, and the message of the last action goes.
    button("Refresh").invoke_accessible_default_action();
    until("refreshed", || !says("Downloaded font cache cleared."));
}

#[test]
fn downloaded_fonts() {
    let root = temp_dir();
    let _ = std::fs::remove_dir_all(&root);
    let folder = |name: &str| {
        let folder = root.join(name);
        std::fs::create_dir_all(&folder).expect("folder");
        folder
    };
    a_download_is_kept_and_drawn_from_the_folder(&folder("kept"));
    an_empty_folder_and_a_download_that_fails(&folder("empty"));
    let packs = folder("packs");
    the_packs_come_beside_the_window(&packs);
    clear_removes_the_downloads_and_the_document_stays(&packs);
    let _ = std::fs::remove_dir_all(&root);
}
