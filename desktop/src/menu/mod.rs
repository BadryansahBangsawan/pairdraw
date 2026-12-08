pub mod events;

use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use tauri::menu::{
    CheckMenuItemBuilder, Menu, MenuBuilder, MenuItemBuilder, MenuItemKind, PredefinedMenuItem,
    Submenu, SubmenuBuilder,
};

#[cfg(not(target_os = "macos"))]
use tauri::menu::{AboutMetadata, AboutMetadataBuilder};

#[derive(Deserialize)]
struct MenuGroup {
    label: String,
    items: Vec<MenuEntry>,
}

#[derive(Deserialize)]
struct MenuEntry {
    #[serde(default)]
    r#type: Option<String>,
    id: Option<String>,
    label: Option<String>,
    accelerator: Option<String>,
    /// The accelerator macOS registers when the menu gives a different key there.
    #[serde(default)]
    accelerator_mac: Option<String>,
    #[serde(default)]
    checkbox: bool,
    /// A feature the frontend turns on before the item shows (`set_native_menu_features`).
    feature: Option<String>,
    #[serde(default)]
    sub: Vec<MenuEntry>,
}

/// What the schema menu is built from for one window: the features its document enables and the
/// check states its menu had. Recent files are the app's, not a window's.
#[derive(Clone, Default)]
pub struct NativeMenuInputs {
    pub features: Vec<String>,
    pub checked: HashMap<String, bool>,
}

/// Everything the menu is built from: the app's recent files and each window's inputs. The live
/// menu follows the window that last had focus.
#[derive(Default)]
pub struct NativeMenuState(Mutex<NativeMenuStateInner>);

#[derive(Default)]
struct NativeMenuStateInner {
    recent_files: Vec<String>,
    /// The window the live menu was last built for.
    focused: Option<String>,
    windows: HashMap<String, NativeMenuInputs>,
}

impl NativeMenuStateInner {
    fn focused_inputs(&self) -> NativeMenuInputs {
        self.focused
            .as_deref()
            .and_then(|label| self.windows.get(label))
            .cloned()
            .unwrap_or_default()
    }

    /// Makes `label` the window the menu follows. The live menu still shows the outgoing window's
    /// checks, so `live_checked` reads them before they are replaced.
    fn focus(&mut self, label: &str, live_checked: impl FnOnce() -> HashMap<String, bool>) {
        if self.focused.as_deref() == Some(label) {
            return;
        }
        if let Some(previous) = self.focused.clone() {
            let checked = live_checked();
            if let Some(inputs) = self.windows.get_mut(&previous) {
                inputs.checked = checked;
            }
        }
        self.focused = Some(label.to_owned());
    }
}

/// What one build reads: the inputs, and the check states the menu being replaced had.
struct MenuBuild<'a> {
    features: &'a [String],
    recent_files: &'a [String],
    checked: &'a HashMap<String, bool>,
}

#[cfg(target_os = "macos")]
#[derive(Deserialize)]
struct AppMenuItem {
    label: String,
    accelerator: Option<String>,
}

/// Generated from `APP_MENU_APP_ITEMS`; placement stays here because the
/// OS-predefined items sit between these entries.
#[cfg(target_os = "macos")]
#[derive(Deserialize)]
struct AppMenuFile {
    about: AppMenuItem,
    #[serde(rename = "check-updates")]
    check_updates: AppMenuItem,
    settings: AppMenuItem,
    quit: AppMenuItem,
}

#[cfg(target_os = "macos")]
fn app_menu_file() -> tauri::Result<AppMenuFile> {
    Ok(serde_json::from_str(include_str!(
        "../../generated/app-menu.json"
    ))?)
}

/// Schema items the macOS application menu holds instead (`install_app_menu`): Settings… in
/// File, and Help's About and Check for Updates….
const MACOS_APP_MENU_IDS: [&str; 3] = ["settings", "about", "check-updates"];

/// Whether `accelerator` holds a modifier other than Shift: Ctrl, Alt, Super, or Cmd.
fn has_command_modifier(accelerator: &str) -> bool {
    let parts: Vec<&str> = accelerator.split('+').collect();
    // The last part is the key itself, which may be `+` as in `CmdOrCtrl++`.
    parts[..parts.len().saturating_sub(1)]
        .iter()
        .any(|part| !part.trim().is_empty() && !part.trim().eq_ignore_ascii_case("shift"))
}

/// The accelerator an item registers natively, if any.
///
/// GTK activates a window's accelerators before the focused widget sees the key, so on Linux a
/// menu accelerator without Ctrl, Alt, or Super takes typed characters, Backspace, and paging
/// keys away from text fields in the WebView. Those, and copy, cut, and paste, whose native
/// commands need X11 automation that Wayland lacks, are left to the frontend's shortcuts, which
/// skip text fields (`src/app/shell/keyboard/registry.ts`).
fn native_accelerator(entry: &MenuEntry) -> Option<&str> {
    let accelerator = if cfg!(target_os = "macos") {
        entry
            .accelerator_mac
            .as_deref()
            .or(entry.accelerator.as_deref())?
    } else {
        entry.accelerator.as_deref()?
    };
    if cfg!(target_os = "linux") {
        let clipboard = matches!(entry.id.as_deref(), Some("copy" | "cut" | "paste"));
        if clipboard || !has_command_modifier(accelerator) {
            return None;
        }
    }
    Some(accelerator)
}

fn is_separator(entry: &MenuEntry) -> bool {
    entry.r#type.as_deref() == Some("separator")
}

fn shown_on_platform(entry: &MenuEntry, macos: bool) -> bool {
    !(macos
        && entry
            .id
            .as_deref()
            .is_some_and(|id| MACOS_APP_MENU_IDS.contains(&id)))
}

/// The entries a menu shows: those another platform menu holds and those waiting for a feature
/// are left out, along with the separators that would then start or end the menu.
fn entries_for<'a>(items: &'a [MenuEntry], features: &[String], macos: bool) -> Vec<&'a MenuEntry> {
    let mut entries: Vec<&MenuEntry> = items
        .iter()
        .filter(|entry| shown_on_platform(entry, macos))
        .filter(|entry| {
            entry
                .feature
                .as_ref()
                .is_none_or(|feature| features.contains(feature))
        })
        .skip_while(|entry| is_separator(entry))
        .collect();
    while entries.last().is_some_and(|entry| is_separator(entry)) {
        entries.pop();
    }
    entries
}

fn platform_entries<'a>(items: &'a [MenuEntry], features: &[String]) -> Vec<&'a MenuEntry> {
    entries_for(items, features, cfg!(target_os = "macos"))
}

/// What the About dialog of Windows and Linux shows: the name the window carries, which is the
/// one people see, the version, and the app icon.
#[cfg(not(target_os = "macos"))]
fn about_metadata<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> AboutMetadata<'_> {
    let info = app.package_info();
    let name = app
        .config()
        .app
        .windows
        .first()
        .map(|window| window.title.clone())
        .unwrap_or_else(|| info.name.clone());
    AboutMetadataBuilder::new()
        .name(Some(name))
        .version(Some(info.version.to_string()))
        .icon(app.default_window_icon().cloned())
        .build()
}

/// The macOS Window menu, as Apple's menu bar guidance orders it: Minimize, Zoom, then switching
/// between windows and Bring All to Front, with the app's windows listed below by AppKit.
#[cfg(target_os = "macos")]
const MACOS_WINDOW_MENU: [WindowMenuEntry; 6] = [
    WindowMenuEntry::Minimize,
    WindowMenuEntry::Zoom,
    WindowMenuEntry::Separator,
    WindowMenuEntry::CycleWindows,
    WindowMenuEntry::Separator,
    WindowMenuEntry::BringAllToFront,
];

#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WindowMenuEntry {
    Minimize,
    Zoom,
    CycleWindows,
    Separator,
    BringAllToFront,
}

/// Builds the Window menu the app bar is missing on macOS: without it Cmd+M, Zoom, Bring All to
/// Front, and the window list have no menu item to run them. Its Tauri window-menu id makes
/// `set_menu` install it as the app's windows menu, which is what makes AppKit list the open
/// windows itself.
#[cfg(target_os = "macos")]
fn build_window_menu<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> tauri::Result<Submenu<R>> {
    let mut builder = SubmenuBuilder::with_id(app, tauri::menu::WINDOW_SUBMENU_ID, "Window");
    for entry in MACOS_WINDOW_MENU {
        builder = match entry {
            WindowMenuEntry::Minimize => builder.item(&PredefinedMenuItem::minimize(app, None)?),
            WindowMenuEntry::Zoom => builder.item(&PredefinedMenuItem::maximize(app, None)?),
            WindowMenuEntry::CycleWindows => builder.item(
                &MenuItemBuilder::new("Cycle Through Windows")
                    .id("cycle-windows")
                    .accelerator("Cmd+`")
                    .build(app)?,
            ),
            WindowMenuEntry::Separator => builder.separator(),
            WindowMenuEntry::BringAllToFront => {
                builder.item(&PredefinedMenuItem::bring_all_to_front(app, None)?)
            }
        };
    }
    builder.build()
}

/// The Help menu macOS needs before it draws its search field (Cmd+Shift+/). The schema's Help
/// entries belong to the application menu on macOS, so this menu is empty; its Tauri help-menu
/// id makes `set_menu` install it as the app's help menu, and the system adds the search field.
#[cfg(target_os = "macos")]
fn build_help_menu<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> tauri::Result<Submenu<R>> {
    SubmenuBuilder::with_id(app, tauri::menu::HELP_SUBMENU_ID, "Help").build()
}

fn build_submenu<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    label: &str,
    items: &[MenuEntry],
    build: &MenuBuild,
) -> tauri::Result<Submenu<R>> {
    let mut builder = SubmenuBuilder::new(app, label);

    for entry in platform_entries(items, build.features) {
        if entry.r#type.as_deref() == Some("separator") {
            builder = builder.separator();
            continue;
        }

        let label = entry.label.as_deref().unwrap_or_default();
        // Windows and Linux show About in Help as their own About dialog; macOS keeps it in the
        // application menu.
        #[cfg(not(target_os = "macos"))]
        if entry.id.as_deref() == Some("about") {
            let about = PredefinedMenuItem::about(app, Some(label), Some(about_metadata(app)))?;
            builder = builder.item(&about);
            continue;
        }
        if entry.id.as_deref() == Some("open-recent") {
            let submenu = build_recent_files_submenu(app, label, build.recent_files)?;
            builder = builder.item(&submenu);
            continue;
        }
        if !entry.sub.is_empty() {
            let submenu = build_submenu(app, label, &entry.sub, build)?;
            builder = builder.item(&submenu);
            continue;
        }

        // Ordinary menu accelerators emit a frontend command without preserving the
        // WebView's focused editing control. Native edit items let WebKit/WebView2
        // route copy, cut, and paste to inputs or dispatch canvas clipboard events.
        // Keep Linux on the frontend path: muda's native edit items require optional
        // X11 automation and are explicitly unsupported on Wayland.
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if let Some(id) = entry.id.as_deref() {
            let native_edit_item = match id {
                "copy" => Some(PredefinedMenuItem::copy(app, Some(label))?),
                "cut" => Some(PredefinedMenuItem::cut(app, Some(label))?),
                "paste" => Some(PredefinedMenuItem::paste(app, Some(label))?),
                _ => None,
            };
            if let Some(item) = native_edit_item {
                builder = builder.item(&item);
                continue;
            }
        }

        if entry.checkbox {
            // A rebuild keeps what the menu it replaces had checked.
            let checked = entry
                .id
                .as_ref()
                .and_then(|id| build.checked.get(id).copied())
                .unwrap_or(true);
            let mut item = CheckMenuItemBuilder::new(label).checked(checked);
            if let Some(id) = &entry.id {
                item = item.id(id);
            }
            if let Some(accelerator) = native_accelerator(entry) {
                item = item.accelerator(accelerator);
            }
            builder = builder.item(&item.build(app)?);
            continue;
        }

        let mut item = MenuItemBuilder::new(label);
        if let Some(id) = &entry.id {
            item = item.id(id);
        }
        if let Some(accelerator) = native_accelerator(entry) {
            item = item.accelerator(accelerator);
        }
        builder = builder.item(&item.build(app)?);
    }

    builder.build()
}

fn recent_file_label(path: &str) -> String {
    let path = Path::new(path);
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| path.as_os_str().to_string_lossy().into_owned());
    let parent = path
        .parent()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str());
    parent.map_or(name.clone(), |parent| format!("{name} — {parent}"))
}

fn build_recent_files_submenu<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    label: &str,
    recent_files: &[String],
) -> tauri::Result<Submenu<R>> {
    let mut builder =
        SubmenuBuilder::with_id(app, "open-recent", label).enabled(!recent_files.is_empty());
    for (index, path) in recent_files.iter().enumerate() {
        let item = MenuItemBuilder::new(recent_file_label(path))
            .id(format!("open-recent:{index}"))
            .build(app)?;
        builder = builder.item(&item);
    }
    if !recent_files.is_empty() {
        builder = builder.separator().item(
            &MenuItemBuilder::new("Clear Menu")
                .id("clear-recent-files")
                .build(app)?,
        );
    }
    builder.build()
}

fn build_schema_menus<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    build: &MenuBuild,
) -> tauri::Result<Vec<Submenu<R>>> {
    let groups: Vec<MenuGroup> = serde_json::from_str(include_str!("../../generated/menu.json"))?;
    // A menu left with nothing, such as Help on macOS, is not shown.
    groups
        .iter()
        .filter(|group| {
            platform_entries(&group.items, build.features)
                .iter()
                .any(|entry| !is_separator(entry))
        })
        .map(|group| build_submenu(app, &group.label, &group.items, build))
        .collect()
}

fn collect_checked<R: tauri::Runtime>(
    items: Vec<MenuItemKind<R>>,
    checked: &mut HashMap<String, bool>,
) {
    for item in items {
        match &item {
            MenuItemKind::Check(check) => {
                if let Ok(state) = check.is_checked() {
                    checked.insert(item.id().0.clone(), state);
                }
            }
            MenuItemKind::Submenu(submenu) => {
                if let Ok(children) = submenu.items() {
                    collect_checked(children, checked);
                }
            }
            _ => {}
        }
    }
}

fn current_checked<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> HashMap<String, bool> {
    let mut checked = HashMap::new();
    if let Some(items) = editor_menu(app).and_then(|menu| menu.items().ok()) {
        collect_checked(items, &mut checked);
    }
    checked
}

fn find_menu_item<R: tauri::Runtime>(
    items: Vec<MenuItemKind<R>>,
    id: &str,
) -> Option<MenuItemKind<R>> {
    for item in items {
        if item.id().0 == id {
            return Some(item);
        }
        if let MenuItemKind::Submenu(submenu) = &item {
            if let Ok(children) = submenu.items() {
                if let Some(found) = find_menu_item(children, id) {
                    return Some(found);
                }
            }
        }
    }
    None
}

/// The menu `install_app_menu` installed: app-wide on macOS, the main window's elsewhere.
fn editor_menu<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Option<Menu<R>> {
    #[cfg(target_os = "macos")]
    return app.menu();
    #[cfg(not(target_os = "macos"))]
    return tauri::Manager::get_webview_window(app, "main").and_then(|window| window.menu());
}

#[tauri::command]
pub fn native_menu_checked<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    id: String,
) -> Result<bool, String> {
    let menu = editor_menu(&app).ok_or_else(|| "Application menu is unavailable".to_string())?;
    let item = find_menu_item(menu.items().map_err(|error| error.to_string())?, &id)
        .ok_or_else(|| format!("Menu item not found: {id}"))?;
    match item {
        MenuItemKind::Check(item) => item.is_checked().map_err(|error| error.to_string()),
        _ => Err(format!("Menu item is not checkable: {id}")),
    }
}

#[tauri::command]
pub fn set_native_menu_checked<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: String,
    checked: bool,
) -> Result<(), String> {
    let label = window.label().to_owned();
    let live = {
        let state = tauri::Manager::state::<NativeMenuState>(&app);
        let mut inner = state
            .0
            .lock()
            .map_err(|_| "Menu state is unavailable".to_string())?;
        inner
            .windows
            .entry(label.clone())
            .or_default()
            .checked
            .insert(id.clone(), checked);
        inner.focused.get_or_insert(label.clone());
        inner.focused.as_deref() == Some(label.as_str())
    };
    if !live {
        return Ok(());
    }
    let menu = editor_menu(&app).ok_or_else(|| "Application menu is unavailable".to_string())?;
    match find_menu_item(menu.items().map_err(|error| error.to_string())?, &id) {
        Some(MenuItemKind::Check(item)) => {
            item.set_checked(checked).map_err(|error| error.to_string())
        }
        Some(_) => Err(format!("Menu item is not checkable: {id}")),
        // A check item the menu hides now, such as Rulers on Home, takes the state when it
        // shows again.
        None => Ok(()),
    }
}

/// One item of a menu as native tests read it: its id and whether the OS draws it, as it does
/// About on every platform.
#[cfg(feature = "native-test")]
#[derive(serde::Serialize)]
pub struct NativeMenuOutlineItem {
    id: String,
    predefined: bool,
}

/// Whether an item is an entry of its menu rather than a separator, a predefined item without
/// text.
#[cfg(feature = "native-test")]
fn menu_item_shown<R: tauri::Runtime>(item: &MenuItemKind<R>) -> tauri::Result<bool> {
    match item {
        MenuItemKind::Predefined(item) => Ok(!item.text()?.is_empty()),
        _ => Ok(true),
    }
}

/// The menu bar's menus, each as the ids of its items, separators left out, so native tests can
/// check what each platform shows, such as Help on Windows and Linux.
#[cfg(feature = "native-test")]
#[tauri::command]
pub fn native_test_menu_outline<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<Vec<Vec<NativeMenuOutlineItem>>, String> {
    let menu = app
        .menu()
        .ok_or_else(|| "Application menu is unavailable".to_string())?;
    let mut outline = Vec::new();
    for item in menu.items().map_err(|error| error.to_string())? {
        let MenuItemKind::Submenu(submenu) = item else {
            continue;
        };
        let mut items = Vec::new();
        for child in submenu.items().map_err(|error| error.to_string())? {
            if !menu_item_shown(&child).map_err(|error| error.to_string())? {
                continue;
            }
            items.push(NativeMenuOutlineItem {
                id: child.id().0.clone(),
                predefined: matches!(child, MenuItemKind::Predefined(_)),
            });
        }
        outline.push(items);
    }
    Ok(outline)
}

pub fn install_app_menu<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    recent_files: &[String],
    inputs: &NativeMenuInputs,
) -> tauri::Result<()> {
    let build = MenuBuild {
        features: &inputs.features,
        recent_files,
        checked: &inputs.checked,
    };
    #[cfg(target_os = "macos")]
    let app_menu = {
        let items = app_menu_file()?;
        let mut check_updates =
            MenuItemBuilder::new(&items.check_updates.label).id("check-updates");
        if let Some(accelerator) = &items.check_updates.accelerator {
            check_updates = check_updates.accelerator(accelerator);
        }
        let mut settings = MenuItemBuilder::new(&items.settings.label).id("settings");
        if let Some(accelerator) = &items.settings.accelerator {
            settings = settings.accelerator(accelerator);
        }
        let mut quit = MenuItemBuilder::new(&items.quit.label).id("quit");
        if let Some(accelerator) = &items.quit.accelerator {
            quit = quit.accelerator(accelerator);
        }
        SubmenuBuilder::new(app, tauri::Manager::package_info(app).name.clone())
            .item(&PredefinedMenuItem::about(
                app,
                Some(&items.about.label),
                None,
            )?)
            .item(&check_updates.build(app)?)
            .separator()
            .item(&settings.build(app)?)
            .separator()
            .item(&PredefinedMenuItem::services(app, None)?)
            .separator()
            .item(&PredefinedMenuItem::hide(app, None)?)
            .item(&PredefinedMenuItem::hide_others(app, None)?)
            .item(&PredefinedMenuItem::show_all(app, None)?)
            .separator()
            .item(&quit.build(app)?)
            .build()?
    };

    let schema_menus = build_schema_menus(app, &build)?;
    // macOS keeps Toggle Full Screen in View, where the menu bar guidance puts it when the app
    // has a View menu; the schema cannot express a predefined item. AppKit pairs the visible
    // shortcut (fn+F by default) with a hidden Control-Command-F alternate, so both work.
    #[cfg(target_os = "macos")]
    for menu in &schema_menus {
        if matches!(menu.text().as_deref(), Ok("View")) {
            menu.append(&PredefinedMenuItem::fullscreen(app, None)?)?;
        }
    }
    let mut builder = MenuBuilder::new(app);

    #[cfg(target_os = "macos")]
    {
        builder = builder.item(&app_menu);
    }

    for menu in &schema_menus {
        builder = builder.item(menu);
    }

    // Window and Help come last, in the menu bar guidance's order: the schema's Help entries are
    // in the application menu on macOS, and the empty Help menu is what gives the system its
    // search field.
    #[cfg(target_os = "macos")]
    let (window_menu, help_menu) = (build_window_menu(app)?, build_help_menu(app)?);

    #[cfg(target_os = "macos")]
    {
        builder = builder.item(&window_menu).item(&help_menu);
    }

    let menu = builder.build()?;
    // On Windows and Linux an app-wide menu is attached to every window without its own,
    // including the Software Update window, so it goes on the editor window alone there.
    #[cfg(target_os = "macos")]
    app.set_menu(menu)?;
    #[cfg(not(target_os = "macos"))]
    if let Some(window) = tauri::Manager::get_webview_window(app, "main") {
        window.set_menu(menu)?;
    }
    Ok(())
}

/// Rebuilds the live menu from the focused window's inputs and the app's recent files.
fn refresh_app_menu<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<(), String> {
    let state = tauri::Manager::state::<NativeMenuState>(app);
    let (inputs, recent_files) = {
        let inner = state
            .0
            .lock()
            .map_err(|_| "Menu state is unavailable".to_string())?;
        (inner.focused_inputs(), inner.recent_files.clone())
    };
    install_app_menu(app, &recent_files, &inputs).map_err(|error| error.to_string())
}

/// The menu follows the focused window: it shows that window's features and check states, while
/// recent files stay the app's. Called when a window gains focus.
pub fn handle_window_focus<R: tauri::Runtime>(app: &tauri::AppHandle<R>, label: &str) {
    let state = tauri::Manager::state::<NativeMenuState>(app);
    let Ok(mut inner) = state.0.lock() else {
        return;
    };
    let changed = inner.focused.as_deref() != Some(label);
    inner.focus(label, || current_checked(app));
    drop(inner);
    if changed {
        let _ = refresh_app_menu(app);
    }
}

/// Forgets a closed window's menu inputs, so a later window under the same label starts clean.
pub fn forget_window<R: tauri::Runtime>(app: &tauri::AppHandle<R>, label: &str) {
    let state = tauri::Manager::state::<NativeMenuState>(app);
    let Ok(mut inner) = state.0.lock() else {
        return;
    };
    inner.windows.remove(label);
    if inner.focused.as_deref() == Some(label) {
        inner.focused = None;
    }
}

/// The app's recent files, which every window's File › Open Recent lists.
pub fn set_recent_files<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    files: Vec<String>,
) -> Result<(), String> {
    let state = tauri::Manager::state::<NativeMenuState>(app);
    {
        let mut inner = state
            .0
            .lock()
            .map_err(|_| "Menu state is unavailable".to_string())?;
        inner.recent_files = files;
    }
    refresh_app_menu(app)
}

#[tauri::command]
pub fn set_native_menu_features<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    features: Vec<String>,
) -> Result<(), String> {
    let label = window.label().to_owned();
    let live = {
        let state = tauri::Manager::state::<NativeMenuState>(&app);
        let mut inner = state
            .0
            .lock()
            .map_err(|_| "Menu state is unavailable".to_string())?;
        inner.windows.entry(label.clone()).or_default().features = features;
        inner.focused.get_or_insert(label.clone());
        inner.focused.as_deref() == Some(label.as_str())
    };
    // A window that is not in front stores its items for when it is; rebuilding now would put
    // them in a menu that shows another window's document.
    if live {
        refresh_app_menu(&app)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{
        entries_for, has_command_modifier, native_accelerator, MenuEntry, MenuGroup,
        NativeMenuInputs, NativeMenuStateInner,
    };

    fn help_menu() -> MenuGroup {
        let menus: Vec<MenuGroup> =
            serde_json::from_str(include_str!("../../generated/menu.json")).unwrap();
        menus
            .into_iter()
            .find(|group| group.label == "Help")
            .expect("the schema has a Help menu")
    }

    fn ids(group: &MenuGroup, macos: bool) -> Vec<Option<String>> {
        entries_for(&group.items, &[], macos)
            .into_iter()
            .map(|entry| entry.id.clone())
            .collect()
    }

    #[test]
    fn windows_and_linux_show_about_and_updates_in_help() {
        let help = help_menu();
        let shown = ids(&help, false);
        assert!(shown.contains(&Some("about".to_string())));
        assert!(shown.contains(&Some("check-updates".to_string())));
    }

    #[test]
    fn macos_leaves_help_empty_for_the_application_menu() {
        assert!(ids(&help_menu(), true).is_empty());
    }

    #[test]
    fn macos_keeps_settings_out_of_file_without_a_trailing_separator() {
        let menus: Vec<MenuGroup> =
            serde_json::from_str(include_str!("../../generated/menu.json")).unwrap();
        let file = menus.iter().find(|group| group.label == "File").unwrap();
        let entries = entries_for(&file.items, &[], true);
        assert!(entries
            .iter()
            .all(|entry| entry.id.as_deref() != Some("settings")));
        assert!(entries.last().is_some_and(|entry| entry.r#type.is_none()));
    }

    fn inputs(features: &[&str]) -> NativeMenuInputs {
        NativeMenuInputs {
            features: features.iter().map(|feature| feature.to_string()).collect(),
            ..NativeMenuInputs::default()
        }
    }

    #[test]
    fn the_menu_reads_the_focused_windows_inputs() {
        let mut state = NativeMenuStateInner::default();
        assert!(state.focused_inputs().features.is_empty());

        state
            .windows
            .insert("main".to_owned(), inputs(&["local-file"]));
        state
            .windows
            .insert("editor-2".to_owned(), inputs(&["cloud-document"]));
        state.focused = Some("editor-2".to_owned());

        assert_eq!(state.focused_inputs().features, vec!["cloud-document"]);
    }

    #[test]
    fn switching_windows_keeps_the_outgoing_windows_checks() {
        let mut state = NativeMenuStateInner::default();
        state
            .windows
            .insert("main".to_owned(), inputs(&["local-file"]));
        state.focused = Some("main".to_owned());

        state.focus("editor-2", || {
            HashMap::from([("autosave".to_owned(), false)])
        });

        assert_eq!(state.focused.as_deref(), Some("editor-2"));
        assert_eq!(state.windows["main"].checked.get("autosave"), Some(&false));
        // Focusing the same window again does not read the live menu.
        state.focus("editor-2", || {
            panic!("the live menu was read for an unchanged focus")
        });
    }

    fn entry(id: &str, accelerator: &str) -> MenuEntry {
        MenuEntry {
            r#type: None,
            id: Some(id.to_owned()),
            label: Some(id.to_owned()),
            accelerator: Some(accelerator.to_owned()),
            accelerator_mac: None,
            checkbox: false,
            feature: None,
            sub: Vec::new(),
        }
    }

    #[test]
    fn counts_every_modifier_but_shift_as_a_command_modifier() {
        for accelerator in ["CmdOrCtrl+Z", "Ctrl+Tab", "Alt+W", "Super+K", "CmdOrCtrl++"] {
            assert!(has_command_modifier(accelerator), "{accelerator}");
        }
        for accelerator in ["N", "[", "Backspace", "PageUp", "Shift+1", "Shift+'", "+"] {
            assert!(!has_command_modifier(accelerator), "{accelerator}");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn leaves_keys_that_text_fields_type_to_the_frontend_on_linux() {
        for (id, accelerator) in [
            ("selection.delete", "Backspace"),
            ("selection.sendToBack", "["),
            ("view.zoomNextFrame", "N"),
            ("view.zoomFit", "Shift+1"),
            ("copy", "CmdOrCtrl+C"),
        ] {
            assert_eq!(native_accelerator(&entry(id, accelerator)), None, "{id}");
        }
        assert_eq!(
            native_accelerator(&entry("edit.undo", "CmdOrCtrl+Z")),
            Some("CmdOrCtrl+Z")
        );
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn registers_every_accelerator_off_linux() {
        assert_eq!(
            native_accelerator(&entry("view.zoomNextFrame", "N")),
            Some("N")
        );
    }
}
