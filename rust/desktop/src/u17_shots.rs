//! `--shot` states of the font, board, export, code, design memory and design check panels, over
//! the scenes of the TS reference shots.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, mock_elapsed_time};
use pairdraw_desktop::{Boards, DesignCheck, Fonts, Memory, Panels, U4, shell};
use serde_json::json;
use slint::{
    ComponentHandle as _, LogicalPosition, platform::PointerEventButton, platform::WindowEvent,
};

use crate::u17_scene::Scene;

pub fn show(_shell: &Rc<RefCell<shell::Shell>>, name: &str) -> Result<(), String> {
    let scene = Scene::open()?;
    let window = &scene.window;
    let panels = window.global::<Panels>();
    panels.set_open(true);
    window.set_show_actions(true);
    let settle = || {
        mock_elapsed_time(Duration::from_millis(300));
        mock_elapsed_time(Duration::from_millis(1));
    };
    let find = |label: &str, role: AccessibleRole| {
        pairdraw_desktop::shot_labels::labelled(window, label)
            .find(|el| el.accessible_role() == Some(role))
            .ok_or_else(|| format!("no {role:?} named {label}"))
    };
    let press = |label: &str, role: AccessibleRole| -> Result<(), String> {
        let control = find(label, role)?;
        let (at, size) = (control.absolute_position(), control.size());
        let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
        let button = PointerEventButton::Left;
        for event in [
            WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed { position, button },
            WindowEvent::PointerReleased { position, button },
        ] {
            window.window().dispatch_event(event);
        }
        settle();
        Ok(())
    };
    // Scrolls the Design panel until this control stands at `y`; one out of view has no element.
    let reveal = |label: &str, y: f32| -> Result<(), String> {
        settle();
        for step in 0..20 {
            let to = -200.0 * step as f32;
            panels.set_design_scroll(to);
            settle();
            if let Ok(control) = find(label, AccessibleRole::Button) {
                panels.set_design_scroll(to + y - control.absolute_position().y);
                settle();
                return Ok(());
            }
        }
        find(label, AccessibleRole::Button).map(|_| ())
    };
    let fonts = window.global::<Fonts>();
    let search = |query: &str| {
        scene.shell.borrow_mut().set_media_sync(true);
        panels.invoke_open_fonts(330.0);
        fonts.set_query(query.into());
        if !query.is_empty() {
            fonts.invoke_query_edited(query.into());
        }
    };
    match name {
        "typography" => {
            scene.text("Inter")?;
            reveal("Font settings", 146.0)?;
        }
        "opentype" => {
            scene.text("Inter")?;
            // A part of the properties shows once it is ticked in their "..." menu.
            scene.shell.borrow_mut().toggle_part("text");
            reveal("More font features", 383.0)?;
        }
        "opentype-all" => {
            scene.text("Inter")?;
            scene.shell.borrow_mut().toggle_part("text");
            fonts.set_own_open(true);
            reveal("More font features", 255.0)?;
        }
        "font-picker" => {
            scene.text("Inter")?;
            search("");
        }
        "font-picker-search" => {
            scene.text("Inter")?;
            search("Int");
        }
        "font-picker-none" => {
            scene.text("Inter")?;
            search("zzqqxx");
        }
        "missing-font" => {
            scene.text("Missing Test Sans")?;
        }
        "missing-font-open" => {
            scene.text("Missing Test Sans")?;
            settle();
            fonts.set_issues_open(true);
        }
        "replace-fonts" => {
            scene.text("Missing Test Sans")?;
            settle();
            fonts.invoke_open_replace();
        }
        "sticky" => {
            let id = {
                let mut app = scene.app.borrow_mut();
                let page = app.page_id.clone();
                let pairdraw_desktop::App {
                    document, editor, ..
                } = &mut *app;
                editor.create_sticky_note(document.graph_mut(), &page, 560.0, 260.0)?
            };
            scene.select(vec![id]);
        }
        "shape-with-text" | "shape-picker" => {
            scene.shape()?;
            if name == "shape-picker" {
                window.global::<Boards>().invoke_open_picker(120.0);
            }
        }
        "connector" => {
            scene.connector()?;
        }
        "code" | "code-empty" | "code-source-list" | "code-jsx" | "code-vue" | "code-folded" => {
            scene.card()?;
            if name == "code-empty" {
                scene.select(Vec::new());
            }
            panels.invoke_choose_properties_tab("code".into());
            match name {
                "code-source-list" => press("Source", AccessibleRole::Combobox)?,
                "code-vue" => scene.shell.borrow_mut().set_code_source("vue"),
                "code-jsx" => scene.shell.borrow_mut().set_code_source("design-jsx"),
                "code-folded" => {
                    settle();
                    press("Fold line", AccessibleRole::Button)?;
                }
                _ => {}
            }
            shell::design_check::finish_design_check(&scene.shell);
        }
        "lint" | "lint-open" | "lint-rules" | "lint-empty" | "lint-hover" => {
            if name != "lint-empty" {
                scene.card()?;
            } else {
                scene.select(Vec::new());
            }
            panels.invoke_choose_properties_tab("lint".into());
            settle();
            shell::design_check::finish_design_check(&scene.shell);
            let check = window.global::<DesignCheck>();
            match name {
                "lint-open" => check.invoke_toggle_group("prefer-auto-layout".into()),
                "lint-rules" => press("Rules", AccessibleRole::Button)?,
                "lint-hover" => {
                    check.invoke_toggle_group("touch-target-size".into());
                    let row = find("Close button", AccessibleRole::Button)?;
                    let at = row.absolute_position();
                    window.window().dispatch_event(WindowEvent::PointerMoved {
                        position: LogicalPosition::new(at.x + 60.0, at.y + 14.0),
                    });
                }
                _ => {}
            }
        }
        "memory-rules" | "memory-decisions" | "memory-examples" | "memory-filled" => {
            scene.card()?;
            scene.memory()?;
            let ui = window.global::<Memory>();
            window.global::<U4>().invoke_dm_open_dialog();
            match name {
                "memory-decisions" => ui.set_tab("decisions".into()),
                "memory-examples" => ui.set_tab("examples".into()),
                "memory-filled" => {
                    ui.set_tab("decisions".into());
                    ui.invoke_add_decision("Buttons are always sentence case.".into());
                    ui.invoke_add_decision(
                        "Prices are written in full wherever people have to check them, and \
                         short in lists where the space is tight."
                            .into(),
                    );
                }
                _ => {}
            }
        }
        "memory-learn" => {
            scene.card()?;
            window.global::<U4>().invoke_dm_learn_selection();
        }
        "export-empty" | "export-several" => {
            let card = scene.card()?;
            if name == "export-several" {
                let settings = json!({ "exportSettings": [
                    { "scale": 1, "format": "png" },
                    { "scale": 2, "format": "jpg", "quality": 80 },
                    { "scale": 1, "format": "svg" },
                    { "scale": 1, "format": "pdf" },
                ]});
                let settings = crate::u17_scene::patch(&settings)?;
                let mut app = scene.app.borrow_mut();
                app.document.graph_mut().update_node(&card, settings)?;
                drop(app);
                scene.select(vec![card]);
            }
            let y = if name == "export-several" {
                562.0
            } else {
                730.0
            };
            if name == "export-empty" {
                scene.shell.borrow_mut().toggle_part("exports");
            }
            reveal("Add export", y)?;
        }
        other => return Err(format!("unknown state {other:?}")),
    }
    settle();
    Ok(())
}
