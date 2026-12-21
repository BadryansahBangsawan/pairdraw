//! Pass 2 menu exports: PNG, SVG and PDF of frames go straight to the system save dialog at 1x
//! with the TS file names and messages (no in-app export dialog).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;

use pairdraw_desktop::shell::FilePicker;
use pairdraw_desktop::{
    Modifiers, PointerKind, headless_app, headless_shell, headless_window, open_headless_session,
    storage::LocalStorage,
};
use slint::Model as _;
use ui_theme::theme::AppTheme;

struct RecordingPicker {
    names: Rc<RefCell<Vec<String>>>,
    paths: VecDeque<String>,
}

impl FilePicker for RecordingPicker {
    fn pick_open(&mut self) -> Option<String> {
        None
    }

    fn pick_save(&mut self, name: &str) -> Option<String> {
        self.names.borrow_mut().push(name.to_owned());
        self.paths.pop_front()
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pairdraw-menu-exports-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn pointer_drag(x1: f64, y1: f64, x2: f64, y2: f64) {
    let shell = headless_shell().expect("shell");
    let mut s = shell.borrow_mut();
    let mods = Modifiers::default();
    s.canvas_pointer(PointerKind::Down, x1, y1, 0, mods);
    s.canvas_pointer(PointerKind::Move, x2, y2, 0, mods);
    s.canvas_pointer(PointerKind::Up, x2, y2, 0, mods);
}

fn pdf_page_count(bytes: &[u8]) -> usize {
    let needle = b"/Type /Page";
    let mut count = 0;
    let mut at = 0;
    while at + needle.len() <= bytes.len() {
        if &bytes[at..at + needle.len()] == needle {
            // `/Type /Pages` is the page tree, not a page.
            if bytes.get(at + needle.len()).copied() != Some(b's') {
                count += 1;
            }
            at += needle.len();
        } else {
            at += 1;
        }
    }
    count
}

#[test]
fn menu_exports_save_directly_with_ts_names_and_messages() {
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("headless session");
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().dispatch("new");
    let window = headless_window().expect("window");

    // PNG and SVG from one selected rectangle: `Name@1x.png`, `Name.svg` at 1x.
    shell.borrow_mut().choose_tool("RECTANGLE");
    pointer_drag(120.0, 120.0, 260.0, 220.0);
    shell.borrow_mut().choose_tool("SELECT");
    let rect_name = {
        let app = headless_app().expect("app");
        let app = app.borrow();
        let id = app.editor.state.selected_ids[0].clone();
        app.document
            .graph()
            .node(&id)
            .and_then(|node| node.name.value())
            .map(|name| name.spelled())
            .expect("rectangle name")
    };
    let dir = temp_dir("single");
    let names = Rc::new(RefCell::new(Vec::new()));
    let png_path = dir.join("one.png");
    let svg_path = dir.join("one.svg");
    let shortcut_path = dir.join("shortcut.png");
    shell.borrow_mut().file_picker = Box::new(RecordingPicker {
        names: Rc::clone(&names),
        paths: VecDeque::from([
            png_path.to_string_lossy().into_owned(),
            svg_path.to_string_lossy().into_owned(),
            shortcut_path.to_string_lossy().into_owned(),
        ]),
    });

    assert!(shell.borrow_mut().dispatch("export-png"));
    assert!(
        !shell.borrow().u6.export_dialog_open,
        "export-png must save directly, not open the export dialog"
    );
    assert!(!window.get_export_open());
    assert_eq!(names.borrow()[0], format!("{rect_name}@1x.png"));
    let png = std::fs::read(&png_path).expect("png written");
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));

    assert!(shell.borrow_mut().dispatch("export-svg"));
    assert_eq!(names.borrow()[1], format!("{rect_name}.svg"));
    let svg = std::fs::read_to_string(&svg_path).expect("svg written");
    assert!(svg.contains("<svg"));

    // Shift+Cmd+E (`export-selection-png`) uses the same direct PNG save.
    assert!(shell.borrow_mut().dispatch("export-selection-png"));
    assert_eq!(names.borrow()[2], format!("{rect_name}@1x.png"));
    let shortcut_png = std::fs::read(&shortcut_path).expect("shortcut png written");
    assert!(shortcut_png.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert!(!shell.borrow().u6.export_dialog_open);

    // PDF of two frames: one PDF page per frame in layer order, named `Export.pdf`.
    shell.borrow_mut().dispatch("new");
    for (x1, y1, x2, y2) in [(100.0, 100.0, 260.0, 220.0), (320.0, 100.0, 500.0, 220.0)] {
        shell.borrow_mut().choose_tool("SELECT");
        shell.borrow_mut().choose_tool("FRAME");
        pointer_drag(x1, y1, x2, y2);
    }
    shell.borrow_mut().choose_tool("SELECT");
    if let Some(app) = headless_app() {
        let mut app = app.borrow_mut();
        app.editor.state.selected_ids.clear();
    }
    {
        let app = headless_app().expect("app");
        let app = app.borrow();
        let graph = app.document.graph();
        let page = app.editor.state.current_page_id.clone();
        let frames = graph
            .node(&page)
            .and_then(|page| page.child_ids.value().cloned())
            .unwrap_or_default()
            .iter()
            .filter(|id| {
                graph
                    .node(id)
                    .and_then(|node| node.type_.value())
                    .is_some_and(|kind| kind.as_str() == "FRAME")
            })
            .count();
        assert_eq!(frames, 2, "two top-level frames were drawn");
    }
    let pdf_path = dir.join("two.pdf");
    names.borrow_mut().clear();
    shell.borrow_mut().file_picker = Box::new(RecordingPicker {
        names: Rc::clone(&names),
        paths: VecDeque::from([pdf_path.to_string_lossy().into_owned()]),
    });
    assert!(shell.borrow_mut().dispatch("export-pdf"));
    assert_eq!(names.borrow().as_slice(), ["Export.pdf"]);
    let pdf = std::fs::read(&pdf_path).expect("pdf written");
    assert!(pdf.starts_with(b"%PDF-"));
    assert_eq!(
        pdf_page_count(&pdf),
        2,
        "two frames export as two PDF pages"
    );
    assert!(!window.get_export_open());

    // PDF with no frames: TS's empty toast, no save dialog.
    shell.borrow_mut().dispatch("new");
    names.borrow_mut().clear();
    shell.borrow_mut().file_picker = Box::new(RecordingPicker {
        names: Rc::clone(&names),
        paths: VecDeque::new(),
    });
    assert!(shell.borrow_mut().dispatch("export-pdf"));
    assert!(names.borrow().is_empty(), "no dialog for an empty page");
    let toasts = window.get_toasts();
    let last = toasts.row_data(toasts.row_count() - 1).expect("toast");
    assert_eq!(last.message.as_str(), "This page has no frames to export.");
    assert!(!window.get_export_open());
}
