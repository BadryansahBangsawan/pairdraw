//! The Rust port of `rust/parity/ui-commands/driver.ts`: a thin layer over `rust/shared/ui-commands`,
//! with the scenario adapter that turns resolved shortcuts into the effects the TS stubs recorded.

#![forbid(unsafe_code)]

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::{Map, Value};

use ui_commands::{
    FiredShortcut, KeyEvent, KeyPlatform, MenuBuild, MenuEntry, MenuEntryView, MenuInputState,
    MenuLabels, NodeEditCall, NodeEditEvent, NodeEditInput, NudgeEvent, NudgePreferences,
    NudgeState, PageRef, SHORTCUT_SHEET_KEYBINDINGS, SHORTCUT_SHEET_SHORTCUT, ShortcutAction,
    ShortcutState, SpaceHandTool, ZoomKeySpring,
};

const MAC_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36";

fn obj(entries: Vec<(&str, Value)>) -> Value {
    let mut map = Map::new();
    for (key, value) in entries {
        map.insert(key.to_owned(), value);
    }
    Value::Object(map)
}

fn to_json(value: &Value) -> Result<String, String> {
    serde_json::to_string(value).map_err(|error| error.to_string())
}

fn option_string(value: Option<String>) -> Value {
    value.map_or(Value::Null, Value::String)
}

fn parse_script(script: &str) -> Result<Value, String> {
    serde_json::from_str(script).map_err(|error| format!("SyntaxError: {error}"))
}

fn parse_object(script: &str) -> Result<Map<String, Value>, String> {
    match parse_script(script)? {
        Value::Object(map) => Ok(map),
        _ => Err("Error: script must be a JSON object".to_owned()),
    }
}

fn string_field<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    map.get(key).and_then(Value::as_str)
}

fn parse_entry_value(value: &Value) -> Result<MenuEntry, String> {
    serde_json::from_value(value.clone()).map_err(|error| format!("Error: {error}"))
}

fn find_menu_entry(id: &str) -> Option<MenuEntry> {
    fn visit(entries: &[MenuEntry], id: &str) -> Option<MenuEntry> {
        for entry in entries {
            if entry.id.as_deref() == Some(id) {
                return Some(entry.clone());
            }
            if let Some(found) = visit(&entry.sub, id) {
                return Some(found);
            }
        }
        None
    }
    for group in ui_commands::app_menu_schema() {
        if let Some(found) = visit(&group.items, id) {
            return Some(found);
        }
    }
    ui_commands::app_menu_app_items()
        .into_iter()
        .find(|entry| entry.id.as_deref() == Some(id))
}

fn shortcut_arg(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_owned)
}

/// Port of `menuSchema`.
pub fn menu_schema() -> Result<String, String> {
    let value = obj(vec![
        (
            "appItems",
            serde_json::to_value(ui_commands::app_menu_app_items())
                .map_err(|error| error.to_string())?,
        ),
        (
            "groups",
            serde_json::to_value(ui_commands::app_menu_schema())
                .map_err(|error| error.to_string())?,
        ),
    ]);
    to_json(&value)
}

/// Port of `appMenuShortcuts`.
pub fn app_menu_shortcuts(script: String) -> Result<String, String> {
    let map = parse_object(&script)?;
    validate_app_menu_shortcuts(&map)?;
    let groups = match map.get("groups") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            serde_json::from_value::<Vec<ui_commands::MenuGroup>>(value.clone())
                .map_err(|error| format!("Error: {error}"))?,
        ),
    };
    let shortcuts = ui_commands::app_menu_shortcuts(groups.as_deref())?;
    to_json(&Value::Array(
        shortcuts.into_iter().map(Value::String).collect(),
    ))
}

/// Port of `appMenuShortcut`.
pub fn app_menu_shortcut(script: String) -> Result<String, String> {
    let map = parse_object(&script)?;
    validate_app_menu_shortcut(&map)?;
    let id = string_field(&map, "id").unwrap_or("");
    let shortcut = ui_commands::app_menu_shortcut(id, ui_commands::shortcut_platform(MAC_UA))?;
    to_json(&obj(vec![("value", option_string(shortcut))]))
}

/// Port of `platformShortcut`.
pub fn platform_shortcut(script: String) -> Result<String, String> {
    let map = parse_object(&script)?;
    validate_platform_shortcut(&map)?;
    let user_agent = string_field(&map, "userAgent").unwrap_or(MAC_UA);
    let platform = ui_commands::shortcut_platform(user_agent);
    let entry = match map.get("entry") {
        Some(Value::Null) | None => match string_field(&map, "id") {
            Some(id) => find_menu_entry(id),
            None => None,
        },
        Some(value) => Some(parse_entry_value(value)?),
    };
    let shortcut = entry.and_then(|entry| ui_commands::platform_shortcut(&entry, platform));
    to_json(&obj(vec![("value", option_string(shortcut))]))
}

/// Port of `shortcutTokenToTinykeys`.
pub fn shortcut_token_to_tinykeys(script: String) -> Result<String, String> {
    let map = parse_object(&script)?;
    validate_shortcut_null(&map)?;
    let shortcut = shortcut_arg(map.get("shortcut"));
    to_json(&obj(vec![(
        "value",
        option_string(ui_commands::shortcut_token_to_tinykeys(shortcut.as_deref())),
    )]))
}

/// Port of `shortcutTokenToAccelerator`.
pub fn shortcut_token_to_accelerator(script: String) -> Result<String, String> {
    let map = parse_object(&script)?;
    validate_shortcut_null(&map)?;
    let shortcut = shortcut_arg(map.get("shortcut"));
    to_json(&obj(vec![(
        "value",
        option_string(ui_commands::shortcut_token_to_accelerator(
            shortcut.as_deref(),
        )),
    )]))
}

/// Port of `formatShortcut`.
pub fn format_shortcut(script: String) -> Result<String, String> {
    let map = parse_object(&script)?;
    validate_format_shortcut(&map)?;
    let shortcut = shortcut_arg(map.get("shortcut"));
    let user_agent = string_field(&map, "userAgent").unwrap_or(MAC_UA);
    let platform = match string_field(&map, "platform") {
        Some("mac") => ui_commands::ShortcutPlatform::Mac,
        Some("windows") => ui_commands::ShortcutPlatform::Windows,
        Some("linux") => ui_commands::ShortcutPlatform::Linux,
        _ => ui_commands::shortcut_platform(user_agent),
    };
    let value = ui_commands::format_shortcut(shortcut.as_deref(), platform);
    to_json(&obj(vec![("value", option_string(value))]))
}

/// Port of `shortcutPlatform`.
pub fn shortcut_platform(user_agent: String) -> Result<String, String> {
    Ok(match ui_commands::shortcut_platform(&user_agent) {
        ui_commands::ShortcutPlatform::Mac => "mac",
        ui_commands::ShortcutPlatform::Windows => "windows",
        ui_commands::ShortcutPlatform::Linux => "linux",
    }
    .to_owned())
}

/// Port of `appMenuShortcutLabel`.
pub fn app_menu_shortcut_label(script: String) -> Result<String, String> {
    let map = parse_object(&script)?;
    validate_id_script(&map)?;
    let id = string_field(&map, "id").unwrap_or("");
    let user_agent = string_field(&map, "userAgent").unwrap_or(MAC_UA);
    let value = ui_commands::app_menu_shortcut_label(id, user_agent)?;
    to_json(&obj(vec![("value", option_string(value))]))
}

/// Port of `appMenuTinykeysShortcut`.
pub fn app_menu_tinykeys_shortcut(script: String) -> Result<String, String> {
    let map = parse_object(&script)?;
    validate_id_script(&map)?;
    let id = string_field(&map, "id").unwrap_or("");
    let value =
        ui_commands::app_menu_tinykeys_shortcut(id, ui_commands::shortcut_platform(MAC_UA))?;
    to_json(&obj(vec![("value", option_string(value))]))
}

/// Port of `appMenuAccelerator`.
pub fn app_menu_accelerator(script: String) -> Result<String, String> {
    let map = parse_object(&script)?;
    validate_id_script(&map)?;
    let id = string_field(&map, "id").unwrap_or("");
    let user_agent = string_field(&map, "userAgent").unwrap_or(MAC_UA);
    let value = ui_commands::app_menu_accelerator(id, ui_commands::shortcut_platform(user_agent))?;
    to_json(&obj(vec![("value", option_string(value))]))
}

/// Port of `editorCommandMetadata`.
pub fn editor_command_metadata(script: String) -> Result<String, String> {
    let map = parse_object(&script)?;
    validate_id_script(&map)?;
    let id = string_field(&map, "id").unwrap_or("");
    let value = match ui_commands::editor_command_metadata(id) {
        Some(metadata) => serde_json::to_value(metadata).map_err(|error| error.to_string())?,
        None => Value::Null,
    };
    to_json(&obj(vec![("value", value)]))
}

/// Port of `editorCommandMetadataAll`.
pub fn editor_command_metadata_all() -> Result<String, String> {
    let mut map = Map::new();
    for (id, metadata) in ui_commands::all_command_metadata() {
        map.insert(
            (*id).to_owned(),
            serde_json::to_value(metadata).map_err(|error| error.to_string())?,
        );
    }
    to_json(&Value::Object(map))
}

/// Port of `menuItemsNeedingSelection`.
pub fn menu_items_needing_selection() -> Result<String, String> {
    let items: Vec<Value> = ui_commands::MENU_ITEMS_NEEDING_SELECTION
        .iter()
        .map(|id| Value::String((*id).to_owned()))
        .collect();
    to_json(&Value::Array(items))
}

/// Port of `shortcutConstants`.
pub fn shortcut_constants() -> Result<String, String> {
    let value = obj(vec![
        ("extraExportFormatsIncluded", Value::Bool(false)),
        ("removeAutoLayout", Value::String("SHIFT+ALT+A".to_owned())),
        (
            "shortcutSheet",
            Value::String(SHORTCUT_SHEET_SHORTCUT.to_owned()),
        ),
        (
            "shortcutSheetKeybindings",
            Value::Array(
                SHORTCUT_SHEET_KEYBINDINGS
                    .iter()
                    .map(|key| Value::String((*key).to_owned()))
                    .collect(),
            ),
        ),
    ]);
    to_json(&value)
}

/// Port of `shortcutCode`.
pub fn shortcut_code(key: String, code: String) -> Result<String, String> {
    Ok(ui_commands::shortcut_code(&key, &code))
}

/// Port of `isReservedModShortcut`.
pub fn is_reserved_mod_shortcut(script: String) -> Result<bool, String> {
    let map = parse_object(&script)?;
    validate_reserved_script(&map)?;
    let event = KeyEvent {
        key: string_field(&map, "key").unwrap_or("").to_owned(),
        code: string_field(&map, "code").unwrap_or("").to_owned(),
        meta_key: map.get("metaKey").and_then(Value::as_bool).unwrap_or(false),
        ctrl_key: map.get("ctrlKey").and_then(Value::as_bool).unwrap_or(false),
        alt_key: map.get("altKey").and_then(Value::as_bool).unwrap_or(false),
        shift_key: map
            .get("shiftKey")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        repeat: false,
    };
    Ok(ui_commands::is_reserved_mod_shortcut(&event))
}

fn profile_tool_keys(document_kind: &str) -> &'static [(&'static str, &'static str)] {
    match document_kind {
        "design" => ui_commands::TOOL_SHORTCUTS_DESIGN,
        "board" => ui_commands::TOOL_SHORTCUTS_BOARD,
        _ => &[],
    }
}

fn node_edit_reaches_tool_lookup(
    input: &NodeEditInput<'_>,
    event: &NodeEditEvent,
    on_canvas: bool,
) -> bool {
    if !input.has_node_edit || input.editing_text || input.number_field_focused {
        return false;
    }
    let code = ui_commands::shortcut_code(&event.key, &event.code);
    let modifier = event.meta_key || event.ctrl_key;
    if modifier && !event.alt_key && !event.shift_key && code == "KeyJ" {
        return false;
    }
    if modifier || event.alt_key || !on_canvas {
        return false;
    }
    if matches!(
        event.code.as_str(),
        "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight"
    ) {
        return false;
    }
    if event.shift_key {
        return false;
    }
    if code == "KeyX" {
        return false;
    }
    if input.cut_tool && event.code == "Escape" {
        return false;
    }
    input.cut_tool
}

fn nudge_from(map: Option<&Value>) -> NudgePreferences {
    let Some(Value::Object(map)) = map else {
        return NudgePreferences::default();
    };
    let small = map.get("small").and_then(Value::as_f64).unwrap_or(1.0);
    let large = map.get("large").and_then(Value::as_f64).unwrap_or(10.0);
    NudgePreferences { small, large }
}

/// Port of `nudgeDistance`.
pub fn nudge_distance(script: String) -> Result<f64, String> {
    let map = parse_object(&script)?;
    validate_nudge_distance(&map)?;
    let large = map.get("large").and_then(Value::as_bool).unwrap_or(false);
    let nudge = nudge_from(map.get("nudge"));
    Ok(ui_commands::nudge_distance(large, &nudge))
}

/// Port of `nudgeForKey`.
pub fn nudge_for_key(script: String) -> Result<String, String> {
    let map = parse_object(&script)?;
    validate_nudge_for_key(&map)?;
    let state = map
        .get("state")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let event_map = map
        .get("event")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let document_kind = string_field(&state, "documentKind").unwrap_or("design");
    let view_id = state
        .get("canvasView")
        .and_then(Value::as_object)
        .and_then(|view| view.get("id"))
        .and_then(Value::as_str)
        .unwrap_or("edit");
    let selected_count = state
        .get("selectedIds")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let editing_text = state
        .get("editingTextId")
        .and_then(Value::as_str)
        .is_some_and(|text| !text.is_empty());
    let profile = ui_commands::profile_facts(document_kind, view_id);
    let event = NudgeEvent {
        code: string_field(&event_map, "code").unwrap_or("").to_owned(),
        shift_key: event_map
            .get("shiftKey")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        meta_key: event_map
            .get("metaKey")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        ctrl_key: event_map
            .get("ctrlKey")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        alt_key: event_map
            .get("altKey")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    };
    let nudge = nudge_from(map.get("nudge"));
    let result = ui_commands::nudge_for_key(
        &NudgeState {
            shortcuts_mode: profile.shortcuts,
            selected_count,
            editing_text,
        },
        &event,
        &nudge,
    );
    let value = match result {
        Some((x, y)) => Value::Array(vec![ui_commands::js_number(x), ui_commands::js_number(y)]),
        None => Value::Null,
    };
    to_json(&obj(vec![("value", value)]))
}

/// Port of `toolAfterZoomKey`.
pub fn tool_after_zoom_key(script: String) -> Result<String, String> {
    let map = parse_object(&script)?;
    validate_tool_after_zoom(&map)?;
    let tool_before = string_field(&map, "toolBefore");
    let active_tool = string_field(&map, "activeTool").unwrap_or("");
    let held_ms = map.get("heldMs").and_then(Value::as_f64).unwrap_or(0.0);
    let zoomed = map.get("zoomed").and_then(Value::as_bool).unwrap_or(false);
    let value = ui_commands::tool_after_zoom_key(tool_before, active_tool, held_ms, zoomed);
    to_json(&obj(vec![("value", option_string(value))]))
}

fn number_text(value: f64) -> String {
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

/// Port of `runNodeEditKey`.
pub fn run_node_edit_key(script: String) -> Result<String, String> {
    let map = parse_object(&script)?;
    validate_run_node_edit_key(&map)?;
    let state = map
        .get("state")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let event_map = map
        .get("event")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let document_kind = string_field(&state, "documentKind").unwrap_or("design");
    let nudge = nudge_from(map.get("nudge"));
    let editing_text = state
        .get("editingTextId")
        .and_then(Value::as_str)
        .is_some_and(|text| !text.is_empty());
    let input = NodeEditInput {
        has_node_edit: state.get("nodeEdit").and_then(Value::as_bool) != Some(false),
        editing_text,
        number_field_focused: state
            .get("numberFieldFocused")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        cut_tool: state
            .get("cutTool")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        tool_keys: profile_tool_keys(document_kind),
        nudge: &nudge,
    };
    let event = NodeEditEvent {
        key: string_field(&event_map, "key").unwrap_or("").to_owned(),
        code: string_field(&event_map, "code").unwrap_or("").to_owned(),
        meta_key: event_map
            .get("metaKey")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        ctrl_key: event_map
            .get("ctrlKey")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        alt_key: event_map
            .get("altKey")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        shift_key: event_map
            .get("shiftKey")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        repeat: event_map
            .get("repeat")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    };
    let on_canvas = map.get("onCanvas").and_then(Value::as_bool).unwrap_or(true);
    let known_kind = document_kind == "design" || document_kind == "board";
    if !known_kind && node_edit_reaches_tool_lookup(&input, &event, on_canvas) {
        return Err(
            "TypeError: Cannot read properties of undefined (reading 'toolKeys')".to_owned(),
        );
    }
    let result = ui_commands::run_node_edit_key(&input, &event, on_canvas);
    let calls: Vec<Value> = result
        .calls
        .iter()
        .map(|call| {
            Value::String(match call {
                NodeEditCall::JoinEndpoints => "node:joinEndpoints".to_owned(),
                NodeEditCall::NudgeSelected { dx, dy, first } => format!(
                    "node:nudgeSelected:{}:{}:{}",
                    number_text(*dx),
                    number_text(*dy),
                    first
                ),
                NodeEditCall::SetCutTool(on) => format!("node:setCutTool:{on}"),
            })
        })
        .collect();
    to_json(&obj(vec![
        ("calls", Value::Array(calls)),
        ("value", Value::Bool(result.handled)),
    ]))
}

/// Port of `shortcutSheet`.
pub fn shortcut_sheet(script: String) -> Result<String, String> {
    let map = parse_object(&script)?;
    validate_shortcut_sheet(&map)?;
    let op = string_field(&map, "op").unwrap_or("");
    let value = match op {
        "constants" => obj(vec![
            (
                "keybindings",
                Value::Array(
                    SHORTCUT_SHEET_KEYBINDINGS
                        .iter()
                        .map(|key| Value::String((*key).to_owned()))
                        .collect(),
                ),
            ),
            (
                "shortcut",
                Value::String(SHORTCUT_SHEET_SHORTCUT.to_owned()),
            ),
        ]),
        "menuEntries" => {
            let entries: Vec<ui_commands::SheetMenuEntry> = map
                .get("entries")
                .cloned()
                .map(|value| {
                    serde_json::from_value(value).map_err(|error| format!("Error: {error}"))
                })
                .transpose()?
                .unwrap_or_default();
            serde_json::to_value(ui_commands::menu_shortcut_entries(&entries))
                .map_err(|error| error.to_string())?
        }
        "sections" => {
            let sections: Vec<ui_commands::ShortcutSheetSection> = map
                .get("sections")
                .cloned()
                .map(|value| {
                    serde_json::from_value(value).map_err(|error| format!("Error: {error}"))
                })
                .transpose()?
                .unwrap_or_default();
            serde_json::to_value(ui_commands::shortcut_sheet_sections(&sections))
                .map_err(|error| error.to_string())?
        }
        "keyGroups" => {
            let shortcut = string_field(&map, "shortcut").unwrap_or("");
            let groups: Vec<Value> = ui_commands::shortcut_key_groups(shortcut)
                .into_iter()
                .map(|group| Value::Array(group.into_iter().map(Value::String).collect()))
                .collect();
            Value::Array(groups)
        }
        "filter" => {
            let sections: Vec<ui_commands::ShortcutSheetSection> = map
                .get("sections")
                .cloned()
                .map(|value| {
                    serde_json::from_value(value).map_err(|error| format!("Error: {error}"))
                })
                .transpose()?
                .unwrap_or_default();
            let query = string_field(&map, "query").unwrap_or("");
            serde_json::to_value(ui_commands::filter_shortcut_sheet(&sections, query))
                .map_err(|error| error.to_string())?
        }
        other => return Err(format!("Error: unknown shortcutSheet op: {other}")),
    };
    to_json(&value)
}

// ---------------------------------------------------------------------------------------------
// Menu state and key resolution scripts: the plain state the driver records.
// ---------------------------------------------------------------------------------------------

fn double_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Some(Option::<T>::deserialize(deserializer)?))
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct CanvasViewScript {
    #[serde(default)]
    id: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SelectedNodeScript {
    #[serde(rename = "type")]
    node_type: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct NodeScript {
    layout_mode: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SnappingScript {
    geometry: Option<bool>,
    objects: Option<bool>,
    #[serde(rename = "pixelGrid")]
    pixel_grid: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct PageScript {
    id: String,
    name: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct CenterScript {
    x: f64,
    y: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct NudgeScript {
    small: f64,
    large: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct StatePatch {
    has_writable_source: Option<bool>,
    cloud_binding: Option<bool>,
    can_start_shader_mode: Option<bool>,
    text_link_targets: Option<f64>,
    replaceable_instance_layers: Option<f64>,
    can_auto_arrange_nodes: Option<bool>,
    visible_pane_count: Option<f64>,
    max_visible_panes: Option<f64>,
    profiler_hud_visible: Option<bool>,
    comments_show_on_canvas: Option<bool>,
    layers_panel_open: Option<bool>,
    design_panel_open: Option<bool>,
    theme: Option<String>,
    locale: Option<String>,
    available_locales: Option<Vec<String>>,
    locale_labels: Option<HashMap<String, String>>,
    other_pages: Option<Vec<PageScript>>,
    command_enabled: Option<HashMap<String, bool>>,
    document_kind: Option<String>,
    canvas_view: Option<CanvasViewScript>,
    selected_ids: Option<Vec<String>>,
    selected_nodes: Option<Vec<SelectedNodeScript>>,
    nodes: Option<HashMap<String, NodeScript>>,
    #[serde(default, deserialize_with = "double_option")]
    editing_text_id: Option<Option<String>>,
    number_field_focused: Option<bool>,
    show_rulers: Option<bool>,
    #[serde(default, deserialize_with = "double_option")]
    show_annotations: Option<Option<bool>>,
    #[serde(default, deserialize_with = "double_option")]
    show_pixel_grid: Option<Option<bool>>,
    #[serde(default, deserialize_with = "double_option")]
    show_layout_grids: Option<Option<bool>>,
    show_remote_cursors: Option<bool>,
    show_ui: Option<bool>,
    snapping_preferences: Option<SnappingScript>,
    autosave_enabled: Option<bool>,
    active_tool: Option<String>,
    zoom: Option<f64>,
    pan_x: Option<f64>,
    pan_y: Option<f64>,
    // setup-only fields (resolveKey)
    input_focused: Option<bool>,
    shows_document: Option<bool>,
    viewport_center: Option<CenterScript>,
    nudge: Option<NudgeScript>,
    focus: Option<String>,
    overlay: Option<String>,
    origin: Option<String>,
}

#[derive(Clone, Debug)]
struct UiState {
    has_writable_source: bool,
    cloud_binding: bool,
    can_start_shader_mode: bool,
    text_link_targets: f64,
    replaceable_instance_layers: f64,
    can_auto_arrange_nodes: bool,
    visible_pane_count: f64,
    max_visible_panes: f64,
    profiler_hud_visible: bool,
    comments_show_on_canvas: bool,
    layers_panel_open: bool,
    design_panel_open: bool,
    theme: String,
    locale: String,
    available_locales: Vec<String>,
    locale_labels: HashMap<String, String>,
    other_pages: Vec<PageScript>,
    command_enabled: HashMap<String, bool>,
    document_kind: String,
    canvas_view_id: String,
    selected_ids: Vec<String>,
    selected_nodes: Vec<SelectedNodeScript>,
    nodes: HashMap<String, NodeScript>,
    editing_text_id: Option<String>,
    number_field_focused: bool,
    show_rulers: bool,
    show_annotations: Option<bool>,
    show_pixel_grid: Option<bool>,
    show_layout_grids: Option<bool>,
    show_remote_cursors: bool,
    snapping_geometry: bool,
    snapping_objects: bool,
    snapping_pixel_grid: bool,
    autosave_enabled: bool,
    active_tool: String,
    zoom: f64,
    pan_x: f64,
    pan_y: f64,
    shows_document: bool,
    viewport_center: (f64, f64),
    nudge: NudgePreferences,
}

impl Default for UiState {
    fn default() -> Self {
        let mut locale_labels = HashMap::new();
        locale_labels.insert("en".to_owned(), "English".to_owned());
        Self {
            has_writable_source: false,
            cloud_binding: false,
            can_start_shader_mode: false,
            text_link_targets: 0.0,
            replaceable_instance_layers: 0.0,
            can_auto_arrange_nodes: false,
            visible_pane_count: 1.0,
            max_visible_panes: 2.0,
            profiler_hud_visible: false,
            comments_show_on_canvas: false,
            layers_panel_open: false,
            design_panel_open: false,
            theme: "light".to_owned(),
            locale: "en".to_owned(),
            available_locales: vec!["en".to_owned()],
            locale_labels,
            other_pages: Vec::new(),
            command_enabled: HashMap::new(),
            document_kind: "design".to_owned(),
            canvas_view_id: "edit".to_owned(),
            selected_ids: Vec::new(),
            selected_nodes: Vec::new(),
            nodes: HashMap::new(),
            editing_text_id: None,
            number_field_focused: false,
            show_rulers: false,
            show_annotations: None,
            show_pixel_grid: None,
            show_layout_grids: None,
            show_remote_cursors: false,
            snapping_geometry: true,
            snapping_objects: true,
            snapping_pixel_grid: true,
            autosave_enabled: false,
            active_tool: "SELECT".to_owned(),
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            shows_document: true,
            viewport_center: (0.0, 0.0),
            nudge: NudgePreferences::default(),
        }
    }
}

fn apply_patch(ui: &mut UiState, patch: &StatePatch) {
    if let Some(value) = patch.has_writable_source {
        ui.has_writable_source = value;
    }
    if let Some(value) = patch.cloud_binding {
        ui.cloud_binding = value;
    }
    if let Some(value) = patch.can_start_shader_mode {
        ui.can_start_shader_mode = value;
    }
    if let Some(value) = patch.text_link_targets {
        ui.text_link_targets = value;
    }
    if let Some(value) = patch.replaceable_instance_layers {
        ui.replaceable_instance_layers = value;
    }
    if let Some(value) = patch.can_auto_arrange_nodes {
        ui.can_auto_arrange_nodes = value;
    }
    if let Some(value) = patch.visible_pane_count {
        ui.visible_pane_count = value;
    }
    if let Some(value) = patch.max_visible_panes {
        ui.max_visible_panes = value;
    }
    if let Some(value) = patch.profiler_hud_visible {
        ui.profiler_hud_visible = value;
    }
    if let Some(value) = patch.comments_show_on_canvas {
        ui.comments_show_on_canvas = value;
    }
    if let Some(value) = patch.layers_panel_open {
        ui.layers_panel_open = value;
    }
    if let Some(value) = patch.design_panel_open {
        ui.design_panel_open = value;
    }
    if let Some(value) = &patch.theme {
        ui.theme = value.clone();
    }
    if let Some(value) = &patch.locale {
        ui.locale = value.clone();
    }
    if let Some(value) = &patch.available_locales {
        ui.available_locales = value.clone();
    }
    if let Some(value) = &patch.locale_labels {
        ui.locale_labels = value.clone();
    }
    if let Some(value) = &patch.other_pages {
        ui.other_pages = value.clone();
    }
    if let Some(value) = &patch.command_enabled {
        ui.command_enabled = value.clone();
    }
    if let Some(value) = &patch.document_kind {
        ui.document_kind = value.clone();
    }
    if let Some(value) = &patch.canvas_view {
        ui.canvas_view_id = value.id.clone();
    }
    if let Some(value) = &patch.selected_ids {
        ui.selected_ids = value.clone();
    }
    if let Some(value) = &patch.selected_nodes {
        ui.selected_nodes = value.clone();
    }
    if let Some(value) = &patch.nodes {
        ui.nodes = value.clone();
    }
    if let Some(value) = &patch.editing_text_id {
        ui.editing_text_id = value.clone();
    }
    if let Some(value) = patch.number_field_focused {
        ui.number_field_focused = value;
    }
    if let Some(value) = patch.show_rulers {
        ui.show_rulers = value;
    }
    if let Some(value) = patch.show_annotations {
        ui.show_annotations = value;
    }
    if let Some(value) = patch.show_pixel_grid {
        ui.show_pixel_grid = value;
    }
    if let Some(value) = patch.show_layout_grids {
        ui.show_layout_grids = value;
    }
    if let Some(value) = patch.show_remote_cursors {
        ui.show_remote_cursors = value;
    }
    if let Some(value) = &patch.snapping_preferences {
        if let Some(value) = value.geometry {
            ui.snapping_geometry = value;
        }
        if let Some(value) = value.objects {
            ui.snapping_objects = value;
        }
        if let Some(value) = value.pixel_grid {
            ui.snapping_pixel_grid = value;
        }
    }
    if let Some(value) = patch.autosave_enabled {
        ui.autosave_enabled = value;
    }
    if let Some(value) = &patch.active_tool {
        ui.active_tool = value.clone();
    }
    if let Some(value) = patch.zoom {
        ui.zoom = value;
    }
    if let Some(value) = patch.pan_x {
        ui.pan_x = value;
    }
    if let Some(value) = patch.pan_y {
        ui.pan_y = value;
    }
    if let Some(value) = patch.shows_document {
        ui.shows_document = value;
    }
    if let Some(value) = &patch.viewport_center {
        ui.viewport_center = (value.x, value.y);
    }
    if let Some(value) = &patch.nudge {
        ui.nudge = NudgePreferences {
            small: value.small,
            large: value.large,
        };
    }
}

impl UiState {
    fn menu_input(&self) -> MenuInputState {
        let selected_has_auto_layout =
            self.selected_ids.iter().any(|id| match self.nodes.get(id) {
                None => true,
                Some(node) => node.layout_mode.as_deref() != Some("NONE"),
            });
        let text_selected_count = self
            .selected_nodes
            .iter()
            .filter(|node| node.node_type == "TEXT")
            .count();
        // The shared state carries pane counts as usize; the driver accepts any integral JS number
        // (up to f64::MAX), and the only rule that reads the pair compares them, so encode that
        // comparison exactly and saturate the zero tests.
        let (visible_pane_count, max_visible_panes) =
            if self.visible_pane_count >= self.max_visible_panes {
                (usize::MAX, usize::MAX)
            } else {
                (0, usize::MAX)
            };
        let nonzero = |value: f64| if value == 0.0 { 0 } else { 1 };
        MenuInputState {
            has_writable_source: self.has_writable_source,
            has_storage_binding: self.cloud_binding,
            is_cloud_binding: self.cloud_binding,
            selected_count: self.selected_ids.len(),
            selected_has_auto_layout,
            text_selected_count,
            visible_pane_count,
            max_visible_panes,
            can_start_shader_mode: self.can_start_shader_mode,
            text_link_targets: nonzero(self.text_link_targets),
            replaceable_instance_layers: nonzero(self.replaceable_instance_layers),
            can_auto_arrange_nodes: self.can_auto_arrange_nodes,
            autosave_enabled: self.autosave_enabled,
            profiler_hud_visible: self.profiler_hud_visible,
            show_rulers: self.show_rulers,
            show_annotations: self.show_annotations,
            show_pixel_grid: self.show_pixel_grid,
            show_layout_grids: self.show_layout_grids,
            show_remote_cursors: self.show_remote_cursors,
            comments_show_on_canvas: self.comments_show_on_canvas,
            layers_panel_open: self.layers_panel_open,
            design_panel_open: self.design_panel_open,
            snapping_geometry: self.snapping_geometry,
            snapping_objects: self.snapping_objects,
            snapping_pixel_grid: self.snapping_pixel_grid,
            theme: self.theme.clone(),
        }
    }
}

struct MockLabels;

impl MenuLabels for MockLabels {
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

/// Port of `menuState`.
pub fn menu_state(script: String) -> Result<String, String> {
    let map = parse_object(&script)?;
    validate_menu_state(&map)?;
    let op = string_field(&map, "op").unwrap_or("");
    let mut ui = UiState::default();
    if let Some(Value::Object(state_map)) = map.get("state") {
        let patch: StatePatch = serde_json::from_value(Value::Object(state_map.clone()))
            .map_err(|error| invalid_script(&error.to_string()))?;
        apply_patch(&mut ui, &patch);
    }
    let user_agent = string_field(&map, "userAgent").unwrap_or(MAC_UA);
    let input = ui.menu_input();
    match op {
        "topMenus" => {
            let other_pages: Vec<PageRef> = ui
                .other_pages
                .iter()
                .map(|page| PageRef {
                    id: page.id.clone(),
                    name: page.name.clone(),
                })
                .collect();
            let language_entries: Vec<MenuEntryView> = ui
                .available_locales
                .iter()
                .map(|code| MenuEntryView {
                    checked: Some(&ui.locale == code),
                    disabled: None,
                    label: ui.locale_labels.get(code).cloned().unwrap_or_default(),
                    menu_id: None,
                    shortcut: None,
                    sub: None,
                    separator: None,
                })
                .collect();
            let build = MenuBuild {
                state: &input,
                user_agent,
                command_enabled: &ui.command_enabled,
                other_pages: &other_pages,
                language_entries: &language_entries,
                labels: &MockLabels,
            };
            let groups = ui_commands::build_top_menus(&build)?;
            let value = serde_json::to_value(groups).map_err(|error| error.to_string())?;
            to_json(&value)
        }
        "featureAvailable" => {
            let local_file = ui_commands::menu_feature_available(Some("local-file"), &input)?;
            let cloud_document =
                ui_commands::menu_feature_available(Some("cloud-document"), &input)?;
            let none = ui_commands::menu_feature_available(None, &input)?;
            let value = obj(vec![
                ("cloudDocument", Value::Bool(cloud_document)),
                ("localFile", Value::Bool(local_file)),
                ("none", Value::Bool(none)),
            ]);
            to_json(&value)
        }
        other => Err(format!("Error: unknown menuState op: {other}")),
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct ResolveEvent {
    #[serde(rename = "type")]
    event_type: Option<String>,
    key: Option<String>,
    code: Option<String>,
    meta: Option<bool>,
    ctrl: Option<bool>,
    alt: Option<bool>,
    shift: Option<bool>,
    repeat: Option<bool>,
    button: Option<f64>,
    setup: StatePatch,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct ResolveScript {
    platform: Option<String>,
    events: Vec<ResolveEvent>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OverlayKind {
    None,
    Dialog,
    Menu,
    Listbox,
    Picker,
    Dismissable,
    ClosedDialog,
    HiddenDialog,
    PickerDismissable,
    PickerInsideDismissable,
}

impl OverlayKind {
    fn parse(name: &str) -> Self {
        match name {
            "dialog" => Self::Dialog,
            "menu" => Self::Menu,
            "listbox" => Self::Listbox,
            "picker" => Self::Picker,
            "dismissable" => Self::Dismissable,
            "closed-dialog" => Self::ClosedDialog,
            "hidden-dialog" => Self::HiddenDialog,
            "picker-dismissable" => Self::PickerDismissable,
            "picker-inside-dismissable" => Self::PickerInsideDismissable,
            _ => Self::None,
        }
    }

    /// (matches the overlay selector, is closing, is or is inside a picker).
    fn overlay_props(self) -> (bool, bool, bool) {
        match self {
            Self::None | Self::Dismissable | Self::PickerInsideDismissable => (false, false, false),
            Self::Dialog | Self::Menu | Self::Listbox => (true, false, false),
            Self::Picker => (true, false, true),
            Self::ClosedDialog => (true, true, false),
            Self::HiddenDialog => (true, false, false),
            Self::PickerDismissable => (true, false, true),
        }
    }

    /// Open dismissable layers: (is closing, is or is inside a picker).
    fn dismissable_layer(self) -> Option<(bool, bool)> {
        match self {
            Self::Dismissable => Some((false, false)),
            Self::PickerDismissable => Some((false, true)),
            Self::PickerInsideDismissable => Some((false, false)),
            _ => None,
        }
    }

    fn is_hidden(self) -> bool {
        self == Self::HiddenDialog
    }

    fn has_open_overlay(self, allow_pickers: bool) -> bool {
        let (matches, closing, picker) = self.overlay_props();
        matches && !closing && !(allow_pickers && picker) && !self.is_hidden()
    }

    fn has_open_dismissable_layer(self, allow_pickers: bool) -> bool {
        self.dismissable_layer()
            .is_some_and(|(closing, picker)| !closing && !(allow_pickers && picker))
    }

    fn originated_in_overlay(self, origin_overlay: bool, allow_pickers: bool) -> bool {
        if !origin_overlay {
            return false;
        }
        let (matches, closing, picker) = self.overlay_props();
        matches && !closing && !(allow_pickers && picker)
    }

    fn holds_keys(self, origin_overlay: bool, history: bool) -> bool {
        self.has_open_overlay(history)
            || self.has_open_dismissable_layer(history)
            || self.originated_in_overlay(origin_overlay, history)
    }
}

/// Port of `resolveKey`: one simulated keyboard/mouse sequence over the shortcut registry.
pub fn resolve_key(script: String) -> Result<String, String> {
    let script_value = parse_script(&script)?;
    let script_map = match &script_value {
        Value::Object(map) => map,
        _ => return Err("Error: script must be a JSON object".to_owned()),
    };
    validate_resolve_key(script_map)?;
    let parsed: ResolveScript =
        serde_json::from_value(script_value).map_err(|error| invalid_script(&error.to_string()))?;
    let platform = if parsed.platform.as_deref() == Some("other") {
        KeyPlatform::Other
    } else {
        KeyPlatform::Mac
    };
    let mut ui = UiState::default();
    let mut space = SpaceHandTool::new();
    let mut spring = ZoomKeySpring::new();
    let mut pointer_pressed_button = false;
    let mut results: Vec<Value> = Vec::new();

    for event in parsed.events {
        let mut effects: Vec<String> = Vec::new();
        let mut sheet_opened = false;
        apply_patch(&mut ui, &event.setup);
        let focus = event.setup.focus.as_deref().unwrap_or("body");
        let overlay_name = event.setup.overlay.as_deref().unwrap_or("none");
        let origin_overlay = event.setup.origin.as_deref() == Some("overlay");
        let event_type = event.event_type.as_deref().unwrap_or("keydown");
        let key = event.key.as_deref().unwrap_or("").to_owned();
        let code = event.code.as_deref().unwrap_or("").to_owned();
        let meta = event.meta.unwrap_or(false);
        let ctrl = event.ctrl.unwrap_or(false);
        let alt = event.alt.unwrap_or(false);
        let shift = event.shift.unwrap_or(false);
        let repeat = event.repeat.unwrap_or(false);
        let button = event.button.unwrap_or(0.0);
        let focus_is_text = matches!(
            focus,
            "input" | "textarea" | "contenteditable" | "canvas-text-input"
        );
        let input_focused = event.setup.input_focused.unwrap_or(focus_is_text);
        let plain_text_field_focused = matches!(focus, "input" | "textarea" | "contenteditable");
        let canvas_text_input_focused = focus == "canvas-text-input";
        let editing_text = ui
            .editing_text_id
            .as_deref()
            .is_some_and(|text| !text.is_empty());
        let overlay = OverlayKind::parse(overlay_name);
        let is_editing_event = !origin_overlay && focus_is_text;
        let is_button_activation = event_type == "keydown"
            && !origin_overlay
            && focus == "button"
            && !(meta || ctrl || alt || shift)
            && (code == "Enter" || code == "Space");
        let canvas_focus = focus == "canvas" && !origin_overlay;
        let key_event = KeyEvent {
            key: key.clone(),
            code: code.clone(),
            meta_key: meta,
            ctrl_key: ctrl,
            alt_key: alt,
            shift_key: shift,
            repeat,
        };
        let mut prevented = false;

        if event_type == "keydown" {
            let focused_button = focus == "button";
            let pointer_focused = focused_button && pointer_pressed_button;
            if let Some(outcome) = space.key_down(
                &key_event,
                input_focused,
                editing_text,
                &ui.active_tool,
                focused_button,
                pointer_focused,
                is_button_activation,
            ) {
                prevented = prevented || outcome.prevent_default;
                if let Some(tool) = outcome.set_tool {
                    effects.push(format!("store:setTool:{tool}"));
                    ui.active_tool = tool;
                }
            }
            if ui_commands::shortcut_code(&key, &code) == "KeyZ"
                && !repeat
                && !(meta || ctrl || alt || shift)
                && !is_editing_event
                && !input_focused
                && !editing_text
            {
                spring.press(&ui.active_tool, ui.pan_x, ui.pan_y, ui.zoom, 0.0);
            }
            let profile = ui_commands::profile_facts(&ui.document_kind, &ui.canvas_view_id);
            let state = ShortcutState {
                is_button_activation,
                overlay_holds_keys: overlay.holds_keys(origin_overlay, false),
                overlay_holds_keys_history: overlay.holds_keys(origin_overlay, true),
                plain_text_field_focused,
                canvas_text_input_focused,
                editing_text,
                number_field_focused: ui.number_field_focused,
                shortcuts_mode: profile.shortcuts,
                tool_keys: profile_tool_keys(&ui.document_kind)
                    .iter()
                    .map(|(key, tool)| ((*key).to_owned(), (*tool).to_owned()))
                    .collect(),
                canvas_focus,
            };
            let resolution = ui_commands::resolve_shortcuts(&key_event, platform, &state);
            prevented = prevented || resolution.prevented;
            for fired in resolution.fired {
                match fired {
                    FiredShortcut::Tool { tool, .. } => {
                        space.reset_tool_before_space();
                        effects.push(format!("store:setTool:{tool}"));
                        ui.active_tool = tool;
                    }
                    FiredShortcut::Shortcut { def, .. } => {
                        apply_action(
                            def.action,
                            &mut ui,
                            canvas_focus,
                            &mut effects,
                            &mut sheet_opened,
                        );
                    }
                }
            }
        } else if event_type == "keyup" {
            if let Some(tool) = space.key_up(&key_event) {
                effects.push(format!("store:setTool:{tool}"));
                ui.active_tool = tool;
            }
            if ui_commands::shortcut_code(&key, &code) == "KeyZ"
                && let Some(tool) =
                    spring.release(&ui.active_tool, ui.pan_x, ui.pan_y, ui.zoom, 0.0)
            {
                effects.push(format!("store:setTool:{tool}"));
                ui.active_tool = tool;
            }
        } else if event_type == "pointerdown" {
            pointer_pressed_button = focus == "button" && !origin_overlay;
            if button == 0.0 {
                spring.pointer_down();
            }
        } else if (event_type == "pointerup" || event_type == "pointercancel")
            && (button == 0.0 || event_type == "pointercancel")
            && let Some(tool) = spring.pointer_up(&ui.active_tool)
        {
            effects.push(format!("store:setTool:{tool}"));
            ui.active_tool = tool;
        } else if event_type == "focusin" && focus != "button" {
            pointer_pressed_button = false;
        }
        if sheet_opened {
            effects.push("sheet:openShortcutSheet".to_owned());
        }
        results.push(obj(vec![
            (
                "effects",
                Value::Array(effects.into_iter().map(Value::String).collect()),
            ),
            ("prevented", Value::Bool(prevented)),
        ]));
    }
    to_json(&obj(vec![("results", Value::Array(results))]))
}

fn push_stub(effects: &mut Vec<String>, name: &str) {
    effects.push(format!("stub:{name}"));
}

fn apply_action(
    action: ShortcutAction,
    ui: &mut UiState,
    canvas_focus: bool,
    effects: &mut Vec<String>,
    sheet_opened: &mut bool,
) {
    match action {
        ShortcutAction::Command(id) => effects.push(format!("command:{id}")),
        ShortcutAction::Action(name) => effects.push(format!("action:{name}")),
        ShortcutAction::SmartDelete(alt) => {
            effects.push(format!("action:smartDelete:{alt}"));
        }
        ShortcutAction::OpacityDigit(digit) => {
            effects.push(format!("action:opacityDigit:{digit}"));
        }
        ShortcutAction::Align { axis, edge } => {
            effects.push(format!(
                "store:alignNodes:{}:{axis}:{edge}",
                ui.selected_ids.join(",")
            ));
        }
        ShortcutAction::OpenFileDialog => effects.push("option:openFileDialog".to_owned()),
        ShortcutAction::CloseActiveTab => effects.push("option:closeActiveTab".to_owned()),
        ShortcutAction::CreateTab => effects.push("option:createTab".to_owned()),
        ShortcutAction::OpenNewFileTab => effects.push("option:openNewFileTab".to_owned()),
        ShortcutAction::SwitchAdjacentTab(step) => {
            effects.push(format!("option:switchAdjacentTab:{step}"));
        }
        ShortcutAction::ExportSelectionPng => {
            effects.push("action:exportSelectionPNG".to_owned());
        }
        ShortcutAction::CopyProperties => push_stub(effects, "copySelectionProperties"),
        ShortcutAction::PasteProperties => push_stub(effects, "pasteClipboardProperties"),
        ShortcutAction::PasteToReplace => push_stub(effects, "pasteClipboardToReplace"),
        ShortcutAction::PasteToReplaceInInstance => {
            push_stub(effects, "pasteClipboardToReplaceInInstance");
        }
        ShortcutAction::CopyAsPng => push_stub(effects, "copySelectionAsPNG"),
        ShortcutAction::RemoveAutoLayout => push_stub(effects, "removeSelectionAutoLayout"),
        ShortcutAction::FindLayers => {
            if ui.shows_document {
                push_stub(effects, "openFindLayers");
            }
        }
        ShortcutAction::OpenSettings => push_stub(effects, "openSettingsDialog"),
        ShortcutAction::ToggleRulers => {
            ui.show_rulers = !ui.show_rulers;
            effects.push("store:requestRepaint".to_owned());
        }
        ShortcutAction::ToggleLayoutGrids => push_stub(effects, "toggleLayoutGrids"),
        ShortcutAction::TogglePixelGrid => push_stub(effects, "togglePixelGrid"),
        ShortcutAction::TogglePixelGridSnap => {
            let value = !ui.snapping_pixel_grid;
            ui.snapping_pixel_grid = value;
            effects.push(format!("stub:setSnappingPreference:pixelGrid:{value}"));
        }
        ShortcutAction::ToggleMultiplayerCursors => push_stub(effects, "toggleRemoteCursors"),
        ShortcutAction::ToggleComments => push_stub(effects, "comments.toggleOnCanvas"),
        ShortcutAction::ToggleUi => effects.push("action:toggleUI".to_owned()),
        ShortcutAction::ToggleAi => effects.push("action:toggleAI".to_owned()),
        ShortcutAction::TogglePreview => effects.push("action:togglePlay".to_owned()),
        ShortcutAction::ToggleAutoLayout => effects.push("action:toggleAutoLayout".to_owned()),
        ShortcutAction::Present => push_stub(effects, "togglePresentation"),
        ShortcutAction::ZoomIn => {
            push_stub(effects, "animateViewport");
            effects.push(format!(
                "store:applyZoom:-100:{}:{}",
                number_text(ui.viewport_center.0),
                number_text(ui.viewport_center.1)
            ));
        }
        ShortcutAction::ZoomOut => {
            push_stub(effects, "animateViewport");
            effects.push(format!(
                "store:applyZoom:100:{}:{}",
                number_text(ui.viewport_center.0),
                number_text(ui.viewport_center.1)
            ));
        }
        ShortcutAction::Save => {
            if ui.shows_document {
                effects.push("store:saveFigFile".to_owned());
            }
        }
        ShortcutAction::SaveAs => {
            if ui.shows_document {
                effects.push("store:saveFigFileAs".to_owned());
            }
        }
        ShortcutAction::SaveVersion => {
            if ui.cloud_binding {
                push_stub(effects, "openVersionDialog");
            }
        }
        ShortcutAction::RenameSelection => push_stub(effects, "requestRenameSelection"),
        ShortcutAction::PlaceImage => push_stub(effects, "openPlaceImageDialog"),
        ShortcutAction::OpenShortcutSheet => *sheet_opened = true,
        ShortcutAction::SelectNextSibling => {
            if canvas_focus {
                effects.push("command:selection.selectNextSibling".to_owned());
            }
        }
        ShortcutAction::SelectPreviousSibling => {
            if canvas_focus {
                effects.push("command:selection.selectPreviousSibling".to_owned());
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Input-shape validation: mirrors `rust/parity/ui-commands/validate.ts`; a wrong shape is a
// TypeError on both sides.
// ---------------------------------------------------------------------------------------------

fn invalid_script(message: &str) -> String {
    format!("TypeError: invalid script: {message}")
}

fn is_record(value: &Value) -> bool {
    matches!(value, Value::Object(_))
}

fn require_str(map: &Map<String, Value>, key: &str) -> Result<(), String> {
    if matches!(map.get(key), Some(Value::String(_))) {
        Ok(())
    } else {
        Err(invalid_script(&format!("{key} must be a string")))
    }
}

fn optional_str(map: &Map<String, Value>, key: &str) -> Result<(), String> {
    match map.get(key) {
        None => Ok(()),
        Some(Value::String(_)) => Ok(()),
        Some(_) => Err(invalid_script(&format!("{key} must be a string"))),
    }
}

fn optional_nullable_str(map: &Map<String, Value>, key: &str) -> Result<(), String> {
    match map.get(key) {
        None | Some(Value::Null) | Some(Value::String(_)) => Ok(()),
        Some(_) => Err(invalid_script(&format!("{key} must be a string or null"))),
    }
}

fn require_nullable_str(map: &Map<String, Value>, key: &str) -> Result<(), String> {
    match map.get(key) {
        Some(Value::Null) | Some(Value::String(_)) => Ok(()),
        _ => Err(invalid_script(&format!("{key} must be a string or null"))),
    }
}

fn optional_bool(map: &Map<String, Value>, key: &str) -> Result<(), String> {
    match map.get(key) {
        None | Some(Value::Bool(_)) => Ok(()),
        Some(_) => Err(invalid_script(&format!("{key} must be a boolean"))),
    }
}

fn optional_nullable_bool(map: &Map<String, Value>, key: &str) -> Result<(), String> {
    match map.get(key) {
        None | Some(Value::Null) | Some(Value::Bool(_)) => Ok(()),
        Some(_) => Err(invalid_script(&format!("{key} must be a boolean or null"))),
    }
}

fn optional_number(map: &Map<String, Value>, key: &str) -> Result<(), String> {
    match map.get(key) {
        None | Some(Value::Number(_)) => Ok(()),
        Some(_) => Err(invalid_script(&format!("{key} must be a number"))),
    }
}

fn optional_count(map: &Map<String, Value>, key: &str) -> Result<(), String> {
    match map.get(key) {
        None => Ok(()),
        Some(Value::Number(number)) => {
            let ok = number
                .as_f64()
                .is_some_and(|value| value.is_finite() && value.fract() == 0.0 && value >= 0.0);
            if ok {
                Ok(())
            } else {
                Err(invalid_script(&format!(
                    "{key} must be a non-negative integer"
                )))
            }
        }
        Some(_) => Err(invalid_script(&format!(
            "{key} must be a non-negative integer"
        ))),
    }
}

fn require_number_obj(map: &Map<String, Value>, key: &str, fields: &[&str]) -> Result<(), String> {
    let Some(value) = map.get(key) else {
        return Ok(());
    };
    let Some(obj) = value.as_object() else {
        return Err(invalid_script(&format!("{key} must be an object")));
    };
    for field in fields {
        if !matches!(obj.get(*field), Some(Value::Number(_))) {
            return Err(invalid_script(&format!("{key}.{field} must be a number")));
        }
    }
    Ok(())
}

fn string_array(value: &Value, name: &str) -> Result<(), String> {
    match value {
        Value::Array(items) if items.iter().all(|item| matches!(item, Value::String(_))) => Ok(()),
        _ => Err(invalid_script(&format!("{name} must be a string array"))),
    }
}

fn validate_canvas_view(map: &Map<String, Value>) -> Result<(), String> {
    let Some(Value::Object(view)) = map.get("canvasView") else {
        return Err(invalid_script("canvasView must be an object"));
    };
    require_str(view, "id")?;
    optional_number(view, "revision")
}

fn validate_state_patch(map: &Map<String, Value>) -> Result<(), String> {
    for key in [
        "hasWritableSource",
        "cloudBinding",
        "canStartShaderMode",
        "canAutoArrangeNodes",
        "profilerHudVisible",
        "commentsShowOnCanvas",
        "layersPanelOpen",
        "designPanelOpen",
        "showRulers",
        "showRemoteCursors",
        "autosaveEnabled",
        "showUI",
        "numberFieldFocused",
        "inputFocused",
        "showsDocument",
    ] {
        optional_bool(map, key)?;
    }
    for key in [
        "textLinkTargets",
        "replaceableInstanceLayers",
        "visiblePaneCount",
        "maxVisiblePanes",
    ] {
        optional_count(map, key)?;
    }
    for key in ["theme", "locale", "documentKind", "activeTool"] {
        optional_str(map, key)?;
    }
    for key in ["focus", "overlay", "origin"] {
        optional_str(map, key)?;
    }
    optional_nullable_str(map, "editingTextId")?;
    for key in ["showAnnotations", "showPixelGrid", "showLayoutGrids"] {
        optional_nullable_bool(map, key)?;
    }
    if map.contains_key("canvasView") {
        validate_canvas_view(map)?;
    }
    if let Some(value) = map.get("hostRestrictions")
        && !is_record(value)
    {
        return Err(invalid_script("hostRestrictions must be an object"));
    }
    if let Some(value) = map.get("selectedIds") {
        string_array(value, "selectedIds")?;
    }
    if let Some(value) = map.get("availableLocales") {
        string_array(value, "availableLocales")?;
    }
    if let Some(value) = map.get("selectedNodes") {
        let Value::Array(nodes) = value else {
            return Err(invalid_script("selectedNodes must be an array"));
        };
        for node in nodes {
            let Some(obj) = node.as_object() else {
                return Err(invalid_script("selectedNodes entries must be objects"));
            };
            require_str(obj, "type")?;
        }
    }
    if let Some(value) = map.get("nodes") {
        let Some(nodes) = value.as_object() else {
            return Err(invalid_script("nodes must be an object"));
        };
        for node in nodes.values() {
            let Some(obj) = node.as_object() else {
                return Err(invalid_script("nodes entries must be objects"));
            };
            optional_str(obj, "layoutMode")?;
        }
    }
    if let Some(value) = map.get("otherPages") {
        let Value::Array(pages) = value else {
            return Err(invalid_script("otherPages must be an array"));
        };
        for page in pages {
            let Some(obj) = page.as_object() else {
                return Err(invalid_script("otherPages entries must be objects"));
            };
            require_str(obj, "id")?;
            require_str(obj, "name")?;
        }
    }
    if let Some(value) = map.get("localeLabels") {
        let Some(labels) = value.as_object() else {
            return Err(invalid_script("localeLabels must be an object"));
        };
        for label in labels.values() {
            if !matches!(label, Value::String(_)) {
                return Err(invalid_script("localeLabels values must be strings"));
            }
        }
    }
    if let Some(value) = map.get("commandEnabled") {
        let Some(enabled) = value.as_object() else {
            return Err(invalid_script("commandEnabled must be an object"));
        };
        for flag in enabled.values() {
            if !matches!(flag, Value::Bool(_)) {
                return Err(invalid_script("commandEnabled values must be booleans"));
            }
        }
    }
    if let Some(value) = map.get("snappingPreferences") {
        let Some(snapping) = value.as_object() else {
            return Err(invalid_script("snappingPreferences must be an object"));
        };
        for field in ["geometry", "objects", "pixelGrid"] {
            if !matches!(snapping.get(field), Some(Value::Bool(_))) {
                return Err(invalid_script(&format!(
                    "snappingPreferences.{field} must be a boolean"
                )));
            }
        }
    }
    require_number_obj(map, "viewportCenter", &["x", "y"])?;
    require_number_obj(map, "nudge", &["small", "large"])?;
    optional_number(map, "zoom")?;
    optional_number(map, "panX")?;
    optional_number(map, "panY")?;
    Ok(())
}

fn validate_entries(entries: &Value) -> Result<(), String> {
    let Value::Array(entries) = entries else {
        return Err(invalid_script("entries must be an array"));
    };
    for entry in entries {
        let Some(obj) = entry.as_object() else {
            return Err(invalid_script("entry must be an object"));
        };
        optional_str(obj, "type")?;
        for key in ["id", "label", "shortcut", "command"] {
            optional_str(obj, key)?;
        }
        if let Some(sub) = obj.get("sub") {
            validate_entries(sub)?;
        }
    }
    Ok(())
}

fn validate_app_menu_shortcuts(map: &Map<String, Value>) -> Result<(), String> {
    let Some(groups) = map.get("groups") else {
        return Ok(());
    };
    let Value::Array(groups) = groups else {
        return Err(invalid_script("groups must be an array"));
    };
    for group in groups {
        let Some(obj) = group.as_object() else {
            return Err(invalid_script("group must be an object"));
        };
        require_str(obj, "label")?;
        match obj.get("items") {
            Some(items) => validate_entries(items)?,
            None => return Err(invalid_script("group.items must be an array")),
        }
    }
    Ok(())
}

fn validate_app_menu_shortcut(map: &Map<String, Value>) -> Result<(), String> {
    require_str(map, "id")
}

fn validate_platform_shortcut(map: &Map<String, Value>) -> Result<(), String> {
    optional_str(map, "id")?;
    optional_str(map, "userAgent")?;
    if let Some(entry) = map.get("entry") {
        let Some(obj) = entry.as_object() else {
            return Err(invalid_script("entry must be an object"));
        };
        optional_str(obj, "shortcut")?;
        optional_str(obj, "shortcutMac")?;
    }
    Ok(())
}

fn validate_shortcut_null(map: &Map<String, Value>) -> Result<(), String> {
    require_nullable_str(map, "shortcut")
}

fn validate_format_shortcut(map: &Map<String, Value>) -> Result<(), String> {
    require_nullable_str(map, "shortcut")?;
    if let Some(platform) = map.get("platform")
        && !platform.is_null()
    {
        let Some(name) = platform.as_str() else {
            return Err(invalid_script("platform must be a string"));
        };
        if !["mac", "windows", "linux"].contains(&name) {
            return Err(invalid_script("unknown platform"));
        }
    }
    optional_str(map, "userAgent")
}

fn validate_id_script(map: &Map<String, Value>) -> Result<(), String> {
    require_str(map, "id")?;
    optional_str(map, "userAgent")
}

fn validate_reserved_script(map: &Map<String, Value>) -> Result<(), String> {
    require_str(map, "key")?;
    require_str(map, "code")?;
    for key in ["metaKey", "ctrlKey", "altKey", "shiftKey"] {
        optional_bool(map, key)?;
    }
    Ok(())
}

fn validate_nudge_distance(map: &Map<String, Value>) -> Result<(), String> {
    optional_bool(map, "large")?;
    require_number_obj(map, "nudge", &["small", "large"])
}

fn validate_nudge_for_key(map: &Map<String, Value>) -> Result<(), String> {
    let Some(Value::Object(state)) = map.get("state") else {
        return Err(invalid_script("state must be an object"));
    };
    require_str(state, "documentKind")?;
    validate_canvas_view(state)?;
    if !matches!(state.get("hostRestrictions"), Some(Value::Object(_))) {
        return Err(invalid_script("hostRestrictions must be an object"));
    }
    if let Some(value) = state.get("selectedIds") {
        string_array(value, "selectedIds")?;
    }
    optional_nullable_str(state, "editingTextId")?;
    let Some(Value::Object(event)) = map.get("event") else {
        return Err(invalid_script("event must be an object"));
    };
    require_str(event, "code")?;
    for key in ["shiftKey", "metaKey", "ctrlKey", "altKey"] {
        optional_bool(event, key)?;
    }
    require_number_obj(map, "nudge", &["small", "large"])
}

fn validate_tool_after_zoom(map: &Map<String, Value>) -> Result<(), String> {
    require_nullable_str(map, "toolBefore")?;
    require_str(map, "activeTool")?;
    if !matches!(map.get("heldMs"), Some(Value::Number(_))) {
        return Err(invalid_script("heldMs must be a number"));
    }
    if !matches!(map.get("zoomed"), Some(Value::Bool(_))) {
        return Err(invalid_script("zoomed must be a boolean"));
    }
    Ok(())
}

fn validate_run_node_edit_key(map: &Map<String, Value>) -> Result<(), String> {
    let Some(Value::Object(state)) = map.get("state") else {
        return Err(invalid_script("state must be an object"));
    };
    require_str(state, "documentKind")?;
    validate_canvas_view(state)?;
    if !matches!(state.get("hostRestrictions"), Some(Value::Object(_))) {
        return Err(invalid_script("hostRestrictions must be an object"));
    }
    optional_nullable_str(state, "editingTextId")?;
    for key in ["numberFieldFocused", "cutTool", "nodeEdit"] {
        optional_bool(state, key)?;
    }
    if let Some(value) = state.get("selectedIds") {
        string_array(value, "selectedIds")?;
    }
    let Some(Value::Object(event)) = map.get("event") else {
        return Err(invalid_script("event must be an object"));
    };
    optional_str(event, "key")?;
    require_str(event, "code")?;
    for key in ["metaKey", "ctrlKey", "altKey", "shiftKey", "repeat"] {
        optional_bool(event, key)?;
    }
    optional_bool(map, "onCanvas")?;
    require_number_obj(map, "nudge", &["small", "large"])
}

fn check_allowed_keys(
    obj: &Map<String, Value>,
    allowed: &[&str],
    name: &str,
) -> Result<(), String> {
    for key in obj.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(invalid_script(&format!("{name} has an unknown key: {key}")));
        }
    }
    Ok(())
}

fn validate_sections(value: &Value) -> Result<(), String> {
    let Value::Array(sections) = value else {
        return Err(invalid_script("sections must be an array"));
    };
    for section in sections {
        let Some(obj) = section.as_object() else {
            return Err(invalid_script("section must be an object"));
        };
        check_allowed_keys(obj, &["id", "label", "entries"], "section")?;
        require_str(obj, "id")?;
        require_str(obj, "label")?;
        let Some(Value::Array(entries)) = obj.get("entries") else {
            return Err(invalid_script("section.entries must be an array"));
        };
        for entry in entries {
            let Some(entry_obj) = entry.as_object() else {
                return Err(invalid_script("section entry must be an object"));
            };
            check_allowed_keys(
                entry_obj,
                &["id", "label", "shortcut", "gesture"],
                "section entry",
            )?;
            require_str(entry_obj, "id")?;
            require_str(entry_obj, "label")?;
            require_str(entry_obj, "shortcut")?;
            optional_str(entry_obj, "gesture")?;
        }
    }
    Ok(())
}

fn validate_sheet_menu_entries(entries: &Value) -> Result<(), String> {
    let Value::Array(entries) = entries else {
        return Err(invalid_script("entries must be an array"));
    };
    for entry in entries {
        let Some(obj) = entry.as_object() else {
            return Err(invalid_script("entry must be an object"));
        };
        check_allowed_keys(
            obj,
            &["menuId", "id", "label", "shortcut", "separator", "sub"],
            "menu entry",
        )?;
        for key in ["menuId", "id", "label", "shortcut"] {
            optional_str(obj, key)?;
        }
        optional_bool(obj, "separator")?;
        if !matches!(obj.get("separator"), Some(Value::Bool(true)))
            && !matches!(obj.get("label"), Some(Value::String(_)))
        {
            return Err(invalid_script("menu entry label must be a string"));
        }
        if let Some(sub) = obj.get("sub") {
            validate_sheet_menu_entries(sub)?;
        }
    }
    Ok(())
}

fn validate_shortcut_sheet(map: &Map<String, Value>) -> Result<(), String> {
    match string_field(map, "op") {
        Some("constants") => Ok(()),
        Some("menuEntries") => match map.get("entries") {
            None => Ok(()),
            Some(entries) => validate_sheet_menu_entries(entries),
        },
        Some("sections") => match map.get("sections") {
            None => Ok(()),
            Some(sections) => validate_sections(sections),
        },
        Some("keyGroups") => require_str(map, "shortcut"),
        Some("filter") => {
            if let Some(sections) = map.get("sections") {
                validate_sections(sections)?;
            }
            require_str(map, "query")
        }
        _ => Ok(()),
    }
}

fn validate_menu_state(map: &Map<String, Value>) -> Result<(), String> {
    require_str(map, "op")?;
    optional_str(map, "userAgent")?;
    if let Some(state) = map.get("state") {
        let Some(obj) = state.as_object() else {
            return Err(invalid_script("state must be an object"));
        };
        validate_state_patch(obj)?;
    }
    Ok(())
}

fn validate_resolve_key(map: &Map<String, Value>) -> Result<(), String> {
    if let Some(platform) = map.get("platform") {
        let Some(name) = platform.as_str() else {
            return Err(invalid_script("platform must be a string"));
        };
        if !["mac", "other"].contains(&name) {
            return Err(invalid_script("unknown platform"));
        }
    }
    optional_str(map, "userAgent")?;
    let Some(Value::Array(events)) = map.get("events") else {
        return Err(invalid_script("events must be an array"));
    };
    for event in events {
        let Some(obj) = event.as_object() else {
            return Err(invalid_script("event must be an object"));
        };
        optional_str(obj, "type")?;
        optional_str(obj, "key")?;
        optional_str(obj, "code")?;
        for key in ["meta", "ctrl", "alt", "shift", "repeat"] {
            optional_bool(obj, key)?;
        }
        optional_number(obj, "button")?;
        if let Some(setup) = obj.get("setup") {
            let Some(setup_obj) = setup.as_object() else {
                return Err(invalid_script("setup must be an object"));
            };
            validate_state_patch(setup_obj)?;
        }
    }
    Ok(())
}
