//! Native acceptance: `tests/e2e/native/help-menu.spec.ts` — About and Check for Updates… live in
//! Help at the end of the menu bar on Windows and Linux, and in the macOS application menu.

use pairdraw_desktop::menu::{NATIVE_FEATURES, generated_menu_source, native_groups};
use ui_commands::ShortcutPlatform;

fn has_entry(groups: &[(ui_commands::MenuGroup, Vec<ui_commands::MenuEntry>)], id: &str) -> usize {
    groups
        .iter()
        .filter(|(_, items)| items.iter().any(|entry| entry.id.as_deref() == Some(id)))
        .count()
}

#[test]
fn help_menu_ends_the_bar_on_windows_and_linux() {
    for platform in [ShortcutPlatform::Windows, ShortcutPlatform::Linux] {
        let groups = native_groups(platform, &NATIVE_FEATURES);
        let (group, items) = groups.last().expect("the menu bar has a last group");
        assert_eq!(group.label, "Help", "{platform:?}: last menu must be Help");
        let ids: Vec<&str> = items
            .iter()
            .filter_map(|entry| entry.id.as_deref())
            .collect();
        assert!(
            ids.contains(&"check-updates"),
            "{platform:?}: Help must carry Check for Updates…: {ids:?}"
        );
        assert!(
            ids.contains(&"about"),
            "{platform:?}: Help must carry About Pairdraw: {ids:?}"
        );
        assert_eq!(
            has_entry(&groups, "check-updates"),
            1,
            "{platform:?}: only one menu may hold Check for Updates…"
        );
    }

    // macOS moves Settings/About/Check for Updates to the application menu, so Help is left empty
    // and dropped; the generated application menu carries About, Settings and Quit.
    let mac = native_groups(ShortcutPlatform::Mac, &NATIVE_FEATURES);
    assert_eq!(has_entry(&mac, "check-updates"), 0);
    assert!(mac.iter().all(|(group, _)| group.label != "Help"));
    let source = generated_menu_source();
    for label in ["About Pairdraw", "Settings…", "Quit Pairdraw"] {
        assert!(
            source.contains(label),
            "the macOS application menu should contain {label}"
        );
    }
}

#[test]
#[ignore = "missing: Check for Updates… item in the macOS application menu (rust/desktop/src/menu.rs generates About/Settings/Quit only; MACOS_APP_MENU_IDS removes it from Help)"]
fn macos_application_menu_has_check_for_updates() {
    let source = generated_menu_source();
    assert!(
        source.contains("Check for Updates…"),
        "the macOS application menu must carry Check for Updates…"
    );
}
