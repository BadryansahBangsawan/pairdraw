//! What the Assets tab says beside `u9.rs`: how many components it searches, and the libraries this file uses with
//! what changed in them (`ui/assets.slint`).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use slint::{ComponentHandle as _, Model as _, ModelRc};

use super::Shell;
use super::language::{tr, tr_count};
use crate::{
    AssetLibraryData, AssetsUi, LibrarySummaryRowData, LibraryUpdateGroupRowData, MainWindow, U9,
};

/// The enabled libraries, those with changes first, each with how many of its components changed.
fn libraries(
    all: &[LibrarySummaryRowData],
    updates: &[LibraryUpdateGroupRowData],
) -> Vec<(String, String, i32)> {
    let mut changes: BTreeMap<&str, i32> = BTreeMap::new();
    for group in updates {
        *changes.entry(group.library_id.as_str()).or_default() += 1;
    }
    let mut used: Vec<_> = all
        .iter()
        .filter(|library| library.enabled)
        .map(|library| {
            let id = library.library_id.as_str();
            (
                id.to_owned(),
                library.name.to_string(),
                changes.get(id).copied().unwrap_or(0),
            )
        })
        .collect();
    used.sort_by_key(|(_, _, changes)| *changes == 0);
    used
}

/// After `U9` got its assets, libraries and updates.
pub(super) fn show(window: &MainWindow) {
    let u9 = window.global::<U9>();
    let ui = window.global::<AssetsUi>();
    let count: usize = u9
        .get_asset_groups()
        .iter()
        .map(|group| group.items.row_count())
        .sum();
    // While a search narrows the list its field still says how many there are.
    if u9.get_query().is_empty() {
        ui.set_count(count as i32);
    }
    let all: Vec<_> = u9.get_libraries().iter().collect();
    let updates: Vec<_> = u9.get_update_groups().iter().collect();
    let rows: Vec<AssetLibraryData> = libraries(&all, &updates)
        .into_iter()
        .map(|(id, name, changes)| AssetLibraryData {
            id: id.into(),
            name: name.into(),
            detail: if changes == 0 {
                tr("cloud", "statusUpToDate", "Up to date").into()
            } else {
                tr_count(
                    "native",
                    "panelChangeCount",
                    changes as usize,
                    "{count} change",
                    "{count} changes",
                )
                .into()
            },
            changes,
        })
        .collect();
    super::panels::sync_rows(
        ui.get_libraries(),
        rows,
        |rows: ModelRc<AssetLibraryData>| ui.set_libraries(rows),
    );
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    window.global::<AssetsUi>().on_update(move |id| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            shell.update_library_groups(&id);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(id: &str, enabled: bool) -> LibrarySummaryRowData {
        LibrarySummaryRowData {
            library_id: id.into(),
            name: id.to_uppercase().into(),
            enabled,
            ..LibrarySummaryRowData::default()
        }
    }

    #[test]
    fn libraries_with_changes_come_first_and_unused_ones_stay_away() {
        let update = |id: &str| LibraryUpdateGroupRowData {
            library_id: id.into(),
            ..LibraryUpdateGroupRowData::default()
        };
        let all = [
            library("icons", true),
            library("old", false),
            library("ui", true),
        ];
        assert_eq!(
            libraries(&all, &[update("ui"), update("ui"), update("old")]),
            [
                ("ui".to_owned(), "UI".to_owned(), 2),
                ("icons".to_owned(), "ICONS".to_owned(), 0)
            ]
        );
    }
}
