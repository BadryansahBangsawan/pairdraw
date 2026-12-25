//! The design panel's Prototype section (`PrototypeSection.vue`, `PrototypeValueEditor.vue`,
//! `src/app/editor/prototype/use.ts`): the rows it shows, their menus, and each edit as one undo
//! step. The setters are `app_collab_extras::prototype::reactions`.

use crate::shell::language::{native, tr, tr_count};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use app_collab_extras::prototype::destinations::{
    DestinationOption, inherited_reaction_count, scroll_destinations, variant_destinations,
};
use app_collab_extras::prototype::reactions::{
    action_choice, add_conditional_block, create_reaction, primary_action,
    remove_conditional_block, set_action_choice, set_conditional_condition, set_conditional_target,
    set_delay, set_target, set_transition, set_transition_curve, set_transition_duration,
    set_transition_easing, set_transition_spring, set_trigger_type, set_variable_mode_target,
    set_variable_target, set_variable_value, trigger_has_delay, with_reaction,
    with_reaction_change, without_reaction,
};
use core_editor::panel::{clamp_number_value, evaluate_number_expression, normalize_number_value};
use core_prototype::play::{as_instance_edit, frames_on_page, scrolls_in_play};
use scene_graph::scene::Graph;
use scene_graph::scene::components::locale_compare;
use scene_graph::types::{
    JsString, NodeField, NodePatch, OverflowDirection, PrototypeReaction, SceneNode,
    ScrollBehavior, Slot, decode_node_patch, encode_node_patch,
};
use serde_json::{Value, json};
use slint::{ComponentHandle as _, Model as _, ModelRc, VecModel};

use super::super::{Shell, panels::number_text};
use crate::{App, MainWindow, Proto, ProtoRowData};

/// A menu: its name, its options as value and label, and the chosen value.
pub type MenuSpec = (&'static str, Vec<(String, String)>, Option<String>);
type Options = Vec<(String, String)>;

/// The width of a panel section's content.
const WIDTH: f32 = 236.0;
const FIELD: f32 = 36.0;
/// A heading and what stands under it, a part and the next.
const HEAD: f32 = 24.0;
const UNDER: f32 = 8.0;
const PART: f32 = 16.0;
const DESTINATION: f32 = 64.0;
const CURVE: f32 = 112.0;
/// The height of a line of small text.
const TEXT: f32 = 17.0;

fn triggers() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "ON_CLICK",
            tr("panels", "prototypeTriggerOnClick", "On click"),
        ),
        (
            "ON_HOVER",
            tr("panels", "prototypeTriggerWhileHovering", "While hovering"),
        ),
        (
            "ON_PRESS",
            tr("panels", "prototypeTriggerWhilePressing", "While pressing"),
        ),
        (
            "MOUSE_ENTER",
            tr("panels", "prototypeTriggerMouseEnter", "Mouse enter"),
        ),
        (
            "MOUSE_LEAVE",
            tr("panels", "prototypeTriggerMouseLeave", "Mouse leave"),
        ),
        (
            "AFTER_TIMEOUT",
            tr("panels", "prototypeTriggerAfterDelay", "After delay"),
        ),
    ]
}

fn action_names() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "NAVIGATE",
            tr("panels", "prototypeActionNavigate", "Navigate to"),
        ),
        (
            "OVERLAY",
            tr("panels", "prototypeActionOverlay", "Open overlay"),
        ),
        (
            "CHANGE_TO",
            tr("panels", "prototypeActionChangeTo", "Change to"),
        ),
        (
            "SCROLL_TO",
            tr("panels", "prototypeActionScrollTo", "Scroll to"),
        ),
        (
            "SET_VARIABLE",
            tr("panels", "prototypeActionSetVariable", "Set variable"),
        ),
        (
            "SET_VARIABLE_MODE",
            tr("panels", "prototypeActionSetVariableMode", "Change mode"),
        ),
        (
            "CONDITIONAL",
            tr("panels", "prototypeActionConditional", "Conditional"),
        ),
        ("BACK", tr("panels", "prototypeActionBack", "Back")),
        (
            "CLOSE",
            tr("panels", "prototypeActionClose", "Close overlay"),
        ),
    ]
}

fn transitions() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "INSTANT",
            tr("panels", "prototypeAnimationInstant", "Instant"),
        ),
        (
            "DISSOLVE",
            tr("panels", "prototypeAnimationDissolve", "Dissolve"),
        ),
        (
            "SMART_ANIMATE",
            tr("panels", "prototypeAnimationSmartAnimate", "Smart animate"),
        ),
    ]
}

fn easings() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "EASE_OUT",
            tr("panels", "prototypeEasingEaseOut", "Ease out"),
        ),
        ("EASE_IN", tr("panels", "prototypeEasingEaseIn", "Ease in")),
        (
            "EASE_IN_AND_OUT",
            tr("panels", "prototypeEasingEaseInAndOut", "Ease in and out"),
        ),
        ("LINEAR", tr("panels", "prototypeEasingLinear", "Linear")),
        (
            "EASE_IN_BACK",
            tr("panels", "prototypeEasingEaseInBack", "Ease in back"),
        ),
        (
            "EASE_OUT_BACK",
            tr("panels", "prototypeEasingEaseOutBack", "Ease out back"),
        ),
        (
            "EASE_IN_AND_OUT_BACK",
            tr(
                "panels",
                "prototypeEasingEaseInAndOutBack",
                "Ease in and out back",
            ),
        ),
        ("GENTLE", tr("panels", "prototypeEasingGentle", "Gentle")),
        ("QUICK", tr("panels", "prototypeEasingQuick", "Quick")),
        ("BOUNCY", tr("panels", "prototypeEasingBouncy", "Bouncy")),
        ("SLOW", tr("panels", "prototypeEasingSlow", "Slow")),
        (
            "CUSTOM_CUBIC_BEZIER",
            tr("panels", "prototypeEasingCustomBezier", "Custom bezier"),
        ),
        (
            "CUSTOM_SPRING",
            tr("panels", "prototypeEasingCustomSpring", "Custom spring"),
        ),
    ]
}

fn overflows() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "NONE",
            tr("panels", "prototypeOverflowNone", "No scrolling"),
        ),
        (
            "VERTICAL",
            tr("panels", "prototypeOverflowVertical", "Vertical"),
        ),
        (
            "HORIZONTAL",
            tr("panels", "prototypeOverflowHorizontal", "Horizontal"),
        ),
        (
            "BOTH",
            tr("panels", "prototypeOverflowBoth", "Both directions"),
        ),
    ]
}

fn scroll_behaviors() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "SCROLLS",
            tr(
                "panels",
                "prototypeScrollBehaviorScrolls",
                "Scroll with parent",
            ),
        ),
        (
            "FIXED",
            tr("panels", "prototypeScrollBehaviorFixed", "Fixed"),
        ),
        (
            "STICKY_SCROLLS",
            tr("panels", "prototypeScrollBehaviorSticky", "Sticky"),
        ),
    ]
}

fn value_kind_names() -> Vec<(&'static str, &'static str)> {
    vec![
        ("number", tr("panels", "prototypeValueNumber", "Number")),
        ("string", tr("panels", "prototypeValueText", "Text")),
        ("boolean", tr("panels", "prototypeValueBoolean", "Boolean")),
        ("alias", tr("panels", "prototypeValueVariable", "Variable")),
        ("color", tr("panels", "prototypeValueColor", "Colour")),
        (
            "expression",
            tr("panels", "prototypeValueExpression", "Expression"),
        ),
    ]
}

fn booleans() -> Vec<(&'static str, &'static str)> {
    vec![
        ("true", tr("panels", "prototypeValueTrue", "True")),
        ("false", tr("panels", "prototypeValueFalse", "False")),
    ]
}

/// `EXPRESSION_ARITY` (`PrototypeValueEditor.vue`).
const FUNCTIONS: &[(&str, usize)] = &[
    ("ADDITION", 2),
    ("SUBTRACTION", 2),
    ("MULTIPLY", 2),
    ("DIVIDE", 2),
    ("EQUALS", 2),
    ("NOT_EQUAL", 2),
    ("LESS_THAN", 2),
    ("LESS_THAN_OR_EQUAL", 2),
    ("GREATER_THAN", 2),
    ("GREATER_THAN_OR_EQUAL", 2),
    ("AND", 2),
    ("OR", 2),
    ("NOT", 1),
    ("NEGATE", 1),
    ("STRINGIFY", 1),
    ("IS_TRUTHY", 1),
    ("TERNARY", 3),
    ("COMPOSE_COLOR", 2),
];

/// The letters of the panel's text that fit in a line of a note.
const NOTE_LINE: usize = 41;

/// `note` in lines of the panel's width. Japanese and Chinese, whose letters are twice as wide,
/// break between any two of them.
fn broken(note: &str) -> Vec<String> {
    let wide = |letter: char| letter >= '\u{2e80}';
    let width = |text: &str| -> usize { text.chars().map(|c| 1 + usize::from(wide(c))).sum() };
    let mut lines = vec![String::new()];
    let mut add = |piece: &str| {
        if let Some(line) = lines.last_mut() {
            if width(line) + width(piece.trim_end()) <= NOTE_LINE {
                line.push_str(piece);
            } else {
                line.truncate(line.trim_end().len());
                lines.push(piece.to_owned());
            }
        }
    };
    for word in note.split_inclusive(' ') {
        if word.contains(wide) {
            word.chars().for_each(|letter| add(&letter.to_string()));
        } else {
            add(word);
        }
    }
    lines
}

fn owned(options: &[(&str, &str)]) -> Options {
    options
        .iter()
        .map(|(value, label)| ((*value).to_owned(), (*label).to_owned()))
        .collect()
}

fn text(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

fn type_of(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

fn str_at<'v>(value: &'v Value, key: &str) -> Option<&'v str> {
    value.get(key).and_then(Value::as_str)
}

fn num_at(value: &Value, key: &str) -> Option<f64> {
    value.get(key).and_then(Value::as_f64)
}

fn number_zero() -> Value {
    json!({ "kind": "number", "value": 0 })
}

fn reactions_json(node: &SceneNode) -> Vec<Value> {
    let Some(list) = node
        .prototype_reactions
        .value()
        .filter(|list| !list.is_empty())
    else {
        return Vec::new();
    };
    let encoded = encode_node_patch(&NodePatch(vec![NodeField::Prototypereactions(
        Slot::Value(list.clone()),
    )]));
    serde_json::from_str::<Value>(&encoded)
        .ok()
        .and_then(|patch| patch.get("prototypeReactions")?.as_array().cloned())
        .unwrap_or_default()
}

fn decode_reactions(list: &[Value]) -> Result<Vec<PrototypeReaction>, String> {
    let patch = decode_node_patch(&json!({ "prototypeReactions": list }).to_string())?;
    for field in patch.0 {
        if let NodeField::Prototypereactions(Slot::Value(reactions)) = field {
            return Ok(reactions);
        }
    }
    Err("the interactions did not decode".to_owned())
}

/// `asInstanceEdit(change(reaction), inherited)` for the one interaction `id` (`use.ts` `edit`).
fn edited(
    graph: &mut Graph,
    node_id: &JsString,
    id: &str,
    change: impl FnMut(&Value) -> Result<Value, String>,
) -> Result<Vec<PrototypeReaction>, String> {
    let node = graph.node(node_id).ok_or("the layer is gone")?;
    let list = decode_reactions(&with_reaction_change(&reactions_json(node), id, change)?)?;
    let inherited = if type_of(node) == "INSTANCE" {
        graph
            .instance_main_component(node_id)
            .and_then(|main| graph.node(&main)?.prototype_reactions.value().cloned())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let fresh = graph
        .mint_entity_ids(1)?
        .into_iter()
        .next()
        .ok_or("no id for the interaction")?;
    let id = JsString::from(id);
    Ok(list
        .into_iter()
        .map(|reaction| {
            if reaction.id == id {
                as_instance_edit(&reaction, &inherited, &mut || fresh.clone())
            } else {
                reaction
            }
        })
        .collect())
}

// -- What the menus offer -----------------------------------------------------------------------

/// What the selected layer's interactions can name, read once per draw or edit.
struct Offers {
    frames: Options,
    variants: Options,
    layers: Options,
    variables: Options,
    /// A collection's id, name, and modes.
    collections: Vec<(String, String, Options)>,
}

impl Offers {
    fn of(graph: &Graph, page_id: &JsString, node_id: &JsString) -> Self {
        let named = |list: Vec<DestinationOption>| {
            list.into_iter()
                .map(|option| (option.value, option.label))
                .collect()
        };
        let mut variables: Vec<_> = graph
            .vars()
            .variables()
            .values()
            .filter(|variable| !variable.is_deleted())
            .collect();
        variables.sort_by(|a, b| locale_compare(&a.name.0, &b.name.0).total_cmp(&0.0));
        let mut collections: Vec<_> = graph
            .vars()
            .collections()
            .values()
            .filter(|collection| collection.deleted.value() != Some(&true))
            .collect();
        collections.sort_by(|a, b| locale_compare(&a.name.0, &b.name.0).total_cmp(&0.0));
        Offers {
            frames: frames_on_page(graph, page_id)
                .iter()
                .filter_map(|id| {
                    let name = graph.node(id)?.name.value().map(text).unwrap_or_default();
                    Some((text(id), name))
                })
                .collect(),
            variants: named(variant_destinations(graph, node_id)),
            layers: named(scroll_destinations(graph, node_id)),
            variables: variables
                .into_iter()
                .map(|variable| (text(&variable.id), text(&variable.name)))
                .collect(),
            collections: collections
                .into_iter()
                .map(|collection| {
                    let modes = collection
                        .modes
                        .iter()
                        .map(|mode| (text(&mode.mode_id), text(&mode.name)))
                        .collect();
                    (text(&collection.id), text(&collection.name), modes)
                })
                .collect(),
        }
    }

    /// `actionOptions(reaction)`: Change to and Scroll to only where there is something to name, and
    /// always the action the interaction has.
    fn actions(&self, current: &str) -> Options {
        let mut options = owned(&action_names());
        let mut offered = |value: &str, any: bool| {
            let at = options.iter().position(|(option, _)| option == value);
            at.filter(|_| !any).map(|at| options.remove(at))
        };
        let variant = offered("CHANGE_TO", !self.variants.is_empty());
        let layer = offered("SCROLL_TO", !self.layers.is_empty());
        let missing = [variant, layer]
            .into_iter()
            .flatten()
            .find(|(value, _)| value == current);
        if let Some(option) = missing {
            options.insert(2, option);
        }
        options
    }

    /// `destinationOptions(reaction)` and `destinationPlaceholder(reaction)`.
    fn destinations(&self, action: &Value) -> (&Options, &'static str) {
        match str_at(action, "navigation") {
            Some("CHANGE_TO") => (
                &self.variants,
                tr("panels", "prototypeVariantPlaceholder", "Select a variant"),
            ),
            Some("SCROLL_TO") => (
                &self.layers,
                tr("panels", "prototypeLayerPlaceholder", "Select a layer"),
            ),
            _ => (
                &self.frames,
                tr(
                    "panels",
                    "prototypeDestinationPlaceholder",
                    "Select a frame",
                ),
            ),
        }
    }

    fn collection_options(&self) -> Options {
        self.collections
            .iter()
            .map(|(id, name, _)| (id.clone(), name.clone()))
            .collect()
    }

    fn modes(&self, collection_id: Option<&str>) -> Options {
        self.collections
            .iter()
            .find(|(id, _, _)| Some(id.as_str()) == collection_id)
            .map(|(_, _, modes)| modes.clone())
            .unwrap_or_default()
    }
}

/// `kinds`: an expression nests two deep, and one from a file still shows.
fn value_kinds(value: &Value, depth: usize) -> Options {
    let mut kinds = owned(&value_kind_names());
    if depth >= 2 && str_at(value, "kind") != Some("expression") {
        kinds.pop();
    }
    kinds
}

/// `functionOptions`: the operations, after one from a file that this build cannot compute.
fn function_options(current: &str) -> Options {
    let known = FUNCTIONS
        .iter()
        .map(|(name, _)| ((*name).to_owned(), (*name).to_owned()));
    if FUNCTIONS.iter().any(|(name, _)| *name == current) {
        known.collect()
    } else {
        std::iter::once((current.to_owned(), current.to_owned()))
            .chain(known)
            .collect()
    }
}

/// `newValue(kind)`: what a value starts as when its kind changes.
fn new_value(kind: &str, variables: &Options) -> Value {
    match kind {
        "boolean" => json!({ "kind": kind, "value": false }),
        "string" => json!({ "kind": kind, "value": "" }),
        "color" => json!({ "kind": kind, "value": { "r": 0, "g": 0, "b": 0, "a": 1 } }),
        "alias" => json!({
            "kind": kind,
            "variableId": variables.first().map_or("", |(id, _)| id.as_str()),
        }),
        "expression" => {
            json!({ "kind": kind, "fn": "ADDITION", "args": [number_zero(), number_zero()] })
        }
        _ => number_zero(),
    }
}

fn function_value(name: &str) -> Value {
    let arity = FUNCTIONS
        .iter()
        .find(|(known, _)| *known == name)
        .map_or(2, |(_, arity)| *arity);
    json!({ "kind": "expression", "fn": name, "args": vec![number_zero(); arity] })
}

// -- Where a value sits -------------------------------------------------------------------------

/// The value a control edits: of a Set variable or of a condition, and the arguments down to it. A
/// control's id is `kind:root/path/interaction`; the interaction's own id comes last, since one
/// from a file may hold any character.
#[derive(Clone, Debug, PartialEq)]
struct ValuePlace<'a> {
    /// The condition's index, or `None` for the value a Set variable writes.
    block: Option<usize>,
    path: Vec<usize>,
    reaction: &'a str,
}

impl<'a> ValuePlace<'a> {
    fn parse(rest: &'a str) -> Option<Self> {
        let mut parts = rest.splitn(3, '/');
        let root = parts.next()?;
        let path = parts.next()?;
        let reaction = parts.next()?;
        Some(ValuePlace {
            block: if root == "v" {
                None
            } else {
                Some(root.parse().ok()?)
            },
            path: path
                .split('.')
                .filter(|part| !part.is_empty())
                .map(|part| part.parse().ok())
                .collect::<Option<_>>()?,
            reaction,
        })
    }

    fn id(&self) -> String {
        let root = self
            .block
            .map_or_else(|| "v".to_owned(), |index| index.to_string());
        let path: Vec<String> = self.path.iter().map(usize::to_string).collect();
        format!("{root}/{}/{}", path.join("."), self.reaction)
    }

    fn argument(&self, index: usize) -> Self {
        let mut next = self.clone();
        next.path.push(index);
        next
    }

    fn root(&self, reaction: &Value) -> Option<Value> {
        let action = primary_action(reaction).ok().flatten()?;
        match self.block {
            None => Some(action.get("value").cloned().unwrap_or_else(number_zero)),
            Some(index) => action.get("blocks")?.get(index)?.get("condition").cloned(),
        }
    }

    fn read(&self, reaction: &Value) -> Option<Value> {
        self.path
            .iter()
            .try_fold(self.root(reaction)?, |value, index| {
                value.get("args")?.get(*index).cloned()
            })
    }

    /// The interaction with `next` at this place (`setArgument` up to the value's own setter).
    fn write(&self, reaction: &Value, next: Value) -> Result<Value, String> {
        let mut root = self.root(reaction).ok_or("the value is gone")?;
        let mut slot = &mut root;
        for index in &self.path {
            slot = slot
                .get_mut("args")
                .and_then(|args| args.get_mut(*index))
                .ok_or("the argument is gone")?;
        }
        *slot = next;
        match self.block {
            None => set_variable_value(reaction, &root),
            Some(index) => set_conditional_condition(reaction, index as f64, Some(&root)),
        }
    }
}

/// The triggers and the motions that stand as words side by side; the others are in the lists.
const WHEN: [&str; 3] = ["ON_CLICK", "ON_HOVER", "AFTER_TIMEOUT"];
const MOTION: [&str; 3] = ["INSTANT", "DISSOLVE", "SMART_ANIMATE"];

/// The two handles of the picture of an easing. A spring has none; its picture is a curve that swings over its end.
fn curve_of(easing: &str, custom: Option<&Value>) -> [f32; 4] {
    match easing {
        "LINEAR" => [0.0, 0.0, 1.0, 1.0],
        "EASE_IN" => [0.42, 0.0, 1.0, 1.0],
        "EASE_IN_AND_OUT" => [0.42, 0.0, 0.58, 1.0],
        "EASE_IN_BACK" => [0.3, -0.05, 0.7, -0.5],
        "EASE_OUT_BACK" => [0.45, 1.45, 0.8, 1.0],
        "EASE_IN_AND_OUT_BACK" => [0.7, -0.4, 0.4, 1.4],
        "GENTLE" | "QUICK" | "BOUNCY" | "SLOW" | "CUSTOM_SPRING" => [0.2, 1.35, 0.5, 1.0],
        "CUSTOM_CUBIC_BEZIER" => ["x1", "y1", "x2", "y2"]
            .map(|key| custom.and_then(|curve| num_at(curve, key)).unwrap_or(0.0) as f32),
        _ => [0.0, 0.0, 0.58, 1.0],
    }
}

/// `index/interaction`, the id of a condition's own controls.
fn block_place(rest: &str) -> Option<(usize, &str)> {
    let (index, reaction) = rest.split_once('/')?;
    Some((index.parse().ok()?, reaction))
}

// -- Rows ---------------------------------------------------------------------------------------

#[derive(Default)]
struct Rows {
    rows: Vec<ProtoRowData>,
    y: f32,
}

impl Rows {
    fn put(&mut self, kind: &str, id: String, [x, width, height]: [f32; 3], label: &str) {
        self.put_value(kind, id, [x, width, height], label, String::new(), "");
    }

    /// A note over the lines a browser breaks it into; the first line speaks for all of them.
    fn hint(&mut self, note: &str) {
        for (index, line) in broken(note).iter().enumerate() {
            let spoken = if index == 0 {
                note.to_owned()
            } else {
                String::new()
            };
            let place = [8.0, WIDTH - 16.0, TEXT];
            self.put_value("hint", String::new(), place, line, spoken, "");
            self.y += TEXT;
        }
    }

    fn put_value(
        &mut self,
        kind: &str,
        id: String,
        [x, width, height]: [f32; 3],
        label: &str,
        value: String,
        suffix: &str,
    ) {
        self.rows.push(ProtoRowData {
            kind: kind.into(),
            id: id.into(),
            x,
            y: self.y,
            width,
            height,
            label: label.into(),
            value: value.into(),
            suffix: suffix.into(),
            ..ProtoRowData::default()
        });
    }

    /// A heading with the list behind its "..." (`menu` and what it is called) and the action of its minus.
    fn heading(&mut self, title: &str, menu: Option<(String, &str)>, remove: String) {
        let (id, name) = menu.unwrap_or_default();
        self.put_value(
            "heading",
            id,
            [0.0, WIDTH, HEAD],
            title,
            name.to_owned(),
            &remove,
        );
        self.y += HEAD + UNDER;
    }

    /// A select showing `current`'s label, or `placeholder` when the options lack it.
    fn select(
        &mut self,
        id: String,
        [x, width]: [f32; 2],
        label: &str,
        options: &Options,
        current: &str,
        placeholder: &str,
    ) {
        let shown = options
            .iter()
            .find(|(value, _)| value == current)
            .map_or(placeholder, |(_, label)| label.as_str())
            .to_owned();
        self.put_value("select", id, [x, width, FIELD], label, shown, "");
    }

    fn number(&mut self, id: String, [x, width]: [f32; 2], label: &str, value: f64, suffix: &str) {
        let shown = number_text(normalize_number_value(value));
        self.put_value("number", id, [x, width, FIELD], label, shown, suffix);
    }

    /// `PrototypeValueEditor` from `self.y`, which it leaves after its last row.
    fn value_editor(
        &mut self,
        value: &Value,
        place: &ValuePlace<'_>,
        [x, width]: [f32; 2],
        label: &str,
        variables: &Options,
    ) {
        const GAP: f32 = 4.0;
        let id = place.id();
        let kind = str_at(value, "kind").unwrap_or("number");
        self.select(
            format!("proto-kind:{id}"),
            [x, width],
            label,
            &value_kinds(value, place.path.len()),
            kind,
            "",
        );
        self.y += FIELD + GAP;
        match kind {
            "string" => self.put_value(
                "text",
                format!("proto-text:{id}"),
                [x, width, FIELD],
                tr("panels", "prototypeValueText", "Text"),
                str_at(value, "value").unwrap_or("").to_owned(),
                "",
            ),
            "boolean" => {
                let current = value.get("value").and_then(Value::as_bool).unwrap_or(false);
                self.select(
                    format!("proto-bool:{id}"),
                    [x, width],
                    tr("panels", "prototypeValueBoolean", "Boolean"),
                    &owned(&booleans()),
                    if current { "true" } else { "false" },
                    "",
                );
            }
            "alias" => self.select(
                format!("proto-alias:{id}"),
                [x, width],
                tr("panels", "prototypeValueVariable", "Variable"),
                variables,
                str_at(value, "variableId").unwrap_or(""),
                tr(
                    "panels",
                    "prototypeVariablePlaceholder",
                    "Choose a variable",
                ),
            ),
            "color" => {
                let cell = (width - 3.0 * GAP) / 4.0;
                for (index, channel) in ["r", "g", "b", "a"].into_iter().enumerate() {
                    self.number(
                        format!("proto-color-{channel}:{id}"),
                        [x + index as f32 * (cell + GAP), cell],
                        &channel.to_uppercase(),
                        value
                            .get("value")
                            .and_then(|color| num_at(color, channel))
                            .unwrap_or(1.0),
                        "",
                    );
                }
            }
            "expression" => {
                let current = str_at(value, "fn").unwrap_or("");
                self.select(
                    format!("proto-fn:{id}"),
                    [x, width],
                    tr("panels", "prototypeExpressionFunction", "Operation"),
                    &function_options(current),
                    current,
                    "",
                );
                self.y += FIELD;
                for (index, argument) in value
                    .get("args")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .enumerate()
                {
                    self.y += GAP;
                    let at = place.argument(index);
                    self.value_editor(
                        argument,
                        &at,
                        [x, width],
                        tr("panels", "behaviourValue", "Value"),
                        variables,
                    );
                }
                return;
            }
            _ => self.number(
                format!("proto-number:{id}"),
                [x, width],
                tr("panels", "prototypeValueNumber", "Number"),
                num_at(value, "value").unwrap_or(0.0),
                "",
            ),
        }
        self.y += FIELD;
    }

    /// One `prototype-conditional-block`: its name, condition and destination in a bordered box.
    fn block(
        &mut self,
        block: &Value,
        reaction: &str,
        (index, count): (usize, usize),
        offers: &Offers,
    ) {
        const INSET: f32 = 7.0;
        const GAP: f32 = 4.0;
        let inner = [INSET, WIDTH - 2.0 * INSET];
        let top = self.y;
        let frame = self.rows.len();
        self.put("box", String::new(), [0.0, WIDTH, 0.0], "");
        self.y += INSET;
        let last = index + 1 == count;
        let name = match index {
            _ if last => tr("panels", "prototypeElse", "Else"),
            0 => tr("panels", "prototypeIf", "If"),
            _ => tr("panels", "prototypeElseIf", "Else if"),
        };
        let height = if last { TEXT } else { 24.0 };
        self.put("caption", String::new(), [INSET, 100.0, height], name);
        if !last {
            self.put(
                "minus",
                format!("remove-condition:{index}/{reaction}"),
                [WIDTH - INSET - 24.0, 24.0, 24.0],
                tr("panels", "prototypeRemoveCondition", "Remove condition"),
            );
        }
        self.y += height + GAP;
        match block.get("condition").filter(|value| value.is_object()) {
            Some(condition) => {
                let place = ValuePlace {
                    block: Some(index),
                    path: Vec::new(),
                    reaction,
                };
                self.value_editor(
                    condition,
                    &place,
                    inner,
                    tr("panels", "prototypeCondition", "Condition"),
                    &offers.variables,
                );
            }
            None => {
                self.put(
                    "caption",
                    String::new(),
                    [INSET, inner[1], TEXT],
                    tr("panels", "prototypeElse", "Else"),
                );
                self.y += TEXT;
            }
        }
        self.y += GAP;
        let target = block
            .get("actions")
            .and_then(|actions| actions.get(0))
            .filter(|action| str_at(action, "type") == Some("NODE"))
            .and_then(|action| str_at(action, "nodeId"))
            .unwrap_or("");
        self.select(
            format!("proto-block-target:{index}/{reaction}"),
            inner,
            tr("panels", "prototypeDestination", "Destination"),
            &offers.frames,
            target,
            tr(
                "panels",
                "prototypeDestinationPlaceholder",
                "Select a frame",
            ),
        );
        self.y += FIELD + INSET;
        if let Some(row) = self.rows.get_mut(frame) {
            row.height = self.y - top;
        }
    }

    /// A node action's destination, animation, and the numbers of its easing.
    fn node_action(&mut self, action: &Value, reaction: &str, offers: &Offers) {
        let row = FIELD + 6.0;
        let (options, placeholder) = offers.destinations(action);
        let target = str_at(action, "nodeId").unwrap_or("");
        let name = options
            .iter()
            .find(|(value, _)| value == target)
            .map(|(_, label)| label.as_str());
        self.put_value(
            "dest",
            format!("proto-dest:{reaction}"),
            [0.0, WIDTH, DESTINATION],
            tr("panels", "prototypeDestination", "Destination"),
            name.unwrap_or(placeholder).to_owned(),
            // Nothing to go to yet: no button that shows it.
            name.map_or("", |_| target),
        );
        self.y += DESTINATION + PART;
        let none = Value::Null;
        let transition = action.get("transition").unwrap_or(&none);
        let kind = str_at(transition, "type").unwrap_or("INSTANT");
        let animates = kind != "INSTANT";
        let easing_name = tr("panels", "prototypeEasing", "Easing");
        self.heading(
            native("panelMotion"),
            animates.then(|| (format!("proto-easing:{reaction}"), easing_name)),
            String::new(),
        );
        let animation = tr("panels", "prototypeAnimation", "Animation");
        match MOTION.iter().position(|known| *known == kind) {
            Some(index) => self.put_value(
                "motion",
                reaction.to_owned(),
                [0.0, WIDTH, FIELD],
                animation,
                index.to_string(),
                "",
            ),
            None => self.select(
                format!("proto-transition:{reaction}"),
                [0.0, WIDTH],
                animation,
                &owned(&transitions()),
                kind,
                "",
            ),
        }
        if animates {
            let easing = str_at(transition, "easing").unwrap_or("EASE_OUT");
            self.y += FIELD + 6.0;
            let duration = num_at(transition, "duration").unwrap_or(0.3) * 1000.0;
            self.put_value(
                "curve",
                format!("proto-ms:{reaction}"),
                [0.0, WIDTH, CURVE],
                tr("panels", "prototypeDuration", "Duration"),
                easing.to_owned(),
                &number_text(duration.round()),
            );
            if let Some(row) = self.rows.last_mut() {
                let curve = curve_of(easing, transition.get("easingCurve"));
                row.curve = ModelRc::new(VecModel::from(curve.to_vec()));
            }
            self.y += CURVE - FIELD;
            let (key, fields): (&str, &[(&str, &str)]) = match easing {
                "CUSTOM_CUBIC_BEZIER" => (
                    "easingCurve",
                    &[("x1", "X1"), ("y1", "Y1"), ("x2", "X2"), ("y2", "Y2")],
                ),
                "CUSTOM_SPRING" => (
                    "easingSpring",
                    &[
                        ("mass", tr("panels", "prototypeSpringMass", "Mass")),
                        (
                            "stiffness",
                            tr("panels", "prototypeSpringStiffness", "Stiffness"),
                        ),
                        ("damping", tr("panels", "prototypeSpringDamping", "Damping")),
                    ],
                ),
                _ => ("", &[]),
            };
            if !fields.is_empty() {
                self.y += row;
                let count = fields.len() as f32;
                let cell = (WIDTH - 4.0 * (count - 1.0)) / count;
                if let Some(numbers) = transition.get(key) {
                    for (index, (field, label)) in fields.iter().enumerate() {
                        self.number(
                            format!("proto-ease-{field}:{reaction}"),
                            [index as f32 * (cell + 4.0), cell],
                            label,
                            num_at(numbers, field).unwrap_or(0.0),
                            "",
                        );
                    }
                }
            }
        }
        self.y += FIELD;
    }

    fn reaction(&mut self, reaction: &Value, last: bool, alone: bool, offers: &Offers) {
        let id = str_at(reaction, "id").unwrap_or("");
        let trigger = reaction
            .get("trigger")
            .and_then(|trigger| str_at(trigger, "type"))
            .unwrap_or("ON_CLICK");
        let named = tr("panels", "prototypeTrigger", "Trigger");
        // Alone, the interaction goes with the button at the foot of the panel.
        let remove = if alone {
            String::new()
        } else {
            format!("remove:{id}")
        };
        self.heading(
            native("panelWhen"),
            Some((format!("proto-trigger:{id}"), named)),
            remove,
        );
        match WHEN.iter().position(|known| *known == trigger) {
            Some(index) => self.put_value(
                "when",
                id.to_owned(),
                [0.0, WIDTH, FIELD],
                named,
                index.to_string(),
                "",
            ),
            None => self.select(
                format!("proto-trigger:{id}"),
                [0.0, WIDTH],
                named,
                &owned(&triggers()),
                trigger,
                "",
            ),
        }
        self.y += FIELD;
        if trigger_has_delay(trigger) {
            let delay = reaction
                .get("trigger")
                .and_then(|trigger| num_at(trigger, "delay"))
                .unwrap_or(0.0);
            self.y += 6.0;
            self.number(
                format!("proto-delay:{id}"),
                [0.0, WIDTH],
                tr("panels", "prototypeDelay", "Delay"),
                delay,
                "s",
            );
            self.y += FIELD;
        }
        self.y += PART;
        self.heading(native("panelThen"), None, String::new());
        let row = FIELD + 6.0;

        let choice = action_choice(reaction).ok().flatten().unwrap_or_default();
        self.select(
            format!("proto-action:{id}"),
            [0.0, WIDTH],
            tr("panels", "prototypeAction", "Action"),
            &offers.actions(&choice),
            &choice,
            "",
        );
        let action = primary_action(reaction)
            .ok()
            .flatten()
            .unwrap_or(Value::Null);
        match str_at(&action, "type") {
            Some("SET_VARIABLE") => {
                self.y += row;
                self.select(
                    format!("proto-variable:{id}"),
                    [0.0, WIDTH],
                    tr("panels", "prototypeVariable", "Variable"),
                    &offers.variables,
                    str_at(&action, "variableId").unwrap_or(""),
                    tr(
                        "panels",
                        "prototypeVariablePlaceholder",
                        "Choose a variable",
                    ),
                );
                self.y += row;
                let zero = number_zero();
                let value = action.get("value").unwrap_or(&zero);
                let place = ValuePlace {
                    block: None,
                    path: Vec::new(),
                    reaction: id,
                };
                self.value_editor(
                    value,
                    &place,
                    [0.0, WIDTH],
                    tr("panels", "behaviourValue", "Value"),
                    &offers.variables,
                );
            }
            Some("SET_VARIABLE_MODE") => {
                let collection = str_at(&action, "collectionId");
                self.y += row;
                self.select(
                    format!("proto-collection:{id}"),
                    [0.0, WIDTH],
                    tr("panels", "prototypeCollection", "Collection"),
                    &offers.collection_options(),
                    collection.unwrap_or(""),
                    tr(
                        "panels",
                        "prototypeCollectionPlaceholder",
                        "Choose a collection",
                    ),
                );
                self.y += row;
                self.select(
                    format!("proto-mode:{id}"),
                    [0.0, WIDTH],
                    tr("panels", "prototypeMode", "Mode"),
                    &offers.modes(collection),
                    str_at(&action, "modeId").unwrap_or(""),
                    tr("panels", "prototypeModePlaceholder", "Choose a mode"),
                );
                self.y += FIELD;
            }
            Some("CONDITIONAL") => {
                self.y += FIELD;
                let blocks: &[Value] = action
                    .get("blocks")
                    .and_then(Value::as_array)
                    .map_or(&[], Vec::as_slice);
                for (index, block) in blocks.iter().enumerate() {
                    self.y += 6.0;
                    self.block(block, id, (index, blocks.len()), offers);
                }
                self.y += 6.0;
                self.put_value(
                    "link",
                    format!("add-condition:{id}"),
                    [0.0, WIDTH, 32.0],
                    tr("panels", "prototypeAddCondition", "Add condition"),
                    String::new(),
                    "",
                );
                self.y += 32.0;
            }
            Some("NODE") => {
                self.y += row;
                self.node_action(&action, id, offers);
            }
            _ => self.y += FIELD,
        }
        self.y += PART;
        if !last {
            self.put("line", String::new(), [0.0, WIDTH, 1.0], "");
            self.y += 1.0 + PART;
        }
    }
}

fn section_rows(
    graph: &Graph,
    node: &SceneNode,
    node_id: &JsString,
    page_id: &JsString,
    has_frames: bool,
) -> Rows {
    let mut rows = Rows::default();
    if matches!(type_of(node), "FRAME" | "COMPONENT" | "INSTANCE") {
        let overflow = node
            .overflow_direction
            .value()
            .map_or("NONE", |direction| direction.as_str());
        rows.put(
            "caption-row",
            String::new(),
            [8.0, 90.5, FIELD],
            tr("panels", "prototypeOverflow", "Overflow scrolling"),
        );
        rows.select(
            "proto-overflow:0".to_owned(),
            [112.5, WIDTH - 112.5],
            tr("panels", "prototypeOverflow", "Overflow scrolling"),
            &owned(&overflows()),
            overflow,
            "",
        );
        rows.y += FIELD;
        if scroll_needs_clip(graph, node) {
            rows.y += 4.0;
            rows.hint(tr(
                "panels",
                "prototypeOverflowNeedsClip",
                "Turn on Clip content to scroll this frame in play.",
            ));
        }
        rows.y += 6.0;
    }
    if parent_of(graph, node).is_some_and(scrolls_in_play) {
        let behavior = node
            .scroll_behavior
            .value()
            .map_or("SCROLLS", |behavior| behavior.as_str());
        rows.put(
            "caption-row",
            String::new(),
            [8.0, 115.5, FIELD],
            tr(
                "panels",
                "prototypeScrollBehavior",
                "Position when scrolling",
            ),
        );
        rows.select(
            "proto-scroll-behavior:0".to_owned(),
            [137.5, WIDTH - 137.5],
            tr(
                "panels",
                "prototypeScrollBehavior",
                "Position when scrolling",
            ),
            &owned(&scroll_behaviors()),
            behavior,
            "",
        );
        rows.y += FIELD + 6.0;
    }
    let inherited = inherited_reaction_count(graph, node_id);
    if inherited > 0 {
        rows.put_value(
            "link",
            "select-main".to_owned(),
            [0.0, 0.0, 32.0],
            &tr_count(
                "panels",
                "prototypeInheritedInteractions",
                inherited,
                "{count} interaction from the main component",
                "{count} interactions from the main component",
            ),
            "component".to_owned(),
            "",
        );
        rows.y += 32.0;
    }
    let reactions = reactions_json(node);
    if !reactions.is_empty() {
        let offers = Offers::of(graph, page_id, node_id);
        for (index, reaction) in reactions.iter().enumerate() {
            rows.reaction(
                reaction,
                index + 1 == reactions.len(),
                reactions.len() == 1,
                &offers,
            );
        }
    }
    if !has_frames {
        rows.hint(tr(
            "panels",
            "prototypeNoFrames",
            "Add a frame to this page to link to.",
        ));
        rows.y += 6.0;
    }
    // Without a frame to go to, the first interaction can still set a variable or go back.
    if has_frames || reactions.is_empty() {
        rows.put(
            "link",
            "add".to_owned(),
            [0.0, 0.0, 32.0],
            tr("panels", "prototypeAddInteraction", "Add interaction"),
        );
        rows.y += 32.0;
    }
    rows
}

fn parent_of<'g>(graph: &'g Graph, node: &SceneNode) -> Option<&'g SceneNode> {
    graph.node(node.parent_id.value()?.as_ref()?)
}

/// `scrollNeedsClip` (`use.ts`): a frame inside another scrolls only while it clips its content.
fn scroll_needs_clip(graph: &Graph, node: &SceneNode) -> bool {
    !matches!(
        node.overflow_direction.value(),
        None | Some(OverflowDirection::None)
    ) && node.clips_content.value() != Some(&true)
        && parent_of(graph, node).map(type_of) != Some("CANVAS")
}

/// The section's rows as Slint holds them. Rows keep their place across edits, so a text field keeps
/// its caret while every keystroke is written.
#[derive(Default)]
pub struct PrototypeSection {
    rows: Rc<VecModel<ProtoRowData>>,
    /// The pictures of the frames the interactions lead to, as the document was when they were drawn.
    pictures: RefCell<Vec<(String, u64, slint::Image)>>,
    /// The window holds `rows`.
    handed: Cell<bool>,
}

impl PrototypeSection {
    /// Gives each destination the picture of its frame, drawn anew after a change of the document.
    fn add_pictures(&self, app: &App, rows: &mut [ProtoRowData]) {
        let changes = app.editor.undo.changes();
        let mut held = self.pictures.borrow_mut();
        held.retain(|(_, at, _)| *at == changes);
        for row in rows
            .iter_mut()
            .filter(|row| row.kind == "dest" && !row.suffix.is_empty())
        {
            if let Some((_, _, picture)) = held.iter().find(|(id, _, _)| *id == row.suffix.as_str())
            {
                row.picture = picture.clone();
                continue;
            }
            let id = JsString::from(row.suffix.as_str());
            let picture =
                super::super::u9::render_node_thumbnail(app.document.graph(), &id, 96.0, Some(1.0))
                    .unwrap_or_default();
            held.push((row.suffix.to_string(), changes, picture.clone()));
            row.picture = picture;
        }
    }

    pub fn refresh(&self, window: &MainWindow, app: Option<&App>) {
        let proto = window.global::<Proto>();
        let shown = app.and_then(|app| {
            let [id] = app.editor.state.selected_ids.as_slice() else {
                return None;
            };
            let graph = app.document.graph();
            let node = graph.node(id)?;
            if matches!(type_of(node), "CONNECTOR" | "") {
                return None;
            }
            let page_id = &app.editor.state.current_page_id;
            let has_frames = !frames_on_page(graph, page_id).is_empty();
            let rows = section_rows(graph, node, id, page_id, has_frames);
            let only = match reactions_json(node).as_slice() {
                [one] => str_at(one, "id").unwrap_or_default().to_owned(),
                _ => String::new(),
            };
            Some((rows, has_frames, only))
        });
        let Some((mut rows, targets, only)) = shown else {
            proto.set_only("".into());
            proto.set_show(false);
            proto.set_has_targets(false);
            self.rows.clear();
            return;
        };
        // They cost a drawing each, so only while they can be seen.
        if let Some(app) = app
            && window.global::<crate::Frame>().get_mode() == "prototype"
        {
            self.add_pictures(app, &mut rows.rows);
        }
        proto.set_only(only.into());
        for (index, row) in rows.rows.iter().enumerate() {
            match self.rows.row_data(index) {
                Some(current) if current == *row => {}
                Some(_) => self.rows.set_row_data(index, row.clone()),
                None => self.rows.push(row.clone()),
            }
        }
        while self.rows.row_count() > rows.rows.len() {
            self.rows.remove(self.rows.row_count() - 1);
        }
        // Handed over once: where the markup is read at run time, handing the same rows over again
        // builds them anew, and the field being typed in loses its caret.
        if !self.handed.replace(true) {
            proto.set_rows(ModelRc::from(Rc::clone(&self.rows)));
        }
        proto.set_body_height(rows.y);
        proto.set_has_targets(targets);
        proto.set_show(true);
    }
}

// -- Menus and edits ----------------------------------------------------------------------------

/// The one selected layer.
fn selected(app: &App) -> Option<&JsString> {
    match app.editor.state.selected_ids.as_slice() {
        [id] => Some(id),
        _ => None,
    }
}

fn find_reaction(app: &App, id: &str) -> Option<Value> {
    let node = app.document.graph().node(selected(app)?)?;
    reactions_json(node)
        .into_iter()
        .find(|reaction| str_at(reaction, "id") == Some(id))
}

/// The menu of the section's select `kind:rest`.
pub fn menu(app: &App, kind: &str, rest: &str) -> Option<MenuSpec> {
    let node_id = selected(app)?;
    let node = app.document.graph().node(node_id)?;
    let offers = || {
        Offers::of(
            app.document.graph(),
            &app.editor.state.current_page_id,
            node_id,
        )
    };
    let action = |id: &str| primary_action(&find_reaction(app, id)?).ok().flatten();
    let own = |value: Option<&str>| value.map(str::to_owned);
    Some(match kind {
        "proto-overflow" => (
            tr("panels", "prototypeOverflow", "Overflow scrolling"),
            owned(&overflows()),
            own(Some(
                node.overflow_direction
                    .value()
                    .map_or("NONE", |direction| direction.as_str()),
            )),
        ),
        "proto-scroll-behavior" => (
            tr(
                "panels",
                "prototypeScrollBehavior",
                "Position when scrolling",
            ),
            owned(&scroll_behaviors()),
            own(Some(
                node.scroll_behavior
                    .value()
                    .map_or("SCROLLS", |behavior| behavior.as_str()),
            )),
        ),
        "proto-trigger" => {
            let reaction = find_reaction(app, rest)?;
            let current = str_at(reaction.get("trigger")?, "type");
            (
                tr("panels", "prototypeTrigger", "Trigger"),
                owned(&triggers()),
                own(current),
            )
        }
        "proto-action" => {
            let current = action_choice(&find_reaction(app, rest)?).ok().flatten()?;
            (
                tr("panels", "prototypeAction", "Action"),
                offers().actions(&current),
                Some(current),
            )
        }
        "proto-dest" => {
            let action = action(rest)?;
            let offers = offers();
            let options = offers.destinations(&action).0.clone();
            (
                tr("panels", "prototypeDestination", "Destination"),
                options,
                own(str_at(&action, "nodeId")),
            )
        }
        "proto-transition" => {
            let action = action(rest)?;
            let current = str_at(action.get("transition")?, "type");
            (
                tr("panels", "prototypeAnimation", "Animation"),
                owned(&transitions()),
                own(current),
            )
        }
        "proto-easing" => {
            let action = action(rest)?;
            let current = str_at(action.get("transition")?, "easing").unwrap_or("EASE_OUT");
            (
                tr("panels", "prototypeEasing", "Easing"),
                owned(&easings()),
                own(Some(current)),
            )
        }
        "proto-variable" => {
            let action = action(rest)?;
            let current = own(str_at(&action, "variableId"));
            (
                tr("panels", "prototypeVariable", "Variable"),
                offers().variables,
                current,
            )
        }
        "proto-collection" => {
            let action = action(rest)?;
            let current = own(str_at(&action, "collectionId"));
            (
                tr("panels", "prototypeCollection", "Collection"),
                offers().collection_options(),
                current,
            )
        }
        "proto-mode" => {
            let action = action(rest)?;
            let modes = offers().modes(str_at(&action, "collectionId"));
            (
                tr("panels", "prototypeMode", "Mode"),
                modes,
                own(str_at(&action, "modeId")),
            )
        }
        "proto-block-target" => {
            let (index, id) = block_place(rest)?;
            let action = action(id)?;
            let current = action
                .get("blocks")
                .and_then(|blocks| blocks.get(index)?.get("actions")?.get(0))
                .and_then(|first| str_at(first, "nodeId"));
            (
                tr("panels", "prototypeDestination", "Destination"),
                offers().frames,
                own(current),
            )
        }
        "proto-kind" | "proto-fn" | "proto-bool" | "proto-alias" => {
            let place = ValuePlace::parse(rest)?;
            let value = place.read(&find_reaction(app, place.reaction)?)?;
            match kind {
                "proto-kind" => {
                    let label = if place.block.is_some() && place.path.is_empty() {
                        tr("panels", "prototypeCondition", "Condition")
                    } else {
                        tr("panels", "behaviourValue", "Value")
                    };
                    let kinds = value_kinds(&value, place.path.len());
                    (label, kinds, own(str_at(&value, "kind")))
                }
                "proto-fn" => {
                    let current = str_at(&value, "fn").unwrap_or("");
                    (
                        tr("panels", "prototypeExpressionFunction", "Operation"),
                        function_options(current),
                        own(Some(current)),
                    )
                }
                "proto-bool" => {
                    let current = value.get("value")?.as_bool()?.to_string();
                    (
                        tr("panels", "prototypeValueBoolean", "Boolean"),
                        owned(&booleans()),
                        Some(current),
                    )
                }
                _ => {
                    let current = own(str_at(&value, "variableId"));
                    (
                        tr("panels", "prototypeValueVariable", "Variable"),
                        offers().variables,
                        current,
                    )
                }
            }
        }
        _ => return None,
    })
}

/// Writes one property of the selected layer as one undo step.
fn write(app: &mut App, field: NodeField, label: &str) -> Result<(), String> {
    let id = selected(app).cloned().ok_or("no layer is selected")?;
    let App {
        document, editor, ..
    } = app;
    editor
        .update_node_with_undo(
            document.graph_mut(),
            &id,
            &NodePatch(vec![field]),
            JsString::from(label),
        )
        .map_err(|error| error.to_string())
}

fn write_reactions(app: &mut App, list: Vec<PrototypeReaction>, label: &str) -> Result<(), String> {
    write(app, NodeField::Prototypereactions(Slot::Value(list)), label)
}

fn edit(
    app: &mut App,
    id: &str,
    change: impl FnMut(&Value) -> Result<Value, String>,
) -> Result<(), String> {
    let node_id = selected(app).cloned().ok_or("no layer is selected")?;
    let list = edited(app.document.graph_mut(), &node_id, id, change)?;
    write_reactions(app, list, "Edit interaction")
}

/// Applies `value` picked in the menu of `kind:rest`. The option already chosen changes nothing.
pub fn pick(app: &mut App, kind: &str, rest: &str, value: &str) -> Result<(), String> {
    let Some((_, _, current)) = menu(app, kind, rest) else {
        return Ok(());
    };
    if current.as_deref() == Some(value) {
        return Ok(());
    }
    match kind {
        "proto-overflow" => {
            let direction = match value {
                "VERTICAL" => OverflowDirection::Vertical,
                "HORIZONTAL" => OverflowDirection::Horizontal,
                "BOTH" => OverflowDirection::Both,
                _ => OverflowDirection::None,
            };
            write(
                app,
                NodeField::Overflowdirection(Slot::Value(direction)),
                "Change overflow scrolling",
            )
        }
        "proto-scroll-behavior" => {
            let behavior = match value {
                "FIXED" => ScrollBehavior::Fixed,
                "STICKY_SCROLLS" => ScrollBehavior::StickyScrolls,
                _ => ScrollBehavior::Scrolls,
            };
            write(
                app,
                NodeField::Scrollbehavior(Slot::Value(behavior)),
                "Change position when scrolling",
            )
        }
        "proto-trigger" => edit(app, rest, |reaction| set_trigger_type(reaction, value)),
        "proto-action" => edit(app, rest, |reaction| set_action_choice(reaction, value)),
        "proto-dest" => edit(app, rest, |reaction| set_target(reaction, Some(value))),
        "proto-transition" => edit(app, rest, |reaction| set_transition(reaction, value)),
        "proto-easing" => edit(app, rest, |reaction| set_transition_easing(reaction, value)),
        "proto-variable" => edit(app, rest, |reaction| {
            set_variable_target(reaction, Some(value))
        }),
        "proto-collection" => {
            // `setCollection`: a collection comes with its first mode.
            let mode = selected(app).and_then(|id| {
                Offers::of(app.document.graph(), &app.editor.state.current_page_id, id)
                    .modes(Some(value))
                    .into_iter()
                    .next()
                    .map(|(id, _)| id)
            });
            edit(app, rest, |reaction| {
                set_variable_mode_target(reaction, Some(value), mode.as_deref())
            })
        }
        "proto-mode" => edit(app, rest, |reaction| {
            let action = primary_action(reaction)?.unwrap_or(Value::Null);
            set_variable_mode_target(reaction, str_at(&action, "collectionId"), Some(value))
        }),
        "proto-block-target" => {
            let (index, id) = block_place(rest).ok_or("no such condition")?;
            edit(app, id, |reaction| {
                set_conditional_target(reaction, index as f64, Some(value))
            })
        }
        _ => {
            let place = ValuePlace::parse(rest).ok_or("no such value")?;
            let next = match kind {
                "proto-kind" => {
                    let variables = selected(app).map(|id| {
                        Offers::of(app.document.graph(), &app.editor.state.current_page_id, id)
                            .variables
                    });
                    new_value(value, &variables.unwrap_or_default())
                }
                "proto-fn" => function_value(value),
                "proto-bool" => json!({ "kind": "boolean", "value": value == "true" }),
                _ => json!({ "kind": "alias", "variableId": value }),
            };
            edit(app, place.reaction, |reaction| {
                place.write(reaction, next.clone())
            })
        }
    }
}

/// The number a field `kind:rest` holds, and its limits.
fn number_field(app: &App, kind: &str, rest: &str) -> Option<(f64, f64, f64)> {
    const NONE: f64 = f64::INFINITY;
    let transition = |id: &str| -> Option<Value> {
        primary_action(&find_reaction(app, id)?)
            .ok()
            .flatten()?
            .get("transition")
            .cloned()
    };
    Some(match kind {
        "proto-delay" => (
            num_at(find_reaction(app, rest)?.get("trigger")?, "delay")?,
            0.0,
            NONE,
        ),
        "proto-ms" => (
            num_at(&transition(rest)?, "duration").unwrap_or(0.3) * 1000.0,
            0.0,
            NONE,
        ),
        "proto-duration" => (
            num_at(&transition(rest)?, "duration").unwrap_or(0.3),
            0.0,
            NONE,
        ),
        "proto-number" => {
            let place = ValuePlace::parse(rest)?;
            let value = place.read(&find_reaction(app, place.reaction)?)?;
            (num_at(&value, "value")?, -NONE, NONE)
        }
        _ => {
            if let Some(channel) = kind.strip_prefix("proto-color-") {
                let place = ValuePlace::parse(rest)?;
                let value = place.read(&find_reaction(app, place.reaction)?)?;
                let current = num_at(value.get("value")?, channel).unwrap_or(1.0);
                return Some((current, 0.0, 1.0));
            }
            let field = kind.strip_prefix("proto-ease-")?;
            let transition = transition(rest)?;
            match field {
                "x1" | "x2" => (num_at(transition.get("easingCurve")?, field)?, 0.0, 1.0),
                "y1" | "y2" => (num_at(transition.get("easingCurve")?, field)?, -NONE, NONE),
                _ => (num_at(transition.get("easingSpring")?, field)?, 0.01, NONE),
            }
        }
    })
}

/// Commits what was typed in the number field `kind:rest`, as `NumberFieldRoot` does: a draft left
/// as it was, or one that is no number, changes nothing.
pub fn commit(app: &mut App, kind: &str, rest: &str, typed: &str) -> Result<(), String> {
    let Some((current, min, max)) = number_field(app, kind, rest) else {
        return Ok(());
    };
    if typed == number_text(normalize_number_value(current)) {
        return Ok(());
    }
    let Ok((value, _)) = evaluate_number_expression(typed, current, max, false) else {
        return Ok(());
    };
    let value = normalize_number_value(clamp_number_value(value, min, max));
    match kind {
        "proto-delay" => edit(app, rest, |reaction| set_delay(reaction, value)),
        "proto-ms" => edit(app, rest, |reaction| {
            set_transition_duration(reaction, value / 1000.0)
        }),
        "proto-duration" => edit(app, rest, |reaction| {
            set_transition_duration(reaction, value)
        }),
        "proto-number" => {
            let place = ValuePlace::parse(rest).ok_or("no such value")?;
            edit(app, place.reaction, |reaction| {
                place.write(reaction, json!({ "kind": "number", "value": value }))
            })
        }
        _ => {
            if let Some(channel) = kind.strip_prefix("proto-color-") {
                let place = ValuePlace::parse(rest).ok_or("no such value")?;
                return edit(app, place.reaction, |reaction| {
                    let mut next = place.read(reaction).ok_or("the value is gone")?;
                    next["value"][channel] = json!(value);
                    place.write(reaction, next)
                });
            }
            let field = kind.trim_start_matches("proto-ease-");
            edit(app, rest, |reaction| {
                if matches!(field, "x1" | "y1" | "x2" | "y2") {
                    set_transition_curve(reaction, field, value)
                } else {
                    set_transition_spring(reaction, field, value)
                }
            })
        }
    }
}

fn add(app: &mut App) -> Result<(), String> {
    let node_id = selected(app).cloned().ok_or("no layer is selected")?;
    let graph = app.document.graph_mut();
    let id = graph
        .mint_entity_ids(1)?
        .into_iter()
        .next()
        .ok_or("no id for the interaction")?;
    let node = graph.node(&node_id).ok_or("the layer is gone")?;
    let list = decode_reactions(&with_reaction(
        &reactions_json(node),
        create_reaction(&text(&id)),
    ))?;
    write_reactions(app, list, "Add interaction")
}

fn act(app: &mut App, action: &str) -> Result<(), String> {
    let (kind, rest) = action.split_once(':').unwrap_or((action, ""));
    match kind {
        "add" => add(app),
        // A word of the switches: `when:1:<interaction>`.
        "when" | "motion" => {
            let (index, id) = rest.split_once(':').ok_or("no such choice")?;
            let known = if kind == "when" { WHEN } else { MOTION };
            let value = index
                .parse::<usize>()
                .ok()
                .and_then(|index| known.get(index))
                .ok_or("no such choice")?;
            let field = if kind == "when" {
                "proto-trigger"
            } else {
                "proto-transition"
            };
            pick(app, field, id, value)
        }
        "show" => {
            let target = JsString::from(rest);
            app.editor
                .reveal_nodes(app.document.graph(), &[target], 48.0);
            app.sync_view();
            Ok(())
        }
        "remove" => {
            let node = selected(app)
                .and_then(|id| app.document.graph().node(id))
                .ok_or("the layer is gone")?;
            let list = decode_reactions(&without_reaction(&reactions_json(node), rest))?;
            write_reactions(app, list, "Remove interaction")
        }
        "add-condition" => edit(app, rest, add_conditional_block),
        "remove-condition" => {
            let (index, id) = block_place(rest).ok_or("no such condition")?;
            edit(app, id, |reaction| {
                remove_conditional_block(reaction, index as f64)
            })
        }
        "select-main" => {
            let main = selected(app)
                .and_then(|id| app.document.graph().instance_main_component(id))
                .ok_or("the main component is gone")?;
            app.editor.set_selected_ids(vec![main]);
            Ok(())
        }
        _ => Ok(()),
    }
}

impl Shell {
    /// Runs one change of the section; a failure shows as a message, and the section stays as it was.
    pub(in crate::shell) fn prototype_change(
        &mut self,
        change: impl FnOnce(&mut App) -> Result<(), String>,
    ) {
        let Some(app) = self.app() else { return };
        let result = change(&mut app.borrow_mut());
        if let Err(message) = result {
            self.toast(&message, super::super::ToastTone::Error);
        }
        self.after_panel_edit();
    }
}

pub fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let proto = window.global::<Proto>();
    {
        let with = with.clone();
        proto.on_add(move || with(&|shell| shell.prototype_change(add)));
    }
    {
        let with = with.clone();
        proto.on_action(move |id| with(&|shell| shell.prototype_change(|app| act(app, &id))));
    }
    proto.on_text_edited(move |id, typed| {
        with(&|shell| {
            shell.prototype_change(|app| {
                let rest = id.strip_prefix("proto-text:").unwrap_or(&id);
                let place = ValuePlace::parse(rest).ok_or("no such value")?;
                edit(app, place.reaction, |reaction| {
                    let next = json!({ "kind": "string", "value": typed.as_str() });
                    place.write(reaction, next)
                })
            });
        });
    });
}
