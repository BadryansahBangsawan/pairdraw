//! `src/components/icon-picker/IconPicker.vue`: the item grouping and the footer/empty states as
//! data the UI renders with its own translated strings.

use core_editor::icons::IconCollection;
use indexmap::IndexMap;

use crate::search::IconSearch;

/// Which group a picker item belongs to. The UI maps these to its messages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickerGroup {
    IconsInFile,
    RecentIcons,
    /// The rest of the chosen set, named by the set's name.
    Set(String),
}

/// One row of the icon picker (`AppPickerItem`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickerItem {
    /// `prefix:name`
    pub value: String,
    /// The part after the colon.
    pub label: String,
    /// The set's name, or its prefix while unknown.
    pub description: String,
    pub group: Option<PickerGroup>,
}

fn item(name: &str, group: Option<PickerGroup>, search: &IconSearch) -> PickerItem {
    let units: Vec<u16> = name.encode_utf16().collect();
    let label = match units.iter().position(|unit| *unit == u16::from(b':')) {
        Some(colon) => String::from_utf16_lossy(&units[colon + 1..]),
        None => name.to_owned(),
    };
    PickerItem {
        value: name.to_owned(),
        label,
        description: search.set_name(name),
        group,
    }
}

/// The items the picker shows: a query shows only its results; otherwise the icons placed in the
/// file, then the recent ones (from the chosen set), then the rest of the visible list. Groups are
/// named only when there are several.
pub fn picker_items(
    search: &IconSearch,
    placed: &[String],
    recent: &[String],
    visible: &[String],
) -> Vec<PickerItem> {
    if !search.query.trim().is_empty() {
        return visible
            .iter()
            .map(|name| item(name, None, search))
            .collect();
    }
    let prefix = search.set.as_deref();
    let in_set = |name: &str| match prefix {
        None => true,
        Some(prefix) => name.starts_with(&format!("{prefix}:")),
    };
    let in_file: Vec<String> = placed.iter().filter(|name| in_set(name)).cloned().collect();
    let recent: Vec<String> = recent
        .iter()
        .filter(|name| in_set(name) && !in_file.contains(name))
        .cloned()
        .collect();
    let rest: Vec<String> = visible
        .iter()
        .filter(|name| !in_file.contains(name) && !recent.contains(name))
        .cloned()
        .collect();
    let groups = [&in_file, &recent, &rest]
        .iter()
        .filter(|group| !group.is_empty())
        .count();
    let named = groups > 1;
    let set_label = if named {
        prefix.map(|prefix| search.set_name(&format!("{prefix}:")))
    } else {
        None
    };
    let mut items = Vec::with_capacity(in_file.len() + recent.len() + rest.len());
    for name in &in_file {
        items.push(item(name, Some(PickerGroup::IconsInFile), search));
    }
    for name in &recent {
        items.push(item(name, Some(PickerGroup::RecentIcons), search));
    }
    for name in &rest {
        items.push(item(name, set_label.clone().map(PickerGroup::Set), search));
    }
    items
}

/// What the footer says with nothing highlighted.
#[derive(Clone, Debug, PartialEq)]
pub enum FooterSummary {
    /// Nothing: the search is still loading.
    Blank,
    ResultCount(usize),
    ResultCountCapped(usize),
    /// A chosen set: its name, license and icon count.
    SetInfo {
        name: String,
        license: Option<String>,
        total: f64,
    },
    SearchHint,
}

/// The footer summary choice (compare `summary` in IconPicker.vue).
pub fn footer_summary(search: &IconSearch) -> FooterSummary {
    if !search.query.trim().is_empty() {
        if search.loading {
            return FooterSummary::Blank;
        }
        let count = search.found();
        return if search.capped {
            FooterSummary::ResultCountCapped(count)
        } else {
            FooterSummary::ResultCount(count)
        };
    }
    if let Some(prefix) = &search.set
        && let Some(info) = search.sets.iter().find(|info| &info.prefix == prefix)
    {
        return FooterSummary::SetInfo {
            name: info.name.clone(),
            license: info.license.clone(),
            total: info.total,
        };
    }
    FooterSummary::SearchHint
}

/// The footer when an item is highlighted: its set name and license.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HighlightDetails {
    pub set_name: String,
    pub license: Option<String>,
}

pub fn highlight_details(search: &IconSearch, name: &str) -> HighlightDetails {
    let units: Vec<u16> = name.encode_utf16().collect();
    let end = match units.iter().position(|unit| *unit == u16::from(b':')) {
        Some(colon) => colon,
        None => units.len().saturating_sub(1),
    };
    let prefix_units = &units[..end];
    let license = search
        .sets
        .iter()
        .find(|info| info.prefix.encode_utf16().eq(prefix_units.iter().copied()))
        .and_then(|info| info.license.clone());
    HighlightDetails {
        set_name: search.set_name(name),
        license,
    }
}

/// What the picker says when there are no items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EmptyLabel {
    SearchFailed,
    SearchingIcons,
    LoadingIcons,
    NoIconsFound,
    SearchHint,
}

pub fn empty_label(search: &IconSearch) -> EmptyLabel {
    if search.failed {
        return EmptyLabel::SearchFailed;
    }
    if search.loading {
        return if !search.query.trim().is_empty() {
            EmptyLabel::SearchingIcons
        } else {
            EmptyLabel::LoadingIcons
        };
    }
    if !search.query.trim().is_empty() || search.set.is_some() {
        EmptyLabel::NoIconsFound
    } else {
        EmptyLabel::SearchHint
    }
}

/// The picker's set selector options: every set (`*`) then the catalogue, grouped by category.
#[derive(Clone, Debug, PartialEq)]
pub struct SetOption {
    pub value: String,
    pub label: String,
    pub total: Option<f64>,
    pub category: Option<String>,
}

pub const ALL_SETS: &str = "*";

pub fn set_options(sets: &[IconCollection]) -> Vec<SetOption> {
    let mut options = vec![SetOption {
        value: ALL_SETS.to_owned(),
        label: String::new(),
        total: None,
        category: None,
    }];
    for info in sets {
        options.push(SetOption {
            value: info.prefix.clone(),
            label: info.name.clone(),
            total: Some(info.total),
            category: info.category.clone(),
        });
    }
    options
}

/// The set prefix a selector value means; `*` is every set.
pub fn chosen_set(value: &str) -> Option<String> {
    if value == ALL_SETS {
        None
    } else {
        Some(value.to_owned())
    }
}

/// Maps `/collections` info to its index by prefix (for footer details).
pub fn sets_by_prefix(sets: &[IconCollection]) -> IndexMap<String, &IconCollection> {
    sets.iter()
        .map(|info| (info.prefix.clone(), info))
        .collect()
}
