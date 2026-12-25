//! A layer's note and its category (`AnnotationSection.vue`).

use crate::shell::language::tr;
use scene_graph::scene::slots::SlotScope;
use scene_graph::types::{Annotation, JsString, NodeField, NodePatch, SceneNode, Slot};

use js_value::JsValue;

use super::{Choice, Choices, View, gap, js, parent_id, row};
use crate::CompRow;
use crate::shell::Shell;

fn note(node: &SceneNode) -> Option<&Annotation> {
    node.annotations.value().and_then(|notes| notes.first())
}

impl View<'_> {
    /// Whether the selected layer has a note.
    pub(super) fn has_annotations(&self) -> bool {
        self.single().is_some_and(|node| note(node).is_some())
    }
}

/// A layer inside an instance keeps its component's note.
fn locked(view: &View<'_>, node: &SceneNode) -> bool {
    parent_id(node)
        .is_some_and(|parent| matches!(view.graph.slot_scope(parent), SlotScope::Locked { .. }))
}

fn categories(view: &View<'_>) -> Vec<(String, String)> {
    let text = |value: Option<&JsValue>| match value {
        Some(JsValue::String(units)) => JsString(units.clone()).spelled(),
        _ => String::new(),
    };
    view.graph
        .annotation_categories
        .values()
        .filter_map(|category| match category {
            JsValue::Object(category) => {
                Some((text(category.get("id")), text(category.get("label"))))
            }
            _ => None,
        })
        .collect()
}

fn category_of(node: &SceneNode) -> String {
    note(node)
        .and_then(|note| note.category_id.as_ref())
        .map(JsString::spelled)
        .unwrap_or_default()
}

pub(super) fn section(view: &View<'_>) -> Option<Vec<CompRow>> {
    let node = view.single()?;
    let locked = locked(view, node);
    let note = note(node);
    if locked && note.is_none() {
        return None;
    }
    let text = note
        .map(|note| note.label_markdown.spelled())
        .unwrap_or_default();
    let mut rows = Vec::new();
    if locked {
        rows.push(row(
            "read-only",
            "",
            tr(
                "panels",
                "annotationLocked",
                "Annotations on instance internals stay read-only here.",
            ),
        ));
        let empty = text.is_empty();
        let mut shown = row(
            "read-only",
            "",
            if empty {
                tr("panels", "noAnnotations", "No annotations").to_owned()
            } else {
                text
            },
        );
        shown.on = true;
        rows.push(gap(shown, 8.0));
    } else {
        let mut area = row(
            "area",
            "annotation",
            tr("panels", "annotationText", "Annotation"),
        );
        area.value = text.into();
        rows.push(area);
    }
    let held = category_of(node);
    let mut category = row(
        "wide-select",
        "annotation-category",
        tr("panels", "annotationCategory", "Category"),
    );
    category.value = categories(view)
        .into_iter()
        .find(|(id, _)| *id == held)
        .map(|(_, label)| label)
        .unwrap_or_default()
        .into();
    category.enabled = !locked;
    rows.push(gap(category, 8.0));
    if !locked {
        rows.push(gap(
            row(
                "plain-button",
                "annotation-remove",
                tr("panels", "removeAnnotation", "Remove annotation"),
            ),
            8.0,
        ));
    }
    Some(rows)
}

pub(super) fn category_list(view: &View<'_>) -> Option<Choices> {
    let node = view.single()?;
    Some(Choices {
        label: tr("panels", "annotationCategory", "Category").to_owned(),
        options: categories(view)
            .into_iter()
            .map(|(id, label)| Choice::new(id, label))
            .collect(),
        current: Some(category_of(node)),
    })
}

impl Shell {
    /// Writes the note's text or its category; the other one, and the fields it lists, stay.
    pub(super) fn comp_annotate(&self, text: Option<&str>, category: Option<&str>) {
        let Some(node) = self.comp_node() else { return };
        let Some((locked, held)) = self.comp_read(|view, _| {
            let node = view.graph.node(&node)?;
            Some((locked(view, node), note(node).cloned()))
        }) else {
            return;
        };
        if locked {
            return;
        }
        let held_text = held.as_ref().map(|note| note.label_markdown.clone());
        let held_category = held.as_ref().and_then(|note| note.category_id.clone());
        let text = text.map_or_else(|| held_text.clone().unwrap_or_default(), js);
        let category = match category {
            Some(category) => Some(js(category)).filter(|category| !category.0.is_empty()),
            None => held_category.clone().filter(|held| !held.0.is_empty()),
        };
        if text == held_text.unwrap_or_default() && category == held_category {
            return;
        }
        let notes = if text.0.is_empty() && category.is_none() {
            Vec::new()
        } else {
            vec![Annotation {
                category_id: category,
                label: text.clone(),
                label_markdown: text,
                properties: held.map(|note| note.properties).unwrap_or_default(),
            }]
        };
        self.comp_write_notes(&node, notes, "Edit annotation");
    }

    /// The component's description, from its Description field.
    pub(in crate::shell) fn comp_describe(&self, text: &str) {
        let Some(node) = self.comp_node() else { return };
        let patch = NodePatch(vec![NodeField::Symboldescription(Slot::Value(js(text)))]);
        self.comp_edit(|editor, graph| {
            editor.update_node_with_undo(graph, &node, &patch, js("Edit component description"))
        });
    }

    pub(super) fn comp_remove_annotation(&self) {
        if let Some(node) = self.comp_node() {
            self.comp_write_notes(&node, Vec::new(), "Remove annotation");
        }
    }

    fn comp_write_notes(&self, node: &JsString, notes: Vec<Annotation>, label: &str) {
        let patch = NodePatch(vec![NodeField::Annotations(Slot::Value(notes))]);
        self.comp_edit(|editor, graph| {
            editor.update_node_with_undo(graph, node, &patch, js(label))
        });
    }
}
