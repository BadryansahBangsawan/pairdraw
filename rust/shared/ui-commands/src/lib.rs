//! Menu schema, shortcut registry and enablement rules of the TS app at `003ed1ce49`
//! (`src/app/shell/menu/schema.ts`, `src/app/shell/keyboard/*`,
//! `packages/vue/src/editor/commands/{shortcut,registry}.ts`), as data and pure functions.
//!
//! Everything here reads only plain input structs; the native app fills them from the Rust editor
//! and the shell. The TS pieces that read Vue stores or the DOM are listed in the lane result
//! (`rust/target/lanes/lane-U1A.md`).

mod commands;
mod commands_data;
mod keymap;
mod menu_state;
mod node_edit;
mod nudge;
mod registry;
mod schema;
mod schema_data;
mod sheet;
mod space;
mod tokens;
mod zoom;

pub use commands::{CommandMetadata, Keybinding, all_command_metadata, editor_command_metadata};
pub use keymap::{
    KeyCombo, KeyCommand, KeyMap, KeyPlace, KeyRefusal, gives_up_its_key, key_commands,
};
pub use menu_state::{
    MenuBuild, MenuEntryView, MenuFeature, MenuGroupView, MenuInputState, MenuLabels, MenuRole,
    PageRef, build_top_menus, menu_checked, menu_disabled, menu_entry_visible,
    menu_feature_available, menu_role, translated_label_key,
};
pub use node_edit::{
    NodeEditCall, NodeEditEvent, NodeEditInput, NodeEditResult, run_node_edit_key,
};
pub use nudge::{NudgeEvent, NudgePreferences, NudgeState, nudge_distance, nudge_for_key};
pub use registry::{
    BindingConflict, FiredShortcut, KeyEvent, KeyPlatform, KeyResolution, PreventDefault,
    ProfileFacts, ShortcutAction, ShortcutDef, ShortcutState, ShortcutsMode, TOOL_SHORTCUTS_BOARD,
    TOOL_SHORTCUTS_DESIGN, is_reserved_mod_shortcut, profile_facts, resolve_shortcuts,
    resolve_shortcuts_with, shortcut_code, shortcut_conflicts, shortcut_definitions,
    tool_shortcut_keys,
};
pub use schema::{
    MenuEntry, MenuGroup, PaletteMetadata, app_menu_app_items, app_menu_schema, is_separator,
};
pub use sheet::{
    SHORTCUT_SHEET_KEYBINDINGS, SHORTCUT_SHEET_SHORTCUT, SheetMenuEntry, ShortcutSheetEntry,
    ShortcutSheetSection, filter_shortcut_sheet, menu_shortcut_entries, shortcut_key_groups,
    shortcut_sheet_sections,
};
pub use space::SpaceHandTool;
pub use tokens::{
    ShortcutPlatform, app_menu_accelerator, app_menu_shortcut, app_menu_shortcut_label,
    app_menu_shortcuts, app_menu_tinykeys_shortcut, format_shortcut, normalize_shortcut_token,
    platform_shortcut, shortcut_platform, shortcut_token_to_accelerator,
    shortcut_token_to_tinykeys, shown_shortcut,
};
pub use zoom::{ZOOM_TOOL_HOLD_MS, ZoomKeySpring, tool_after_zoom_key};

/// Names of the items that act on the selected layers (`selection-gate.ts`).
pub const MENU_ITEMS_NEEDING_SELECTION: &[&str] = &[
    "copy",
    "cut",
    "export-selection",
    "export-png",
    "export-svg",
    "export-pptx",
    "export-drawio",
    "export-fig",
];

/// Shortcuts a focused text field lets the app run (`registry.ts` `APP_LEVEL_SHORTCUTS`).
pub const APP_LEVEL_SHORTCUTS: &[&str] = &[
    "open-file",
    "new-design",
    "open-settings",
    "save",
    "save-as",
    "toggle-ai",
    "toggle-ui",
];

/// Keys the browser and the native app cancel before the page sees them (`reserved.ts`).
pub const RESERVED_MOD_CODES: &[&str] = &[
    "Backslash",
    "BracketLeft",
    "BracketRight",
    "Digit0",
    "Digit1",
    "Digit2",
    "KeyA",
    "KeyB",
    "KeyD",
    "KeyE",
    "KeyF",
    "KeyG",
    "KeyH",
    "KeyJ",
    "KeyK",
    "KeyL",
    "KeyN",
    "KeyO",
    "KeyS",
    "KeyT",
    "KeyW",
    "KeyY",
    "KeyZ",
];

/// Menu entry ids whose keys a focused text field handles itself (`menu/shortcut.ts`).
pub(crate) const FIELD_EDIT_IDS: &[&str] = &[
    "edit.undo",
    "edit.redo",
    "selection.selectAll",
    "copy",
    "cut",
    "paste",
];

/// Whether `ESCAPE_HTML` style helpers need a JSON number matching JavaScript's number printing.
pub(crate) fn js_number_text(value: f64) -> String {
    if value.is_finite() && value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        let mut text = format!("{value}");
        if text.ends_with(".0") {
            text.truncate(text.len() - 2);
        }
        text
    }
}

pub fn js_number(value: f64) -> serde_json::Value {
    if value.is_finite() && value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
        serde_json::Value::from(value as i64)
    } else {
        serde_json::Number::from_f64(value)
            .map(serde_json::Value::Number)
            .unwrap_or(serde_json::Value::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_and_platforms() {
        assert_eq!(
            shortcut_platform("Mozilla/5.0 (Macintosh)"),
            ShortcutPlatform::Mac
        );
        assert_eq!(shortcut_platform("Windows NT"), ShortcutPlatform::Windows);
        assert_eq!(shortcut_platform("X11; Linux"), ShortcutPlatform::Linux);
        assert_eq!(
            format_shortcut(Some("MOD+SHIFT+K"), ShortcutPlatform::Mac),
            Some("⇧⌘K".to_owned())
        );
        assert_eq!(
            format_shortcut(Some("ALT+MOD+S"), ShortcutPlatform::Windows),
            Some("Ctrl+Alt+S".to_owned())
        );
        assert_eq!(
            shortcut_token_to_tinykeys(Some("ALT+MOD+↩")),
            Some("Alt+$mod+Enter".to_owned())
        );
        assert_eq!(
            shortcut_token_to_tinykeys(Some("MOD+SHIFT+K")),
            Some("$mod+Shift+KeyK".to_owned())
        );
        assert_eq!(
            shortcut_token_to_accelerator(Some("MOD+,")),
            Some("CmdOrCtrl+,".to_owned())
        );
        assert_eq!(shortcut_token_to_tinykeys(Some("")), None);
    }

    #[test]
    fn key_spelling_and_reserved_keys() {
        assert_eq!(shortcut_code("z", "KeyY"), "KeyZ");
        assert_eq!(shortcut_code("я", "KeyZ"), "KeyZ");
        let event = KeyEvent {
            key: "s".to_owned(),
            code: "KeyS".to_owned(),
            meta_key: true,
            ..KeyEvent::default()
        };
        assert!(is_reserved_mod_shortcut(&event));
        let alt_c = KeyEvent {
            key: "c".to_owned(),
            code: "KeyC".to_owned(),
            meta_key: true,
            alt_key: true,
            ..KeyEvent::default()
        };
        assert!(!is_reserved_mod_shortcut(&alt_c));
        let alt_b = KeyEvent {
            key: "b".to_owned(),
            code: "KeyB".to_owned(),
            meta_key: true,
            alt_key: true,
            ..KeyEvent::default()
        };
        assert!(is_reserved_mod_shortcut(&alt_b));
    }

    #[test]
    fn registry_resolves_commands_and_tools() {
        let state = ShortcutState {
            shortcuts_mode: ShortcutsMode::All,
            tool_keys: profile_facts("design", "edit")
                .tool_keys
                .iter()
                .map(|(key, tool)| ((*key).to_owned(), (*tool).to_owned()))
                .collect(),
            ..ShortcutState::default()
        };
        let undo = KeyEvent {
            key: "z".to_owned(),
            code: "KeyZ".to_owned(),
            meta_key: true,
            ..KeyEvent::default()
        };
        let resolution = resolve_shortcuts(&undo, KeyPlatform::Mac, &state);
        assert!(resolution.prevented);
        assert!(matches!(
            resolution.fired.first(),
            Some(FiredShortcut::Shortcut { def, .. }) if def.id == "edit.undo"
        ));
        let other = resolve_shortcuts(&undo, KeyPlatform::Other, &state);
        assert!(other.fired.is_empty());

        let tool_key = KeyEvent {
            key: "v".to_owned(),
            code: "KeyV".to_owned(),
            ..KeyEvent::default()
        };
        let tool = resolve_shortcuts(&tool_key, KeyPlatform::Mac, &state);
        assert!(matches!(
            tool.fired.first(),
            Some(FiredShortcut::Tool { tool, .. }) if tool == "SELECT"
        ));

        assert!(shortcut_conflicts(KeyPlatform::Mac).is_empty());
        // On Windows and Linux `$mod` is Control, so paste-properties ($mod+Alt+V) collides with
        // selection.distributeVertical (Control+Alt+V); the later binding (paste-properties) wins.
        let other_conflicts = shortcut_conflicts(KeyPlatform::Other);
        assert_eq!(other_conflicts.len(), 1);
        assert_eq!(other_conflicts[0].signature, "Alt+Control+KeyV");
        assert_eq!(
            other_conflicts[0].bindings,
            vec![
                "selection.distributeVertical".to_owned(),
                "paste-properties".to_owned()
            ]
        );
    }

    #[test]
    fn focus_rules_keep_field_keys() {
        let state = ShortcutState {
            plain_text_field_focused: true,
            shortcuts_mode: ShortcutsMode::All,
            tool_keys: profile_facts("design", "edit")
                .tool_keys
                .iter()
                .map(|(key, tool)| ((*key).to_owned(), (*tool).to_owned()))
                .collect(),
            ..ShortcutState::default()
        };
        let escape = KeyEvent {
            key: "Escape".to_owned(),
            code: "Escape".to_owned(),
            ..KeyEvent::default()
        };
        assert!(
            resolve_shortcuts(&escape, KeyPlatform::Mac, &state)
                .fired
                .is_empty()
        );
        let save = KeyEvent {
            key: "s".to_owned(),
            code: "KeyS".to_owned(),
            meta_key: true,
            ..KeyEvent::default()
        };
        let saved = resolve_shortcuts(&save, KeyPlatform::Mac, &state);
        assert!(matches!(
            saved.fired.first(),
            Some(FiredShortcut::Shortcut { def, .. }) if def.id == "save"
        ));
    }

    #[test]
    fn menu_rules_read_state() {
        let mut state = MenuInputState::default();
        assert_eq!(menu_checked("view-pixel-grid", &state), Some(true));
        assert_eq!(menu_checked("view-annotations", &state), Some(false));
        assert_eq!(menu_disabled("copy", &state), Some(true));
        state.selected_count = 1;
        assert_eq!(menu_disabled("copy", &state), Some(false));
        assert_eq!(menu_disabled("view-split-right", &state), Some(false));
        state.visible_pane_count = 2;
        assert_eq!(menu_disabled("view-split-right", &state), Some(true));
        assert_eq!(menu_role(&app_menu_schema()[0].items[0]), MenuRole::Item);
        assert!(menu_feature_available(Some("local-file"), &state) == Ok(false));
        state.has_writable_source = true;
        assert_eq!(menu_feature_available(Some("local-file"), &state), Ok(true));
        state.is_cloud_binding = true;
        assert_eq!(
            menu_feature_available(Some("cloud-document"), &state),
            Ok(true)
        );
    }

    #[test]
    fn nudging_and_node_edit() {
        let prefs = NudgePreferences::default();
        assert_eq!(nudge_distance(true, &prefs), 10.0);
        let state = NudgeState {
            shortcuts_mode: ShortcutsMode::All,
            selected_count: 1,
            editing_text: false,
        };
        let event = NudgeEvent {
            code: "ArrowUp".to_owned(),
            shift_key: true,
            ..NudgeEvent::default()
        };
        assert_eq!(nudge_for_key(&state, &event, &prefs), Some((0.0, -10.0)));
        let input = NodeEditInput {
            has_node_edit: true,
            editing_text: false,
            number_field_focused: false,
            cut_tool: false,
            tool_keys: profile_facts("design", "edit").tool_keys,
            nudge: &prefs,
        };
        let x = NodeEditEvent {
            key: "x".to_owned(),
            code: "KeyX".to_owned(),
            ..NodeEditEvent::default()
        };
        let result = run_node_edit_key(&input, &x, true);
        assert!(result.handled);
        assert_eq!(result.calls, vec![NodeEditCall::SetCutTool(true)]);
    }

    #[test]
    fn zoom_spring_and_space_hand_tool() {
        assert_eq!(
            tool_after_zoom_key(Some("SELECT"), "ZOOM", 250.0, false),
            Some("SELECT".to_owned())
        );
        let mut spring = ZoomKeySpring::new();
        spring.press("RECTANGLE", 0.0, 0.0, 1.0, 0.0);
        assert_eq!(spring.release("ZOOM", 0.0, 0.0, 1.0, 10.0), None);
        spring.press("RECTANGLE", 0.0, 0.0, 1.0, 0.0);
        assert_eq!(
            spring.release("ZOOM", 0.0, 0.0, 2.0, 10.0),
            Some("RECTANGLE".to_owned())
        );
        let mut space = SpaceHandTool::new();
        let key = KeyEvent {
            code: "Space".to_owned(),
            ..KeyEvent::default()
        };
        assert!(
            space
                .key_down(&key, true, false, "SELECT", false, false, false)
                .is_none()
        );
        let outcome = space.key_down(&key, false, false, "SELECT", false, false, false);
        assert!(matches!(outcome, Some(result) if result.set_tool == Some("HAND".to_owned())));
        assert_eq!(space.key_up(&key), Some("SELECT".to_owned()));
    }

    #[test]
    fn shortcut_sheet_helpers() {
        assert_eq!(
            shortcut_key_groups("1-9, 0"),
            vec![vec!["1-9".to_owned()], vec!["0".to_owned()]]
        );
        let sections = vec![ShortcutSheetSection {
            id: "s".to_owned(),
            label: "Edit".to_owned(),
            entries: vec![
                ShortcutSheetEntry {
                    id: "a".to_owned(),
                    label: "İstanbul Test".to_owned(),
                    shortcut: "⌘I".to_owned(),
                    gesture: None,
                },
                ShortcutSheetEntry {
                    id: "b".to_owned(),
                    label: "Other".to_owned(),
                    shortcut: "⌘O".to_owned(),
                    gesture: None,
                },
            ],
        }];
        let filtered = filter_shortcut_sheet(&sections, "İSTANBUL");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].entries.len(), 1);
    }

    struct TestLabels;
    impl MenuLabels for TestLabels {
        fn group(&self, key: &str) -> String {
            format!("@{key}")
        }
        fn item(&self, key: &str) -> String {
            format!("@{key}")
        }
        fn command(&self, id: &str) -> String {
            id.to_owned()
        }
    }

    #[test]
    fn builds_menu_groups_with_visibility() {
        let state = MenuInputState::default();
        let enabled = std::collections::HashMap::new();
        let other_pages = [PageRef {
            id: "p2".to_owned(),
            name: "Page Two".to_owned(),
        }];
        let language = [MenuEntryView {
            checked: Some(true),
            disabled: None,
            label: "English".to_owned(),
            menu_id: None,
            shortcut: None,
            sub: None,
            separator: None,
        }];
        let build = MenuBuild {
            state: &state,
            user_agent: "Macintosh",
            command_enabled: &enabled,
            other_pages: &other_pages,
            language_entries: &language,
            labels: &TestLabels,
        };
        let groups = build_top_menus(&build);
        assert!(groups.is_ok(), "menu build should succeed");
        let Ok(groups) = groups else { return };
        assert_eq!(groups.len(), 6);
        assert_eq!(groups[0].label, "@file");
        assert!(groups.iter().all(|group| group.label != "@help"));
    }
}
