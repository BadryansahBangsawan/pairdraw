//! Slots: an instance's content (`SlotPropertyRow.vue`, `SlotLimitsPopover.vue`,
//! `controls/slots/instance.ts`) and a component's definitions (`SlotAuthoringSection.vue`,
//! `SlotSettingsPopover.vue`, `controls/slots/authoring.ts`).

use crate::shell::language::{tr, tr_count};
use scene_graph::scene::Graph;
use scene_graph::scene::slots::{
    SlotPropertyPatch, SlotSettingsPatch, is_preferred_component, slot_property_id,
};
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyType, JsString, SceneNode, Slot,
};

use super::instance::compare;
use super::{
    CompState, Form, FormView, View, children, definitions, gap, id_of, js, kind, menu_item,
    name_of, node_id, parent_id, row,
};
use crate::shell::Shell;
use crate::shell::panels::{icon, number_text};
use crate::{CompMenuItem, CompRow};
use app_design_extras::text::ui_count;

/// One limit of a slot: how it reads and whether the content meets it.
struct Limit {
    label: String,
    met: bool,
}

/// A slot's limits against `content`, and the layers its preferred-only limit refuses.
fn limits(
    graph: &Graph,
    definition: &ComponentPropertyDefinition,
    content: &[&SceneNode],
) -> (Vec<Limit>, Vec<JsString>) {
    let Some(settings) = definition.slot_settings.value() else {
        return (Vec::new(), Vec::new());
    };
    let count = content.len() as f64;
    let layers = |key: &str, one: &str, many: &str, limit: f64| {
        ui_count("panels", key, &crate::shell::locale(), limit).unwrap_or_else(|| {
            if limit == 1.0 { one } else { many }.replace("{count}", &number_text(limit))
        })
    };
    let mut found = Vec::new();
    if let Some(&minimum) = settings.min_children.value() {
        found.push(Limit {
            label: layers(
                "slotMinimumLayers",
                "At least {count} layer",
                "At least {count} layers",
                minimum,
            ),
            met: count >= minimum,
        });
    }
    if let Some(&maximum) = settings.max_children.value() {
        found.push(Limit {
            label: layers(
                "slotMaximumLayers",
                "At most {count} layer",
                "At most {count} layers",
                maximum,
            ),
            met: count <= maximum,
        });
    }
    let mut offending = Vec::new();
    if settings.allow_preferred_values_only {
        offending = graph.non_preferred_layers(definition, content);
        found.push(Limit {
            label: tr("panels", "slotPreferredOnly", "Preferred instances only").to_owned(),
            met: offending.is_empty(),
        });
    }
    (found, offending)
}

fn is_slot(definition: &ComponentPropertyDefinition) -> bool {
    definition.type_ == ComponentPropertyType::Slot
}

/// The slots of the selected instance.
pub(super) fn instance_rows(view: &View<'_>, instance: &SceneNode) -> Vec<CompRow> {
    let frames = view.graph.instance_slot_frames(instance);
    let mut rows = Vec::new();
    for definition in view.graph.component_property_definitions(instance) {
        if !is_slot(&definition) {
            continue;
        }
        let Some(frame) = frames
            .iter()
            .filter_map(|id| view.graph.node(id))
            .find(|frame| slot_property_id(frame).as_ref() == Some(&definition.id))
        else {
            continue;
        };
        let content: Vec<&SceneNode> = children(view.graph, frame).collect();
        let modified = view.graph.owns_slot_content(frame, Some(&definition.id));
        let (limits, _) = limits(view.graph, &definition, &content);
        let name = definition.name.spelled();
        let args = [node_id(frame).spelled(), definition.id.spelled()];
        let ids = [args[0].as_str(), args[1].as_str()];
        let above = if rows.is_empty() { 0.0 } else { 4.0 };
        rows.push(gap(row("label", "", name.as_str()), above));
        let mut slot = row("slot", args.join(&super::SEP.to_string()), name);
        slot.value = if modified {
            tr("panels", "slotModified", "Modified")
        } else {
            tr("panels", "slotDefault", "Default")
        }
        .into();
        slot.on = modified;
        slot.detail = tr_count(
            "panels",
            "slotItemCount",
            content.len(),
            "{count} item",
            "{count} items",
        )
        .into();
        rows.push(slot);
        if !limits.is_empty() {
            let mut chip = row(
                "slot-limits",
                id_of("slot-limits", &ids),
                tr_count(
                    "panels",
                    "slotLimitCount",
                    limits.len(),
                    "{count} limit",
                    "{count} limits",
                ),
            );
            chip.invalid = limits.iter().any(|limit| !limit.met);
            rows.push(gap(chip, 6.0));
        }
    }
    rows
}

/// A slot frame of the selected instance and the property it stands for.
fn frame_of<'a>(
    view: &View<'a>,
    frame: &str,
    property: &str,
) -> Option<(&'a SceneNode, ComponentPropertyDefinition)> {
    let definition = view
        .graph
        .component_property_definitions(view.single()?)
        .into_iter()
        .find(|definition| definition.id == js(property))?;
    Some((view.graph.node(&js(frame))?, definition))
}

pub(super) fn limits_form(view: &View<'_>, frame: &str, property: &str) -> Option<FormView> {
    let (node, definition) = frame_of(view, frame, property)?;
    let content: Vec<&SceneNode> = children(view.graph, node).collect();
    let (limits, offending) = limits(view.graph, &definition, &content);
    if limits.is_empty() {
        return None;
    }
    let issues = limits.iter().filter(|limit| !limit.met).count();
    let mut rows = Vec::new();
    for limit in limits {
        let mut line = row("limit", "", limit.label);
        line.on = limit.met;
        rows.push(gap(line, if rows.is_empty() { 0.0 } else { 10.0 }));
    }
    if !offending.is_empty() {
        let mut found = row(
            "note",
            "",
            tr_count(
                "panels",
                "slotNonPreferredFound",
                offending.len(),
                "{count} layer is not preferred",
                "{count} layers are not preferred",
            ),
        );
        found.inset = 22.0;
        rows.push(found);
        let mut select = row(
            "button",
            id_of("slot-layers", &[frame, property]),
            tr("panels", "selectLayers", "Select layers"),
        );
        select.tone = -1;
        select.on = true;
        select.inset = 22.0;
        rows.push(gap(select, 4.0));
    }
    let mut form = FormView::new(tr("panels", "slotLimits", "Slot limits"), rows);
    if issues > 0 {
        form.note = tr_count(
            "panels",
            "slotLimitIssueCount",
            issues,
            "{count} issue",
            "{count} issues",
        );
    }
    Some(form)
}

/// What a slot's ⋯ offers.
pub(super) fn actions_menu(
    view: &View<'_>,
    frame: &str,
    property: &str,
) -> Option<Vec<CompMenuItem>> {
    let (node, definition) = frame_of(view, frame, property)?;
    let mut reset = menu_item(
        id_of("slot-reset", &[frame]),
        tr("panels", "resetSlot", "Reset slot"),
        "rotate-ccw",
    );
    reset.enabled = view.graph.owns_slot_content(node, Some(&definition.id));
    let mut clear = menu_item(
        id_of("slot-clear", &[frame]),
        tr("panels", "deleteSlotContents", "Delete contents"),
        "trash",
    );
    clear.enabled = children(view.graph, node).next().is_some();
    Some(vec![reset, clear])
}

/// A component a slot can take.
pub(super) struct Candidate {
    pub(super) id: JsString,
    pub(super) name: String,
    pub(super) preferred: bool,
    /// The page it is on.
    pub(super) source: String,
}

fn page_name(graph: &Graph, node: &SceneNode) -> String {
    let mut current = Some(node);
    while let Some(node) = current {
        if kind(node) == "CANVAS" {
            return name_of(node);
        }
        current = parent_id(node).and_then(|parent| graph.node(parent));
    }
    String::new()
}

/// The components a slot can take, its preferred ones first.
fn candidates(graph: &Graph, definition: &ComponentPropertyDefinition) -> Vec<Candidate> {
    let preferred = definition
        .preferred_values
        .value()
        .map_or(&[][..], Vec::as_slice);
    let mut list: Vec<Candidate> = graph
        .nodes()
        .filter(|node| kind(node) == "COMPONENT")
        .map(|node| Candidate {
            id: node_id(node),
            name: name_of(node),
            preferred: is_preferred_component(Some(node), preferred),
            source: page_name(graph, node),
        })
        .collect();
    list.sort_by(|a, b| {
        b.preferred
            .cmp(&a.preferred)
            .then_with(|| compare(&a.name, &b.name))
    });
    list
}

/// What Add instances lists for a slot, and whether only its preferred components fit.
pub(super) fn addable(
    view: &View<'_>,
    frame: &str,
    property: &str,
) -> Option<(Vec<Candidate>, bool)> {
    let (_, definition) = frame_of(view, frame, property)?;
    let only = definition
        .slot_settings
        .value()
        .is_some_and(|settings| settings.allow_preferred_values_only);
    Some((candidates(view.graph, &definition), only))
}

// -- a component's definitions ----------------------------------------------------------------

/// What the section is about: the component, and the slot or plain frame selected in it.
struct Target<'a> {
    owner: &'a SceneNode,
    /// The selected frame's own slot; `None` with a frame that is no slot yet.
    frame: Option<Option<JsString>>,
}

fn target<'a>(view: &View<'a>) -> Option<Target<'a>> {
    let node = view.single()?;
    if kind(node) == "COMPONENT" {
        return Some(Target {
            owner: view.graph.node(&view.graph.property_owner(node))?,
            frame: None,
        });
    }
    let owner = view.graph.node(&view.graph.slot_owner(node)?)?;
    let property = slot_property_id(node);
    if property.is_none() && !view.graph.can_create_slot(node) {
        return None;
    }
    Some(Target {
        owner,
        frame: Some(property),
    })
}

impl<'a> Target<'a> {
    fn slots(&self) -> impl Iterator<Item = &'a ComponentPropertyDefinition> {
        let frame = self.frame.clone();
        definitions(self.owner)
            .iter()
            .filter(|definition| is_slot(definition))
            .filter(move |definition| match &frame {
                Some(property) => property.as_ref() == Some(&definition.id),
                None => true,
            })
    }

    fn slot(&self, id: &str) -> Option<&'a ComponentPropertyDefinition> {
        self.slots().find(|definition| definition.id == js(id))
    }
}

pub(super) fn section(view: &View<'_>, state: &CompState) -> Option<Vec<CompRow>> {
    let target = target(view)?;
    let mut rows = Vec::new();
    if target.frame == Some(None) {
        let mut create = row(
            "button",
            "slot-create",
            tr("panels", "createSlot", "Create slot"),
        );
        create.icon = icon("square-dashed");
        create.tone = 2;
        create.on = true;
        rows.push(create);
    }
    for definition in target.slots() {
        let id = definition.id.spelled();
        let mut line = row("slot-definition", id.as_str(), definition.name.spelled());
        line.value = definition.name.spelled().into();
        line.open = state.form == Some(Form::SlotSettings(id));
        rows.push(gap(line, if rows.is_empty() { 0.0 } else { 6.0 }));
    }
    (!rows.is_empty()).then_some(rows)
}

pub(super) fn settings_form(view: &View<'_>, id: &str) -> Option<FormView> {
    let definition = target(view)?.slot(id)?;
    let settings = definition.slot_settings.value();
    let limit = |value: Option<&f64>| value.map(|value| number_text(*value)).unwrap_or_default();
    let mut rows = vec![row("label", "", tr("panels", "description", "Description"))];
    let mut description = row(
        "area-small",
        id_of("slot-description", &[id]),
        tr("panels", "description", "Description"),
    );
    description.value = definition
        .description
        .value()
        .map(JsString::spelled)
        .unwrap_or_default()
        .into();
    rows.push(description);
    let mut limits = row(
        "pair",
        id_of("slot-minimum", &[id]),
        tr("panels", "slotMinimum", "Minimum layers"),
    );
    limits.value = limit(settings.and_then(|settings| settings.min_children.value())).into();
    limits.second = crate::CompCell {
        id: id_of("slot-maximum", &[id]).into(),
        label: tr("panels", "slotMaximum", "Maximum layers").into(),
        name: tr("panels", "slotMaximum", "Maximum layers").into(),
        value: limit(settings.and_then(|settings| settings.max_children.value())).into(),
    };
    rows.push(gap(limits, 12.0));
    rows.push(gap(
        row("label", "", tr("panels", "preferredInstances", "Preferred")),
        12.0,
    ));
    let preferred: Vec<Candidate> = candidates(view.graph, definition)
        .into_iter()
        .filter(|candidate| candidate.preferred)
        .collect();
    for (index, candidate) in preferred.iter().enumerate() {
        let line = row(
            "preferred",
            id_of("slot-unprefer", &[id, &candidate.id.spelled()]),
            candidate.name.as_str(),
        );
        rows.push(gap(line, if index == 0 { 0.0 } else { 2.0 }));
    }
    let mut add = row(
        "button",
        id_of("slot-prefer", &[id]),
        tr("panels", "addPreferredInstances", "Add preferred instances"),
    );
    add.icon = icon("plus");
    add.tone = 3;
    add.on = true;
    add.open = true;
    rows.push(gap(add, 6.0));
    let mut only = row(
        "wide-switch",
        id_of("slot-only", &[id]),
        tr("panels", "slotPreferredOnly", "Preferred instances only"),
    );
    only.detail = tr("panels", "slotPreferredOnly", "Preferred instances only").into();
    only.on = settings.is_some_and(|settings| settings.allow_preferred_values_only);
    rows.push(gap(only, 12.0));
    let mut form = FormView::new(definition.name.spelled(), rows);
    form.icon = Some((icon("square-dashed"), 2));
    Some(form)
}

/// The components a slot does not prefer yet.
pub(super) fn preferable(view: &View<'_>, id: &str) -> Option<Vec<Candidate>> {
    let definition = target(view)?.slot(id)?;
    Some(
        candidates(view.graph, definition)
            .into_iter()
            .filter(|candidate| !candidate.preferred)
            .collect(),
    )
}

/// A limit field: a whole number of layers, or none when it is empty (`Number.parseInt`).
fn limit_of(text: &str) -> Option<f64> {
    let digits: String = text
        .trim()
        .trim_start_matches('+')
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

impl Shell {
    /// The component that holds a slot, and the slot.
    fn comp_slot(&self, id: &str) -> Option<(JsString, ComponentPropertyDefinition)> {
        self.comp_read(|view, _| {
            let target = target(view)?;
            Some((node_id(target.owner), target.slot(id)?.clone()))
        })
    }

    fn comp_update_slot(&self, id: &str, patch: &SlotPropertyPatch) {
        if let Some((owner, _)) = self.comp_slot(id) {
            self.comp_edit(|editor, graph| editor.update_slot(graph, &owner, &js(id), patch));
        }
    }

    pub(super) fn comp_rename_slot(&self, id: &str, text: &str) {
        let name = text.trim();
        if !name.is_empty() {
            self.comp_update_slot(
                id,
                &SlotPropertyPatch {
                    name: Some(js(name)),
                    ..SlotPropertyPatch::default()
                },
            );
        }
    }

    pub(super) fn comp_describe_slot(&self, id: &str, text: &str) {
        let Some((_, definition)) = self.comp_slot(id) else {
            return;
        };
        let text = js(text.trim());
        if definition.description.value().cloned().unwrap_or_default() != text {
            self.comp_update_slot(
                id,
                &SlotPropertyPatch {
                    description: Some(text),
                    ..SlotPropertyPatch::default()
                },
            );
        }
    }

    /// Sets a slot's limits; an empty field has none.
    pub(super) fn comp_limit_slot(&self, id: &str, minimum: Option<&str>, maximum: Option<&str>) {
        let Some((_, definition)) = self.comp_slot(id) else {
            return;
        };
        let held = definition.slot_settings.value();
        let limit = |typed: Option<&str>, held: Option<&f64>| {
            let limit = match typed {
                Some(text) => limit_of(text),
                None => held.copied(),
            };
            Some(limit.map_or(Slot::Undefined, Slot::Value))
        };
        self.comp_update_slot(
            id,
            &SlotPropertyPatch {
                slot_settings: Some(SlotSettingsPatch {
                    min_children: limit(minimum, held.and_then(|held| held.min_children.value())),
                    max_children: limit(maximum, held.and_then(|held| held.max_children.value())),
                    ..SlotSettingsPatch::default()
                }),
                ..SlotPropertyPatch::default()
            },
        );
    }

    pub(super) fn comp_toggle_preferred_only(&self, id: &str) {
        let Some((_, definition)) = self.comp_slot(id) else {
            return;
        };
        let only = definition
            .slot_settings
            .value()
            .is_some_and(|settings| settings.allow_preferred_values_only);
        self.comp_update_slot(
            id,
            &SlotPropertyPatch {
                slot_settings: Some(SlotSettingsPatch {
                    allow_preferred_values_only: Some(!only),
                    ..SlotSettingsPatch::default()
                }),
                ..SlotPropertyPatch::default()
            },
        );
    }

    /// Adds a component to a slot's preferred ones, by its key when it has one, or takes it out.
    pub(super) fn comp_prefer(&self, id: &str, component: &str, preferred: bool) {
        let Some((_, definition)) = self.comp_slot(id) else {
            return;
        };
        let Some((key, library)) = self.comp_read(|view, _| {
            let node = view.graph.node(&js(component))?;
            Some((
                node.component_key.value().and_then(Option::as_ref).cloned(),
                node.source_library_key
                    .value()
                    .and_then(Option::as_ref)
                    .cloned(),
            ))
        }) else {
            return;
        };
        let names = [Some(js(component)), key.clone(), library];
        let mut values = definition
            .preferred_values
            .value()
            .cloned()
            .unwrap_or_default();
        values.retain(|value| !names.iter().flatten().any(|name| name == value));
        if preferred {
            values.push(key.unwrap_or_else(|| js(component)));
        }
        self.comp_update_slot(
            id,
            &SlotPropertyPatch {
                preferred_values: Some(values),
                ..SlotPropertyPatch::default()
            },
        );
    }

    pub(super) fn comp_remove_slot(&self, id: &str) {
        if let Some((owner, _)) = self.comp_slot(id) {
            self.comp_edit(|editor, graph| editor.remove_slot(graph, &owner, &js(id)));
        }
    }

    /// Selects the layers a slot's preferred-only limit refuses.
    pub(super) fn comp_select_offending(&self, frame: &str, property: &str) {
        let ids = self.comp_read(|view, _| {
            let (node, definition) = frame_of(view, frame, property)?;
            let content: Vec<&SceneNode> = children(view.graph, node).collect();
            Some(limits(view.graph, &definition, &content).1)
        });
        if let Some(ids) = ids {
            self.comp_edit(|editor, graph| editor.select(graph, &ids, false));
        }
    }
}
