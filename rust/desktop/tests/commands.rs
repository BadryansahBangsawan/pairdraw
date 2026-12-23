//! One test over every kept menu id: each runs in the native app, or is on the explicit list with
//! the reason it cannot yet.

use pairdraw_desktop::menu::REMOVED;
use pairdraw_desktop::shell::commands::{
    DROPPED_IDS, UNSUPPORTED_KEPT, is_supported, unsupported_kept_reason,
};
use ui_commands::{MenuEntry, app_menu_app_items, app_menu_schema};

fn collect_ids(entries: &[MenuEntry], out: &mut Vec<String>) {
    for entry in entries {
        if entry.entry_type.as_deref() == Some("separator") {
            continue;
        }
        if let Some(id) = entry.id.as_deref() {
            // Submenu containers (Theme, Preferences, Auto Arrange, Export Selection) act through
            // their children; they have no action of their own.
            if entry.sub.is_empty() || id == "selection.moveToPage" {
                out.push(id.to_owned());
            }
        }
        collect_ids(&entry.sub, out);
    }
}

#[test]
fn every_kept_menu_id_is_supported_or_explicitly_unavailable() {
    let mut ids = Vec::new();
    for group in app_menu_schema() {
        collect_ids(&group.items, &mut ids);
    }
    for item in app_menu_app_items() {
        if let Some(id) = item.id.as_deref() {
            ids.push(id.to_owned());
        }
    }
    ids.sort();
    ids.dedup();

    let mut missing = Vec::new();
    for id in &ids {
        if DROPPED_IDS
            .iter()
            .chain(REMOVED)
            .any(|(dropped, _)| dropped == id)
        {
            continue;
        }
        if let Some(reason) = unsupported_kept_reason(id) {
            assert!(!reason.trim().is_empty(), "{id} needs a reason");
            continue;
        }
        if !is_supported(id) {
            missing.push(id.clone());
        }
    }
    assert!(
        missing.is_empty(),
        "kept menu ids neither supported nor on the explicit unsupported list: {missing:?}"
    );

    // Every explicit unsupported entry names a real kept id (no stale entries).
    for (id, reason) in UNSUPPORTED_KEPT {
        assert!(
            ids.iter().any(|kept| kept == id),
            "{id} is not a kept menu id"
        );
        assert!(!reason.trim().is_empty(), "{id} needs a reason");
        assert!(
            !is_supported(id),
            "{id} is supported now; remove it from UNSUPPORTED_KEPT"
        );
    }
}
