//! The SceneGraph-taking exports of `packages/dom-css/src` as driver ops: the Rust side of
//! `rust/parity/dom-css/graph.ts`. [`dom_css_ops`] is the [`sg_script::ExtraOps`] function of the
//! driver crate `dom-css-graph-rs`; it handles the dom-css ops and leaves every other op to the
//! caller's chain (`sg-instance-ops`, then `sg-variable-ops`).

#![forbid(unsafe_code)]

pub mod behaviour;
pub mod border;
pub mod components;
pub mod controls;
mod drawn;
mod encode;
pub mod flow;
pub mod grid;
mod js;
pub mod num;
pub mod position;
mod read;
mod references;
pub mod stacking;
pub mod text;

use js_json::Json;
use js_value::JsValue;
use scene_graph::scene::Graph;
use sg_script::read::{field, invalid, units_text};
use sg_script::{Op, Script};

use encode::encode;
use read::R;

fn axis(op: Op<'_>) -> R<position::Axis> {
    match field(op, "axis") {
        Some(Json::Str(s)) if units_text(s) == "width" => Ok(position::Axis::Width),
        Some(Json::Str(s)) if units_text(s) == "height" => Ok(position::Axis::Height),
        _ => Err(invalid("\"axis\" must be width or height")),
    }
}

/// `numbers(op, key)`: a list of numbers (`$num` markers included).
fn numbers_list(op: Op<'_>, key: &str) -> R<Vec<f64>> {
    let Some(Json::Arr(items)) = field(op, key) else {
        return Err(invalid(format!("\"{key}\" must be a list of numbers")));
    };
    items
        .iter()
        .map(|item| {
            let wrapper = vec![(js_value::units("n"), item.clone())];
            sg_script::read::num(&wrapper, "n")
                .map_err(|_| invalid(format!("\"{key}\" must be a list of numbers")))
        })
        .collect()
}

/// The `applyParagraphs` op: `fields.textParagraphs`, `spaceAfter`, `indents`, `hangingList`.
fn apply_paragraphs_op(g: &mut Graph, op: Op<'_>) -> R<String> {
    use scene_graph::types::{NodeField, Slot};
    let id = sg_script::read::text(op, "id")?;
    read::node_named(g, &id)?;
    let patch = sg_script::read::node_fields(op, "fields")?;
    let paragraphs = patch
        .0
        .into_iter()
        .find_map(|f| match f {
            NodeField::Textparagraphs(Slot::Value(list)) => Some(list),
            _ => None,
        })
        .unwrap_or_default();
    let space_after = numbers_list(op, "spaceAfter")?;
    let indents = numbers_list(op, "indents")?;
    if space_after.len() != paragraphs.len() || indents.len() != paragraphs.len() {
        return Err(invalid(
            "\"spaceAfter\" and \"indents\" must have one entry per paragraph",
        ));
    }
    let hanging_list = sg_script::read::optional_bool(op, "hangingList")?.unwrap_or(false);
    text::apply_paragraphs(
        g,
        &id,
        text::Rich {
            paragraphs,
            space_after,
            indents,
            hanging_list,
        },
    )?;
    Ok(encode(&JsValue::Undefined))
}

/// The `applyStacking` op: `id` (the container), `style`, and `parts`, a list of `{ id, style }`.
fn apply_stacking_op(g: &mut Graph, op: Op<'_>) -> R<String> {
    let id = sg_script::read::text(op, "id")?;
    read::node_named(g, &id)?;
    let style = read::style(op)?;
    let Some(Json::Arr(items)) = field(op, "parts") else {
        return Err(invalid("\"parts\" must be a list"));
    };
    let mut parts = Vec::new();
    for item in items {
        let Json::Obj(entries) = item else {
            return Err(invalid("\"parts\" must be a list of objects"));
        };
        let part_id = sg_script::read::text(entries, "id")?;
        read::node_named(g, &part_id)?;
        parts.push(stacking::Painted {
            id: part_id,
            style: read::style(entries)?,
        });
    }
    stacking::apply_stacking(g, &id, &style, &parts)?;
    Ok(encode(&JsValue::Undefined))
}

/// The `referencedLayers` op: `root`, `variants`, `references` and `taken` (element keys).
fn referenced_layers_op(g: &Graph, op: Op<'_>) -> R<String> {
    let text_list = |key: &str, items: &[Json]| -> R<Vec<Vec<u16>>> {
        items
            .iter()
            .map(|item| match item {
                Json::Str(text) => Ok(text.clone()),
                _ => Err(invalid(format!("\"{key}\" must be a list of strings"))),
            })
            .collect()
    };
    let root = references::element(field(op, "root"))?;
    let Some(Json::Arr(variants)) = field(op, "variants") else {
        return Err(invalid("\"variants\" must be a list"));
    };
    let variants: Vec<scene_graph::types::JsString> = text_list("variants", variants)?
        .into_iter()
        .map(scene_graph::types::JsString)
        .collect();
    let Some(Json::Obj(entries)) = field(op, "references") else {
        return Err(invalid("\"references\" must be an object"));
    };
    let mut models: Vec<(Vec<u16>, references::Component)> = Vec::new();
    for (id, model) in entries {
        models.push((id.clone(), references::component(Some(model))?));
    }
    let taken = match field(op, "taken") {
        None | Some(Json::Null) => Vec::new(),
        Some(Json::Arr(items)) => text_list("taken", items)?,
        Some(_) => return Err(invalid("\"taken\" must be a list")),
    };
    Ok(encode(&references::referenced_layers(
        g, root, &variants, &models, &taken,
    )?))
}

/// `flowOf(op)`.
fn flow_kind(op: Op<'_>) -> R<flow::Flow> {
    match field(op, "flow") {
        Some(Json::Str(s)) => flow::Flow::parse(&units_text(s)),
        _ => None,
    }
    .ok_or_else(|| invalid("\"flow\" must be block, flex, grid or inline"))
}

/// `parentFlowOf(op)`.
fn parent_flow(op: Op<'_>) -> R<flow::ParentFlow> {
    match field(op, "parentFlow") {
        Some(Json::Str(s)) if units_text(s) == "none" => Some(flow::ParentFlow::None),
        Some(Json::Str(s)) => flow::Flow::parse(&units_text(s)).map(flow::ParentFlow::Of),
        _ => None,
    }
    .ok_or_else(|| invalid("\"parentFlow\" must be none, block, flex, grid or inline"))
}

/// `namedCss(name)`: the named `css` callback of `addGridContainer`.
/// A `css` callback: `(field, literal) => text`.
type Css = Box<dyn Fn(&str, &str) -> String>;

fn named_css(op: Op<'_>) -> R<Css> {
    let name = match field(op, "css") {
        None => "literal".to_owned(),
        Some(Json::Str(s)) => units_text(s),
        Some(other) => return Err(unknown_callback(other)),
    };
    match name.as_str() {
        "literal" => Ok(Box::new(|_, literal| literal.to_owned())),
        "field" => Ok(Box::new(|field, literal| format!("{field}:{literal}"))),
        "var" => Ok(Box::new(|field, literal| {
            format!("var(--{field}, {literal})")
        })),
        _ => Err(invalid(format!("unknown callback \"{name}\""))),
    }
}

/// The error for a callback name that is not text (`String(name)` of the value).
fn unknown_callback(value: &Json) -> String {
    let shown = match value {
        Json::Null => "null".to_owned(),
        Json::Bool(b) => b.to_string(),
        Json::Num(n) => js_json::number_to_string(*n),
        Json::Arr(_) => String::new(),
        _ => "[object Object]".to_owned(),
    };
    invalid(format!("unknown callback \"{shown}\""))
}

fn numbers(values: [f64; 4]) -> JsValue {
    let mut object = js_value::JsObject::new();
    for (key, value) in ["top", "right", "bottom", "left"].into_iter().zip(values) {
        object.insert(key, JsValue::Number(value));
    }
    JsValue::Object(object)
}

/// The dom-css ops, or `None` for an op another slice owns.
pub fn dom_css_ops(
    _script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<R<String>> {
    Some(match name {
        "borderWidths" => read::node(g, op, "id")
            .and_then(border::border_widths)
            .map(|widths| encode(&numbers(widths))),
        "textCaseToCSS" => Ok(text_case(op)),
        "ownLayerName" => read::node(g, op, "id").map(|node| encode(&own_layer_name(node))),
        "addGridContainer" => (|| {
            let mut style = read::style(op)?;
            let node = read::node(g, op, "id")?;
            let css = named_css(op)?;
            grid::add_grid_container(&mut style, node, &*css);
            Ok(encode(&JsValue::Object(style)))
        })(),
        "addGridPlacement" => (|| {
            let mut style = read::style(op)?;
            grid::add_grid_placement(&mut style, read::node(g, op, "id")?);
            Ok(encode(&JsValue::Object(style)))
        })(),
        "constraintSizes" => (|| {
            let node = read::node(g, op, "id")?;
            let parent = read::optional_node(g, op, "parent")?;
            let axis = axis(op)?;
            position::constraint_sizes(node, parent, axis).map(|b| encode(&JsValue::Bool(b)))
        })(),
        "placement" => (|| {
            let node = read::node(g, op, "id")?;
            let parent = read::optional_node(g, op, "parent")?;
            Ok(match position::placement(node, parent) {
                None => "null".to_owned(),
                Some(frame) => {
                    let mut object = js_value::JsObject::new();
                    object.insert(
                        "parent",
                        frame.map_or(JsValue::Undefined, |f| {
                            f.id.value()
                                .map_or(JsValue::Undefined, |id| JsValue::String(id.0.clone()))
                        }),
                    );
                    encode(&JsValue::Object(object))
                }
            })
        })(),
        "addPositioning" => (|| {
            let mut style = read::style(op)?;
            let node = read::node(g, op, "id")?;
            let parent = read::optional_node(g, op, "parent")?;
            position::add_positioning(&mut style, node, parent)?;
            Ok(encode(&JsValue::Object(style)))
        })(),
        "applyGridPlacement" => (|| {
            let id = sg_script::read::text(op, "id")?;
            read::node_named(g, &id)?;
            flow::apply_grid_placement(g, &id, &read::style(op)?)?;
            Ok(encode(&JsValue::Undefined))
        })(),
        "applyContainerLayout" => (|| {
            let id = sg_script::read::text(op, "id")?;
            read::node_named(g, &id)?;
            let tag = sg_script::read::optional_text(op, "tag")?;
            let tag = tag.map_or_else(|| "div".to_owned(), |t| String::from_utf16_lossy(&t.0));
            let style = read::style(op)?;
            let flow = flow_kind(op)?;
            flow::apply_container_layout(g, &id, &tag, &style, flow)?;
            Ok(encode(&JsValue::Undefined))
        })(),
        "applyWrappedAlignContent" => (|| {
            let id = sg_script::read::text(op, "id")?;
            read::node_named(g, &id)?;
            flow::apply_wrapped_align_content(g, &id, &read::style(op)?)?;
            Ok(encode(&JsValue::Undefined))
        })(),
        "applyFlowSizing" => (|| {
            let id = sg_script::read::text(op, "id")?;
            read::node_named(g, &id)?;
            let style = read::style(op)?;
            let display = sg_script::read::text(op, "display")?;
            let parent_flow = parent_flow(op)?;
            flow::apply_flow_sizing(
                g,
                &id,
                &style,
                &String::from_utf16_lossy(&display.0),
                parent_flow,
            )?;
            Ok(encode(&JsValue::Undefined))
        })(),
        "applyParagraphs" => apply_paragraphs_op(g, op),
        "uniformLetterSpacing" => read::node(g, op, "id").map(|node| {
            encode(
                &text::uniform_letter_spacing(node).map_or(JsValue::Undefined, |length| {
                    let mut object = js_value::JsObject::new();
                    object.insert("unit", JsValue::string(length.unit.as_str()));
                    object.insert("value", JsValue::Number(length.value));
                    JsValue::Object(object)
                }),
            )
        }),
        "variantConditions" => (|| {
            let set = read::node(g, op, "id")?;
            let variants = ids_list(g, op, "variants")?;
            Ok(encode(&behaviour::variant_conditions(g, set, &variants)))
        })(),
        "drawsAsMain" => (|| {
            let instance = read::node(g, op, "instance")?;
            let main = read::node(g, op, "main")?;
            Ok(encode(&JsValue::Bool(drawn::draws_as_main(
                g, instance, main,
            ))))
        })(),
        "shownText" => (|| {
            let instance = read::node(g, op, "instance")?;
            let property = sg_script::read::text(op, "propertyId")?;
            let shown = drawn::shown_text(g, instance, &property)?;
            Ok(encode(
                &shown.map_or(JsValue::Undefined, |t| JsValue::String(t.0)),
            ))
        })(),
        "behaviourArgs" => {
            read::node(g, op, "id").map(|set| encode(&behaviour::behaviour_args(g, set)))
        }
        "layerKind" => {
            read::optional_node(g, op, "id").map(|node| encode(&behaviour::layer_kind(g, node)))
        }
        "ownerVariants" => {
            read::node(g, op, "id").map(|owner| encode(&ids(behaviour::owner_variants(g, owner))))
        }
        "collectionVariables" => Ok(encode(&ids(collection_variables(g)))),
        "referenceValues" => (|| {
            let instance = read::node(g, op, "instance")?;
            let component = references::component(field(op, "component"))?;
            Ok(encode(&references::reference_values(
                g, instance, &component,
            )?))
        })(),
        "placementOnly" => (|| {
            let element = references::element(field(op, "element"))?;
            Ok(encode(&references::placement_only_op(element)))
        })(),
        "referencedLayers" => referenced_layers_op(g, op),
        "behaviourControls" => (|| {
            let root = sg_script::read::text(op, "root")?;
            Ok(encode(&controls::behaviour_controls(g, &root)?))
        })(),
        "applyStacking" => apply_stacking_op(g, op),
        "buttonReset" => Ok(encode(&JsValue::Object(components::reset_object(
            &components::BUTTON_RESET,
        )))),
        "inputReset" => Ok(encode(&JsValue::Object(components::reset_object(
            &components::INPUT_RESET,
        )))),
        "inputValue" => (|| {
            let kind = sg_script::read::text(op, "kind")?.to_string();
            Ok(encode(
                &components::input_value(&kind).map_or(JsValue::Undefined, JsValue::string),
            ))
        })(),
        "isGroup" => (|| {
            let kind = sg_script::read::text(op, "kind")?.to_string();
            Ok(encode(&JsValue::Bool(components::is_group(&kind))))
        })(),
        "slotProps" => (|| {
            let set = read::node(g, op, "id")?;
            let string_list = |key: &str, default_empty: bool| -> R<Vec<String>> {
                match field(op, key) {
                    None if default_empty => Ok(Vec::new()),
                    Some(Json::Arr(items)) => items
                        .iter()
                        .map(|item| match item {
                            Json::Str(s) => Ok(units_text(s)),
                            _ => Err(invalid(format!("\"{key}\" must be a list of strings"))),
                        })
                        .collect(),
                    _ => Err(invalid(format!("\"{key}\" must be a list of strings"))),
                }
            };
            let elements = string_list("elements", false)?;
            let mut taken: std::collections::HashSet<String> =
                string_list("taken", true)?.into_iter().collect();
            let parts: std::collections::HashSet<String> =
                string_list("parts", true)?.into_iter().collect();
            let out = components::slot_props(g, set, &elements, &mut taken, &parts);
            Ok(encode(&out.to_js()))
        })(),
        _ => return None,
    })
}

/// `variants` of an op: a list of ids of nodes the graph holds.
fn ids_list<'a>(g: &'a Graph, op: Op<'_>, key: &str) -> R<Vec<&'a scene_graph::types::SceneNode>> {
    match field(op, key) {
        Some(Json::Arr(items)) => items
            .iter()
            .map(|item| match item {
                Json::Str(id) => read::node_named(g, &scene_graph::types::JsString(id.clone())),
                _ => Err(invalid(format!("\"{key}\" must be a list of strings"))),
            })
            .collect(),
        _ => Err(invalid(format!("\"{key}\" must be a list of strings"))),
    }
}

/// A list of ids as the list value the TS driver returns.
fn ids(list: Vec<scene_graph::types::JsString>) -> JsValue {
    JsValue::Array(list.into_iter().map(|id| JsValue::String(id.0)).collect())
}

/// `collectionVariables(graph)`, as the ids of the variables: every live collection's variables,
/// collection by collection, in each collection's own order.
fn collection_variables(g: &Graph) -> Vec<scene_graph::types::JsString> {
    let vars = g.vars();
    vars.collections()
        .values()
        .filter(|collection| !collection.is_deleted())
        .flat_map(|collection| collection.variable_ids.iter())
        .filter(|id| vars.variables().contains_key(*id))
        .cloned()
        .collect()
}

/// `textCaseToCSS(op.value)`.
fn text_case(op: Op<'_>) -> String {
    let css = match field(op, "value") {
        Some(Json::Str(s)) => match units_text(s).as_str() {
            "UPPER" => Some("uppercase"),
            "LOWER" => Some("lowercase"),
            "TITLE" => Some("capitalize"),
            _ => None,
        },
        _ => None,
    };
    encode(&css.map_or(JsValue::Undefined, JsValue::string))
}

/// `ownLayerName(node)`: the name, unless it is empty or only repeats the layer's type.
fn own_layer_name(node: &scene_graph::types::SceneNode) -> JsValue {
    let Some(name) = node.name.value().filter(|n| !n.0.is_empty()) else {
        return JsValue::Undefined;
    };
    let type_text = node.type_.value().map(|t| js_value::units(t.as_str()));
    if type_text.as_deref() == Some(name.0.as_slice()) {
        return JsValue::Undefined;
    }
    JsValue::String(name.0.clone())
}

#[cfg(test)]
mod tests;
