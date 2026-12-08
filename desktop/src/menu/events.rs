use tauri::{Emitter, Manager};

use crate::system::quit::request_quit;
use crate::system::window::{focused_window, is_editor_label, key_window, MAIN_WINDOW_LABEL};

/// Where File › Close Tab's ⌘W goes: a key window that is not an editor (the Software Update
/// window, the browser page) closes itself natively; otherwise the editor in front decides
/// between its tab and its window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CloseRoute {
    KeyWindow,
    Editor,
}

fn close_route(key_label: Option<&str>) -> CloseRoute {
    match key_label {
        Some(label) if !is_editor_label(label) => CloseRoute::KeyWindow,
        _ => CloseRoute::Editor,
    }
}

/// The window's creation order: `main` first, then the numeric editor suffix, so `editor-2`
/// comes before `editor-10` (a plain string sort would reverse them).
fn editor_order(label: &str) -> Option<u32> {
    if label == MAIN_WINDOW_LABEL {
        return Some(0);
    }
    label.strip_prefix("editor-")?.parse().ok()
}

/// The next window ⌘` focuses: visible, unminimized editor windows in creation order, wrapping
/// after the key window. None when fewer than two are usable, or when the key window is not an
/// editor (focus then goes to the first usable one).
fn next_cycle_label(windows: &[(String, bool)], current: Option<&str>) -> Option<String> {
    let mut usable: Vec<(u32, &str)> = windows
        .iter()
        .filter(|(_, usable)| *usable)
        .filter_map(|(label, _)| editor_order(label).map(|order| (order, label.as_str())))
        .collect();
    usable.sort_by_key(|(order, _)| *order);
    if usable.len() < 2 {
        return None;
    }
    let start = current
        .and_then(|label| usable.iter().position(|(_, candidate)| *candidate == label))
        .map_or(0, |index| (index + 1) % usable.len());
    Some(usable[start].1.to_owned())
}

/// Focuses the next usable editor window, the command behind Window › Cycle Through Windows
/// (Cmd+`). A minimized or hidden window cannot take focus (`tao`'s `set_focus` does nothing
/// for it), so cycling skips it. It stays native, like the Window menu's other items: the window
/// that gets focus changes, not the document the menu event would otherwise reach.
fn cycle_windows<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    let windows: Vec<(String, bool)> = app
        .webview_windows()
        .into_iter()
        .filter(|(label, _)| is_editor_label(label))
        .map(|(label, window)| {
            let usable =
                !window.is_minimized().unwrap_or(false) && window.is_visible().unwrap_or(false);
            (label, usable)
        })
        .collect();
    let current = key_window(app).map(|window| window.label().to_owned());
    if let Some(next) = next_cycle_label(&windows, current.as_deref()) {
        if let Some(window) = app.get_webview_window(&next) {
            let _ = window.set_focus();
        }
    }
}

pub fn handle_menu_event<R: tauri::Runtime>(app: &tauri::AppHandle<R>, event_id: &str) {
    // Quit is the app's, not the window's: every window confirms its own documents.
    if event_id == "quit" {
        request_quit(app);
        return;
    }
    if event_id == "cycle-windows" {
        cycle_windows(app);
        return;
    }
    if event_id == "close" {
        if let Some(window) = key_window(app) {
            if close_route(Some(window.label())) == CloseRoute::KeyWindow {
                let _ = window.close();
                return;
            }
        }
    }
    let focused = focused_window(app);
    // macOS keeps running with no windows: a command that makes work opens one first, since no
    // window would otherwise receive its event.
    #[cfg(target_os = "macos")]
    if focused.is_none() && crate::system::window::menu_command_opens_window(event_id) {
        crate::system::window::show_main_window(app);
        return;
    }
    #[cfg(debug_assertions)]
    if event_id == "dev-tools" {
        if let Some(window) = focused {
            if window.is_devtools_open() {
                window.close_devtools();
            } else {
                window.open_devtools();
            }
        }
        return;
    }
    // A command belongs to the window in front: the document it saves, the tab it closes, and the
    // selection it acts on are that window's, so no other window may run it as well.
    if let Some(window) = focused {
        let _ = app.emit_to(window.label(), "menu-event", event_id);
    }
}

#[cfg(test)]
mod tests {
    use super::{close_route, next_cycle_label, CloseRoute};

    fn windows(entries: &[(&str, bool)]) -> Vec<(String, bool)> {
        entries
            .iter()
            .map(|(label, usable)| ((*label).to_owned(), *usable))
            .collect()
    }

    #[test]
    fn close_goes_to_the_key_window_only_when_it_is_not_an_editor() {
        assert_eq!(close_route(Some("updater")), CloseRoute::KeyWindow);
        assert_eq!(close_route(Some("browser")), CloseRoute::KeyWindow);
        assert_eq!(close_route(Some("main")), CloseRoute::Editor);
        assert_eq!(close_route(Some("editor-2")), CloseRoute::Editor);
        assert_eq!(close_route(None), CloseRoute::Editor);
    }

    #[test]
    fn cycling_skips_minimized_and_hidden_windows() {
        let all = windows(&[("main", true), ("editor-2", false), ("editor-3", true)]);
        assert_eq!(
            next_cycle_label(&all, Some("main")),
            Some("editor-3".to_owned())
        );
        assert_eq!(
            next_cycle_label(&all, Some("editor-3")),
            Some("main".to_owned())
        );
    }

    #[test]
    fn cycling_needs_two_usable_windows() {
        assert_eq!(
            next_cycle_label(&windows(&[("main", true)]), Some("main")),
            None
        );
    }

    #[test]
    fn cycling_starts_at_the_first_usable_window_when_the_key_window_is_not_an_editor() {
        let all = windows(&[("main", true), ("editor-2", true), ("editor-3", true)]);
        assert_eq!(
            next_cycle_label(&all, Some("updater")),
            Some("main".to_owned())
        );
        assert_eq!(next_cycle_label(&all, None), Some("main".to_owned()));
    }

    #[test]
    fn cycling_orders_editor_labels_numerically() {
        let all = windows(&[("editor-10", true), ("main", true), ("editor-2", true)]);
        assert_eq!(
            next_cycle_label(&all, Some("editor-2")),
            Some("editor-10".to_owned())
        );
        assert_eq!(
            next_cycle_label(&all, Some("editor-10")),
            Some("main".to_owned())
        );
    }
}
