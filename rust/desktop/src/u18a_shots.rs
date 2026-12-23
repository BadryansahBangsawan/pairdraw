//! `--shot` states of slice U18 (Home, tabs, toasts, recovery offer, loading), over the scenes of
//! the TS reference shots.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use pairdraw_desktop::shell::toasts::{ToastAction, ToastProgress};
use pairdraw_desktop::shell::{Shell, ToastTone, states};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{StatesUi, ToolbarUi, headless_app, headless_window};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition};

/// The six recent files of the TS scenes.
pub fn use_demo_recents(storage: &mut LocalStorage) {
    let names = [
        "Landing page",
        "Mobile checkout",
        "Design system",
        "Poster",
        "Onboarding flow",
        "Icons",
    ];
    let recents: Vec<serde_json::Value> = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let path = format!("/Users/demo/Designs/{name}.fig");
            let at = format!("2026-12-{}T0{i}:30:00.000Z", 20 - i);
            serde_json::json!({"id": format!("local:{path}"), "kind": "local", "path": path,
                "name": format!("{name}.fig"), "updatedAt": at, "createdAt": at})
        })
        .collect();
    storage.set(
        app_documents::recent::RECENT_DOCUMENTS_STORAGE_KEY,
        &serde_json::Value::Array(recents).to_string(),
    );
}

/// Whether the state shows Home rather than a document.
pub fn starts_at_home(state: &str) -> bool {
    state.starts_with("home-")
}

fn wait(ms: u64) {
    for _ in 0..ms / 10 {
        mock_elapsed_time(Duration::from_millis(10));
    }
}

fn send(event: WindowEvent) -> Result<(), String> {
    let window = headless_window().ok_or_else(|| "no window".to_owned())?;
    window.window().dispatch_event(event);
    wait(10);
    Ok(())
}

fn middle(label: &str) -> Result<LogicalPosition, String> {
    let window = headless_window().ok_or_else(|| "no window".to_owned())?;
    let found = ElementHandle::find_by_accessible_label(&*window, label)
        .find(|element| element.size().width > 0.0)
        .ok_or_else(|| format!("no control labelled {label:?}"))?;
    let (at, size) = (found.absolute_position(), found.size());
    Ok(LogicalPosition::new(
        at.x + size.width / 2.0,
        at.y + size.height / 2.0,
    ))
}

fn press(label: &str, button: PointerEventButton) -> Result<(), String> {
    let position = middle(label)?;
    send(WindowEvent::PointerMoved { position })?;
    send(WindowEvent::PointerPressed { position, button })?;
    send(WindowEvent::PointerReleased { position, button })?;
    wait(200);
    Ok(())
}

fn command_click(label: &str) -> Result<(), String> {
    send(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    })?;
    press(label, PointerEventButton::Left)?;
    send(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    })
}

fn action(label: &str) -> ToastAction {
    ToastAction {
        label: label.to_owned(),
        run: Rc::new(|_| {}),
    }
}

pub fn show(shell: &Rc<RefCell<Shell>>, state: &str) -> Result<(), String> {
    let window = headless_window().ok_or_else(|| "no window".to_owned())?;
    window.set_show_actions(true);
    wait(300);
    match state {
        "home-recent" | "home-empty" => {}
        "home-list" => shell.borrow_mut().home_view_chosen(false),
        "home-search-none" => {
            for letter in ["z", "z", "q", "q"] {
                send(WindowEvent::KeyPressed {
                    text: letter.into(),
                })?;
            }
        }
        "home-multi-select" => {
            command_click("Landing page.fig")?;
            command_click("Mobile checkout.fig")?;
        }
        "home-entry-menu" => press("Actions for Landing page.fig", PointerEventButton::Left)?,
        "home-context-menu" => press("Landing page.fig", PointerEventButton::Right)?,
        "home-open-failed" => press("Landing page.fig", PointerEventButton::Left)?,
        "home-drafts" => press("Drafts", PointerEventButton::Left)?,
        "home-design-systems" => press("Design systems", PointerEventButton::Left)?,
        "home-draft-question" => {
            let store = desktop_services::drafts::MemoryDraftStore::new();
            let store: Box<dyn desktop_services::drafts::DraftStore> = Box::new(store);
            shell.borrow().workspace.borrow_mut().drafts = Some(Rc::new(RefCell::new(store)));
            shell.borrow_mut().dispatch("new");
            headless_app()
                .ok_or_else(|| "no document".to_owned())?
                .borrow_mut()
                .add_rectangle(200.0, 150.0, 200.0, 150.0)?;
            shell.borrow_mut().advance_services_clock(5000);
            let tab = {
                let shell = shell.borrow();
                let workspace = shell.workspace.borrow();
                workspace.registry.active_tab_id().to_owned()
            };
            shell.borrow_mut().close_tab(&tab);
            press("Drafts", PointerEventButton::Left)?;
            press("Untitled", PointerEventButton::Right)?;
            press("Delete draft", PointerEventButton::Left)?;
        }
        "tabs-overflow" => {
            for _ in 0..12 {
                shell.borrow_mut().dispatch("new");
            }
        }
        "tab-rename" => {
            let tab = middle("Untitled")?;
            for _ in 0..2 {
                send(WindowEvent::PointerPressed {
                    position: tab,
                    button: PointerEventButton::Left,
                })?;
                send(WindowEvent::PointerReleased {
                    position: tab,
                    button: PointerEventButton::Left,
                })?;
            }
        }
        "recovered" => shell.borrow_mut().show_recovered_question(),
        "toast-action" => shell.borrow_mut().toast_with_action(
            "Removed 2 files from recents",
            ToastTone::Default,
            action("Undo"),
        ),
        "toast-error-action" => shell.borrow_mut().toast_with_action(
            "Could not open the file",
            ToastTone::Error,
            action("Retry"),
        ),
        "toast-progress" => {
            let progress = ToastProgress {
                done: Some(0.375),
                label: "3 of 8".to_owned(),
            };
            shell
                .borrow_mut()
                .start_progress_toast("Exporting Card…", progress);
        }
        "toast-tones" => {
            let mut shell = shell.borrow_mut();
            shell.toast("Saved", ToastTone::Default);
            shell.toast("Fonts were substituted", ToastTone::Warning);
            shell.toast("Export failed", ToastTone::Error);
        }
        "loading" => window.global::<StatesUi>().set_loading(true),
        "canvas-failed" => states::show_canvas_failure(&window, true),
        "wide-gamut" => window.global::<StatesUi>().set_notice(true),
        "about" => shell.borrow_mut().open_about(),
        // The given document: its pages with a divider, and the tree scrolled into an open frame.
        "layers" => {
            let app = headless_app().ok_or_else(|| "no document".to_owned())?;
            {
                let mut app = app.borrow_mut();
                let graph = app.document.graph_mut();
                for name in ["---", "Icons"] {
                    graph
                        .add_page(&name.into())
                        .map_err(|error| format!("{error:?}"))?;
                }
            }
            let panels = window.global::<pairdraw_desktop::Panels>();
            panels.set_open(true);
            shell.borrow_mut().refresh_panels(true);
            wait(100);
            press("Hero section", PointerEventButton::Left)?;
            wait(100);
            panels.set_layers_scroll(-60.0);
        }
        "toolbar-menu" => {
            window.global::<ToolbarUi>().invoke_context(60.0, 200.0);
        }
        "toolbar-settings" => {
            window.global::<ToolbarUi>().invoke_context(60.0, 200.0);
            wait(100);
            press("Customize toolbar…", PointerEventButton::Left)?;
        }
        other => return Err(format!("unknown U18 state {other:?}")),
    }
    wait(300);
    Ok(())
}
