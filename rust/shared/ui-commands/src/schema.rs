//! The menu schema data: `APP_MENU_SCHEMA` and `APP_MENU_APP_ITEMS` of
//! `src/app/shell/menu/schema.ts`.

use serde::{Deserialize, Serialize};

use super::schema_data;

pub(crate) fn is_false(value: &bool) -> bool {
    !*value
}

/// Palette metadata of a menu entry (`AppMenuPaletteMetadata`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PaletteMetadata {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// One entry of a menu: an action item or a separator (`AppMenuEntry`).
///
/// Fields are in the serialized order (alphabetical keys) so `serde_json::to_string` matches the
/// canonical JSON the recording compares.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MenuEntry {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accelerator: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accelerator_mac: Option<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub checkbox: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub handler: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub palette: Option<PaletteMetadata>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shortcut_mac: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sub: Vec<MenuEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub entry_type: Option<String>,
}

/// A top-level menu (`AppMenuGroupSchema`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MenuGroup {
    pub items: Vec<MenuEntry>,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub palette_icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

/// Whether an entry is a separator (`isMenuSeparator`).
pub fn is_separator(entry: &MenuEntry) -> bool {
    entry.entry_type.as_deref() == Some("separator")
}

/// Every top-level menu of `APP_MENU_SCHEMA`, in schema order.
pub fn app_menu_schema() -> Vec<MenuGroup> {
    schema_data::schema_groups()
}

/// The custom macOS application menu entries of `APP_MENU_APP_ITEMS`, in schema order.
pub fn app_menu_app_items() -> Vec<MenuEntry> {
    schema_data::app_items()
}
