//! `editor/styles.ts` and the no-file actions of `editor/design-tokens.ts`: shared styles made from
//! the selection, edits of a shared definition, and forgetting a link to code.

use std::rc::Rc;

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::fields::{self, PatchExt, to_patch};
use scene_graph::scene::shared_styles::shared_style_type_for_kind;
use scene_graph::scene::token_sources::{read_token_sources, token_sources_plugin_data};
use scene_graph::scene::undo::Program;
use scene_graph::scene::values::value_text;
use scene_graph::types::{Field, JsString, NodeField, NodePatch, SceneNode, SharedStyleType, Slot};

use crate::text::js_trim;
use crate::{Act as RootAct, Editor, R, kind, node_id};

/// `STYLE_REF_KEYS` with `SHARED_STYLE_FIELDS` (shared-styles.ts:14, :58); the scene graph keeps
/// its own copy private.
pub(crate) fn style_kind(name: &str) -> Option<(&'static str, &'static [&'static str])> {
    const TEXT: &[&str] = &[
        "fontFamily",
        "fontWeight",
        "italic",
        "fontStyle",
        "fontSize",
        "lineHeight",
        "letterSpacing",
        "textDecoration",
        "textCase",
        "fontFeatures",
        "paragraphSpacing",
        "paragraphIndent",
        "listSpacing",
    ];
    Some(match name {
        "fill" => ("fillStyleId", &["fills"]),
        "stroke" => ("strokeStyleId", &["strokes"]),
        "text" => ("textStyleId", TEXT),
        "effect" => ("effectStyleId", &["effects"]),
        "grid" => ("gridStyleId", &["layoutGrids"]),
        _ => return None,
    })
}

/// A style node's creation: redo (`true`) makes it again from the snapshot, undo deletes it.
#[derive(Debug)]
pub struct StyleNode {
    snapshot: SceneNode,
    parent: Option<JsString>,
}

/// A field of `node` as a patch entry, `undefined` when it has none.
fn field_of(node: &SceneNode, name: &str) -> Option<NodeField> {
    fields::get(node, name).or_else(|| fields::undefined_field(name))
}

/// `supportsStyleKind(node, kind)` (styles.ts:51).
fn supports_style_kind(node: &SceneNode, style: &str) -> bool {
    match kind(node) {
        "CANVAS" => false,
        k if style == "text" => k == "TEXT",
        k if style == "grid" => matches!(k, "FRAME" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE"),
        _ => true,
    }
}

/// `carriesStyleKind(node, kind)` (styles.ts:59): a field that is a non-empty list, or a value
/// that is neither null nor undefined.
fn carries_style_kind(node: &SceneNode, names: &[&str]) -> bool {
    names.iter().any(|name| {
        fields::get(node, name).is_some_and(|f| {
            !fields::holds_undefined(&f)
                && !matches!(
                    value_text(&f).as_str(),
                    "null" | "[]" | r#"{"$undefined":true}"#
                )
        })
    })
}

impl Editor {
    fn selected_layers(&self, g: &Graph) -> Vec<SceneNode> {
        self.state
            .selected_ids
            .iter()
            .filter_map(|id| g.node(id).cloned())
            .collect()
    }

    /// `styleSource(layers, kind)` (styles.ts:67).
    fn style_source<'a>(layers: &'a [SceneNode], style: &str) -> Option<&'a SceneNode> {
        let (_, names) = style_kind(style)?;
        layers
            .iter()
            .find(|l| supports_style_kind(l, style) && carries_style_kind(l, names))
    }

    /// `canCreateStyle(kind)` (styles.ts:113).
    pub fn can_create_style(&self, g: &Graph, style: &str) -> bool {
        Self::style_source(&self.selected_layers(g), style).is_some()
    }

    /// `createStyleNode(ctx, type, fields)` (styles.ts:21): the source id comes from the editor's
    /// counted `crypto.randomUUID`.
    pub fn create_style_node(
        &mut self,
        g: &mut Graph,
        ty: SharedStyleType,
        fields: &NodePatch,
    ) -> R<JsString> {
        let node_type = if ty == SharedStyleType::Text {
            "TEXT"
        } else {
            "RECTANGLE"
        };
        let props = fields.spread(&NodePatch(vec![
            NodeField::Sharedstyletype(Slot::Value(Some(ty))),
            NodeField::Internalonly(Slot::Value(true)),
        ]));
        let page = self.state.current_page_id.clone();
        let id = g.create_node(node_type, &page, &props)?;
        self.e7.uuids += 1;
        let uuid = scene_graph::scene::uuid::random_uuid()
            .unwrap_or_else(|| format!("00000000-0000-4000-8000-{:012}", self.e7.uuids));
        let uuid = JsString::from(uuid.as_str());
        let Some(node) = g.node_mut(&id) else {
            return Ok(id);
        };
        if let Field::Value(source) = &mut node.source {
            source.id = Some(uuid);
        }
        let step = Rc::new(StyleNode {
            snapshot: node.clone(),
            parent: node.parent_id.value().cloned().flatten(),
        });
        self.push(
            g,
            &JsString::from("Add style"),
            Program::Run(RootAct::E7(super::Act::Style(step.clone(), true))),
            Program::Run(RootAct::E7(super::Act::Style(step, false))),
        );
        Ok(id)
    }

    pub(crate) fn run_style_act(&mut self, g: &mut Graph, step: &StyleNode, redo: bool) -> R<()> {
        let id = node_id(&step.snapshot);
        if redo {
            g.create_node_with_id(
                &id,
                kind(&step.snapshot),
                step.parent.as_ref(),
                &to_patch(&step.snapshot),
            )?;
        } else {
            g.delete_node(&id)?;
        }
        Ok(())
    }

    /// `createStyleFromSelection(kind, name)` (styles.ts:78): the new style node's id.
    pub fn create_style_from_selection(
        &mut self,
        g: &mut Graph,
        style: &str,
        name: &JsString,
    ) -> R<Option<JsString>> {
        let layers = self.selected_layers(g);
        let (Some((ref_key, names)), Some(ty)) = (
            style_kind(style),
            shared_style_type_for_kind(style)
                .and_then(|t| SharedStyleType::from_units(&JsString::from(t).0)),
        ) else {
            return Ok(None);
        };
        let Some(first) = Self::style_source(&layers, style).cloned() else {
            return Ok(None);
        };
        let mut patch = NodePatch(names.iter().filter_map(|n| field_of(&first, n)).collect());
        let trimmed = js_trim(&name.0);
        patch.put(NodeField::Name(Slot::Value(if trimmed.is_empty() {
            first.name.value().cloned().unwrap_or_default()
        } else {
            JsString(trimmed.to_vec())
        })));
        self.run_batch(g, &JsString::from("Create style"), |e, g| {
            let id = e.create_style_node(g, ty, &patch)?;
            let style_id = g
                .node(&id)
                .and_then(|n| n.source.value())
                .and_then(|s| s.id.clone())
                .unwrap_or_default();
            for layer in &layers {
                if !supports_style_kind(layer, style) {
                    continue;
                }
                let Some(reference) = style_ref(ref_key, &style_id) else {
                    continue;
                };
                e.update_node_with_undo(
                    g,
                    &node_id(layer),
                    &NodePatch(vec![reference]),
                    JsString::from(format!("Apply {style} style").as_str()),
                )?;
            }
            e.request_render();
            Ok(Some(id))
        })
    }

    /// `updateSharedStyle(styleId, kind, changes)` (styles.ts:155): the style id and the linked
    /// layers, or `None` when no such style exists.
    pub fn update_shared_style(
        &mut self,
        g: &mut Graph,
        style_id: &JsString,
        style: &str,
        changes: &NodePatch,
    ) -> R<Option<Vec<JsString>>> {
        let (Some((ref_key, names)), Some(ty)) =
            (style_kind(style), shared_style_type_for_kind(style))
        else {
            return Ok(None);
        };
        let found = g.shared_style_layers().values().find_map(|id| {
            g.node(id).filter(|n| {
                n.source.value().and_then(|s| s.id.as_ref()) == Some(style_id)
                    && n.shared_style_type
                        .value()
                        .and_then(|t| t.as_ref())
                        .is_some_and(|t| t.as_str() == ty)
            })
        });
        let Some(found) = found.cloned() else {
            return Ok(None);
        };
        let mut patch = NodePatch(
            names
                .iter()
                .filter_map(|n| changes.field(n).cloned())
                .collect(),
        );
        if let Some(NodeField::Name(Slot::Value(name))) = changes.field("name") {
            let trimmed = js_trim(&name.0);
            patch.put(NodeField::Name(Slot::Value(if trimmed.is_empty() {
                found.name.value().cloned().unwrap_or_default()
            } else {
                JsString(trimmed.to_vec())
            })));
        }
        if let Some(description @ NodeField::Symboldescription(Slot::Value(_))) =
            changes.field("symbolDescription")
        {
            patch.put(description.clone());
        }
        let found_id = node_id(&found);
        let linked: Vec<JsString> = g
            .nodes()
            .filter(|n| {
                node_id(n) != found_id
                    && fields::get(n, ref_key).as_ref().and_then(ref_value) == Some(style_id)
            })
            .map(node_id)
            .collect();
        self.run_batch(g, &JsString::from("Edit style"), |e, g| {
            for layer in &linked {
                let Some(reference) = style_ref(ref_key, style_id) else {
                    continue;
                };
                let mut layer_patch = NodePatch(vec![reference]);
                for name in names {
                    let Some(value) = patch.field(name) else {
                        continue;
                    };
                    if g.has_instance_override_at(layer, name)? {
                        continue;
                    }
                    layer_patch.put(value.clone());
                }
                if layer_patch.0.len() == 1 {
                    continue;
                }
                e.update_node_with_undo(
                    g,
                    layer,
                    &layer_patch,
                    JsString::from("Update style layer"),
                )?;
            }
            e.update_node_with_undo(g, &found_id, &patch, JsString::from("Edit style"))
        })?;
        self.request_render();
        Ok(Some(linked))
    }

    /// `unlinkTokenSource(id)` (design-tokens.ts:95): forgets a link to code.
    pub fn unlink_token_source(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        let sources = read_token_sources(g);
        let is_it = |source: &JsValue| match source {
            JsValue::Object(fields) => {
                matches!(fields.get("id"), Some(JsValue::String(s)) if *s == id.0)
            }
            _ => false,
        };
        if !sources.iter().any(is_it) {
            return Ok(());
        }
        let kept: Vec<JsValue> = sources.into_iter().filter(|s| !is_it(s)).collect();
        let data = token_sources_plugin_data(g, &kept)?;
        let root = g.root_id().clone();
        self.update_node_with_undo(
            g,
            &root,
            &NodePatch(vec![NodeField::Plugindata(Slot::Value(data))]),
            JsString::from("Unlink code"),
        )
    }
}

/// The style id a reference field holds.
fn ref_value(field: &NodeField) -> Option<&JsString> {
    match field {
        NodeField::Fillstyleid(Slot::Value(Some(s)))
        | NodeField::Strokestyleid(Slot::Value(Some(s)))
        | NodeField::Textstyleid(Slot::Value(Some(s)))
        | NodeField::Effectstyleid(Slot::Value(Some(s)))
        | NodeField::Gridstyleid(Slot::Value(Some(s))) => Some(s),
        _ => None,
    }
}

/// `{[refKey]: styleId}`.
fn style_ref(ref_key: &str, style_id: &JsString) -> Option<NodeField> {
    let mut field = fields::undefined_field(ref_key)?;
    let value = Slot::Value(Some(style_id.clone()));
    match &mut field {
        NodeField::Fillstyleid(s)
        | NodeField::Strokestyleid(s)
        | NodeField::Textstyleid(s)
        | NodeField::Effectstyleid(s)
        | NodeField::Gridstyleid(s) => *s = value,
        _ => return None,
    }
    Some(field)
}
