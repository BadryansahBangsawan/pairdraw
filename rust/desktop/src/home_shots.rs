//! `--shot` states of Home with real files (`lie-files`, `lie-many`, `lie-search`, `lie-none`, `lie-drafts`,
//! `lie-first`, `lie-systems`, `lie-trash`, `lie-long`): copies of the app's examples in a folder of their own.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use desktop_services::drafts::{DraftStore, DraftWriteInput, MemoryDraftStore};
use i_slint_backend_testing::mock_elapsed_time;
use pairdraw_desktop::shell::Shell;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{HomeUi, UI5, headless_window};
use slint::{ComponentHandle as _, Model as _};

const EXAMPLES: [(&str, &str); 3] = [
    (
        "Kopi Senja",
        include_str!("../assets/samples/kopi-senja.pen"),
    ),
    (
        "Pasar Malam",
        include_str!("../assets/samples/pasar-malam.pen"),
    ),
    (
        "Island icons",
        include_str!("../assets/samples/island-icons.pen"),
    ),
];
const LONG: &str =
    "A menu for the wall of the second branch, with every drink and all of its sizes in it";

/// Writes the files of the state and puts them in the recent list.
pub fn prepare(storage: &mut LocalStorage, state: &str) -> Result<(), String> {
    let dir = std::env::temp_dir().join("pairdraw-home-shots");
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let count = match state {
        "first" => 0,
        "many" => 200,
        _ => 7,
    };
    let now = chrono::Utc::now();
    let mut recents = Vec::new();
    for at in 0..count {
        let (name, text) = EXAMPLES[at % 3];
        let name = match (state, at) {
            ("long", 0 | 1) => LONG.to_owned(),
            (_, 0..3) => name.to_owned(),
            _ => format!("{name} {at}"),
        };
        let path = dir.join(format!("{name}.pen"));
        std::fs::write(&path, text).map_err(|error| error.to_string())?;
        // One file is not there any more.
        let path = if at == 5 {
            Path::new("/Users/demo/Downloads/Menu lama.fig").to_path_buf()
        } else {
            path
        };
        let hours = if count > 100 {
            at * 9
        } else {
            [0, 26, 27, 50, 51, 75, 400][at]
        };
        let used = (now - chrono::Duration::hours(hours as i64)).format("%Y-%m-%dT%H:%M:%S%.3fZ");
        let path = path.to_string_lossy();
        recents.push(serde_json::json!({
            "id": format!("local:{path}"), "kind": "local", "path": path,
            "name": app_documents::recent::file_name(&path), "updatedAt": used.to_string(), "createdAt": used.to_string(),
        }));
    }
    storage.set(
        app_documents::recent::RECENT_DOCUMENTS_STORAGE_KEY,
        &serde_json::Value::Array(recents).to_string(),
    );
    storage.set(
        "pairdraw:preferences:v1",
        r#"{"files":{"recentLimit":100}}"#,
    );
    Ok(())
}

/// Waits until Home knows of each of its files what it shows, or that it is gone, and has its samples.
pub fn wait_until_read(samples: bool) -> Result<(), String> {
    let window = headless_window().ok_or_else(|| "no window".to_owned())?;
    let ui = window.global::<HomeUi>();
    // The worker reads the files meanwhile.
    for _ in 0..3000 {
        window.global::<UI5>().invoke_thumbnails_read();
        mock_elapsed_time(Duration::from_millis(10));
        let read = ui.get_files().iter().all(|file| {
            file.missing
                || file
                    .frames
                    .iter()
                    .any(|frame| frame.picture.size().width > 0)
        });
        let shown = !samples || ui.get_samples().row_count() == 3;
        if read && shown {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

pub fn show(shell: &Rc<RefCell<Shell>>, state: &str) -> Result<(), String> {
    let window = headless_window().ok_or_else(|| "no window".to_owned())?;
    let ui = window.global::<HomeUi>();
    let settle = |ms: u64| {
        for _ in 0..ms / 10 {
            mock_elapsed_time(Duration::from_millis(10));
        }
    };
    match state {
        "drafts" => {
            let mut store = MemoryDraftStore::new();
            for (name, text) in EXAMPLES {
                let mut document = pairdraw_desktop::document::Document::open_pen(name, text)?;
                let page = document.first_page();
                let fig_bytes = document.fig_bytes(name, page.as_ref())?;
                store
                    .write(DraftWriteInput {
                        id: name.to_owned(),
                        name: name.to_owned(),
                        fig_bytes,
                    })
                    .map_err(|error| error.to_string())?;
            }
            let store: Box<dyn DraftStore> = Box::new(store);
            shell.borrow().workspace.borrow_mut().drafts = Some(Rc::new(RefCell::new(store)));
            shell.borrow_mut().home_place_chosen(1);
            for id in ["Kopi Senja", "Pasar Malam"] {
                ui.invoke_entry_clicked(id.into(), true, false, false, 0.0, 0.0);
            }
        }
        "systems" => shell.borrow_mut().home_place_chosen(2),
        _ => {}
    }
    wait_until_read(state == "first")?;
    match state {
        "search" => {
            window.set_home_query("latte".into());
            shell.borrow_mut().home_query_edited("latte");
            shell.borrow_mut().home_scope_chosen(1);
        }
        "none" => {
            window.set_home_query("kopii".into());
            shell.borrow_mut().home_query_edited("kopii");
        }
        "trash" => {
            let id = ui
                .get_files()
                .row_data(1)
                .map(|file| file.id)
                .unwrap_or_default();
            shell.borrow_mut().ask_trash(&id);
        }
        _ => {}
    }
    settle(400);
    Ok(())
}
