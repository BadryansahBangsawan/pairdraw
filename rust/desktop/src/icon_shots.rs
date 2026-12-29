//! `--shot` states of the icon picker, the Icon section and the tour, over the scenes of the TS
//! reference shots.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use pairdraw_desktop::{Icons, Panels, shell};
use slint::{ComponentHandle as _, Model as _};

use crate::icon_stub::{FONT, IconStub, Mode};

const HOME: &str = "material-symbols-rounded:home";
const LONG: &str = "long-set:an-extremely-long-icon-name-that-never-fits-in-one-line-01";

pub fn show(shell: &Rc<RefCell<shell::Shell>>, name: &str) -> Result<(), String> {
    // The font is in Git LFS: a checkout without it has a few lines that name it.
    if FONT.starts_with(b"version https://git-lfs") {
        return Err("the icon font is only named, not there: run `git lfs pull`".to_owned());
    }
    let window = pairdraw_desktop::headless_window().ok_or_else(|| "no window".to_owned())?;
    let ui = window.global::<Icons>();
    let mode = match name {
        "picker-loading" => Mode::Loading,
        "picker-failed" => Mode::Failed,
        "picker-empty" => Mode::Empty,
        "picker-long-names" | "section-long-name" => Mode::Long,
        _ => Mode::Ok,
    };
    shell.borrow_mut().set_media_sync(mode != Mode::Loading);
    shell
        .borrow_mut()
        .set_media_http(Arc::new(IconStub::new(mode)));
    let settle = || {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(300));
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1));
    };
    let open = |query: &str| {
        shell.borrow_mut().dispatch("insert-icon");
        if !query.is_empty() {
            ui.set_query(query.into());
            ui.invoke_query_edited(query.into());
        }
        settle();
    };
    let choose_set = |name: &str| {
        ui.invoke_toggle_sets();
        ui.invoke_sets_query_edited(name.into());
        ui.invoke_set_pick_highlighted();
        settle();
    };
    let insert = |icon: &str, query: &str| -> Result<(), String> {
        open(query);
        let at = ui
            .get_cells()
            .iter()
            .position(|cell| cell.name == icon)
            .ok_or_else(|| format!("{icon} is not in the picker"))?;
        ui.invoke_pick(i32::try_from(at).map_err(|error| error.to_string())?);
        settle();
        let app = pairdraw_desktop::headless_app().ok_or_else(|| "no document".to_owned())?;
        let page = app.borrow().page_id.clone();
        let layers = app
            .borrow()
            .document
            .graph()
            .node(&page)
            .and_then(|page| page.child_ids.value().cloned())
            .unwrap_or_default();
        app.borrow_mut().editor.set_selected_ids(layers);
        window
            .global::<Panels>()
            .invoke_choose_view("design".into());
        shell.borrow_mut().refresh_panels(true);
        settle();
        Ok(())
    };
    let press = |label: &str| -> Result<(), String> {
        pairdraw_desktop::shot_labels::labelled(&window, label)
            .find(|el| {
                el.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button)
            })
            .ok_or_else(|| format!("no {label} button"))?
            .invoke_accessible_default_action();
        settle();
        Ok(())
    };
    match name {
        "picker-hint" => open(""),
        "picker-results" => open("a"),
        "picker-set" => {
            open("");
            choose_set("lucide");
        }
        "picker-sets" => {
            open("");
            ui.invoke_toggle_sets();
        }
        "picker-loading" | "picker-failed" => open("home"),
        "picker-empty" => open("zzzz"),
        "picker-long-names" => {
            open("");
            choose_set("very long");
            ui.invoke_hover(0);
        }
        "section-options" => insert(HOME, "home")?,
        "section-plain" => insert("lucide:home", "home")?,
        "section-long-name" => {
            open("");
            choose_set("very long");
            shell.borrow_mut().escape_or_deselect();
            insert(LONG, "")?;
        }
        "swap" => {
            insert(HOME, "home")?;
            press("Swap icon")?;
        }
        "section-colour" => {
            insert("lucide:home", "home")?;
            press("Edit color")?;
        }
        "tour" => {
            shell.borrow_mut().dispatch("open-tour");
        }
        other => return Err(format!("unknown icon shot {other:?}")),
    }
    Ok(())
}
