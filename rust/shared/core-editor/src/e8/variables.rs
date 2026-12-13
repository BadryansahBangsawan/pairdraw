//! Variable members of a layer proxy (`accessors/variables.ts`, `variables/bindings.ts`):
//! `resolvedVariableModes`, `setExplicitVariableModeForCollection`,
//! `clearExplicitVariableModeForCollection` and `setBoundVariable`.

use scene_graph::scene::Graph;
use scene_graph::scene::variables::Fallback;
use scene_graph::types::JsString;

use super::value::{self, V};
use super::{error, type_error, unported};
use crate::e7::Scope;
use crate::{Editor, R, assert_node_editable, kind};

/// `NODE_FIELDS` of bindings.ts: Figma's field and the document field it binds, in the order
/// Figma's message lists them.
const NODE_FIELDS: &[(&str, &str)] = &[
    ("height", "height"),
    ("width", "width"),
    ("characters", "text"),
    ("itemSpacing", "itemSpacing"),
    ("paddingLeft", "paddingLeft"),
    ("paddingRight", "paddingRight"),
    ("paddingTop", "paddingTop"),
    ("paddingBottom", "paddingBottom"),
    ("visible", "visible"),
    ("cornerRadius", "cornerRadius"),
    ("topLeftRadius", "topLeftRadius"),
    ("topRightRadius", "topRightRadius"),
    ("bottomLeftRadius", "bottomLeftRadius"),
    ("bottomRightRadius", "bottomRightRadius"),
    ("strokeWeight", "strokeWeight"),
    ("strokeTopWeight", "borderTopWeight"),
    ("strokeBottomWeight", "borderBottomWeight"),
    ("strokeLeftWeight", "borderLeftWeight"),
    ("strokeRightWeight", "borderRightWeight"),
    ("minWidth", "minWidth"),
    ("maxWidth", "maxWidth"),
    ("minHeight", "minHeight"),
    ("maxHeight", "maxHeight"),
    ("counterAxisSpacing", "counterAxisSpacing"),
    ("opacity", "opacity"),
    ("gridRowGap", "gridRowGap"),
    ("gridColumnGap", "gridColumnGap"),
];

/// `TEXT_BINDABLE_FIELDS` (scene-graph types.ts).
const TEXT_FIELDS: &[&str] = &[
    "fontFamily",
    "fontSize",
    "fontStyle",
    "fontWeight",
    "letterSpacing",
    "lineHeight",
    "paragraphSpacing",
    "paragraphIndent",
];

const CORNER_FIELDS: &[&str] = &[
    "topLeftRadius",
    "topRightRadius",
    "bottomLeftRadius",
    "bottomRightRadius",
];

const CONTAINER_FIELDS: &[&str] = &[
    "itemSpacing",
    "paddingLeft",
    "paddingRight",
    "paddingTop",
    "paddingBottom",
    "counterAxisSpacing",
    "gridRowGap",
    "gridColumnGap",
];

/// `fieldType(field)`.
fn field_type(field: &str) -> &'static str {
    match field {
        "characters" | "fontFamily" | "fontStyle" => "STRING",
        "visible" => "BOOLEAN",
        _ => "FLOAT",
    }
}

/// `assertBindableField(field)`.
fn assert_bindable_field(field: &V) -> R<String> {
    if let V::Str(units) = field {
        let name = String::from_utf16_lossy(units);
        if name == "fills" || name == "strokes" {
            return Err(error(
                "in setBoundVariable: fills and strokes variable bindings must be set on paints directly",
            ));
        }
        let known = NODE_FIELDS.iter().any(|(f, _)| *f == name) || TEXT_FIELDS.contains(&&*name);
        if known {
            return Ok(name);
        }
    }
    let names: Vec<String> = NODE_FIELDS
        .iter()
        .map(|(f, _)| *f)
        .chain(TEXT_FIELDS.iter().copied())
        .map(|f| format!("\"{f}\""))
        .collect();
    Err(error(format!(
        "in setBoundVariable: Property \"field\" failed validation: Invalid option: expected one of {}",
        names.join("|")
    )))
}

/// A value as a template literal writes it into a message.
fn message_text(value: &V) -> R<String> {
    match value {
        V::Str(units) => Ok(JsString(units.clone()).spelled()),
        // `String(value)` of the host objects whose text is deterministic.
        V::Other(super::value::OtherKind::Set(_)) => Ok("[object Set]".to_owned()),
        V::Other(super::value::OtherKind::Map(_)) => Ok("[object Map]".to_owned()),
        V::Other(super::value::OtherKind::BigInt(digits)) => Ok(digits.clone()),
        V::Bytes(_) => Ok(value.js_string()),
        // A Date's text is the host's locale and time zone; a function or mixed value is ADR-004.
        V::Other(_) | V::Node(_) | V::Func | V::Mixed => {
            Err(unported("a message naming a host value"))
        }
        other => Ok(other.js_string()),
    }
}

/// `collectionId(collection)`: a string itself, otherwise its `id`.
fn collection_id(collection: &V) -> R<V> {
    match collection {
        V::Str(_) => Ok(collection.clone()),
        V::Undef | V::Null => Err(type_error(format!(
            "Cannot read properties of {} (reading 'id')",
            collection.js_string()
        ))),
        V::Node(id) => Ok(V::Str(id.0.clone())),
        V::Obj(_) => Ok(collection.get("id")),
        // `collection.id` is `undefined` for every value without the property.
        _ => Ok(V::Undef),
    }
}

impl Editor {
    /// `resolvedVariableModes`: the mode each collection gives the layer.
    pub(super) fn resolved_variable_modes(&mut self, g: &mut Graph, id: &JsString) -> R<V> {
        self.raw(g, id)?;
        let mut modes = Vec::new();
        let collections: Vec<JsString> = g.vars().collections().keys().cloned().collect();
        for collection in collections {
            let mode = g.get_node_variable_mode_id(id, &collection, Fallback::Active);
            if !mode.0.is_empty() {
                modes.push((collection.0, V::Str(mode.0)));
            }
        }
        Ok(V::Obj(modes))
    }

    /// `setVariableModes(target, internals, variableModes)`.
    fn set_variable_modes(&mut self, g: &mut Graph, id: &JsString, modes: V) -> R<()> {
        self.raw(g, id)?;
        Editor::edit_node(g, id, vec![(units("variableModes"), modes)])?;
        self.reconcile_variable_layouts(g, &Scope::Subtrees(vec![id.clone()]))?;
        Ok(())
    }

    /// `setLayerBinding(graph, node, field, variable)`.
    fn set_layer_binding(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        field: &str,
        variable: Option<&JsString>,
    ) -> R<()> {
        if field == "cornerRadius" && variable.is_none() {
            return Ok(());
        }
        if field == "cornerRadius" || CORNER_FIELDS.contains(&field) {
            // `separateCorners`.
            let Some(node) = g.node(id).cloned() else {
                return Ok(());
            };
            let changes = super::visual::independent_corner_changes(&node)?;
            if !changes.is_empty() {
                let keys: Vec<JsString> =
                    changes.iter().map(|(k, _)| JsString(k.clone())).collect();
                g.update_node(id, value::to_patch(&V::Obj(changes))?)?;
                g.record_instance_override(id, &keys)?;
            }
        }
        let fields: Vec<&str> = if field == "cornerRadius" {
            CORNER_FIELDS.to_vec()
        } else {
            NODE_FIELDS
                .iter()
                .filter(|(f, _)| *f == field)
                .map(|(_, d)| *d)
                .collect()
        };
        for name in fields {
            match variable {
                Some(variable) => g.bind_variable(id, name, variable)?,
                None => g.unbind_variable(id, name)?,
            }
        }
        self.reconcile_variable_layouts(g, &Scope::Subtrees(vec![id.clone()]))?;
        Ok(())
    }

    /// The variable methods, or `None` for another method.
    pub(super) fn variable_calls(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        method: &str,
        args: &[V],
    ) -> Option<R<V>> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(V::Undef);
        let run = |e: &mut Editor, g: &mut Graph| -> R<V> {
            match method {
                "setExplicitVariableModeForCollection" => {
                    let collection = collection_id(&arg(0))?;
                    let mode = arg(1);
                    let found = collection.as_str().and_then(|c| {
                        g.vars().collections().get(&c).map(|c| {
                            c.modes
                                .iter()
                                .any(|m| matches!(&mode, V::Str(u) if *u == m.mode_id.0))
                        })
                    });
                    if found != Some(true) {
                        return Err(error(format!(
                            "in setExplicitVariableModeForCollection: Could not find modeId {} in variable set with variableCollectionId: '{}'",
                            message_text(&collection)?,
                            message_text(&mode)?
                        )));
                    }
                    let node = e.raw(g, id)?;
                    let mut modes = match value::node_field(&node, "variableModes") {
                        V::Obj(modes) => modes,
                        _ => Vec::new(),
                    };
                    if let V::Str(key) = &collection {
                        value::assign(&mut modes, &V::Obj(vec![(key.clone(), mode)]));
                    }
                    e.set_variable_modes(g, id, V::Obj(modes))?;
                    Ok(V::Undef)
                }
                "clearExplicitVariableModeForCollection" => {
                    let node = e.raw(g, id)?;
                    let modes = match value::node_field(&node, "variableModes") {
                        V::Obj(modes) => modes,
                        _ => Vec::new(),
                    };
                    let collection = collection_id(&arg(0))?;
                    // `id in modes` converts the id to a property key.
                    let key: Vec<u16> = match &collection {
                        V::Str(units) => units.clone(),
                        other => message_text(other)?.encode_utf16().collect(),
                    };
                    if modes.iter().any(|(k, _)| *k == key) {
                        let kept = modes.into_iter().filter(|(k, _)| *k != key).collect();
                        e.set_variable_modes(g, id, V::Obj(kept))?;
                    }
                    Ok(V::Undef)
                }
                // "setBoundVariable"
                _ => {
                    let field = assert_bindable_field(&arg(0))?;
                    let variable = arg(1);
                    let bound = match &variable {
                        V::Null => None,
                        _ => {
                            let wanted = match &variable {
                                V::Str(_) => variable.clone(),
                                other => collection_id(other)?,
                            };
                            let found = wanted
                                .as_str()
                                .and_then(|v| g.vars().variables().get(&v).cloned());
                            let Some(found) = found else {
                                return Err(error("in setBoundVariable: Variable not found"));
                            };
                            let found_type = found.type_.as_str();
                            if found_type != field_type(&field) {
                                return Err(error(format!(
                                    "in setBoundVariable: variable of resolved type '{found_type}' cannot be bound to '{field}'"
                                )));
                            }
                            Some(found.id)
                        }
                    };
                    let node = e.raw(g, id)?;
                    let node_kind = kind(&node);
                    let is_text_field = TEXT_FIELDS.contains(&field.as_str());
                    let has = if field == "characters" || is_text_field {
                        node_kind == "TEXT"
                    } else if CONTAINER_FIELDS.contains(&field.as_str()) {
                        matches!(
                            node_kind,
                            "FRAME" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE"
                        )
                    } else {
                        true
                    };
                    if !has {
                        return Ok(V::Undef);
                    }
                    assert_node_editable(g, id)?;
                    if is_text_field {
                        let length = match value::node_field(&node, "text") {
                            V::Str(text) => text.len(),
                            _ => 0,
                        };
                        if length == 0 {
                            // `setEmptyTextBinding`: the layer keeps only some text fields.
                            if !["fontFamily", "fontSize", "letterSpacing", "lineHeight"]
                                .contains(&field.as_str())
                            {
                                return Err(error(format!(
                                    "in setBoundVariable: Pairdraw binds {field} only on text that has characters"
                                )));
                            }
                            match &bound {
                                Some(variable) => g.bind_variable(id, &field, variable)?,
                                None => g.unbind_variable(id, &field)?,
                            }
                            e.reconcile_variable_layouts(g, &Scope::Subtrees(vec![id.clone()]))?;
                            return Ok(V::Undef);
                        }
                        // A text binds every character, as setting the field on the whole text
                        // does (`setRangeBoundVariable(0, text.length, ...)`).
                        let (runs, paragraph) = super::range::bind_text_range(
                            g,
                            &node,
                            0.0,
                            length as f64,
                            &field,
                            bound.as_ref(),
                        )?;
                        g.update_node(
                            id,
                            crate::patch(vec![scene_graph::types::NodeField::Styleruns(
                                scene_graph::types::Slot::Value(runs),
                            )]),
                        )?;
                        e.request_render();
                        if paragraph.is_some()
                            && ["paragraphSpacing", "paragraphIndent"].contains(&field.as_str())
                        {
                            // `setRangeParagraphSpacing` checks the font after writing the runs.
                            let method = if field == "paragraphSpacing" {
                                "setRangeParagraphSpacing"
                            } else {
                                "setRangeParagraphIndent"
                            };
                            return Err(super::error(super::text::unloaded_text_font(
                                method,
                                &value::node_object(&node),
                            )));
                        }
                        return Ok(V::Undef);
                    }
                    e.set_layer_binding(g, id, &field, bound.as_ref())?;
                    Ok(V::Undef)
                }
            }
        };
        matches!(
            method,
            "setExplicitVariableModeForCollection"
                | "clearExplicitVariableModeForCollection"
                | "setBoundVariable"
        )
        .then(|| run(self, g))
    }
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}
