//! The live controls of a playing canvas (`play/islands.ts`, `packages/vue/src/canvas/islands`): a
//! top-level layer that holds a switch, a slider, a checkbox and the like draws in the states its
//! controls are in, and they answer the pointer and the keys. The document never changes.
//!
//! Left out: shaders.

use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use core_editor::e4::play::{InstanceState, play_island_roots, reflow, resolve_play_state};
use core_editor::layout::{State as LayoutState, compute_all_layouts};
use core_font_host::FontHost;
use core_prototype::play::pointer_path;
use dom_css_components::fields::{RangeModel, number_settings};
use dom_css_graph::controls::behaviour_controls;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodeField, NodePatch, Slot};

use super::fields::{self, Text, Typing};

type Outcome<T> = Result<T, String>;

fn member<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

fn text(value: Option<&JsValue>) -> Option<JsString> {
    match value? {
        JsValue::String(units) if !units.is_empty() => Some(JsString(units.clone())),
        _ => None,
    }
}

fn is_true(value: Option<&JsValue>) -> bool {
    matches!(value, Some(JsValue::Bool(true)))
}

fn paths(value: Option<&JsValue>) -> Vec<JsString> {
    match value {
        Some(JsValue::Array(items)) => items.iter().filter_map(|item| text(Some(item))).collect(),
        _ => Vec::new(),
    }
}

/// One control as the design describes it, with what it holds while it runs (`ControlState`).
struct Control {
    path: JsString,
    kind: String,
    model: JsValue,
    /// The controls that are its items, by path (`ControlModel.items`).
    items: Vec<JsString>,
    range: Option<RangeModel>,
    booleans: Vec<(String, bool)>,
    choice: Option<usize>,
    number: f64,
    /// The text layers that are inputs, with what they hold (`ControlState.texts`).
    texts: Vec<Text>,
    hovered: bool,
    pressed: bool,
    /// Whether it shows focus: from the keyboard, or always for a text field.
    focused: bool,
    /// The item of a group that had the keys last (`currentTabStopId`).
    last: Option<usize>,
}

impl Control {
    fn new(path: JsString, model: JsValue) -> Self {
        let kind = text(member(&model, "kind")).map_or_else(String::new, |kind| kind.spelled());
        let mut booleans = Vec::new();
        if let Some(JsValue::Object(record)) = member(&model, "booleans") {
            for (id, value) in record.iter() {
                booleans.push((
                    String::from_utf16_lossy(id),
                    is_true(member(value, "designed")),
                ));
            }
        }
        let range = member(&model, "behaviour").and_then(|own| number_settings(own, "value"));
        let items: Vec<&JsValue> = match member(&model, "items") {
            Some(JsValue::Array(items)) => items.iter().collect(),
            _ => Vec::new(),
        };
        // `initialChoice`.
        let choice = match member(&model, "choice").and_then(|choice| member(choice, "designed")) {
            Some(JsValue::Number(index)) => Some(*index as usize),
            _ if kind == "tabs" => Some(0),
            _ => items
                .iter()
                .position(|item| {
                    member(item, "booleans").is_some_and(|values| {
                        let value = member(values, "value").or_else(|| member(values, "open"));
                        value.is_some_and(|value| is_true(member(value, "designed")))
                    })
                })
                // A radio group always has one radio on; other groups may have none.
                .or((kind == "radioGroup").then_some(0)),
        };
        // `initialTexts`: a field drawn empty starts empty, its text the placeholder.
        let filled = member(&model, "booleans").and_then(|all| member(all, "filled"));
        let empty = filled.is_some_and(|filled| !is_true(member(filled, "designed")));
        let mut texts = Vec::new();
        if let Some(JsValue::Object(record)) = member(&model, "texts") {
            for (_, value) in record.iter() {
                let Some(path) = text(member(value, "path")) else {
                    continue;
                };
                let designed = text(member(value, "designed"))
                    .map_or_else(String::new, |text| text.to_string());
                texts.push(Text {
                    path,
                    value: if empty {
                        String::new()
                    } else {
                        designed.clone()
                    },
                    placeholder: filled.is_some().then_some(designed),
                });
            }
        }
        Control {
            items: (items.iter())
                .filter_map(|item| text(member(item, "path")))
                .collect(),
            path,
            kind,
            number: range.as_ref().map_or(0.0, |range| range.default),
            range,
            model,
            booleans,
            choice,
            texts,
            hovered: false,
            pressed: false,
            focused: false,
            last: None,
        }
    }

    fn on(&self, id: &str) -> bool {
        self.booleans.iter().any(|(own, on)| own == id && *on)
    }

    fn set(&mut self, id: &str, on: bool) {
        match self.booleans.iter_mut().find(|(own, _)| own == id) {
            Some(value) => value.1 = on,
            None => self.booleans.push((id.to_owned(), on)),
        }
    }

    /// A text field, textarea or number field (`TEXT_INPUTS`).
    fn is_field(&self) -> bool {
        matches!(self.kind.as_str(), "textField" | "textarea" | "numberField")
    }

    /// `isDisabled`: its disabled value is on, or it is drawn disabled.
    fn disabled(&self) -> bool {
        self.on("disabled")
            || member(&self.model, "states")
                .is_some_and(|states| is_true(member(states, "designedDisabled")))
    }

    fn part(&self, id: &str) -> Option<JsString> {
        text(member(member(&self.model, "parts")?, id))
    }

    /// `instanceState`: how its instance shows.
    fn shown(&self) -> InstanceState {
        let mut state = InstanceState::default();
        for (id, on) in &self.booleans {
            // The Filled value follows whether the field holds text.
            let on = &if id == "filled" && self.is_field() {
                (self.texts.first()).is_some_and(|text| !text.value.is_empty())
            } else {
                *on
            };
            let Some(model) = member(&self.model, "booleans").and_then(|all| member(all, id))
            else {
                continue;
            };
            let Some(definition) = member(model, "definition") else {
                continue;
            };
            let named = |key: &str| text(member(definition, key));
            if named("type").is_some_and(|kind| kind.spelled() == "BOOLEAN") {
                if let Some(id) = named("id") {
                    state
                        .properties
                        .push((id, JsString::from(if *on { "true" } else { "false" })));
                }
            } else if let (Some(name), Some(value)) = (
                named("name"),
                text(member(model, if *on { "on" } else { "off" })),
            ) {
                state.variants.push((name, value));
            }
        }
        if let Some(choice) = member(&self.model, "choice")
            && let Some(name) =
                member(choice, "definition").and_then(|definition| text(member(definition, "name")))
            && let Some(option) = self
                .choice
                .and_then(|index| paths(member(choice, "options")).get(index).cloned())
        {
            state.variants.push((name, option));
        }
        if let Some(states) = member(&self.model, "states")
            && let Some(name) = text(member(states, "name"))
        {
            let wanted = if self.disabled() {
                "disabled"
            } else if self.pressed {
                "pressed"
            } else if self.hovered {
                "hover"
            } else if self.focused {
                "focus"
            } else {
                "rest"
            };
            let value = member(states, "values")
                .and_then(|values| text(member(values, wanted)))
                .or_else(|| text(member(states, "rest")));
            if let Some(value) = value {
                state.prefer.push((name, value));
            }
        }
        state.reveal = paths(member(&self.model, "reveal"));
        state
    }

    /// The layers of its content, each with whether it shows: a tab's panels, a collapsible's
    /// content.
    fn content(&self) -> Vec<(JsString, bool)> {
        let layers = paths(member(&self.model, "reveal"));
        if self.kind == "tabs" {
            return (layers.into_iter().enumerate())
                .map(|(index, path)| (path, self.choice == Some(index)))
                .collect();
        }
        let open = self.on("open");
        layers.into_iter().map(|path| (path, open)).collect()
    }

    /// How far along its range the number is, from 0 to 1.
    fn ratio(&self) -> Option<f64> {
        let range = self.range.as_ref()?;
        let span = range.max - range.min;
        Some(if span > 0.0 {
            ((self.number - range.min) / span).clamp(0.0, 1.0)
        } else {
            0.0
        })
    }

    /// `handleChangingValue` of Reka's number field: `steps` from the number `from`, or from the
    /// least one when it is none.
    fn step(&mut self, from: Option<f64>, steps: f64) {
        let least = self.range.as_ref().map_or(0.0, |range| range.min);
        let size = self.range.as_ref().map_or(1.0, |range| range.step);
        let Some(from) = from else {
            self.settle(least);
            return;
        };
        self.settle(from);
        let snapped = self.number;
        // Off the steps, the next step of its way counts as the first.
        let reached = (snapped - from) * steps > 0.0;
        self.settle(snapped + (steps - if reached { steps.signum() } else { 0.0 }) * size);
    }

    /// A number the field takes: on the steps, inside the range.
    fn settle(&mut self, value: f64) {
        if self.range.is_some() {
            self.slide_to(value);
        } else {
            self.number = value.round();
        }
    }

    /// `updateValues` of Reka's slider: the value on the steps, inside the range.
    fn slide_to(&mut self, value: f64) {
        let Some(range) = &self.range else { return };
        if range.step <= 0.0 {
            return;
        }
        let decimals = range
            .step
            .to_string()
            .split_once('.')
            .map_or(0, |(_, decimals)| decimals.len());
        let rounder = 10_f64.powi(i32::try_from(decimals).unwrap_or(0));
        let snapped = ((value - range.min) / range.step + 0.5).floor() * range.step + range.min;
        self.number = ((snapped * rounder + 0.5).floor() / rounder).clamp(range.min, range.max);
    }
}

/// What a press on a layer does.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Act {
    /// A button, or a control that is disabled: the press is its own and nothing follows.
    Nothing,
    /// On and off: a switch, a toggle, a checkbox, or a collapsible.
    Turn(&'static str),
    /// On, and only on: a radio of its own.
    TurnOn,
    /// One of a group's items or tabs; `again` turns a chosen one off.
    Choose {
        index: usize,
        again: bool,
    },
    Slide,
    /// The text layer of a field: the press puts the caret there.
    Type,
    /// A number field's button, up or down.
    Step(bool),
}

/// The element that has the keys: a button, a slider's thumb, or a field's input.
#[derive(Clone, Debug)]
struct Focus {
    target: Target,
    /// Its layer, by path.
    layer: JsString,
    /// Whether it shows a ring (`:focus-visible`).
    ring: bool,
}

/// An element that takes the keys, by its layer, with what they do there.
type Stop = (JsString, (usize, Act));

/// A control by its place in the lists.
type Place = (usize, usize);

/// A control, and what a press does to it.
type Target = (Place, Act);

/// One top-level layer that runs live.
struct Island {
    root: JsString,
    controls: Vec<Control>,
    /// The layer as its controls show it, a copy of its page.
    graph: Graph,
}

/// The page of `root` with its controls in the states they are in.
fn projected(
    document: &mut Graph,
    layout: &mut LayoutState,
    root: &JsString,
    controls: &[Control],
    typing: Option<(usize, &mut Typing)>,
    host: Option<&Rc<FontHost>>,
) -> Outcome<Graph> {
    let states: Vec<(JsString, InstanceState)> = controls
        .iter()
        .map(|control| (control.path.clone(), control.shown()))
        .collect();
    let mut graph = resolve_play_state(layout, document, root, &states)?;
    let mut hidden = false;
    for (path, _) in (controls.iter().flat_map(Control::content)).filter(|(_, shown)| !shown) {
        if let Some(id) = graph.find_layer_by_path(root, &path)? {
            let hide = NodePatch(vec![NodeField::Visible(Slot::Value(false))]);
            graph.update_node(&id, hide)?;
            reflow(&mut graph, &id)?;
            hidden = true;
        }
    }
    if hidden {
        compute_all_layouts(layout, &mut graph, Some(root))?;
    }
    let mut typing = typing;
    for (index, control) in controls.iter().enumerate() {
        place_parts(&mut graph, root, control)?;
        for text in &control.texts {
            let typing = (typing.as_mut())
                .filter(|(owner, typing)| *owner == index && typing.path == text.path)
                .map(|(_, typing)| &mut **typing);
            let number = (control.kind == "numberField").then_some(control.number);
            if control.is_field() {
                fields::place(&mut graph, root, text, number, typing, host)?;
            }
        }
    }
    Ok(graph)
}

impl Island {
    fn find(&self, path: &JsString) -> Option<usize> {
        self.controls
            .iter()
            .position(|control| control.path == *path)
    }

    /// The layers under a point of the page, from the deepest up, by path.
    fn under(&mut self, (x, y): (f64, f64)) -> Outcome<Vec<JsString>> {
        let ids = pointer_path(
            &mut self.graph,
            &self.root,
            x,
            y,
            &HashMap::new(),
            &mut |_| true,
        );
        ids.iter()
            .rev()
            .map(|id| self.graph.layer_path(&self.root, id))
            .collect()
    }

    /// The control a press on these layers is for, and what it does there.
    fn act_at(&self, layers: &[JsString]) -> Option<(usize, Act)> {
        layers.iter().find_map(|layer| {
            (0..self.controls.len()).find_map(|index| {
                let (owner, act) = self.act_on(index, layer)?;
                let off = self.controls[index].disabled() || self.controls[owner].disabled();
                Some((owner, if off { Act::Nothing } else { act }))
            })
        })
    }

    /// The group a control is an item of, and which item it is.
    fn group_of(&self, control: &Control) -> Option<(usize, usize)> {
        self.controls.iter().enumerate().find_map(|(group, other)| {
            let index = other.items.iter().position(|path| *path == control.path)?;
            Some((group, index))
        })
    }

    /// What a press on `layer` does by the control at `index`, and to which control.
    fn act_on(&self, index: usize, layer: &JsString) -> Option<(usize, Act)> {
        let control = &self.controls[index];
        let kind = control.kind.as_str();
        let group = self.group_of(control);
        if kind == "collapsible" {
            if control.part("trigger").as_ref() != Some(layer) {
                return None;
            }
            return Some(match group {
                Some((group, index)) => (group, Act::Choose { index, again: true }),
                None => (index, Act::Turn("open")),
            });
        }
        if kind == "tabs" {
            let tab = paths(member(&control.model, "triggers"))
                .iter()
                .position(|path| path == layer)?;
            let act = Act::Choose {
                index: tab,
                again: false,
            };
            return Some((index, act));
        }
        if control.is_field() {
            if control.texts.iter().any(|text| text.path == *layer) {
                return Some((index, Act::Type));
            }
            if control.kind == "numberField" {
                for (part, up) in [("increment", true), ("decrement", false)] {
                    if control.part(part).as_ref() == Some(layer) {
                        return Some((index, Act::Step(up)));
                    }
                }
            }
            return None;
        }
        if control.path != *layer {
            return None;
        }
        if let Some((group, item)) = group {
            let act = Act::Choose {
                index: item,
                again: kind != "radio",
            };
            return Some((group, act));
        }
        let act = match kind {
            "button" => Act::Nothing,
            "switch" | "toggle" | "checkbox" => Act::Turn("value"),
            "radio" => Act::TurnOn,
            "slider" => Act::Slide,
            _ => return None,
        };
        Some((index, act))
    }

    /// What the keys do on `layer`, if it takes them (`tabindex`).
    fn focusable(&self, layer: &JsString) -> Option<(usize, Act)> {
        (0..self.controls.len()).find_map(|index| {
            let (owner, act) = if self.controls[index].kind == "slider" {
                let thumb = self.controls[index].part("thumb");
                (thumb.as_ref() == Some(layer)).then_some((index, Act::Slide))?
            } else {
                self.act_on(index, layer)
                    .filter(|(_, act)| !matches!(act, Act::Step(_)))?
            };
            let off = self.controls[index].disabled() || self.controls[owner].disabled();
            (!off).then_some((owner, act))
        })
    }

    /// Every element that takes the keys, in the order of the layers.
    fn stops(&self) -> Outcome<Vec<Stop>> {
        let mut stops = Vec::new();
        self.walk(&self.root, &mut stops)?;
        Ok(stops)
    }

    fn walk(&self, id: &JsString, stops: &mut Vec<Stop>) -> Outcome<()> {
        let shows = |node: &scene_graph::types::SceneNode| node.visible.value() == Some(&true);
        if !self.graph.node(id).is_some_and(shows) {
            return Ok(());
        }
        let path = self.graph.layer_path(&self.root, id)?;
        if let Some(target) = self.focusable(&path) {
            stops.push((path, target));
        }
        for child in self.graph.get_children(id) {
            self.walk(&child, stops)?;
        }
        Ok(())
    }

    /// The stops of Tab: a radio group, a toggle group and a tab list are one, at the item that
    /// has the keys, else the chosen one, the last one or the first (`RovingFocusGroup`).
    fn tab_stops(&self, at: Option<&JsString>) -> Outcome<Vec<Stop>> {
        let all = self.stops()?;
        let place = |act: &Act| match act {
            Act::Choose { index, .. } => Some(*index),
            _ => None,
        };
        let roving = |owner: usize| self.controls[owner].kind != "accordion";
        let entry = |owner: usize| {
            let items = || all.iter().filter(move |(_, (own, _))| *own == owner);
            let control = &self.controls[owner];
            (items().find(|(path, _)| Some(path) == at))
                .or_else(|| {
                    [control.choice, control.last]
                        .into_iter()
                        .flatten()
                        .find_map(|index| items().find(|(_, (_, act))| place(act) == Some(index)))
                })
                .or_else(|| items().next())
        };
        Ok((all.iter())
            .filter(|stop| {
                let (owner, act) = &stop.1;
                place(act).is_none()
                    || !roving(*owner)
                    || entry(*owner).is_some_and(|entry| entry.0 == stop.0)
            })
            .cloned()
            .collect())
    }

    /// The controls that hear of the focus on a layer: those it is in. A group has no look of
    /// its own.
    fn around(&self, layer: &JsString) -> Outcome<Vec<usize>> {
        let mut found = Vec::new();
        let mut id = self.graph.find_layer_by_path(&self.root, layer)?;
        while let Some(own) = id {
            let path = self.graph.layer_path(&self.root, &own)?;
            found.extend(self.find(&path).filter(|index| {
                !matches!(
                    self.controls[*index].kind.as_str(),
                    "radioGroup" | "toggleGroup" | "accordion" | "progress" | "tabs"
                )
            }));
            if own == self.root {
                break;
            }
            id = (self.graph.node(&own)).and_then(|node| node.parent_id.value().cloned().flatten());
        }
        Ok(found)
    }

    fn run(&mut self, index: usize, act: &Act) {
        match act {
            Act::Nothing | Act::Slide | Act::Type | Act::Step(_) => {}
            Act::Turn(id) => {
                let on = self.controls[index].on(id);
                self.controls[index].set(id, !on);
            }
            Act::TurnOn => self.controls[index].set("value", true),
            Act::Choose { index: item, again } => {
                let chosen = self.controls[index].choice == Some(*item);
                let choice = (!(chosen && *again)).then_some(*item);
                self.controls[index].choice = choice;
                // `chooseItem`: only the chosen item is on.
                for (place, path) in self.controls[index].items.clone().iter().enumerate() {
                    if let Some(item) = self.find(path) {
                        let open = self.controls[item].kind == "collapsible";
                        let id = if open { "open" } else { "value" };
                        self.controls[item].set(id, choice == Some(place));
                    }
                }
            }
        }
    }

    /// Where a layer starts across the page, and how wide it is.
    fn span(&self, path: &JsString) -> Option<(f64, f64)> {
        let id = self.graph.find_layer_by_path(&self.root, path).ok()??;
        let bounds = self.graph.axis_aligned_world_bounds(self.graph.node(&id)?);
        Some((bounds.x, bounds.width))
    }

    /// The value of a slider with its thumb `offset` left of the pointer
    /// (`getValueFromPointerEvent`).
    fn slide(&mut self, index: usize, x: f64, offset: Option<f64>) {
        let control = &self.controls[index];
        let Some((left, width)) = self.span(&control.path) else {
            return;
        };
        let thumb = control
            .part("thumb")
            .and_then(|path| self.span(&path))
            .map_or(0.0, |(_, width)| width);
        let Some(range) = &control.range else { return };
        let (min, max) = (range.min, range.max);
        let room = width - thumb;
        let at = x - left - offset.unwrap_or(thumb / 2.0);
        let value = if room == 0.0 {
            min
        } else {
            min + (max - min) / room * at
        };
        self.controls[index].slide_to(value);
    }
}

/// Where Reka's slider and progress put the parts they position themselves.
fn place_parts(graph: &mut Graph, root: &JsString, control: &Control) -> Outcome<()> {
    let filled = match control.kind.as_str() {
        "slider" => "range",
        "progress" => "indicator",
        _ => return Ok(()),
    };
    let Some(ratio) = control.ratio() else {
        return Ok(());
    };
    for part in [filled, "thumb"] {
        let Some(path) = control.part(part) else {
            continue;
        };
        let Some(id) = graph.find_layer_by_path(root, &path)? else {
            continue;
        };
        let around = (graph.node(&id))
            .and_then(|node| node.parent_id.value().cloned().flatten())
            .and_then(|parent| graph.node(&parent)?.width.value().copied())
            .unwrap_or(0.0);
        let own = (graph.node(&id))
            .and_then(|node| node.width.value().copied())
            .unwrap_or(0.0);
        let patch = if part == "thumb" {
            vec![NodeField::X(Slot::Value(ratio * (around - own)))]
        } else if control.kind == "slider" {
            vec![
                NodeField::X(Slot::Value(0.0)),
                NodeField::Width(Slot::Value(ratio * around)),
            ]
        } else {
            vec![NodeField::Width(Slot::Value(ratio * around))]
        };
        graph.update_node(&id, NodePatch(patch))?;
    }
    Ok(())
}

/// The live controls of one playing canvas.
#[derive(Default)]
pub struct Islands {
    list: Vec<Island>,
    roots: BTreeSet<JsString>,
    /// The run, the page and the edits the list was made from.
    seen: Option<(f64, JsString, u64)>,
    /// Grows whenever a control shows something else.
    revision: u64,
    layout: LayoutState,
    pressed: Option<Target>,
    /// The slider in hand, with how far left of the pointer its thumb starts once it moved.
    sliding: Option<(Place, Option<f64>)>,
    /// What has the keys: the control pressed last, or the one Tab came to.
    focused: Option<Focus>,
    /// The field being typed into.
    typing: Option<Typing>,
    /// Grows whenever a field asks for the keyboard.
    asked: u64,
    /// The faces the texts are measured with.
    host: Option<Rc<FontHost>>,
    over: bool,
    over_text: bool,
}

impl Islands {
    /// Follows the document: another run starts every control as designed, an edit keeps the
    /// states of those that are still there. Returns whether anything changed.
    pub fn follow(
        &mut self,
        document: &mut Graph,
        page: &JsString,
        live: f64,
        edits: u64,
    ) -> Outcome<bool> {
        let now = (live, page.clone(), edits);
        if self.seen.as_ref() == Some(&now) {
            return Ok(false);
        }
        let fresh = !(self.seen.as_ref()).is_some_and(|(run, on, _)| *run == live && on == page);
        self.seen = Some(now);
        let roots = play_island_roots(document, page);
        if roots.is_empty() && self.list.is_empty() {
            return Ok(false);
        }
        let mut before = std::mem::take(&mut self.list);
        self.pressed = None;
        self.sliding = None;
        self.focused = None;
        self.typing = None;
        for root in &roots {
            let JsValue::Map(models) = behaviour_controls(document, root)? else {
                continue;
            };
            let mut controls: Vec<Control> = models
                .into_iter()
                .filter_map(|(path, model)| match path {
                    // Empty for a layer that is a control itself.
                    JsValue::String(path) => Some(Control::new(JsString(path), model)),
                    _ => None,
                })
                .collect();
            let old = before.iter_mut().find(|old| old.root == *root);
            if let Some(old) = old.filter(|_| !fresh)
                && old.controls.len() == controls.len()
                && (old.controls.iter().zip(&controls)).all(|(old, new)| old.path == new.path)
            {
                for (old, new) in old.controls.iter_mut().zip(&mut controls) {
                    new.booleans = std::mem::take(&mut old.booleans);
                    new.choice = old.choice;
                    new.number = old.number;
                    new.last = old.last;
                    for (old, new) in old.texts.iter_mut().zip(&mut new.texts) {
                        new.value = std::mem::take(&mut old.value);
                    }
                }
            }
            self.list.push(Island {
                graph: projected(
                    document,
                    &mut self.layout,
                    root,
                    &controls,
                    None,
                    self.host.as_ref(),
                )?,
                root: root.clone(),
                controls,
            });
        }
        self.roots = (self.list.iter())
            .map(|island| island.root.clone())
            .collect();
        self.revision += 1;
        Ok(true)
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The layers the canvas leaves to the islands.
    pub fn roots(&self) -> &BTreeSet<JsString> {
        &self.roots
    }

    /// Each island's layer and the graph it draws from.
    pub fn shown(&self) -> impl Iterator<Item = (&JsString, &Graph)> {
        self.list.iter().map(|island| (&island.root, &island.graph))
    }

    /// Whether the pointer is over something to press.
    pub fn over(&self) -> bool {
        self.over
    }

    /// Whether the pointer is over a field's text.
    pub fn over_text(&self) -> bool {
        self.over_text
    }

    /// The faces the texts are measured with.
    pub fn measure_with(&mut self, host: Option<Rc<FontHost>>) {
        self.host = host;
    }

    /// The field being typed into, and how often a field asked for the keyboard.
    pub fn typing(&self) -> Option<(&Typing, u64)> {
        Some((self.typing.as_ref()?, self.asked))
    }

    /// What the focus looks like over the layer `root`: a ring, or a field's caret.
    pub fn mark(&self, root: &JsString) -> Option<fields::Mark> {
        let focus = self.focused.as_ref()?;
        let island = &self.list[focus.target.0.0];
        if island.root != *root {
            return None;
        }
        if let Some(typing) = &self.typing {
            return typing.mark.clone();
        }
        let id = (island.graph.find_layer_by_path(root, &focus.layer)).ok()??;
        focus.ring.then(|| fields::ring(&island.graph, &id))?
    }

    /// The control under a point of the page. A stage shows one frame, `only`, and the controls
    /// of the others are behind its edges.
    fn at(
        &mut self,
        point: (f64, f64),
        only: Option<&JsString>,
    ) -> Outcome<(Vec<Place>, Option<Target>)> {
        for (at, island) in self.list.iter_mut().enumerate().rev() {
            if only.is_some_and(|only| *only != island.root) {
                continue;
            }
            let layers = island.under(point)?;
            if layers.is_empty() {
                continue;
            }
            let on = (layers.iter().filter_map(|layer| island.find(layer)))
                .map(|index| (at, index))
                .collect();
            let act = (island.act_at(&layers)).map(|(index, act)| ((at, index), act));
            return Ok((on, act));
        }
        Ok((Vec::new(), None))
    }

    fn changed(&mut self, document: &mut Graph, island: usize) -> Outcome<()> {
        self.revision += 1;
        let typing = (self.focused.as_ref())
            .map(|focus| focus.target.0)
            .filter(|(own, _)| *own == island)
            .and_then(|(_, index)| Some((index, self.typing.as_mut()?)));
        let island = &mut self.list[island];
        island.graph = projected(
            document,
            &mut self.layout,
            &island.root,
            &island.controls,
            typing,
            self.host.as_ref(),
        )?;
        Ok(())
    }

    /// The pointer is over these controls and no other.
    fn point_at(&mut self, document: &mut Graph, on: &[Place], down: Option<bool>) -> Outcome<()> {
        for island in 0..self.list.len() {
            let mut looks = false;
            for index in 0..self.list[island].controls.len() {
                let control = &mut self.list[island].controls[index];
                let hovered = on.contains(&(island, index));
                let pressed = hovered && down.unwrap_or(control.pressed);
                let same = control.hovered == hovered && control.pressed == pressed;
                control.hovered = hovered;
                control.pressed = pressed;
                let states = member(&control.model, "states");
                looks |= !same && states.is_some_and(|states| *states != JsValue::Null);
            }
            if looks {
                self.changed(document, island)?;
            }
        }
        Ok(())
    }

    /// The left button went down. Returns whether a control took the press.
    pub fn down(
        &mut self,
        document: &mut Graph,
        point: (f64, f64),
        only: Option<&JsString>,
    ) -> Outcome<bool> {
        let (on, act) = self.at(point, only)?;
        self.point_at(document, &on, Some(true))?;
        self.press_focus(document, point, act.as_ref())?;
        self.pressed = act;
        if let Some(((island, index), Act::Step(up))) = self.pressed {
            // `usePressedHold`: the button steps as it goes down.
            self.step(document, (island, index), if up { 1.0 } else { -1.0 })?;
        }
        let Some(((island, index), Act::Slide)) = self.pressed else {
            return Ok(self.pressed.is_some());
        };
        let held = &mut self.list[island];
        let thumb = held.controls[index].part("thumb");
        let on_thumb = match thumb {
            Some(path) => held.under(point)?.contains(&path),
            None => false,
        };
        if !on_thumb {
            held.slide(index, point.0, None);
            self.changed(document, island)?;
        }
        self.sliding = Some(((island, index), None));
        Ok(true)
    }

    /// The pointer moved. Returns whether a control holds it.
    pub fn moved(
        &mut self,
        document: &mut Graph,
        point: (f64, f64),
        only: Option<&JsString>,
    ) -> Outcome<bool> {
        if let Some(((island, index), offset)) = self.sliding {
            let held = &mut self.list[island];
            // The first move keeps the pointer where it holds the thumb.
            let offset = offset.or_else(|| {
                let thumb = held.span(&held.controls[index].part("thumb")?)?;
                Some(point.0 - thumb.0)
            });
            self.sliding = Some(((island, index), offset));
            let before = held.controls[index].number;
            held.slide(index, point.0, offset.or(Some(0.0)));
            if held.controls[index].number.to_bits() != before.to_bits() {
                self.changed(document, island)?;
            }
            return Ok(true);
        }
        let (on, act) = self.at(point, only)?;
        self.over_text = matches!(act, Some((_, Act::Type)));
        self.over = act.is_some_and(|((island, index), act)| {
            act != Act::Type && self.list[island].controls[index].kind != "slider"
        });
        self.point_at(document, &on, None)?;
        Ok(self.pressed.is_some())
    }

    /// The left button came up: a control that was pressed there acts. Returns whether the press
    /// was a control's.
    pub fn up(
        &mut self,
        document: &mut Graph,
        point: (f64, f64),
        only: Option<&JsString>,
    ) -> Outcome<bool> {
        let Some(pressed) = self.pressed.take() else {
            return Ok(false);
        };
        self.sliding = None;
        let (on, act) = self.at(point, only)?;
        self.point_at(document, &on, Some(false))?;
        if act.as_ref() == Some(&pressed) {
            self.act(document, &pressed)?;
        }
        Ok(true)
    }

    fn act(&mut self, document: &mut Graph, ((island, index), act): &Target) -> Outcome<()> {
        if matches!(act, Act::Nothing | Act::Slide | Act::Type | Act::Step(_)) {
            return Ok(());
        }
        self.list[*island].run(*index, act);
        self.changed(document, *island)
    }

    /// The pointer left the canvas, or `cancelled`, the platform took the press away.
    pub fn left(&mut self, document: &mut Graph, cancelled: bool) -> Outcome<()> {
        if cancelled {
            self.pressed = None;
            self.sliding = None;
        }
        self.over = false;
        self.over_text = false;
        self.point_at(document, &[], None)
    }

    /// The keys go to `to`, from the keyboard or a press; what had them lets go.
    fn focus(
        &mut self,
        document: &mut Graph,
        to: Option<(usize, Stop)>,
        keyboard: bool,
    ) -> Outcome<()> {
        let before = self.focused.as_ref().map(|focus| focus.target.0.0);
        self.commit();
        self.typing = None;
        if let Some(before) = before {
            for control in &mut self.list[before].controls {
                control.focused = false;
            }
        }
        let after = to.as_ref().map(|(island, _)| *island);
        self.focused = to.map(|(island, (layer, (index, act)))| Focus {
            target: ((island, index), act),
            layer,
            ring: keyboard,
        });
        if let Some(focus) = &mut self.focused {
            let (island, index) = focus.target.0;
            let held = &mut self.list[island];
            let input = focus.target.1 == Act::Type;
            // An input shows its focus however it came, and has no ring (`INPUT_RESET`).
            if keyboard || input {
                for index in held.around(&focus.layer)? {
                    held.controls[index].focused = true;
                }
            }
            focus.ring &= !input;
            let control = &mut held.controls[index];
            if let Act::Choose { index, .. } = focus.target.1 {
                control.last = Some(index);
            }
            if input && let Some(text) = control.texts.iter().find(|text| text.path == focus.layer)
            {
                let number = (control.kind == "numberField").then_some(control.number);
                let shown = number.map_or_else(|| text.value.clone(), fields::written);
                self.typing = Some(Typing::new(control.kind.as_str(), &focus.layer, shown));
                self.asked += 1;
            }
        }
        if let Some(before) = before.filter(|before| after != Some(*before)) {
            self.changed(document, before)?;
        }
        after.map_or(Ok(()), |after| self.changed(document, after))
    }

    /// A press gives the keys to what is under it (`mousedown`), or takes them from all.
    fn press_focus(
        &mut self,
        document: &mut Graph,
        point: (f64, f64),
        act: Option<&Target>,
    ) -> Outcome<()> {
        let mut to = None;
        if let Some(((island, index), act)) = act {
            let held = &mut self.list[*island];
            let control = &held.controls[*index];
            // The track gives the keys to the thumb, and a number's buttons to its input.
            let layer = match act {
                Act::Slide => control.part("thumb"),
                Act::Step(_) => control.texts.first().map(|text| text.path.clone()),
                _ => {
                    let layers = held.under(point)?;
                    layers
                        .into_iter()
                        .find(|layer| held.focusable(layer).is_some())
                }
            };
            to = layer.and_then(|layer| {
                let target = held.focusable(&layer)?;
                Some((*island, (layer, target)))
            });
        }
        if to.is_none() && self.focused.is_none() {
            return Ok(());
        }
        let typed = matches!(act, Some((_, Act::Type)));
        self.focus(document, to, false)?;
        if typed && let Some(typing) = &mut self.typing {
            let island = act.map_or(0, |((island, _), _)| *island);
            let held = &self.list[island];
            typing.press(&held.graph, &held.root, point, self.host.as_ref());
            self.changed(document, island)?;
        }
        Ok(())
    }

    /// The text of the field changed in the window's own field, whose caret and anchor are byte
    /// offsets. Returns whether anything did.
    pub fn typed(
        &mut self,
        document: &mut Graph,
        text: &str,
        cursor: usize,
        anchor: usize,
    ) -> Outcome<bool> {
        let (Some(focus), Some(typing)) = (&self.focused, &mut self.typing) else {
            return Ok(false);
        };
        let (island, index) = focus.target.0;
        let control = &mut self.list[island].controls[index];
        let least = control.range.as_ref().map(|range| range.min);
        let most = control.range.as_ref().map(|range| range.max);
        if !typing.edit(text, cursor, anchor, (least, most)) {
            return Ok(false);
        }
        if control.kind != "numberField" {
            for own in &mut control.texts {
                if own.path == typing.path {
                    own.value.clone_from(&typing.text);
                }
            }
        }
        self.changed(document, island)?;
        Ok(true)
    }

    /// `applyInputValue`: the number typed counts once the field is left, or at Enter.
    fn commit(&mut self) {
        let (Some(focus), Some(typing)) = (&self.focused, &mut self.typing) else {
            return;
        };
        let (island, index) = focus.target.0;
        let control = &mut self.list[island].controls[index];
        if control.kind == "numberField" {
            if let Some(number) = fields::parsed(&typing.text) {
                control.settle(number);
            }
            typing.show(fields::written(control.number));
        }
    }

    /// The number field at `place` goes `steps` up or down from what is typed in it.
    fn step(&mut self, document: &mut Graph, place: Place, steps: f64) -> Outcome<()> {
        let Some(typing) = &mut self.typing else {
            return Ok(());
        };
        let control = &mut self.list[place.0].controls[place.1];
        control.step(fields::parsed(&typing.text), steps);
        typing.show(fields::written(control.number));
        self.changed(document, place.0)
    }

    /// Tab: the next element that takes the keys, or the one before it. Past the last one the
    /// keys go on to the window.
    fn tab(&mut self, document: &mut Graph, back: bool, only: Option<&JsString>) -> Outcome<bool> {
        let at = self
            .focused
            .as_ref()
            .map(|focus| (focus.target.0.0, focus.layer.clone()));
        let mut stops: Vec<(usize, Stop)> = Vec::new();
        for (island, held) in self.list.iter().enumerate() {
            if only.is_some_and(|only| *only != held.root) {
                continue;
            }
            let own = at.as_ref().filter(|(own, _)| *own == island);
            let found = held.tab_stops(own.map(|(_, layer)| layer))?;
            stops.extend(found.into_iter().map(|stop| (island, stop)));
        }
        let place = at.and_then(|(island, layer)| {
            (stops.iter()).position(|(own, stop)| *own == island && stop.0 == layer)
        });
        let next = match (place, back) {
            (Some(place), false) => place.checked_add(1),
            (Some(place), true) => place.checked_sub(1),
            (None, false) => Some(0),
            (None, true) => stops.len().checked_sub(1),
        };
        let to = next.and_then(|next| stops.into_iter().nth(next));
        let found = to.is_some();
        if found || self.focused.is_some() {
            self.focus(document, to, true)?;
        }
        Ok(found)
    }

    /// The arrows, Home and End inside a group (`RovingFocusItem`, `useArrowNavigation`).
    fn rove(&mut self, document: &mut Graph, code: &str) -> Outcome<bool> {
        let Some(focus) = &self.focused else {
            return Ok(false);
        };
        let ((island, owner), Act::Choose { .. }) = focus.target else {
            return Ok(false);
        };
        let held = &self.list[island];
        let kind = held.controls[owner].kind.clone();
        let (across, down) = match kind.as_str() {
            "tabs" => (true, false),
            "accordion" => (false, true),
            _ => (true, true),
        };
        let items: Vec<Stop> = (held.stops()?.into_iter())
            .filter(|(_, (own, act))| *own == owner && matches!(act, Act::Choose { .. }))
            .collect();
        let Some(at) = items.iter().position(|(layer, _)| *layer == focus.layer) else {
            return Ok(false);
        };
        let count = items.len();
        let next = match code {
            "ArrowLeft" if across => (at + count - 1) % count,
            "ArrowUp" if down => (at + count - 1) % count,
            "ArrowRight" if across => (at + 1) % count,
            "ArrowDown" if down => (at + 1) % count,
            "Home" => 0,
            "End" => count - 1,
            "PageUp" if kind != "accordion" => 0,
            "PageDown" if kind != "accordion" => count - 1,
            _ => return Ok(false),
        };
        let stop = items[next].clone();
        let target = ((island, owner), stop.1.1.clone());
        self.focus(document, Some((island, stop)), true)?;
        // A tab opens with the focus, a radio with the arrows.
        if kind == "tabs" || (kind == "radioGroup" && code.starts_with("Arrow")) {
            self.act(document, &target)?;
        }
        Ok(true)
    }

    /// A key for the control that has them. Returns whether it was one of its keys.
    pub fn key(
        &mut self,
        document: &mut Graph,
        code: &str,
        shift: bool,
        only: Option<&JsString>,
    ) -> Outcome<bool> {
        if code == "Tab" {
            return self.tab(document, shift, only);
        }
        let Some(focused) = self.focused.as_ref().map(|focus| focus.target.clone()) else {
            return Ok(false);
        };
        let ((island, index), act) = &focused;
        if only.is_some_and(|only| *only != self.list[*island].root) {
            return Ok(false);
        }
        if *act == Act::Type {
            return self.field_key(document, code, (*island, *index));
        }
        if !shift && self.rove(document, code)? {
            return Ok(true);
        }
        if *act != Act::Slide {
            let runs = matches!(code, "Space" | "Enter" | "NumpadEnter");
            // Reka's checkbox and radio leave Enter alone, as the native ones do.
            let kind = &self.list[*island].controls[*index].kind;
            if !runs
                || (code != "Space" && matches!(kind.as_str(), "checkbox" | "radio" | "radioGroup"))
            {
                return Ok(false);
            }
            self.act(document, &focused)?;
            return Ok(true);
        }
        let control = &mut self.list[*island].controls[*index];
        let Some(range) = control.range.clone() else {
            return Ok(false);
        };
        let page = matches!(code, "PageUp" | "PageDown");
        let step = range.step * if page || shift { 10.0 } else { 1.0 };
        let next = match code {
            "Home" => range.min,
            "End" => range.max,
            "ArrowRight" | "ArrowUp" | "PageUp" => control.number + step,
            "ArrowLeft" | "ArrowDown" | "PageDown" => control.number - step,
            _ => return Ok(false),
        };
        control.slide_to(next);
        self.changed(document, *island)?;
        Ok(true)
    }

    /// The keys a field's input takes before the text does (`NumberFieldInput.vue`).
    fn field_key(&mut self, document: &mut Graph, code: &str, place: Place) -> Outcome<bool> {
        let kind = self.list[place.0].controls[place.1].kind.clone();
        let enter = matches!(code, "Enter" | "NumpadEnter");
        if kind != "numberField" {
            // One line takes no new one.
            return Ok(enter && kind == "textField");
        }
        let range = self.list[place.0].controls[place.1].range.clone();
        let steps = match code {
            "ArrowUp" => 1.0,
            "ArrowDown" => -1.0,
            "PageUp" => 10.0,
            "PageDown" => -10.0,
            "Home" | "End" => {
                if let (Some(range), Some(typing)) = (range, &mut self.typing) {
                    let control = &mut self.list[place.0].controls[place.1];
                    control.settle(if code == "Home" { range.min } else { range.max });
                    typing.show(fields::written(control.number));
                    self.changed(document, place.0)?;
                }
                return Ok(true);
            }
            _ if enter => {
                self.commit();
                self.changed(document, place.0)?;
                return Ok(true);
            }
            _ => return Ok(false),
        };
        self.step(document, place, steps)?;
        Ok(true)
    }
}
