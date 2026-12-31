//! Integration tests for slice U6: export formats (PNG/SVG/PDF/JSX/HTML), clipboard adapters
//! (in-app cross-doc snapshot, HTML, JSX, web-capture, text), import prompt dialog, static Code
//! panel, and colour picker leftovers (RGB/HSL/HSB/Hex, alpha checkerboard, eyedropper).

use std::path::PathBuf;

use app_clipboard::{ClipboardCommand, WebClipboardSupport};
use pairdraw_desktop::clipboard::{MemoryOsClipboard, WebCaptureSupport};
use pairdraw_desktop::export::{
    ExportRequestOptions, ExportTarget, HtmlExportSettings, export_file_name, format_maps_to_srgb,
    format_supports_quality, format_supports_scale,
};
use pairdraw_desktop::{
    Modifiers, Paint, Panels, PointerKind, headless_app, headless_shell, headless_window,
    open_headless_session, storage::LocalStorage,
};
use scene_graph::types::{JsString, NodeType};
use slint::{ComponentHandle as _, Model as _};
use ui_theme::theme::AppTheme;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pairdraw-u6-{}-{}", std::process::id(), name));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn draw_rect(x1: f64, y1: f64, x2: f64, y2: f64) {
    let shell = headless_shell().expect("shell");
    let mut s = shell.borrow_mut();
    s.choose_tool("RECTANGLE");
    s.canvas_pointer(PointerKind::Down, x1, y1, 0, Modifiers::default());
    s.canvas_pointer(PointerKind::Move, x2, y2, 0, Modifiers::default());
    s.canvas_pointer(PointerKind::Up, x2, y2, 0, Modifiers::default());
    s.choose_tool("SELECT");
}

fn main() {
    export_formats_and_options();
    clipboard_copy_paste_between_documents_and_html_jsx();
    import_prompt_code_tab_and_color_models();
    a_pdf_carries_its_own_moment_and_identifier();
    println!("test u6_end_to_end ... ok");
}

fn export_formats_and_options() {
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("headless");
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().dispatch("new");
    draw_rect(100.0, 100.0, 220.0, 180.0);

    let dir = temp_dir("exports");
    let target = {
        let app = headless_app().expect("app");
        let app = app.borrow();
        ExportTarget::Selection {
            ids: app.editor.state.selected_ids.clone(),
        }
    };

    assert!(format_supports_scale("png"));
    assert!(format_supports_quality("jpg"));
    assert!(!format_supports_quality("png"));
    assert!(format_maps_to_srgb("pdf"));
    assert_eq!(export_file_name("Card", "png", 2.0), "Card@2x.png");
    assert_eq!(export_file_name("Card", "svg", 2.0), "Card.svg");

    let opts = ExportRequestOptions {
        scale: 2.0,
        quality: Some(90),
        html: HtmlExportSettings {
            html: "fragment".to_owned(),
            style: "inline".to_owned(),
            assets: "inline".to_owned(),
            layer_names: true,
            layer_ids: false,
        },
        solid_background: false,
        pdf_clock_millis: Some(1_767_225_600_000),
        pdf_utc_offset_minutes: Some(pairdraw_desktop::export::local_utc_offset_minutes()),
        pdf_pinned_random: None,
        pdf_random_seed: None,
        pdf_random_lcg_seed: Some(1),
        pdf_include_title: false,
    };

    for ext in ["png", "svg", "pdf", "jsx", "html"] {
        let path = dir.join(format!("sel.{ext}"));
        shell
            .borrow_mut()
            .export_to_path(&target, ext, &opts, &path)
            .unwrap_or_else(|e| panic!("export {ext} failed: {e}"));
        let bytes = std::fs::read(&path).expect("read exported file");
        assert!(!bytes.is_empty(), "empty {ext} export");
        if ext == "svg" {
            let text = String::from_utf8_lossy(&bytes);
            assert!(text.contains("<svg"), "svg missing root tag");
        }
        if ext == "pdf" {
            assert!(bytes.starts_with(b"%PDF-"), "pdf missing header");
        }
        if ext == "jsx" {
            let text = String::from_utf8_lossy(&bytes);
            assert!(text.contains("<Rectangle"), "jsx missing Rectangle");
        }
        if ext == "html" {
            let text = String::from_utf8_lossy(&bytes);
            assert!(text.contains("<div"), "html missing div");
        }
    }

    let _ = std::fs::remove_dir_all(&dir);
}

fn clipboard_copy_paste_between_documents_and_html_jsx() {
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("headless");
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().dispatch("new");
    draw_rect(100.0, 100.0, 180.0, 160.0);

    // Copy in doc 1, open new doc 2, paste copied snapshot.
    assert!(
        shell
            .borrow_mut()
            .run_clipboard(ClipboardCommand::Copy, None)
    );
    shell.borrow_mut().dispatch("new");
    let before = headless_app()
        .expect("app2")
        .borrow()
        .document
        .graph()
        .get_children(&headless_app().expect("app2").borrow().page_id)
        .len();
    assert_eq!(before, 0);
    assert!(
        shell
            .borrow_mut()
            .run_clipboard(ClipboardCommand::Paste, None)
    );
    let after = headless_app()
        .expect("app2")
        .borrow()
        .document
        .graph()
        .get_children(&headless_app().expect("app2").borrow().page_id)
        .len();
    assert_eq!(after, 1);

    // Measure hidden wry WKWebView styler directly (first vs warm) for HTML and JSX.
    let html_sample = r#"<meta charset="utf-8"><div style="display: flex; gap: 8px; padding: 12px; width: 200px; background-color: rgb(16, 185, 129)"><span style="color: white">Sale</span><b>-20%</b></div>"#;
    let jsx_sample = r#"export default function LoginPage({ title, children }: { title: string; children: unknown }) { return (<main style={{ display: 'flex', flexDirection: 'column', gap: 16, padding: 32, background: '#fff' }}><h1 style={{ fontSize: 24 }}>{title}</h1>{children}</main>) }"#;
    let t0 = std::time::Instant::now();
    let html_first = pairdraw_desktop::styler::style_html(html_sample, None, false)
        .expect("first webview html style");
    let html_first_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let t1 = std::time::Instant::now();
    let html_warm = pairdraw_desktop::styler::style_html(html_sample, None, false)
        .expect("warm webview html style");
    let html_warm_ms = t1.elapsed().as_secs_f64() * 1000.0;
    let t2 = std::time::Instant::now();
    let jsx_first = pairdraw_desktop::styler::style_jsx(jsx_sample, None, None, true)
        .expect("first webview jsx style");
    let jsx_first_ms = t2.elapsed().as_secs_f64() * 1000.0;
    let t3 = std::time::Instant::now();
    let jsx_warm = pairdraw_desktop::styler::style_jsx(jsx_sample, None, None, true)
        .expect("warm webview jsx style");
    let jsx_warm_ms = t3.elapsed().as_secs_f64() * 1000.0;
    println!(
        "styler timings: html_first={html_first_ms:.2}ms html_warm={html_warm_ms:.2}ms jsx_first={jsx_first_ms:.2}ms jsx_warm={jsx_warm_ms:.2}ms"
    );
    assert_eq!(
        html_first.document["children"].as_array().map(Vec::len),
        Some(1)
    );
    assert_eq!(html_first.document, html_warm.document);
    assert_eq!(
        jsx_first.document["children"].as_array().map(Vec::len),
        Some(1)
    );
    assert_eq!(jsx_first.document, jsx_warm.document);

    // Paste HTML (verify it adds nodes — inside the selected frame if it accepts content).
    let nodes_before_html = headless_app()
        .expect("app2")
        .borrow()
        .document
        .graph()
        .nodes()
        .count();
    shell
        .borrow_mut()
        .paste_synthetic(
            Some("Sale"),
            Some("<div style=\"display:flex;padding:8px;background:#10b981\"><span>Sale</span></div>"),
            false,
        )
        .expect("html paste");
    let nodes_after_html = headless_app()
        .expect("app2")
        .borrow()
        .document
        .graph()
        .nodes()
        .count();
    assert!(
        nodes_after_html > nodes_before_html,
        "expected html paste to add nodes ({nodes_before_html} -> {nodes_after_html})"
    );

    paste_takes_web_html_as_layers();

    // Web capture support adapter handles plain/invalid/empty HTML cleanly.
    let mut web = WebCaptureSupport;
    assert_eq!(
        web.read_capture("<div>plain</div>").expect("read_capture"),
        app_clipboard::WebCaptureRead::None
    );
    assert!(
        web.style_html("<script>alert(1)</script>")
            .expect("style_html")
            .is_none()
    );
}

/// Paste with HTML of a web page or a spreadsheet on the system clipboard, as a browser writes it
/// beside the plain text, makes layers; Paste here and HTML that draws nothing take the text.
fn paste_takes_web_html_as_layers() {
    let shell = headless_shell().expect("shell");
    // What is in the document and is not a page.
    let count = || {
        let app = headless_app().expect("app");
        let app = app.borrow();
        let nodes = app.document.graph().nodes();
        nodes
            .filter(|node| (node.type_.value()).is_some_and(|kind| *kind != NodeType::Canvas))
            .count()
    };
    let paste = |html: &str, text: &str, at: Option<app_clipboard::Vector>| {
        shell.borrow_mut().dispatch("new");
        let empty = count();
        let mut os = MemoryOsClipboard::new();
        (os.html, os.text) = (Some(html.to_owned()), Some(text.to_owned()));
        shell.borrow_mut().u6.os_clipboard = Box::new(os);
        assert!(
            shell
                .borrow_mut()
                .run_clipboard(ClipboardCommand::Paste, at)
        );
        let app = headless_app().expect("app");
        let app = app.borrow();
        let texts: Vec<String> = (app.document.graph().nodes())
            .filter_map(|node| node.text.value().map(JsString::spelled))
            .filter(|text| !text.is_empty())
            .collect();
        (count() - empty, texts)
    };
    let web = r#"<meta charset="utf-8"><h1 style="color: rgb(10, 20, 30)">Title</h1><p>Body <b>bold</b></p>"#;
    let (layers, texts) = paste(web, "Title\nBody bold", None);
    assert!(layers >= 2, "{layers} {texts:?}");
    assert!(texts.iter().any(|text| text == "Title"), "{texts:?}");

    let table = "<table><tr><td>a</td><td>b</td></tr><tr><td>c</td><td>d</td></tr></table>";
    let (layers, texts) = paste(table, "a\tb\nc\td", None);
    assert!(layers > 4 && texts.len() == 4, "{layers} {texts:?}");

    let (layers, texts) = paste(
        web,
        "Title\nBody bold",
        Some(app_clipboard::Vector { x: 0.0, y: 0.0 }),
    );
    assert_eq!((layers, texts), (1, vec!["Title\nBody bold".to_owned()]));
    let (layers, texts) = paste("<meta charset=\"utf-8\">", "only text", None);
    assert_eq!((layers, texts), (1, vec!["only text".to_owned()]));

    // A real page nests deep, past what a JSON reader takes unasked.
    let nested = |depth: usize| {
        format!(
            "{}<p>inside</p>{}",
            "<div style=\"padding: 1px\">".repeat(depth),
            "</div>".repeat(depth)
        )
    };
    let (layers, texts) = paste(&nested(100), "inside", None);
    assert!(layers > 100, "{layers}");
    assert_eq!(texts, ["inside"]);

    // Past what the layout engine lays out, it says so, as the web app does, and pastes nothing.
    let (layers, _) = paste(&nested(300), "inside", None);
    assert_eq!(layers, 0);
    let toasts = headless_window().expect("window").get_toasts();
    let said: Vec<String> = toasts
        .iter()
        .map(|toast| toast.message.to_string())
        .collect();
    assert!(
        said.iter()
            .any(|message| message.contains("128 auto-layout frames")),
        "{said:?}"
    );

    // Broken and very deep HTML from outside never crashes.
    let broken = format!("{}deep<table><p></b></i>\u{0}<span", "<div>".repeat(20_000));
    paste(&broken, "deep", None);
    shell.borrow_mut().u6.os_clipboard = Box::new(MemoryOsClipboard::new());
}

fn import_prompt_code_tab_and_color_models() {
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("headless");
    let shell = headless_shell().expect("shell");
    let window = headless_window().expect("window");
    let panels = window.global::<Panels>();
    let paint = window.global::<Paint>();
    shell.borrow_mut().dispatch("new");
    draw_rect(80.0, 80.0, 200.0, 160.0);

    // Code tab: JSX and HTML+CSS (inline + Tailwind).
    shell.borrow_mut().set_properties_tab("code");
    assert!(panels.get_code_has_selection());
    assert!(panels.get_code_text().contains("<Rectangle"));
    shell.borrow_mut().set_code_source("html-css");
    assert!(panels.get_code_text().contains("<div"));
    shell.borrow_mut().set_code_styling("tailwind");
    assert!(!panels.get_code_text().is_empty());

    // The colour's code comes first since the redesign, then the models of `context.ts`: a paint offers OkHCL too, the
    // page's background does not.
    panels.invoke_choose_view("design".into());
    shell.borrow_mut().set_properties_tab("design");
    panels.invoke_open_color("fill:0".into(), 300.0);
    assert_eq!(paint.get_format().as_str(), "hex");
    panels.invoke_open_menu("color-model".into(), 50.0, 400.0, 160.0);
    assert!(panels.get_menu_open());
    let fill_menu: Vec<String> = (0..panels.get_menu_items().row_count())
        .map(|i| panels.get_menu_items().row_data(i).unwrap().to_string())
        .collect();
    assert_eq!(fill_menu, vec!["Hex", "RGB", "HSL", "HSB", "OkHCL"]);
    panels.invoke_menu_pick(2); // HSL
    assert_eq!(paint.get_format().as_str(), "hsl");
    assert_eq!(
        paint.get_channels().row_data(1).unwrap().label.as_str(),
        "Saturation"
    );
    panels.invoke_open_menu("color-model".into(), 50.0, 400.0, 160.0);
    panels.invoke_menu_pick(3); // HSB
    assert_eq!(paint.get_format().as_str(), "hsb");
    assert_eq!(
        paint.get_channels().row_data(2).unwrap().label.as_str(),
        "Brightness"
    );
    panels.invoke_open_menu("color-model".into(), 50.0, 400.0, 160.0);
    panels.invoke_menu_pick(4); // OkHCL
    assert_eq!(paint.get_format().as_str(), "okhcl");
    assert_eq!(
        paint
            .get_format_sliders()
            .row_data(1)
            .unwrap()
            .label
            .as_str(),
        "Chroma"
    );
    assert!(paint.get_hint().contains("chroma"));
    panels.invoke_field("paint-slider:okhcl-l".into(), "50".into());
    assert!((paint.get_format_sliders().row_data(2).unwrap().at - 0.5).abs() < 0.05);

    // Page picker has no OkHCL controls: falls back to RGB and lists only RGB / HSL / HSB.
    panels.invoke_open_color("page".into(), 300.0);
    assert_eq!(paint.get_format().as_str(), "rgb");
    panels.invoke_open_menu("color-model".into(), 50.0, 400.0, 160.0);
    let page_menu: Vec<String> = (0..panels.get_menu_items().row_count())
        .map(|i| panels.get_menu_items().row_data(i).unwrap().to_string())
        .collect();
    assert_eq!(page_menu, vec!["Hex", "RGB", "HSL", "HSB"]);
    panels.invoke_menu_close();
    panels.invoke_open_color("fill:0".into(), 300.0);

    // Eyedropper toggles on and Escape cancels.
    paint.invoke_sample();
    assert!(paint.get_sampling());
    shell.borrow_mut().canvas_key(&ui_commands::KeyEvent {
        key: "Escape".to_owned(),
        code: "Escape".to_owned(),
        ctrl_key: false,
        alt_key: false,
        shift_key: false,
        meta_key: false,
        ..Default::default()
    });
    assert!(!paint.get_sampling());

    // Import prompt opens with conflict rows and toggles resolution.
    let plan = serde_json::json!({
        "collections": [{ "id": "col-1", "name": "Brand", "variableCount": 4, "existing": { "id": "c-0", "name": "Brand" } }],
        "styles": [{ "id": "sty-1", "name": "Body", "type": "TEXT", "existing": { "id": "s-0", "name": "Body" } }]
    });
    shell.borrow_mut().open_import_prompt(1, &plan);
    assert!(window.get_import_open());
    assert_eq!(window.get_import_conflicts().row_count(), 2);
    shell
        .borrow_mut()
        .set_import_conflict_resolution("col-1", "add-renamed");
    assert!(
        window
            .get_import_conflicts()
            .row_data(0)
            .expect("row 0")
            .add_renamed
    );
    shell.borrow_mut().answer_import_dialog(0);
    assert!(!window.get_import_open());
    pairdraw_desktop::styler::shutdown_styler();
}

/// The app's own export pins nothing: a PDF says when it was made, and no two share a file
/// identifier (jsPDF's `CreationDate` from `new Date()`, its `/ID` from `Math.random`). Runs last,
/// since it installs the random source a shipped program starts with.
fn a_pdf_carries_its_own_moment_and_identifier() {
    static NEXT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);
    scene_graph::scene::uuid::use_random_uuids(|| {
        [NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed); 16]
    });
    draw_rect(300.0, 100.0, 380.0, 180.0);
    let ids = headless_app()
        .expect("app")
        .borrow()
        .editor
        .state
        .selected_ids
        .clone();
    let dir = temp_dir("pdf-clock");
    let export = |name: &str| {
        let path = dir.join(name);
        headless_shell()
            .expect("shell")
            .borrow_mut()
            .export_to_path(
                &ExportTarget::Selection { ids: ids.clone() },
                "pdf",
                &ExportRequestOptions::default(),
                &path,
            )
            .expect("the PDF is exported");
        let bytes = std::fs::read(&path).expect("read exported file");
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let between = |pdf: &str, start: &str, end: &str| {
        let rest = pdf.split_once(start).expect(start).1;
        rest.split_once(end).expect(end).0.to_owned()
    };
    let now = || {
        let now = chrono::Local::now().format("%Y%m%d%H%M%S%z").to_string();
        let (zone, minutes) = now.split_at(now.len() - 2);
        // jsPDF writes the zone from `getTimezoneOffset()`, and puts a minus before zero.
        let zone = zone.replace("+00", "-00");
        format!("{zone}'{minutes}'")
    };
    let before = now();
    let (first, second) = (export("first.pdf"), export("second.pdf"));
    let after = now();
    let created = between(&first, "/CreationDate (D:", ")");
    assert!(
        before <= created && created <= after,
        "{created} is not between {before} and {after}"
    );
    assert_ne!(
        between(&first, "/ID [", "]"),
        between(&second, "/ID [", "]")
    );
    let _ = std::fs::remove_dir_all(&dir);
}
