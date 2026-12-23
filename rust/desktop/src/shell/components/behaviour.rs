//! How a component behaves (`BehaviourSection.vue`, `BehaviourRow.vue`, `BehaviourStates.vue`,
//! `controls/behaviour/use.ts`): the control it acts as, the properties that hold its values,
//! the slots that are its parts, and the variants that draw its states.

use crate::shell::language::{fill as fill_slots, tr};
use js_value::{JsObject, JsValue};
use scene_graph::scene::behaviours::{
    BehaviourContract, DEFAULT_NUMBER_SETTINGS, behaviour_contract, empty_behaviour,
    guess_interaction_states, guess_on_off, is_number_range, read_behaviour,
};
use scene_graph::types::{ComponentPropertyDefinition, ComponentPropertyType, JsString, SceneNode};

use super::picker::Item;
use super::{Choice, Choices, CompState, View, gap, id_of, js, node_id, parts, row};
use crate::CompCell;
use crate::CompRow;
use crate::shell::panels::number_text;
use crate::shell::{Shell, text_or};

/// The controls a component can act as: id, name, and what it does.
pub(super) fn kinds() -> [(&'static str, &'static str, &'static str); 15] {
    [
        (
            "button",
            tr("panels", "behaviourButton", "Button"),
            tr(
                "panels",
                "behaviourButtonDescription",
                "Shows hover, pressed, focus, and disabled states",
            ),
        ),
        (
            "textField",
            tr("panels", "behaviourTextField", "Text field"),
            tr(
                "panels",
                "behaviourTextFieldDescription",
                "Takes one line of typing",
            ),
        ),
        (
            "textarea",
            tr("panels", "behaviourTextarea", "Textarea"),
            tr(
                "panels",
                "behaviourTextareaDescription",
                "Takes several lines of typing",
            ),
        ),
        (
            "numberField",
            tr("panels", "behaviourNumberField", "Number field"),
            tr(
                "panels",
                "behaviourNumberFieldDescription",
                "Steps and types a number",
            ),
        ),
        (
            "toggle",
            tr("panels", "behaviourToggle", "Toggle"),
            tr("panels", "behaviourToggleDescription", "Presses in and out"),
        ),
        (
            "switch",
            tr("panels", "behaviourSwitch", "Switch"),
            tr(
                "panels",
                "behaviourSwitchDescription",
                "Toggles between on and off",
            ),
        ),
        (
            "checkbox",
            tr("panels", "behaviourCheckbox", "Checkbox"),
            tr(
                "panels",
                "behaviourCheckboxDescription",
                "Checks and unchecks",
            ),
        ),
        (
            "radio",
            tr("panels", "behaviourRadio", "Radio"),
            tr(
                "panels",
                "behaviourRadioDescription",
                "Turns on within its radio group",
            ),
        ),
        (
            "radioGroup",
            tr("panels", "behaviourRadioGroup", "Radio group"),
            tr(
                "panels",
                "behaviourRadioGroupDescription",
                "Turns on one of its radios",
            ),
        ),
        (
            "toggleGroup",
            tr("panels", "behaviourToggleGroup", "Toggle group"),
            tr(
                "panels",
                "behaviourToggleGroupDescription",
                "Turns on at most one of its toggles",
            ),
        ),
        (
            "slider",
            tr("panels", "behaviourSlider", "Slider"),
            tr(
                "panels",
                "behaviourSliderDescription",
                "Drags a thumb along a track",
            ),
        ),
        (
            "progress",
            tr("panels", "behaviourProgress", "Progress"),
            tr(
                "panels",
                "behaviourProgressDescription",
                "Fills a track up to a value",
            ),
        ),
        (
            "tabs",
            tr("panels", "behaviourTabs", "Tabs"),
            tr(
                "panels",
                "behaviourTabsDescription",
                "Shows one panel at a time",
            ),
        ),
        (
            "collapsible",
            tr("panels", "behaviourCollapsible", "Collapsible"),
            tr(
                "panels",
                "behaviourCollapsibleDescription",
                "Shows and hides its content",
            ),
        ),
        (
            "accordion",
            tr("panels", "behaviourAccordion", "Accordion"),
            tr(
                "panels",
                "behaviourAccordionDescription",
                "Opens one of its collapsibles at a time",
            ),
        ),
    ]
}

fn state_names() -> [(&'static str, &'static str); 5] {
    [
        ("rest", tr("panels", "behaviourStateRest", "Default")),
        ("hover", tr("panels", "behaviourStateHover", "Hover")),
        ("pressed", tr("panels", "behaviourStatePressed", "Pressed")),
        ("focus", tr("panels", "behaviourStateFocus", "Focus")),
        (
            "disabled",
            tr("panels", "behaviourStateDisabled", "Disabled"),
        ),
    ]
}

fn number_names() -> [(&'static str, &'static str); 4] {
    [
        ("min", tr("panels", "behaviourMin", "Min")),
        ("max", tr("panels", "behaviourMax", "Max")),
        ("step", tr("panels", "behaviourStep", "Step")),
        ("default", tr("panels", "behaviourStart", "Start")),
    ]
}

fn kind_label(kind: &str) -> &'static str {
    kinds()
        .iter()
        .find(|(id, _, _)| *id == kind)
        .map_or("", |(_, label, _)| label)
}

fn value_label(kind: &str, id: &str) -> String {
    let main = match (id, kind) {
        ("value", "switch" | "checkbox" | "radio") => tr("panels", "behaviourChecked", "Checked"),
        ("value", "toggle") => tr("panels", "behaviourPressed", "Pressed"),
        ("value" | "text", "textField" | "textarea") | ("text", _) => {
            tr("panels", "behaviourText", "Text")
        }
        ("value", _) => tr("panels", "behaviourValue", "Value"),
        ("open", _) => tr("panels", "behaviourOpen", "Open"),
        ("filled", _) => tr("panels", "behaviourFilled", "Filled"),
        ("disabled", _) => tr("panels", "behaviourDisabled", "Disabled"),
        _ => id,
    };
    main.to_owned()
}

fn part_label(id: &str) -> String {
    let mut letters = id.chars();
    let name: String = letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default();
    text_or("panels", &format!("behaviour{name}"), &name)
}

/// `Intl.ListFormat` with `conjunction`.
fn listed(names: &[String]) -> String {
    let (comma, two, last_of_many) = match crate::shell::locale().as_str() {
        "de" => (", ", " und ", " und "),
        "es" => (", ", " y ", " y "),
        "fr" => (", ", " et ", " et "),
        "id" => (", ", " dan ", ", dan "),
        "it" => (", ", " e ", " e "),
        "ja" => ("、", "、", "、"),
        "pl" => (", ", " i ", " i "),
        "ru" => (", ", " и ", " и "),
        "zh-CN" => ("、", "和", "和"),
        _ => (", ", " and ", ", and "),
    };
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => format!("{first}{two}{second}"),
        [most @ .., last] => format!("{}{last_of_many}{last}", most.join(comma)),
    }
}

fn text(value: Option<&JsValue>) -> Option<String> {
    match value {
        Some(JsValue::String(units)) => Some(JsString(units.clone()).spelled()),
        _ => None,
    }
}

fn number(value: Option<&JsValue>) -> Option<f64> {
    match value {
        Some(JsValue::Number(number)) => Some(*number),
        _ => None,
    }
}

fn object<'v>(value: &'v JsValue, key: &str) -> Option<&'v JsObject> {
    match value {
        JsValue::Object(object) => match object.get(key) {
            Some(JsValue::Object(found)) => Some(found),
            _ => None,
        },
        _ => None,
    }
}

fn entry<'v>(value: &'v JsValue, list: &str, id: &str) -> Option<&'v JsObject> {
    match object(value, list)?.get(id) {
        Some(JsValue::Object(found)) => Some(found),
        _ => None,
    }
}

/// The section's component, its behaviour, and the properties it can bind.
struct Behaviour<'a> {
    owner: &'a SceneNode,
    value: JsValue,
    kind: String,
    contract: BehaviourContract,
    properties: Vec<&'a ComponentPropertyDefinition>,
}

fn owner_of<'a>(view: &View<'a>) -> Option<&'a SceneNode> {
    view.graph.behaviour_owner(view.single()?)
}

/// A row of the section: a value of the control, or one of its parts.
struct Line {
    id: &'static str,
    /// `part`, or the value's type.
    type_: &'static str,
    label: String,
    required: bool,
    bound: Option<String>,
}

impl<'a> Behaviour<'a> {
    fn of(view: &View<'a>) -> Option<Self> {
        let owner = owner_of(view)?;
        let value = read_behaviour(owner)?;
        let JsValue::Object(fields) = &value else {
            return None;
        };
        let kind = text(fields.get("kind"))?;
        Some(Self {
            owner,
            contract: behaviour_contract(&kind)?,
            properties: view.graph.behaviour_properties(owner),
            kind,
            value,
        })
    }

    fn options(&self, types: &[ComponentPropertyType]) -> Vec<&'a ComponentPropertyDefinition> {
        self.properties
            .iter()
            .copied()
            .filter(|definition| types.contains(&definition.type_))
            .collect()
    }

    /// The properties, or the slots no other part uses, a row can bind.
    fn choices(&self, line: &Line) -> Vec<&'a ComponentPropertyDefinition> {
        match line.type_ {
            "boolean" => self.options(&[
                ComponentPropertyType::Variant,
                ComponentPropertyType::Boolean,
            ]),
            "text" => self.options(&[ComponentPropertyType::Text]),
            "part" => {
                let parts = object(&self.value, "parts");
                let others: Vec<String> = self
                    .contract
                    .parts
                    .iter()
                    .filter(|part| part.id != line.id)
                    .filter_map(|part| text(parts.and_then(|parts| parts.get(part.id))))
                    .collect();
                self.options(&[ComponentPropertyType::Slot])
                    .into_iter()
                    .filter(|slot| !others.contains(&slot.id.spelled()))
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn lines(&self) -> Vec<Line> {
        let values = self.contract.values.iter().filter_map(|value| {
            let list = match value.type_ {
                "boolean" => "booleans",
                "text" => "texts",
                "number" => "",
                _ => return None,
            };
            Some(Line {
                id: value.id,
                type_: value.type_,
                label: value_label(&self.kind, value.id),
                required: value.required,
                bound: entry(&self.value, list, value.id)
                    .and_then(|binding| text(binding.get("propertyId"))),
            })
        });
        let parts = self.contract.parts.iter().map(|part| Line {
            id: part.id,
            type_: "part",
            label: part_label(part.id),
            required: part.required,
            bound: text(object(&self.value, "parts").and_then(|parts| parts.get(part.id))),
        });
        values
            .chain(parts)
            // An unbound Disabled leaves its look to the states, unless something can hold it.
            .filter(|line| {
                line.id != "disabled"
                    || line.type_ == "number"
                    || line.bound.is_some()
                    || (!self.choices(line).is_empty() && self.state("disabled").is_none())
            })
            .collect()
    }

    fn state(&self, state: &str) -> Option<String> {
        text(object(&self.value, "states")?.get(state)).filter(|value| !value.is_empty())
    }

    fn states_property(&self) -> Option<&'a ComponentPropertyDefinition> {
        let id = text(object(&self.value, "states")?.get("propertyId"))?;
        self.property(&id)
    }

    fn property(&self, id: &str) -> Option<&'a ComponentPropertyDefinition> {
        self.properties
            .iter()
            .copied()
            .find(|definition| definition.id == js(id))
    }

    fn missing_label(&self, id: &str) -> String {
        if self.contract.parts.iter().any(|part| part.id == id) {
            part_label(id)
        } else if id == "states" {
            tr("panels", "behaviourStates", "States").to_owned()
        } else {
            value_label(&self.kind, id)
        }
    }

    fn numbers(&self, id: &str) -> [f64; 4] {
        let held = entry(&self.value, "numbers", id);
        let (min, max, step, start) = DEFAULT_NUMBER_SETTINGS;
        let mut settings = [min, max, step, start];
        for (index, (field, _)) in number_names().iter().enumerate() {
            if let Some(value) = number(held.and_then(|held| held.get(*field))) {
                settings[index] = value;
            }
        }
        settings
    }
}

fn values_of(definition: &ComponentPropertyDefinition) -> Vec<String> {
    definition
        .variant_options
        .value()
        .into_iter()
        .flatten()
        .map(JsString::spelled)
        .collect()
}

/// A picker of what a row can bind, or, without anything, the button that creates it.
fn binding_row(behaviour: &Behaviour<'_>, line: &Line) -> CompRow {
    let missing = line.required && line.bound.is_none();
    if behaviour.choices(line).is_empty() {
        let mut create = row(
            "dashed",
            id_of("behaviour-create", &[line.type_, line.id]),
            create_label(line.type_, &line.label),
        );
        create.invalid = line.required;
        return create;
    }
    let mut picker = row(
        "wide-picker",
        id_of("behaviour", &[line.type_, line.id]),
        line.label.as_str(),
    );
    picker.value = line
        .bound
        .as_deref()
        .and_then(|id| behaviour.property(id))
        .map(|definition| definition.name.spelled())
        .unwrap_or_default()
        .into();
    picker.placeholder = if line.type_ == "part" {
        tr("panels", "behaviourChooseSlot", "Choose slot")
    } else {
        tr("panels", "behaviourChooseProperty", "Choose property")
    }
    .into();
    picker.invalid = missing;
    picker
}

fn create_label(type_: &str, label: &str) -> String {
    match type_ {
        "part" => fill_slots(
            tr("panels", "behaviourAddSlot", "Add {name} slot"),
            &[("name", label)],
        ),
        "text" => tr("panels", "behaviourAddTextLayer", "Add text layer").to_owned(),
        "states" => tr("panels", "behaviourAddStates", "Add state variants").to_owned(),
        _ => tr("panels", "behaviourAddVariants", "Add Off and On variants").to_owned(),
    }
}

/// Two selects beside each other.
fn select_pair(first: CompCell, second: Option<CompCell>) -> CompRow {
    let mut pair = row("selects", first.id, first.label);
    pair.detail = first.name;
    pair.value = first.value;
    pair.second = second.unwrap_or_default();
    pair
}

fn line_rows(behaviour: &Behaviour<'_>, line: &Line, above: f32, rows: &mut Vec<CompRow>) {
    let mut label = row("label", "", line.label.as_str());
    label.invalid = line.type_ != "number" && line.required && line.bound.is_none();
    rows.push(gap(label, above));
    if line.type_ == "number" {
        let held = behaviour.numbers(line.id);
        let cell = |index: usize| {
            let (field, label) = number_names()[index];
            CompCell {
                id: id_of("beh-num", &[line.id, field]).into(),
                label: label.into(),
                name: label.into(),
                value: number_text(held[index]).into(),
            }
        };
        for (index, above) in [(0, 0.0), (2, 4.0)] {
            let first = cell(index);
            let mut pair = row("numbers", first.id, first.label);
            pair.value = first.value;
            pair.second = cell(index + 1);
            rows.push(gap(pair, above));
        }
        return;
    }
    rows.push(binding_row(behaviour, line));
    let Some(property) = line.bound.as_deref().and_then(|id| behaviour.property(id)) else {
        return;
    };
    if line.type_ != "boolean" || values_of(property).is_empty() {
        return;
    }
    let mapping = entry(&behaviour.value, "booleans", line.id);
    let side = |key: &str, label: &str| CompCell {
        id: id_of("behaviour-map", &[line.id, key]).into(),
        label: label.into(),
        name: fill_slots(
            tr("panels", "behaviourValueField", "{value}: {side}"),
            &[("value", &line.label), ("side", label)],
        )
        .into(),
        value: text(mapping.and_then(|mapping| mapping.get(key)))
            .unwrap_or_default()
            .into(),
    };
    rows.push(gap(
        select_pair(
            side("on", tr("panels", "behaviourOnValue", "On")),
            Some(side("off", "Off")),
        ),
        12.0,
    ));
}

fn state_rows(behaviour: &Behaviour<'_>, above: f32, rows: &mut Vec<CompRow>) {
    rows.push(gap(
        row("note", "", tr("panels", "behaviourStates", "States")),
        above,
    ));
    if behaviour
        .options(&[ComponentPropertyType::Variant])
        .is_empty()
    {
        rows.push(gap(
            row(
                "note",
                "",
                tr(
                    "panels",
                    "behaviourStatesHint",
                    "Hover, pressed, focus, and disabled looks are drawn as variants.",
                ),
            ),
            6.0,
        ));
        rows.push(gap(
            row(
                "dashed",
                id_of("behaviour-create", &["states", "states"]),
                create_label("states", ""),
            ),
            6.0,
        ));
        return;
    }
    let bound = behaviour.states_property();
    let mut picker = row(
        "wide-picker",
        id_of("behaviour", &["states", "states"]),
        tr("panels", "behaviourStates", "States"),
    );
    picker.placeholder = tr("panels", "behaviourChooseProperty", "Choose property").into();
    picker.value = bound
        .map(|definition| definition.name.spelled())
        .unwrap_or_default()
        .into();
    rows.push(gap(picker, 6.0));
    if bound.is_none() {
        return;
    }
    let cell = |(id, label): &(&str, &str)| CompCell {
        id: id_of("behaviour-state", &[id]).into(),
        label: (*label).into(),
        name: fill_slots(
            tr("panels", "behaviourStateField", "{state} state"),
            &[("state", label)],
        )
        .into(),
        value: behaviour
            .state(id)
            .unwrap_or_else(|| tr("panels", "behaviourStateUnset", "None").to_owned())
            .into(),
    };
    for pair in state_names().chunks(2) {
        if let [first, rest @ ..] = pair {
            rows.push(gap(select_pair(cell(first), rest.first().map(cell)), 6.0));
        }
    }
}

pub(super) fn section(view: &View<'_>, state: &CompState) -> Option<(bool, Vec<CompRow>)> {
    owner_of(view)?;
    let Some(behaviour) = Behaviour::of(view) else {
        return Some((false, Vec::new()));
    };
    let missing: Vec<String> = view
        .graph
        .missing_bindings(behaviour.owner, &behaviour.value)
        .into_iter()
        .map(|id| behaviour.missing_label(id))
        .collect();
    let mut head = row("behaviour", "", kind_label(&behaviour.kind));
    head.on = missing.is_empty();
    let mut rows = vec![head];
    if !missing.is_empty() {
        let needed = fill_slots(
            tr("panels", "behaviourNextStep", "Still needed: {names}."),
            &[("names", &listed(&missing))],
        );
        rows.push(gap(row("needed", "", needed), 8.0));
    }
    let lines = behaviour.lines();
    let states_first = behaviour.states_property().is_some()
        || !lines
            .iter()
            .any(|line| line.type_ != "number" && line.required);
    let (first, more): (Vec<&Line>, Vec<&Line>) = lines
        .iter()
        .partition(|line| line.type_ == "number" || line.required || line.bound.is_some());
    for line in first {
        line_rows(&behaviour, line, 8.0, &mut rows);
    }
    if states_first {
        state_rows(&behaviour, 8.0, &mut rows);
    }
    if !more.is_empty() || !states_first {
        let mut fold = row(
            "more",
            "more",
            tr("panels", "behaviourMoreOptions", "More options"),
        );
        fold.on = state.more_open;
        rows.push(gap(fold, 8.0));
        if state.more_open {
            for line in more {
                line_rows(&behaviour, line, 8.0, &mut rows);
            }
            if !states_first {
                state_rows(&behaviour, 8.0, &mut rows);
            }
        }
    }
    Some((true, rows))
}

/// What the picker of a row lists, and the choice it has now.
pub(super) struct Bindable {
    pub(super) label: String,
    pub(super) items: Vec<Item>,
    pub(super) current: Option<String>,
    pub(super) empty: &'static str,
    /// The action under the list; the states have none.
    pub(super) create: Option<(String, String)>,
}

pub(super) fn bindable(view: &View<'_>, type_: &str, id: &str) -> Option<Bindable> {
    let behaviour = Behaviour::of(view)?;
    let item = |definition: &&ComponentPropertyDefinition| {
        Item::new(definition.id.spelled(), definition.name.spelled())
    };
    if type_ == "states" {
        return Some(Bindable {
            label: tr("panels", "behaviourStates", "States").to_owned(),
            items: behaviour
                .options(&[ComponentPropertyType::Variant])
                .iter()
                .map(item)
                .collect(),
            current: behaviour
                .states_property()
                .map(|definition| definition.id.spelled()),
            empty: tr("panels", "noComponentProperties", "No properties found"),
            create: None,
        });
    }
    let line = behaviour
        .lines()
        .into_iter()
        .find(|line| line.type_ == type_ && line.id == id)?;
    Some(Bindable {
        items: behaviour.choices(&line).iter().map(item).collect(),
        current: line.bound.clone(),
        empty: if type_ == "part" {
            tr(
                "panels",
                "behaviourNoSlots",
                "No slots yet; make one with Create slot",
            )
        } else {
            tr("panels", "noComponentProperties", "No properties found")
        },
        create: Some((
            id_of("behaviour-create", &[type_, id]),
            create_label(type_, &line.label),
        )),
        label: line.label,
    })
}

/// The variant values that can mean on, or off.
pub(super) fn map_list(view: &View<'_>, id: &str, side: &str) -> Option<Choices> {
    let behaviour = Behaviour::of(view)?;
    let mapping = entry(&behaviour.value, "booleans", id)?;
    let property = behaviour.property(&text(mapping.get("propertyId"))?)?;
    Some(Choices {
        label: fill_slots(
            tr("panels", "behaviourValueField", "{value}: {side}"),
            &[
                ("value", &value_label(&behaviour.kind, id)),
                (
                    "side",
                    if side == "on" {
                        tr("panels", "behaviourOnValue", "On")
                    } else {
                        tr("panels", "behaviourOffValue", "Off")
                    },
                ),
            ],
        ),
        options: values_of(property)
            .into_iter()
            .map(|value| Choice::new(value.clone(), value))
            .collect(),
        current: text(mapping.get(side)),
    })
}

/// The variant values that can draw a state; the first leaves it to the default look.
pub(super) fn state_list(view: &View<'_>, state: &str) -> Option<Choices> {
    let behaviour = Behaviour::of(view)?;
    let property = behaviour.states_property()?;
    let (_, label) = state_names().into_iter().find(|(id, _)| *id == state)?;
    let mut options = vec![Choice::new("", tr("panels", "behaviourStateUnset", "None"))];
    options.extend(
        values_of(property)
            .into_iter()
            .map(|value| Choice::new(value.clone(), value)),
    );
    Some(Choices {
        label: fill_slots(
            tr("panels", "behaviourStateField", "{state} state"),
            &[("state", label)],
        ),
        options,
        current: Some(behaviour.state(state).unwrap_or_default()),
    })
}

/// The entry `id` of the record `list`, made when it is not there.
fn record<'v>(behaviour: &'v mut JsObject, list: &str) -> Option<&'v mut JsObject> {
    if !matches!(behaviour.get(list), Some(JsValue::Object(_))) {
        behaviour.insert(list, JsValue::Object(JsObject::new()));
    }
    match behaviour.get_mut(list) {
        Some(JsValue::Object(found)) => Some(found),
        _ => None,
    }
}

impl Shell {
    pub(super) fn comp_set_behaviour(&self, value: Option<JsValue>) {
        let owner = self.comp_read(|view, _| Some(node_id(owner_of(view)?)));
        if let Some(owner) = owner {
            self.comp_edit(|editor, graph| editor.set_behaviour(graph, &owner, value));
        }
    }

    pub(super) fn comp_add_behaviour(&self, kind: &str) {
        self.comp_set_behaviour(Some(empty_behaviour(kind)));
    }

    /// Changes the behaviour, as one undo step.
    fn comp_change_behaviour(
        &self,
        change: impl FnOnce(&Behaviour<'_>, &mut JsObject) -> Option<()>,
    ) {
        let next = self.comp_read(|view, _| {
            let behaviour = Behaviour::of(view)?;
            let JsValue::Object(mut fields) = behaviour.value.clone() else {
                return None;
            };
            change(&behaviour, &mut fields)?;
            Some(JsValue::Object(fields))
        });
        if next.is_some() {
            self.comp_set_behaviour(next);
        }
    }

    /// Binds a value, a part or the states to a property; a variant property starts with the
    /// values that likely mean on and off, or each state.
    pub(super) fn comp_bind_behaviour(&self, type_: &str, id: &str, property: &str) {
        self.comp_change_behaviour(|behaviour, fields| {
            let definition = behaviour.property(property)?;
            let values = values_of(definition);
            match type_ {
                "part" => {
                    record(fields, "parts")?.insert(id, JsValue::string(property));
                }
                "states" => {
                    fields.insert("states", guess_interaction_states(property, &values));
                }
                _ => {
                    let mut binding = JsObject::new();
                    binding.insert("propertyId", JsValue::string(property));
                    if type_ == "boolean" && definition.type_ == ComponentPropertyType::Variant {
                        let (on, off) = guess_on_off(&values, None, None);
                        for (side, value) in [("on", on), ("off", off)] {
                            if let Some(value) = value {
                                binding.insert(side, JsValue::string(&value));
                            }
                        }
                    }
                    let list = if type_ == "text" { "texts" } else { "booleans" };
                    record(fields, list)?.insert(id, JsValue::Object(binding));
                }
            }
            Some(())
        });
    }

    pub(super) fn comp_map_value(&self, id: &str, side: &str, value: &str) {
        self.comp_change_behaviour(|_, fields| {
            let Some(JsValue::Object(binding)) = record(fields, "booleans")?.get_mut(id) else {
                return None;
            };
            for held in ["on", "off"] {
                if held == side {
                    binding.insert(held, JsValue::string(value));
                } else if text(binding.get(held)).is_none() {
                    binding.insert(held, JsValue::string(""));
                }
            }
            Some(())
        });
    }

    pub(super) fn comp_map_state(&self, state: &str, value: &str) {
        self.comp_change_behaviour(|_, fields| {
            let states = record(fields, "states")?;
            if value.is_empty() {
                states.remove(state);
            } else {
                states.insert(state, JsValue::string(value));
            }
            Some(())
        });
    }

    /// Makes what a row has nothing to bind to: a slot, a text layer, or variants.
    pub(super) fn comp_create_for(&self, type_: &str, id: &str) {
        let Some((owner, name)) = self.comp_read(|view, _| {
            let behaviour = Behaviour::of(view)?;
            Some((
                node_id(behaviour.owner),
                js(&if type_ == "part" {
                    part_label(id)
                } else {
                    value_label(&behaviour.kind, id)
                }),
            ))
        }) else {
            return;
        };
        let id = js(id);
        self.comp_edit(|editor, graph| match type_ {
            "part" => editor.add_behaviour_part(graph, &owner, &id, &name),
            "text" => editor.add_behaviour_text(graph, &owner, &id, &name),
            "states" => editor.add_behaviour_states(graph, &owner),
            _ => editor.add_behaviour_variant(graph, &owner, &id, &name),
        });
    }

    /// The commit of a number field of the section; whether `id` is one.
    pub(in crate::shell) fn comp_commit_number(&mut self, id: &str, typed: &str) -> bool {
        let ("beh-num", args) = parts(id) else {
            return false;
        };
        let [value, field] = args.as_slice() else {
            return false;
        };
        let typed = typed.trim_matches(['(', ')']).parse::<f64>().ok();
        if let Some(input) = typed {
            self.comp_change_behaviour(|behaviour, fields| {
                let mut settings = behaviour.numbers(value);
                let index = number_names().iter().position(|(id, _)| id == field)?;
                if settings[index] == input {
                    return None;
                }
                settings[index] = input;
                let [min, max, step, _] = settings;
                if !is_number_range(min, max, step) {
                    return None;
                }
                let mut held = JsObject::new();
                for ((id, _), value) in number_names().iter().zip(settings) {
                    held.insert(*id, JsValue::Number(value));
                }
                record(fields, "numbers")?.insert(*value, JsValue::Object(held));
                Some(())
            });
        }
        self.after_panel_edit();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{listed, part_label, value_label};

    #[test]
    fn names_read_as_a_list() {
        let names =
            |list: &[&str]| listed(&list.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>());
        assert_eq!(names(&["Track"]), "Track");
        assert_eq!(names(&["Track", "Thumb"]), "Track and Thumb");
        assert_eq!(names(&["A", "B", "C"]), "A, B, and C");
    }

    #[test]
    fn a_value_is_named_for_its_control() {
        assert_eq!(value_label("switch", "value"), "Checked");
        assert_eq!(value_label("toggle", "value"), "Pressed");
        assert_eq!(value_label("textField", "value"), "Text");
        assert_eq!(value_label("slider", "value"), "Value");
        assert_eq!(part_label("track"), "Track");
    }
}
