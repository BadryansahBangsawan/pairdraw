//! What the command search finds besides commands: the layers of every page, the notes, and the values a selected
//! layer takes in place ("round the corners, 20"). The commands themselves are `filter_palette`'s.

use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};
use slint::Model as _;

use super::language::native;
use super::panels::layer_icon_name;
use super::{PaletteGroup, PaletteItem, Shell, text_or};
use crate::App;

/// How many layers and notes stand under the commands.
const FOUND: usize = 4;
/// Names read before the best of them are chosen.
const CANDIDATES: usize = 200;

/// A property that takes a number: the design field that sets it, its words, and what else finds it.
struct ValueCommand {
    field: &'static str,
    key: &'static str,
    icon: &'static str,
    words: &'static str,
    reads: fn(&SceneNode) -> Option<f64>,
}

fn number(field: &scene_graph::types::Field<f64>) -> Option<f64> {
    field.value().copied()
}

const VALUES: [ValueCommand; 6] = [
    ValueCommand {
        field: "radius",
        key: "valueRadius",
        icon: "square-round-corner",
        words: "round corners corner radius rounded",
        reads: |node| number(&node.corner_radius),
    },
    ValueCommand {
        field: "opacity",
        key: "valueOpacity",
        icon: "blend",
        words: "opacity transparency fade",
        reads: |node| number(&node.opacity).map(|value| value * 100.0),
    },
    ValueCommand {
        field: "width",
        key: "valueWidth",
        icon: "move-horizontal",
        words: "width wide size",
        reads: |node| number(&node.width),
    },
    ValueCommand {
        field: "height",
        key: "valueHeight",
        icon: "move-vertical",
        words: "height tall size",
        reads: |node| number(&node.height),
    },
    ValueCommand {
        field: "rotation",
        key: "valueRotation",
        icon: "rotate-cw",
        words: "rotate rotation turn angle",
        reads: |node| number(&node.rotation),
    },
    ValueCommand {
        field: "gap",
        key: "valueGap",
        icon: "between-vertical-start",
        words: "gap spacing space between",
        reads: |node| {
            (node
                .layout_mode
                .value()
                .is_some_and(|mode| mode.as_str() != "NONE"))
            .then(|| number(&node.item_spacing))
            .flatten()
        },
    },
];

/// The words of a query and the number at its end: `round the corners, 20` is `round the corners` and 20.
pub fn split_value(query: &str) -> (&str, Option<f64>) {
    let query = query.trim();
    let start = query
        .rfind(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '%')))
        .map_or(0, |at| {
            at + query[at..].chars().next().map_or(1, char::len_utf8)
        });
    let (words, tail) = query.split_at(start);
    match tail.trim_end_matches('%').parse::<f64>() {
        // A number alone is a name to look for, not a value.
        Ok(value) if value.is_finite() && !words.trim().is_empty() => (
            words.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ':' | '=')),
            Some(value),
        ),
        _ => (query, None),
    }
}

/// Every word of the query starts a word of the text, small words aside.
fn names(text: &str, query: &str) -> bool {
    let text = text.to_lowercase();
    let mut words = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty() && !matches!(*word, "the" | "a" | "to"))
        .peekable();
    words.peek().is_some()
        && words.all(|word| {
            text.split(|c: char| !c.is_alphanumeric())
                .any(|other| other.starts_with(word))
        })
}

/// A value as a field shows it: at most two decimals.
fn shown(value: f64) -> String {
    format!("{}", (value * 100.0).round() / 100.0)
}

fn values_group(app: &App, query: &str) -> Option<PaletteGroup> {
    let graph = app.document.graph();
    let nodes = app.editor.selected_nodes(graph);
    let first = nodes.first()?;
    let (words, typed) = split_value(query);
    let items: Vec<PaletteItem> = VALUES
        .iter()
        .filter_map(|command| {
            let label = native(command.key);
            if !names(command.words, &words.to_lowercase()) && !names(label, &words.to_lowercase())
            {
                return None;
            }
            let now = (command.reads)(first)?;
            Some(item(
                format!("value:{}:{}", command.field, shown(typed.unwrap_or(now))),
                label.to_owned(),
                command.icon,
                None,
            ))
        })
        .collect();
    let name = if nodes.len() == 1 {
        spelled(first)
    } else {
        native("searchLayerCount").replace("{count}", &nodes.len().to_string())
    };
    (!items.is_empty()).then(|| PaletteGroup {
        label: native("searchFor").replace("{name}", &name),
        items,
    })
}

fn item(id: String, label: String, icon: &str, description: Option<String>) -> PaletteItem {
    PaletteItem {
        id,
        label,
        icon: Some(icon.to_owned()),
        keys: Vec::new(),
        description,
        keywords: Vec::new(),
        disabled: false,
        children: Vec::new(),
        search_only: false,
    }
}

fn spelled(node: &SceneNode) -> String {
    node.name.value().map(JsString::spelled).unwrap_or_default()
}

/// The layers whose name holds the query, those that start with it first; the page in front comes before the others.
fn layers_group(app: &App, query: &str) -> Option<PaletteGroup> {
    let graph = app.document.graph();
    let mut pages = graph.get_pages(false);
    pages.sort_by_key(|page| *page != app.page_id);
    let mut found: Vec<(bool, String, PaletteItem)> = Vec::new();
    for page in &pages {
        let place = if *page == app.page_id {
            None
        } else {
            graph.node(page).map(spelled)
        };
        let mut stack: Vec<&JsString> = child_ids(graph, page).iter().rev().collect();
        while let Some(id) = stack.pop() {
            let Some(node) = graph.node(id) else { continue };
            stack.extend(child_ids(graph, id).iter().rev());
            if node.internal_only.value() == Some(&true) {
                continue;
            }
            let name = spelled(node);
            let lower = name.to_lowercase();
            if !lower.contains(query) {
                continue;
            }
            let description = place.clone().or_else(|| parent_name(graph, node, page));
            found.push((
                !lower.starts_with(query),
                lower,
                item(
                    format!("find:{}:{}", page.spelled(), id.spelled()),
                    name,
                    layer_icon_name(node),
                    description,
                ),
            ));
            if found.len() >= CANDIDATES {
                break;
            }
        }
        if found.len() >= CANDIDATES {
            break;
        }
    }
    // Stable: among equals the page in front and the order of its layers stay.
    found.sort_by_key(|(inside, _, _)| *inside);
    let items: Vec<PaletteItem> = found.into_iter().take(FOUND).map(|found| found.2).collect();
    (!items.is_empty()).then(|| PaletteGroup {
        label: text_or("panels", "layers", "Layers"),
        items,
    })
}

fn child_ids<'a>(graph: &'a Graph, id: &JsString) -> &'a [JsString] {
    graph
        .node(id)
        .and_then(|node| node.child_ids.value())
        .map_or(&[], Vec::as_slice)
}

fn parent_name(graph: &Graph, node: &SceneNode, page: &JsString) -> Option<String> {
    let parent = node.parent_id.value()?.as_ref()?;
    (parent != page)
        .then(|| graph.node(parent).map(spelled))
        .flatten()
}

impl Shell {
    /// Adds what a query finds in the document to the commands it finds.
    pub(super) fn search_document(&self, query: &str, groups: &mut Vec<PaletteGroup>) {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return;
        }
        let Some(app) = self.app() else { return };
        let app = app.borrow();
        if let Some(values) = values_group(&app, &query) {
            groups.insert(0, values);
        }
        groups.extend(layers_group(&app, &query));
        let notes = super::comments::notes_matching(app.document.graph(), &query, FOUND);
        if !notes.is_empty() {
            groups.push(PaletteGroup {
                label: native("searchNotes").to_owned(),
                items: notes
                    .into_iter()
                    .map(|(id, text, resolved)| {
                        let state = resolved.then(|| native("paletteNoteResolved").to_owned());
                        item(format!("note:{id}"), text, "message-circle", state)
                    })
                    .collect(),
            });
        }
    }

    /// Runs what [`Self::search_document`] found; whether the row was one of its.
    pub(super) fn run_found(&mut self, id: &str) -> bool {
        if let Some((field, value)) = id
            .strip_prefix("value:")
            .and_then(|rest| rest.split_once(':'))
        {
            let value = self
                .palette_value
                .take()
                .unwrap_or_else(|| value.to_owned());
            self.design_field(field, &value);
            return true;
        }
        if let Some((page, layer)) = id.strip_prefix("find:").and_then(split_ids) {
            if self
                .app()
                .is_some_and(|app| app.borrow().page_id.spelled() != page)
            {
                self.page_click(page);
            }
            self.go_to_layer(layer);
            return true;
        }
        if let Some(note) = id.strip_prefix("note:") {
            self.focus_comment(note);
            return true;
        }
        false
    }

    /// The value typed into a row of the search; Enter runs the row with it.
    pub fn palette_value_edited(&mut self, index: i32, value: &str) {
        self.palette_hover(index);
        self.palette_value = Some(value.to_owned());
    }

    /// What the search shows, for tests: `(label, id, value)` of each row that is no heading.
    pub fn palette_found(&self) -> Vec<(String, String, String)> {
        let Some(window) = self.window() else {
            return Vec::new();
        };
        let rows = window.get_palette_rows();
        rows.iter()
            .filter(|row| !row.header)
            .map(|row| (row.label.into(), row.id.into(), row.value.into()))
            .collect()
    }
}

/// A page's id and a layer's, which both hold a colon (`7:2:7:3`).
fn split_ids(ids: &str) -> Option<(&str, &str)> {
    let middle = ids.match_indices(':').nth(1)?.0;
    Some((&ids[..middle], &ids[middle + 1..]))
}

/// The value a row's id carries, for its field.
pub(super) fn value_of(id: &str) -> Option<&str> {
    id.strip_prefix("value:")?
        .split_once(':')
        .map(|(_, value)| value)
}

#[cfg(test)]
mod tests {
    use super::{names, split_ids, split_value, value_of};

    #[test]
    fn a_number_at_the_end_is_the_value() {
        assert_eq!(
            split_value("round the corners, 20"),
            ("round the corners", Some(20.0))
        );
        assert_eq!(split_value("opacity 45%"), ("opacity", Some(45.0)));
        assert_eq!(split_value("rotate -12.5"), ("rotate", Some(-12.5)));
        assert_eq!(split_value("round"), ("round", None));
        // Alone, or inside a name, it is no value.
        assert_eq!(split_value("404"), ("404", None));
        assert_eq!(split_value("é"), ("é", None));
        assert_eq!(split_value(""), ("", None));
    }

    #[test]
    fn a_command_answers_to_the_start_of_each_word() {
        assert!(names("round corners corner radius", "round"));
        assert!(names("round corners corner radius", "round the corners"));
        assert!(!names("round corners corner radius", "round hole"));
        assert!(!names("round corners", "the"));
    }

    #[test]
    fn ids_come_apart_again() {
        assert_eq!(split_ids("7:2:7:3"), Some(("7:2", "7:3")));
        assert_eq!(value_of("value:radius:20"), Some("20"));
        assert_eq!(value_of("zoom-in"), None);
    }
}
