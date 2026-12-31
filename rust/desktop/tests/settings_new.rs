//! The Settings window, driven by its controls on Slint's testing backend: every control of every
//! page is used and the stored setting and its effect read back, then the search, the keys, and
//! each place of the app that opens a page.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use desktop_media::http::{
    BodyError, HttpClient, HttpError, HttpRequest, RawResponse, ResponseBody,
};
use desktop_media::stock_photo::StockPhotoService;
use desktop_services::credentials::{BackendError, CredentialStatus};
use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery, mock_elapsed_time};
use pairdraw_desktop::media::{
    get_image_ai_status, load_image_ai_preferences, load_vectorize_preferences,
    stock_credential_status,
};
use pairdraw_desktop::services::{
    MemoryMcpClientStore, failing_credential_store, memory_mcp_client_store,
};
use pairdraw_desktop::shell::settings::SettingsPage;
use pairdraw_desktop::shell::{QueuedFilePicker, Shell};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    AlertUi, MainWindow, Panels, SettingsGroupData, SettingsUi, headless_shell, headless_window,
    open_headless_session,
};
use pairdraw_mcp_host::HttpClientSource;
use serde_json::{Value, json};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _, SharedString};
use ui_theme::theme::AppTheme;

// -- the hand --------------------------------------------------------------------------------------

fn window() -> Rc<MainWindow> {
    headless_window().expect("window")
}

fn shell() -> Rc<RefCell<Shell>> {
    headless_shell().expect("shell")
}

fn wait(ms: u64) {
    for _ in 0..ms / 10 {
        mock_elapsed_time(Duration::from_millis(10));
    }
}

/// Settings at `page`, over an app that starts anew.
fn open(page: SettingsPage) {
    open_with(page, LocalStorage::memory());
}

fn open_with(page: SettingsPage, storage: LocalStorage) {
    open_headless_session(None, 1280.0, 900.0, AppTheme::Dark, storage).expect("session");
    shell().borrow().workspace.borrow_mut().mcp_client_store =
        memory_mcp_client_store(MemoryMcpClientStore::preview());
    shell().borrow_mut().open_settings_at(page);
    wait(100);
}

fn scroll(by: f32) {
    window()
        .window()
        .dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(900.0, 400.0),
            delta_x: 0.0,
            delta_y: by,
        });
    wait(20);
}

/// What `look` finds at each place of the page, from its top to its end or to where it is `enough`:
/// Slint leaves out what is scrolled out of sight.
fn along_the_page<T>(look: impl Fn() -> Vec<T>, enough: impl Fn(&[T]) -> bool) -> Vec<T> {
    scroll(5000.0);
    let mut found = look();
    for _ in 0..12 {
        if enough(&found) {
            break;
        }
        scroll(-200.0);
        found.extend(look());
    }
    found
}

fn found(name: &str, role: AccessibleRole) -> Vec<ElementHandle> {
    let look = || -> Vec<ElementHandle> {
        ElementHandle::find_by_accessible_label(&*window(), name)
            .filter(|element| element.accessible_role() == Some(role))
            .collect()
    };
    let here = look();
    if !here.is_empty() || !window().get_settings_open() {
        return here;
    }
    along_the_page(look, |found| !found.is_empty())
}

fn control(name: &str, role: AccessibleRole) -> ElementHandle {
    let mut found = found(name, role);
    assert_eq!(found.len(), 1, "{name:?} as {role:?}");
    found.remove(0)
}

fn use_control(name: &str, role: AccessibleRole) {
    control(name, role).invoke_accessible_default_action();
    wait(50);
}

fn turn(name: &str) {
    use_control(name, AccessibleRole::Switch);
}

fn is_on(name: &str) -> bool {
    control(name, AccessibleRole::Switch).accessible_checked() == Some(true)
}

fn press(name: &str) {
    use_control(name, AccessibleRole::Button);
}

fn shows(text: &str) -> bool {
    !found(text, AccessibleRole::Text).is_empty()
}

fn choose(field: &str, option: &str) {
    pick(field, option);
    assert_eq!(value(field), option);
}

/// Opens the list of a field and takes `option`.
fn pick(field: &str, option: &str) {
    use_control(field, AccessibleRole::Combobox);
    let window = window();
    let panels = window.global::<Panels>();
    assert!(panels.get_menu_open(), "{field} opens its list");
    let options: Vec<SharedString> = panels.get_menu_items().iter().collect();
    let at = options.iter().position(|label| label == option);
    let at = at.unwrap_or_else(|| panic!("{option:?} in {options:?}"));
    panels.invoke_menu_pick(at as i32);
    wait(50);
}

fn value(field: &str) -> SharedString {
    control(field, AccessibleRole::Combobox)
        .accessible_value()
        .unwrap_or_default()
}

fn reset(row: &str) {
    press(&format!("Reset to default: {row}"));
    assert!(
        found(&format!("Reset to default: {row}"), AccessibleRole::Button).is_empty(),
        "{row} is at its default"
    );
}

fn key(key: impl Into<SharedString>) {
    let text = key.into();
    let window = window();
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    wait(30);
}

fn click(x: f32, y: f32) {
    let window = window();
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    for event in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        window.window().dispatch_event(event);
        wait(10);
    }
}

fn preference(id: &str) -> Value {
    let path: Vec<&str> = id.split('.').collect();
    let shell = shell();
    let shell = shell.borrow();
    let workspace = shell.workspace.borrow();
    workspace.preference(&path).cloned().unwrap_or(Value::Null)
}

fn stored(key: &str) -> Option<String> {
    shell().borrow().workspace.borrow().storage.get(key)
}

fn groups() -> Vec<SettingsGroupData> {
    let window = window();
    window.global::<SettingsUi>().get_groups().iter().collect()
}

fn title() -> String {
    window().global::<SettingsUi>().get_title().into()
}

fn search(text: &str) {
    let window = window();
    let ui = window.global::<SettingsUi>();
    ui.set_search(text.into());
    ui.invoke_search_edited(text.into());
    wait(50);
}

/// The labels of the rows on the page.
fn labels() -> Vec<String> {
    groups()
        .iter()
        .flat_map(|group| group.rows.iter().collect::<Vec<_>>())
        .map(|row| row.label.into())
        .collect()
}

// -- the pages -------------------------------------------------------------------------------------

/// A switch of the preferences: turned, stored, and put back by its arrow.
fn turns(name: &str, id: &str) {
    let default = preference(id);
    let on = default.as_bool().expect("a switch");
    assert_eq!(is_on(name), on, "{name}");
    turn(name);
    assert_eq!(preference(id), json!(!on), "{id}");
    assert_eq!(is_on(name), !on, "{name}");
    reset(name);
    assert_eq!(preference(id), default, "{id} reset");
}

fn look_and_language() {
    open(SettingsPage::Look);
    assert_eq!(title(), "Look and language");

    use_control("Light", AccessibleRole::RadioButton);
    assert_eq!(shell().borrow().theme_setting, AppTheme::Light);
    assert_eq!(stored("pairdraw:theme").as_deref(), Some("light"));
    let ground = window().global::<pairdraw_desktop::Theme>().get_panel();
    use_control("Dark", AccessibleRole::RadioButton);
    assert_eq!(shell().borrow().theme_setting, AppTheme::Dark);
    assert_ne!(
        window().global::<pairdraw_desktop::Theme>().get_panel(),
        ground
    );
    // The animations have a choice of that name too, further down.
    let same = if cfg!(target_os = "macos") {
        "Same as Mac"
    } else {
        "Same as PC"
    };
    found(same, AccessibleRole::RadioButton)[0].invoke_accessible_default_action();
    assert_eq!(shell().borrow().theme_setting, AppTheme::Auto);
    use_control("Dark", AccessibleRole::RadioButton);

    let accent = || window().global::<pairdraw_desktop::Theme>().get_accent();
    let before = accent();
    use_control("green", AccessibleRole::RadioButton);
    assert_eq!(preference("appearance.accent")["preset"], "green");
    assert_ne!(accent(), before, "the app has the accent at once");
    reset("Accent color");
    assert_eq!(accent(), before);

    // Whatever the machine of this test asks for.
    shell().borrow().set_less_motion(false);
    shell().borrow_mut().refresh_settings();
    let motion = || window().global::<pairdraw_desktop::Theme>().get_motion();
    assert!(motion() > 0.0);
    use_control("Less", AccessibleRole::RadioButton);
    assert_eq!(preference("appearance.animations"), "off");
    assert_eq!(motion(), 0.0);
    reset("Animations");
    assert!(motion() > 0.0);

    pick("App language", "Bahasa Indonesia");
    assert_eq!(title(), "Tampilan dan bahasa");
    assert_eq!(shell().borrow().workspace.borrow().preferences.locale, "id");
    pick("Bahasa aplikasi", "English");
    assert_eq!(title(), "Look and language");
}

fn canvas() {
    open(SettingsPage::Canvas);
    for (name, id) in [
        ("Snap to other layers", "editing.snapping.objects"),
        (
            "Snap points to other points in a path",
            "editing.snapping.geometry",
        ),
        ("Snap to whole pixels", "editing.snapping.pixelGrid"),
        ("Also allow half pixels", "editing.snapping.halfPixel"),
        ("Show the pixel grid when zoomed in", "view.pixelGrid"),
        ("Reverse direction", "navigation.invertZoom"),
    ] {
        turns(name, id);
    }
    let wheel = if cfg!(target_os = "macos") {
        "Scroll wheel zooms without ⌘"
    } else {
        "Scroll wheel zooms without Ctrl"
    };
    turns(wheel, "navigation.wheelZoom");
    turn("Snap to other layers");
    assert!(!shell().borrow().snapping().objects, "the canvas follows");

    choose("One press moves a layer by", "2 px");
    choose("With Shift held", "16 px");
    let nudge = shell().borrow().nudge_preferences();
    assert_eq!((nudge.small, nudge.large), (2.0, 16.0));
    reset("One press moves a layer by");
    reset("With Shift held");
    let nudge = shell().borrow().nudge_preferences();
    assert_eq!((nudge.small, nudge.large), (1.0, 10.0));
    choose("Speed", "2×");
    assert_eq!(preference("navigation.zoomSpeed").as_f64(), Some(2.0));
    reset("Speed");
}

fn toolbar_page() {
    open(SettingsPage::Canvas);
    let counts = || {
        let rows = shell().borrow().settings_rows();
        rows.iter()
            .find(|(id, ..)| id == "toolbar")
            .expect("row")
            .2
            .clone()
    };
    let all = counts();
    press("Toolbar");
    assert_eq!(title(), "Toolbar");
    let ui = window()
        .global::<SettingsUi>()
        .get_toolbar_preview()
        .row_count();
    assert!(ui > 3, "the bar shows on top");
    let hidden = preference("toolbar.hidden");
    turn("Show Section");
    let now = preference("toolbar.hidden");
    assert!(now.as_array().expect("tools").contains(&json!("SECTION")));
    press("Back");
    assert_eq!(title(), "Canvas");
    assert_ne!(counts(), all);
    press("Toolbar");
    press("Reset");
    assert_eq!(preference("toolbar.hidden"), hidden);
    // Escape closes the window from here too; it opens again at the page this one belongs to.
    key(Key::Escape);
    assert!(!window().get_settings_open());
    shell().borrow_mut().dispatch("settings");
    wait(50);
    assert_eq!(title(), "Canvas");
}

fn files_and_recovery() {
    open(SettingsPage::Files);
    let saves = || shell().borrow().workspace.borrow().autosave_enabled();
    let was = saves();
    turn("Save changes automatically");
    assert_eq!((saves(), preference("files.autosave")), (!was, json!(!was)));
    // File > Autosave is the same switch.
    shell().borrow_mut().dispatch("autosave");
    wait(50);
    assert_eq!((saves(), is_on("Save changes automatically")), (was, was));
    turns("Keep a recovery copy of unsaved work", "recovery.enabled");
    choose("Files shown in Recents", "25");
    assert_eq!(preference("files.recentLimit"), json!(25));
    reset("Files shown in Recents");
}

fn fonts() {
    open(SettingsPage::Fonts);
    let chosen = || stored("pairdraw:font-providers").unwrap_or_default();
    for name in ["Google Fonts", "Fontsource", "Bunny Fonts", "Fontshare"] {
        let (on, before) = (is_on(name), chosen());
        turn(name);
        assert_eq!(is_on(name), !on, "{name}");
        assert_ne!(chosen(), before, "{name}");
        turn(name);
    }
    turn("Download missing fonts");
    assert_eq!(
        stored("pairdraw:online-fonts-enabled").as_deref(),
        Some("false")
    );
    let google = control("Google Fonts", AccessibleRole::Switch);
    assert_eq!(
        google.accessible_enabled(),
        Some(false),
        "nothing to choose"
    );
    turn("Download missing fonts");
}

/// Image services that answer with a status, or not at all, and what was asked of them.
#[derive(Clone, Default)]
struct Services {
    answers: Arc<Mutex<Option<u16>>>,
    asked: Arc<Mutex<Vec<String>>>,
}

struct Empty;

impl ResponseBody for Empty {
    fn read_bounded(&mut self, _max_bytes: usize) -> Result<Vec<u8>, BodyError> {
        Ok(b"{}".to_vec())
    }
}

impl HttpClientSource for Services {
    fn client(&self) -> Box<dyn HttpClient + Send> {
        Box::new(self.clone())
    }
}

impl HttpClient for Services {
    fn fetch(&mut self, request: &HttpRequest) -> Result<RawResponse, HttpError> {
        self.asked.lock().expect("asked").push(request.url.clone());
        let Some(status) = *self.answers.lock().expect("answers") else {
            return Err(HttpError::Network("offline".to_owned()));
        };
        Ok(RawResponse {
            status,
            status_text: String::new(),
            url: request.url.clone(),
            headers: Vec::new(),
            body: Box::new(Empty),
        })
    }
}

fn image_services() -> Services {
    let services = Services::default();
    let shell = shell();
    let mut shell = shell.borrow_mut();
    shell.set_media_sync(true);
    shell.set_media_http(Arc::new(services.clone()));
    services
}

fn form() -> bool {
    groups().iter().any(|group| group.kind == 3)
}

fn type_key(text: &str) {
    let window = window();
    window.global::<SettingsUi>().set_form_key(text.into());
    window.global::<SettingsUi>().invoke_form_edited();
    wait(20);
}

fn images() {
    open(SettingsPage::Images);
    let services = image_services();
    let answer = |status: Option<u16>| *services.answers.lock().expect("answers") = status;
    let store = || shell().borrow().workspace.borrow().credential_store.clone();
    let photos = |service| stock_credential_status(&store(), service);
    let error = || String::from(window().global::<SettingsUi>().get_form_error());

    // Every row has its form right under it, and one is open at a time.
    let rows = [
        "Pexels",
        "Unsplash",
        "Remove background",
        "Convert image to vector",
        "Create and edit images",
    ];
    for row in rows {
        press(&format!("Add key: {row}"));
        let groups = groups();
        let at = groups.iter().position(|group| group.kind == 3).expect(row);
        let above = groups[at - 1].rows.iter().last().expect(row);
        assert_eq!(above.label, row);
        assert_eq!(groups.iter().filter(|group| group.kind == 3).count(), 1);
    }
    press("Cancel");
    assert!(!form());

    // A key is asked for, tried, and kept only when its service takes it.
    press("Add key: Pexels");
    press("Test and save");
    assert_eq!(error(), "Enter a key first.");
    assert!(services.asked.lock().expect("asked").is_empty());
    type_key("made-up");
    assert_eq!(error(), "", "typing takes the error away");
    answer(Some(401));
    press("Test and save");
    assert!(
        error().starts_with("Pexels refused this key"),
        "{}",
        error()
    );
    assert!(window().global::<SettingsUi>().get_form_key_wrong());
    answer(None);
    press("Test and save");
    assert!(error().contains("reach Pexels"), "{}", error());
    assert_eq!(photos(StockPhotoService::Pexels), CredentialStatus::Missing);
    answer(Some(200));
    press("Test and save");
    assert!(!form(), "{}", error());
    assert_eq!(
        photos(StockPhotoService::Pexels),
        CredentialStatus::Configured
    );
    assert_eq!(window().global::<SettingsUi>().get_form_key(), "");
    let row = control("Pexels", AccessibleRole::Button);
    assert_eq!(row.accessible_value().as_deref(), Some("Connected"));

    // It never shows again, and goes with its button.
    press("Pexels");
    assert!(window().global::<SettingsUi>().get_form_key_saved());
    assert_eq!(window().global::<SettingsUi>().get_form_key(), "");
    press("Remove key");
    assert_eq!(photos(StockPhotoService::Pexels), CredentialStatus::Missing);
    press("Add key: Pexels");
    press("Cancel");

    // The services with a choice keep it, and their address and model.
    let ai = || {
        let shell = shell();
        let shell = shell.borrow();
        let workspace = shell.workspace.borrow();
        load_image_ai_preferences(&workspace.storage)
    };
    press("Add key: Create and edit images");
    choose("Service", "OpenAI-compatible");
    {
        let window = window();
        let ui = window.global::<SettingsUi>();
        ui.set_form_address("http://ai.test/v1".into());
        ui.set_form_model("small".into());
    }
    type_key("made-up");
    press("Test and save");
    assert!(error().contains("HTTPS"), "{}", error());
    window()
        .global::<SettingsUi>()
        .set_form_address("https://ai.test/v1".into());
    press("Test and save");
    assert!(!form(), "{}", error());
    assert_eq!(
        services
            .asked
            .lock()
            .expect("asked")
            .last()
            .map(String::as_str),
        Some("https://ai.test/v1/models")
    );
    let kept = ai();
    assert_eq!(
        (kept.provider_id(), kept.base_url(), kept.model()),
        ("openai-compatible", "https://ai.test/v1", "small")
    );
    assert_eq!(
        get_image_ai_status(&store(), "openai-compatible"),
        CredentialStatus::Configured
    );

    press("Add key: Convert image to vector");
    choose("Service", "fal.ai");
    type_key("made-up");
    press("Test and save");
    let vector = {
        let shell = shell();
        let shell = shell.borrow();
        let workspace = shell.workspace.borrow();
        load_vectorize_preferences(&workspace.storage).provider_id()
    };
    assert_eq!(vector.as_str(), "fal");

    // Backgrounds go through the image service, which has its key, until remove.bg is chosen.
    let row = control("Remove background", AccessibleRole::Button);
    assert_eq!(row.accessible_value().as_deref(), Some("Connected"));
    press("Remove background");
    assert!(!window().global::<SettingsUi>().get_form_has_key());
    choose("Service", "remove.bg");
    assert!(window().global::<SettingsUi>().get_form_has_key());
    type_key("made-up");
    press("Test and save");
    assert_eq!(ai().background_service_id(), "remove-bg");
    let asked = services.asked.lock().expect("asked").last().cloned();
    assert_eq!(asked.as_deref(), Some("https://api.remove.bg/v1.0/account"));
}

/// The keychain locked: one notice with the way out, and no field that would fail.
fn images_without_the_keychain() {
    open(SettingsPage::Look);
    let store = failing_credential_store(BackendError::Locked);
    shell().borrow().workspace.borrow_mut().credential_store = store;
    press_page("Images");
    *image_services().answers.lock().expect("answers") = Some(200);
    let paused = "Access to saved credentials is paused.";
    assert!(
        !shows(paused),
        "looking whether a key is there pauses nothing"
    );
    let add = control("Add key: Pexels", AccessibleRole::Button);
    assert_eq!(add.accessible_enabled(), Some(true));
    press("Add key: Pexels");
    type_key("made-up");
    press("Test and save");
    assert!(shows(paused));
    assert!(form(), "the key is still there to save");
    // Escape leaves the form before it leaves Settings.
    key(Key::Escape);
    assert!(!form() && window().get_settings_open());
    let add = control("Add key: Pexels", AccessibleRole::Button);
    assert_eq!(add.accessible_enabled(), Some(false));
    press("Retry access");
    assert!(!shows(paused));
    let add = control("Add key: Pexels", AccessibleRole::Button);
    assert_eq!(add.accessible_enabled(), Some(true));
}

fn press_page(name: &str) {
    use_control(name, AccessibleRole::Tab);
}

fn assistants() {
    open(SettingsPage::Assistants);
    let dir = std::env::temp_dir().join(format!("pairdraw-settings-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    shell().borrow_mut().mcp_refresh_sync();
    wait(20);

    // Not running, then running.
    assert!(shows("AI assistants are off"));
    let free = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
    let port = free.local_addr().expect("address").port();
    {
        let shell = shell();
        let mut shell = shell.borrow_mut();
        let mcp = &mut shell.services_ui.mcp;
        mcp.port_override = Some(port);
        mcp.socket_override = Some(dir.join("mcp.sock"));
        mcp.discovery_override = Some(dir.join("mcp.json"));
    }
    // Another app has the port.
    press("Start");
    assert!(shows("AI assistants cannot connect"));
    let why = format!("Another app already uses port {port}. Quit it, then try again.");
    assert!(shows(&why));
    drop(free);
    press("Try again");
    assert!(shows("Ready for AI assistants"));

    // The assistants of this computer, and only those.
    assert!(is_on("Claude Code"));
    assert!(labels().iter().all(|label| label != "Zed"));
    shell().borrow_mut().mcp_toggle_sync("claude-code", false);
    wait(20);
    assert!(!is_on("Claude Code"));
    assert!(shows("Removed from Claude Code"));
    let codex = shell().borrow().services_ui.mcp.statuses.len();
    press("Check again");
    for _ in 0..200 {
        if !shell().borrow().services_ui.mcp.loading {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
        wait(30);
    }
    assert_eq!(shell().borrow().services_ui.mcp.statuses.len(), codex);

    // What they may do. The running server follows after a restart, and the page says so.
    let notice = "Restart to use this change, then connect your assistants again.";
    assert!(!shows(notice));
    turn("Only see the layers I select");
    assert_eq!(
        stored("pairdraw:mcp:selection-only").as_deref(),
        Some("true")
    );
    assert!(shows(notice));
    turn("Only see the layers I select");
    assert!(!shows(notice), "back as it runs");
    turn("Require a secret token");
    assert_eq!(
        stored("pairdraw:mcp:authentication-enabled").as_deref(),
        Some("false")
    );
    turn("Require a secret token");

    let folder = "Folder they can open and save in";
    let mut picker = QueuedFilePicker::default();
    picker.folder_queue.push_back("/tmp/Designs".to_owned());
    shell().borrow_mut().file_picker = Box::new(picker);
    press(folder);
    assert_eq!(
        stored("pairdraw:mcp:root-directory").as_deref(),
        Some("/tmp/Designs")
    );
    let row = control(folder, AccessibleRole::Button);
    assert_eq!(row.accessible_value().as_deref(), Some("Designs"));
    assert!(shows(notice));
    reset(folder);
    assert_eq!(stored("pairdraw:mcp:root-directory"), None);

    // Each single action, by its group.
    let disabled = || -> Vec<String> {
        let stored = stored("pairdraw:mcp:disabled-tools").unwrap_or_else(|| "[]".to_owned());
        serde_json::from_str(&stored).expect("json")
    };
    press("Allowed actions");
    assert_eq!(title(), "Allowed actions");
    press("Export files");
    turn("Export image");
    assert_eq!(disabled(), ["export_image"]);
    turn("Export files");
    assert!(disabled().is_empty(), "the group's switch allows all of it");
    turn("Export files");
    assert_eq!(disabled().len(), 2);
    press("Allow all");
    assert!(disabled().is_empty());
    let look_for = |text: &str| {
        let window = window();
        let ui = window.global::<SettingsUi>();
        ui.set_action_search(text.into());
        ui.invoke_action_search_edited(text.into());
        wait(20);
    };
    look_for("export image");
    assert_eq!(labels(), ["Export files", "Export image"]);
    look_for("notes");
    assert_eq!(labels(), ["Change layers", "Notes"]);
    assert!(shows(
        "Reads the notes you leave for it, answers them and marks them done"
    ));
    turn("Notes");
    assert_eq!(disabled(), ["notes"]);
    turn("Notes");
    assert!(disabled().is_empty());
    look_for("bluetooth");
    assert!(shows("No action called “bluetooth”"));
    look_for("");
    assert_eq!(labels().len(), 9, "seven groups, one of them open");
    press("Back");
    assert_eq!(title(), "AI assistants");
    shell().borrow_mut().stop_local_mcp_server();
    let _ = std::fs::remove_dir_all(dir);
}

fn problem_log() {
    open(SettingsPage::Log);
    shell().borrow_mut().settings_press("log.clear");
    window().global::<AlertUi>().invoke_answer(0);
    wait(50);
    assert!(shows("No problems recorded"));
    assert!(found("Copy", AccessibleRole::Button).is_empty());

    let record = if cfg!(target_os = "macos") {
        "Record problems on this Mac"
    } else {
        "Record problems on this PC"
    };
    let log = |level: &str, part: &str, text: &str| {
        shell().borrow_mut().record_diagnostic(level, part, text);
        wait(20);
    };
    turn(record);
    log("error", "document", "unseen");
    assert!(shows("No problems recorded"));
    turn(record);

    log("error", "document", "boom");
    log("warning", "performance", "slow");
    log("info", "document", "fine");
    let events = || -> Vec<String> {
        let groups = groups();
        let events = groups.iter().find(|group| group.id == "events");
        let rows = events.map(|group| group.rows.iter().collect::<Vec<_>>());
        rows.unwrap_or_default()
            .iter()
            .map(|row| row.label.to_string())
            .collect()
    };
    assert_eq!(events(), ["slow", "boom"]);
    choose("Event level", "All");
    assert_eq!(events(), ["fine", "slow", "boom"]);
    choose("Event category", "Performance");
    assert_eq!(events(), ["slow"]);
    choose("Event level", "Errors and warnings");
    choose("Event category", "All parts");

    for at in 0..25 {
        log("error", "document", &format!("error {at}"));
    }
    assert!(shows("20 of 27"));
    press("Show more");
    assert_eq!(events().len(), 27);
    choose("Keep the last", "100");
    assert_eq!(
        stored("pairdraw:diagnostics-retention").as_deref(),
        Some("100")
    );
    reset("Keep the last");

    press("Copy");
    let copied = shell().borrow_mut().u6.os_clipboard.read_text();
    let copied = copied.expect("clipboard").unwrap_or_default();
    assert!(copied.contains("\"boom\""));
    let file = std::env::temp_dir().join(format!("pairdraw-log-{}.json", std::process::id()));
    let mut picker = QueuedFilePicker::default();
    picker
        .save_queue
        .push_back(file.to_string_lossy().into_owned());
    shell().borrow_mut().file_picker = Box::new(picker);
    press("Save");
    assert_eq!(std::fs::read_to_string(&file).expect("report"), copied);
    let _ = std::fs::remove_file(file);

    // Clearing asks first.
    press("Clear");
    assert!(window().global::<AlertUi>().get_open());
    window().global::<AlertUi>().invoke_answer(3);
    wait(50);
    assert!(!events().is_empty());
    press("Clear");
    window().global::<AlertUi>().invoke_answer(0);
    wait(50);
    assert!(shows("No problems recorded"));
}

// -- search and keys -------------------------------------------------------------------------------

fn the_search_finds_working_rows() {
    open(SettingsPage::Fonts);
    search("snap");
    let pages: Vec<String> = groups()
        .iter()
        .map(|group| group.title.to_string())
        .collect();
    assert_eq!(pages, ["Canvas", "Shortcuts"]);
    assert_eq!(title(), format!("{} results", labels().len()));
    // A result is the row itself.
    let was = preference("editing.snapping.objects");
    turn("Snap to other layers");
    assert_ne!(preference("editing.snapping.objects"), was);
    assert_eq!(pages.len(), groups().len(), "the search stays");
    let keys: Vec<_> = groups()[1].rows.iter().collect();
    assert!(
        keys.iter()
            .all(|row| row.kind == 7 && row.options.row_count() > 0)
    );
    press("Go to page: Canvas");
    assert_eq!(title(), "Canvas");
    assert_eq!(window().global::<SettingsUi>().get_search(), "");

    // By the name of a page.
    search("problem log");
    assert_eq!(labels().len(), 2, "{:?}", labels());
    // The rows that open something else open it.
    search("toolbar");
    press("Toolbar");
    assert_eq!(title(), "Toolbar");
    search("pexels");
    press("Add key: Pexels");
    assert_eq!((title().as_str(), form()), ("Images", true));

    // In the language in effect.
    shell().borrow_mut().set_language("id");
    search("tempelkan");
    assert!(labels().iter().any(|label| label.starts_with("Tempelkan")));
    search("snap to other");
    assert!(labels().is_empty());
    shell().borrow_mut().set_language("en");

    search("bluetooth");
    let nothing = groups();
    assert_eq!(nothing.len(), 1);
    assert_eq!(nothing[0].title, "No setting called “bluetooth”");
    let clear: Vec<_> = found("Clear search", AccessibleRole::Button);
    clear
        .last()
        .expect("Clear search")
        .invoke_accessible_default_action();
    wait(50);
    assert_eq!(title(), "Images");
}

fn the_keys_reach_everything() {
    open(SettingsPage::Look);
    // The arrows go through the pages, and stop at the ends.
    key(Key::Tab);
    let mut seen = vec![title()];
    press_page("Look and language");
    for _ in 0..8 {
        let ui = window();
        ui.global::<SettingsUi>().invoke_step_page(1);
        wait(20);
        seen.push(title());
    }
    assert_eq!(seen[7], "Problem log");
    assert_eq!(seen[7], seen[8]);

    // Closed three ways, and it opens where it was.
    key(Key::Escape);
    assert!(!window().get_settings_open());
    shell().borrow_mut().dispatch("settings");
    wait(50);
    assert_eq!(title(), "Problem log");
    press("Close");
    assert!(!window().get_settings_open());
    shell().borrow_mut().dispatch("settings");
    wait(50);
    click(20.0, 450.0);
    assert!(!window().get_settings_open());

    // Tab goes once around the window; what it reaches has a name, and nothing is left out.
    for page in [
        SettingsPage::Look,
        SettingsPage::Canvas,
        SettingsPage::Files,
        SettingsPage::Fonts,
        SettingsPage::Images,
        SettingsPage::Assistants,
        SettingsPage::Actions,
        SettingsPage::Log,
    ] {
        open(page);
        shell().borrow_mut().mcp_refresh_sync();
        wait(20);
        let roles = [
            AccessibleRole::Switch,
            AccessibleRole::Button,
            AccessibleRole::Combobox,
            AccessibleRole::RadioButton,
        ];
        let dialog = control("Settings", AccessibleRole::Groupbox);
        // Those of the window itself stay where they are.
        let fixed = ["Close", "Back", "Reset", "Allow all", "Start"];
        let controls = || -> Vec<(String, String)> {
            dialog
                .query_descendants()
                .find_all()
                .iter()
                .filter_map(|element| {
                    let role = element
                        .accessible_role()
                        .filter(|role| roles.contains(role))?;
                    let name = element.accessible_label().unwrap_or_default();
                    assert!(!name.is_empty(), "{page:?}: a {role:?} without a name");
                    let usable = element.accessible_enabled() != Some(false);
                    (usable && !fixed.contains(&name.as_str()))
                        .then(|| (name.to_string(), format!("{role:?}")))
                })
                .collect()
        };
        let controls: HashSet<_> = along_the_page(controls, |_| false).into_iter().collect();
        scroll(5000.0);
        let window = window();
        let focus = window.global::<pairdraw_desktop::SettingsFocus>();
        // From the page's first stop to its last.
        let (mut stops, mut last) = (0, focus.get_moves());
        for _ in 0..80 {
            key(Key::Tab);
            if focus.get_moves() == last {
                if stops > 0 {
                    break;
                }
                continue;
            }
            last = focus.get_moves();
            stops += 1;
            let y = focus.get_top() + focus.get_height() / 2.0;
            assert!(
                y > 166.0 && y < 794.0,
                "{page:?}: the focus is in sight, not at {y}"
            );
        }
        assert!(
            stops >= controls.len(),
            "{page:?}: {stops} stops for {controls:?}"
        );
    }
}

// -- the ways in -----------------------------------------------------------------------------------

fn every_way_in_opens_its_page() {
    open_headless_session(None, 1280.0, 900.0, AppTheme::Dark, LocalStorage::memory())
        .expect("session");
    shell().borrow_mut().dispatch("new");
    let opened = || {
        wait(50);
        assert!(window().get_settings_open());
        let title = title();
        shell().borrow_mut().close_settings();
        wait(20);
        title
    };
    shell().borrow_mut().dispatch("settings");
    assert_eq!(opened(), "Look and language");
    shell().borrow_mut().dispatch("diagnostics");
    assert_eq!(opened(), "Problem log");
    shell().borrow_mut().save_failure_action(1);
    assert_eq!(opened(), "Problem log");
    window()
        .global::<Panels>()
        .invoke_action("font-settings".into());
    assert_eq!(opened(), "Fonts");
    window()
        .global::<pairdraw_desktop::U8>()
        .invoke_photo_open_settings();
    assert_eq!(opened(), "Images");
    // An AI image without a key: the notice names the page it opens.
    image_services();
    {
        let shell = shell();
        let mut shell = shell.borrow_mut();
        shell.open_image_ai_prompt("generate-image", None);
    }
    window()
        .global::<pairdraw_desktop::U8>()
        .invoke_prompt_edited("A cup".into());
    shell().borrow_mut().submit_image_ai_prompt();
    let toast = window().get_toasts().iter().last().expect("a notice");
    assert!(
        toast.message.contains("Settings → Images"),
        "{}",
        toast.message
    );
    assert_eq!(opened(), "Images");
    // Online storage is gone, from the menu too.
    shell().borrow_mut().dispatch("save-to");
    assert!(!window().get_settings_open());
}

/// Nothing shows half: in the longest languages and the smallest window every text has its place
/// inside the page.
fn nothing_is_cut_off() {
    for (width, height) in [(1280.0, 900.0), (900.0, 600.0)] {
        for locale in ["en", "id", "de", "ru"] {
            for page in [
                SettingsPage::Look,
                SettingsPage::Canvas,
                SettingsPage::Files,
                SettingsPage::Fonts,
                SettingsPage::Images,
                SettingsPage::Assistants,
                SettingsPage::Actions,
                SettingsPage::Toolbar,
                SettingsPage::Log,
            ] {
                open_headless_session(None, width, height, AppTheme::Dark, LocalStorage::memory())
                    .expect("session");
                shell().borrow_mut().set_language(locale);
                shell()
                    .borrow_mut()
                    .record_diagnostic("error", "mcp", "MCP connection failed");
                shell().borrow_mut().open_settings_at(page);
                // With their fields, which make these rows the widest.
                for id in [
                    "editing.nudge.small",
                    "editing.nudge.large",
                    "files.recentLimit",
                    "log.keep",
                ] {
                    shell().borrow_mut().settings_choose(id, "custom");
                }
                wait(50);
                let edge = (width as f32 + (width as f32 - 48.0).min(960.0)) / 2.0;
                let window = window();
                // The last one: Home behind it has groups of its own.
                let dialog = ElementQuery::from_root(&*window)
                    .match_descendants()
                    .match_accessible_role(AccessibleRole::Groupbox)
                    .find_all()
                    .pop()
                    .expect("Settings");
                let controls = || dialog.query_descendants().find_all();
                for element in along_the_page(controls, |_| false) {
                    let role = element.accessible_role();
                    // The close button stands nearer to the edge than the page does.
                    let room = match role {
                        Some(AccessibleRole::Button) => 14.0,
                        Some(
                            AccessibleRole::Switch
                            | AccessibleRole::Combobox
                            | AccessibleRole::RadioButton
                            | AccessibleRole::TextInput,
                        ) => 24.0,
                        _ => continue,
                    };
                    let end = element.absolute_position().x + element.size().width;
                    let name = element.accessible_label().unwrap_or_default();
                    assert!(
                        end <= edge - room,
                        "{locale} {page:?}: {name:?} ends at {end}"
                    );
                }
            }
        }
    }
}

// -- typed numbers ---------------------------------------------------------------------------------

const SMALL: &str = "One press moves a layer by: Custom…";
const BIG: &str = "With Shift held: Custom…";
const RECENT: &str = "Files shown in Recents: Custom…";
const KEEP: &str = "Keep the last: Custom…";

fn field(name: &str) -> ElementHandle {
    control(name, AccessibleRole::TextInput)
}

fn written(name: &str) -> SharedString {
    field(name).accessible_value().unwrap_or_default()
}

/// A click in the field, what it holds marked, and `text` typed over it.
fn type_in(name: &str, text: &str) {
    let field = field(name);
    let (at, size) = (field.absolute_position(), field.size());
    click(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let window = window();
    let held = if cfg!(target_os = "macos") {
        Key::Meta
    } else {
        Key::Control
    };
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: held.into() });
    key("a");
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: held.into() });
    if text.is_empty() {
        key(Key::Backspace);
    }
    for letter in text.chars() {
        key(letter.to_string());
    }
}

fn enter(name: &str, text: &str) {
    type_in(name, text);
    key(Key::Return);
}

/// The field takes `good`, and refuses each of `bad` with `message`, the old number staying.
fn takes(name: &str, id: &str, good: &[(&str, Value)], bad: &[&str], message: &str) {
    for (text, value) in good {
        enter(name, text);
        assert_eq!(&preference(id), value, "{id} {text:?}");
        assert!(!shows(message), "{id} {text:?} is not refused");
    }
    let held = preference(id);
    for text in bad {
        enter(name, text);
        assert_eq!(preference(id), held, "{id} keeps its number at {text:?}");
        assert_eq!(written(name), *text, "what was typed stays");
        assert!(shows(message), "{id} says why {text:?} is refused");
    }
}

fn typed_nudges() {
    open(SettingsPage::Canvas);
    assert!(found(SMALL, AccessibleRole::TextInput).is_empty());
    pick("One press moves a layer by", "Custom…");
    assert_eq!(value("One press moves a layer by"), "Custom…");
    assert_eq!(written(SMALL), "1");
    // The field has the caret at once, its number marked.
    key("3");
    key(Key::Return);
    assert_eq!(preference("editing.nudge.small"), json!(3));
    takes(
        SMALL,
        "editing.nudge.small",
        &[
            ("0.1", json!(0.1)),
            ("1000", json!(1000)),
            ("2.5", json!(2.5)),
        ],
        &["0.09", "1000.5", "abc", "", "2,5"],
        "Enter a number from 0.1 to 1000.",
    );

    // Escape takes back what was typed, and only then closes.
    type_in(SMALL, "9");
    key(Key::Escape);
    assert!(window().get_settings_open());
    assert_eq!(written(SMALL), "2.5");
    assert!(!shows("Enter a number from 0.1 to 1000."));
    assert_eq!(preference("editing.nudge.small"), json!(2.5));

    reset("One press moves a layer by");
    assert!(found(SMALL, AccessibleRole::TextInput).is_empty());
    assert_eq!(value("One press moves a layer by"), "1 px");

    pick("With Shift held", "Custom…");
    takes(
        BIG,
        "editing.nudge.large",
        &[("12", json!(12))],
        &["0", "1001"],
        "Enter a number from 0.1 to 1000.",
    );
    // A preset chosen in the list takes the field and the refusal away.
    pick("With Shift held", "8 px");
    assert!(found(BIG, AccessibleRole::TextInput).is_empty());
    assert!(!shows("Enter a number from 0.1 to 1000."));
    assert_eq!(preference("editing.nudge.large"), json!(8));
}

/// Every way out of a field that is not Enter.
fn typed_and_left() {
    open(SettingsPage::Canvas);
    pick("With Shift held", "Custom…");
    let large = || preference("editing.nudge.large");

    // A press on nothing: the header of the page, and the ground under its rows.
    type_in(BIG, "21");
    click(700.0, 122.0);
    assert_eq!(large(), json!(21), "a press beside the field");
    type_in(BIG, "22");
    click(430.0, 790.0);
    assert_eq!(large(), json!(22), "a press under the rows");

    // A control that takes no focus of its own.
    type_in(BIG, "23");
    turn("Snap to whole pixels");
    assert_eq!(large(), json!(23), "a switch");

    // Another page, the close button, the ground around the window.
    type_in(BIG, "24");
    control("Files and recovery", AccessibleRole::Tab).invoke_accessible_default_action();
    wait(50);
    assert_eq!(large(), json!(24), "another page");
    shell().borrow_mut().open_settings_at(SettingsPage::Canvas);
    wait(100);
    type_in(BIG, "25");
    press("Close");
    assert!(!window().get_settings_open());
    assert_eq!(large(), json!(25), "the close button");
    shell().borrow_mut().open_settings_at(SettingsPage::Canvas);
    wait(100);
    type_in(BIG, "26");
    click(20.0, 450.0);
    assert!(!window().get_settings_open());
    assert_eq!(large(), json!(26), "a press around the window");

    // Refused ones are dropped with the window.
    shell().borrow_mut().open_settings_at(SettingsPage::Canvas);
    wait(100);
    type_in(BIG, "5000");
    press("Close");
    assert_eq!(large(), json!(26));
    shell().borrow_mut().open_settings_at(SettingsPage::Canvas);
    wait(100);
    assert_eq!(written(BIG), "26");
    assert!(!shows("Enter a number from 0.1 to 1000."));
}

fn typed_lengths() {
    open(SettingsPage::Files);
    pick("Files shown in Recents", "Custom…");
    takes(
        RECENT,
        "files.recentLimit",
        &[("1", json!(1)), ("1000", json!(1000)), ("3", json!(3))],
        &["0", "1001", "2.5", "ten"],
        "Enter a whole number from 1 to 1000.",
    );
    press("Close");
    let shell = shell();
    for at in 0..5 {
        let path = format!("/tmp/typed-{at}.fig");
        shell.borrow().workspace.borrow_mut().remember_recent(&path);
    }
    assert_eq!(
        shell.borrow().workspace.borrow().recent_documents().len(),
        3
    );

    shell.borrow_mut().open_settings_at(SettingsPage::Log);
    wait(100);
    pick("Keep the last", "Custom…");
    let message = "Enter a whole number from 50 to 20000.";
    for good in ["50", "20000", "60"] {
        enter(KEEP, good);
        assert_eq!(
            stored("pairdraw:diagnostics-retention").as_deref(),
            Some(good)
        );
        assert!(!shows(message), "{good}");
    }
    for bad in ["49", "20001", "60.5", ""] {
        enter(KEEP, bad);
        assert_eq!(
            stored("pairdraw:diagnostics-retention").as_deref(),
            Some("60")
        );
        assert!(shows(message), "{bad:?}");
    }
    for at in 0..90 {
        shell
            .borrow_mut()
            .record_diagnostic("error", "mcp", &format!("failure {at}"));
    }
    let kept = shell
        .borrow()
        .workspace
        .borrow()
        .diagnostics
        .borrow()
        .events
        .len();
    assert_eq!(kept, 60);
}

/// What was typed, and numbers the web app stored that are no choice, after the app starts anew.
fn typed_after_a_restart() {
    let file = std::env::temp_dir().join(format!("pairdraw-typed-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&file);
    open_with(SettingsPage::Canvas, LocalStorage::file(file.clone()));
    pick("One press moves a layer by", "Custom…");
    enter(SMALL, "0.25");
    shell().borrow_mut().open_settings_at(SettingsPage::Log);
    wait(100);
    pick("Keep the last", "Custom…");
    // Left in the field: closing applies it.
    type_in(KEEP, "1234");
    press("Close");

    open_with(SettingsPage::Canvas, LocalStorage::file(file.clone()));
    assert_eq!(value("One press moves a layer by"), "Custom…");
    assert_eq!(written(SMALL), "0.25");
    assert_eq!(shell().borrow().nudge_preferences().small, 0.25);
    shell().borrow_mut().open_settings_at(SettingsPage::Log);
    wait(100);
    assert_eq!(value("Keep the last"), "Custom…");
    assert_eq!(written(KEEP), "1234");

    // A language with a decimal comma: it is read, shown, and named in the refusal.
    shell().borrow_mut().set_language("id");
    shell().borrow_mut().open_settings_at(SettingsPage::Canvas);
    wait(100);
    let field = "Sekali tekan menggeser layer sejauh: Kustom…";
    assert_eq!(written(field), "0,25");
    enter(field, "2,5");
    assert_eq!(preference("editing.nudge.small"), json!(2.5));
    enter(field, "0,05");
    assert!(shows("Masukkan angka dari 0,1 hingga 1000."));
    shell().borrow_mut().set_language("en");
    let _ = std::fs::remove_file(&file);
}

/// `SETTINGS_SHOTS=<folder>` keeps pictures of the pages with a typed number, light and dark.
fn pictures(folder: &std::path::Path) {
    std::fs::create_dir_all(folder).expect("a folder");
    for (theme, name) in [(AppTheme::Dark, "dark"), (AppTheme::Light, "light")] {
        let shot = |page: &str| {
            wait(400);
            let png = pairdraw_desktop::snapshot_headless(1.0).expect("a picture");
            std::fs::write(folder.join(format!("{page}-{name}.png")), png).expect("write");
        };
        open_headless_session(None, 1280.0, 900.0, theme, LocalStorage::memory()).expect("session");
        shell().borrow_mut().open_settings_at(SettingsPage::Canvas);
        wait(100);
        pick("One press moves a layer by", "Custom…");
        enter(SMALL, "2.5");
        pick("With Shift held", "Custom…");
        enter(BIG, "5000");
        shot("canvas");
        shell().borrow_mut().open_settings_at(SettingsPage::Files);
        wait(100);
        pick("Files shown in Recents", "Custom…");
        enter(RECENT, "250");
        shot("files");
        shell().borrow_mut().open_settings_at(SettingsPage::Log);
        wait(100);
        pick("Keep the last", "Custom…");
        enter(KEEP, "12");
        shot("log");
        shell().borrow_mut().close_settings();
    }
}

#[test]
fn settings_do_what_they_show() {
    let scenes: [(&str, fn()); 17] = [
        ("look and language", look_and_language),
        ("canvas", canvas),
        ("toolbar", toolbar_page),
        ("files and recovery", files_and_recovery),
        ("fonts", fonts),
        ("images", images),
        ("images without the keychain", images_without_the_keychain),
        ("assistants", assistants),
        ("problem log", problem_log),
        ("search", the_search_finds_working_rows),
        ("keys", the_keys_reach_everything),
        ("ways in", every_way_in_opens_its_page),
        ("nothing cut off", nothing_is_cut_off),
        ("typed nudges", typed_nudges),
        ("typed and left", typed_and_left),
        ("typed lengths", typed_lengths),
        ("typed after a restart", typed_after_a_restart),
    ];
    let only = std::env::var("SETTINGS_SCENE").unwrap_or_default();
    let failed: Vec<&str> = scenes
        .iter()
        .filter(|(name, _)| name.contains(&only))
        .filter(|(name, scene)| {
            println!("-- {name}");
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(scene)).is_err()
        })
        .map(|(name, _)| *name)
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
    if let Some(folder) = std::env::var_os("SETTINGS_SHOTS").filter(|folder| !folder.is_empty()) {
        pictures(std::path::Path::new(&folder));
    }
}
