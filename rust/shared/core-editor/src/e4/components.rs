//! `components.ts`, `components/create.ts`, `components/variant-set.ts` and
//! `components/instances.ts` (create and detach): making components and sets, and placing and
//! detaching instances.

use std::rc::Rc;

use scene_graph::matrix;
use scene_graph::scene::Graph;
use scene_graph::scene::undo::Program;
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyType, InstanceOverrideState, JsString, NodeField,
    NodePatch, NodeType, Record, SceneNode, Slot, decode_node_patch,
};

use super::record::{Subtree, restore_subtree, snapshot_subtree};
use super::{Act, Detached};
use crate::text::js_trim;
use crate::{Act as RootAct, Editor, R, child_ids, kind, node_id, patch, truthy_parent};

/// `DEFAULT_FRAME_FILL` as `newLayerDefaults('COMPONENT')` copies it.
fn component_defaults() -> R<NodePatch> {
    decode_node_patch(
        r#"{"fills":[{"type":"SOLID","color":{"r":1,"g":1,"b":1,"a":1},"opacity":1,"visible":true}]}"#,
    )
}

fn name_of(node: &SceneNode) -> JsString {
    node.name.value().cloned().unwrap_or_default()
}

fn run(act: Act) -> Program<RootAct> {
    Program::Run(RootAct::E4(act))
}

fn root(act: RootAct) -> Program<RootAct> {
    Program::Run(act)
}

/// A JavaScript string as a list of code units split on `/`.
fn split_slash(name: &JsString) -> Vec<Vec<u16>> {
    name.0
        .split(|u| *u == u16::from(b'/'))
        .map(<[u16]>::to_vec)
        .collect()
}

/// `parseVariantName(name)`: `Property=Value` pairs, the later of a repeated key winning.
fn parse_variant_name(name: &JsString) -> Vec<(Vec<u16>, Vec<u16>)> {
    let mut values: Vec<(Vec<u16>, Vec<u16>)> = Vec::new();
    for part in name.0.split(|u| *u == u16::from(b',')) {
        let part = js_trim(part);
        let Some(eq) = part.iter().position(|u| *u == u16::from(b'=')) else {
            continue;
        };
        let key = js_trim(&part[..eq]).to_vec();
        let value = js_trim(&part[eq + 1..]).to_vec();
        match values.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = value,
            None => values.push((key, value)),
        }
    }
    values
}

/// `deriveVariantProperties` results: the set's definitions and each component's values and name.
struct Derived {
    definitions: Vec<ComponentPropertyDefinition>,
    variants: Vec<(JsString, Record<JsString>, JsString)>,
}

fn uniq_units(items: impl IntoIterator<Item = Vec<u16>>) -> Vec<Vec<u16>> {
    let mut out: Vec<Vec<u16>> = Vec::new();
    for item in items {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

fn variant_definition(
    id: JsString,
    name: JsString,
    options: Vec<Vec<u16>>,
) -> ComponentPropertyDefinition {
    let default = options.first().cloned().unwrap_or_default();
    ComponentPropertyDefinition {
        default_value: JsString(default),
        description: scene_graph::types::Field::Absent,
        id,
        name,
        preferred_values: scene_graph::types::Field::Absent,
        slot_settings: scene_graph::types::Field::Absent,
        type_: ComponentPropertyType::Variant,
        variant_options: scene_graph::types::Field::Value(
            options.into_iter().map(JsString).collect(),
        ),
    }
}

fn join_units(parts: Vec<Vec<u16>>, sep: &str) -> JsString {
    let sep: Vec<u16> = sep.encode_utf16().collect();
    let mut out = Vec::new();
    for (i, part) in parts.into_iter().enumerate() {
        if i > 0 {
            out.extend(&sep);
        }
        out.extend(part);
    }
    JsString(out)
}

impl Editor {
    /// `createComponentPropertyId()`. Every document has an editor that counts from the start, so
    /// counted ids would meet in the document that a component is copied to.
    pub(crate) fn mint_property_id(&mut self) -> JsString {
        self.e4.minted += 1;
        JsString::from(scene_graph::scene::uuid::component_property_id(self.e4.minted).as_str())
    }

    /// `deriveSlashVariantProperties`.
    fn derive_slash(&mut self, components: &[SceneNode]) -> Option<Derived> {
        let counts: Vec<usize> = components
            .iter()
            .map(|c| {
                name_of(c)
                    .0
                    .iter()
                    .filter(|u| **u == u16::from(b'/'))
                    .count()
            })
            .collect();
        let slashes = counts.first().copied().unwrap_or(0);
        if slashes == 0 || !counts.iter().all(|c| *c == slashes) {
            return None;
        }
        let mut definitions = Vec::new();
        let mut names: Vec<JsString> = Vec::new();
        for index in 0..slashes {
            let id = self.mint_property_id();
            let name = if index == 0 {
                JsString::from("Variant")
            } else {
                JsString::from(format!("Property {}", index + 1).as_str())
            };
            names.push(name.clone());
            definitions.push(variant_definition(id, name, Vec::new()));
        }
        let mut options: Vec<Vec<Vec<u16>>> = vec![Vec::new(); slashes];
        let mut variants = Vec::new();
        for component in components {
            let parts = split_slash(&name_of(component));
            let mut values: Vec<(JsString, JsString)> = Vec::new();
            let mut shown: Vec<Vec<u16>> = Vec::new();
            for (index, name) in names.iter().enumerate() {
                let value = parts
                    .get(index + 1)
                    .map(|p| js_trim(p).to_vec())
                    .unwrap_or_default();
                if !options[index].contains(&value) {
                    options[index].push(value.clone());
                }
                shown.push(value.clone());
                values.push((name.clone(), JsString(value)));
            }
            variants.push((node_id(component), Record(values), join_units(shown, ", ")));
        }
        for (definition, options) in definitions.iter_mut().zip(options) {
            definition.default_value = JsString(options.first().cloned().unwrap_or_default());
            definition.variant_options =
                scene_graph::types::Field::Value(options.into_iter().map(JsString).collect());
        }
        Some(Derived {
            definitions,
            variants,
        })
    }

    /// `deriveNamedVariantProperties`.
    fn derive_named(&mut self, components: &[SceneNode]) -> Option<Derived> {
        let parsed: Vec<Vec<(Vec<u16>, Vec<u16>)>> = components
            .iter()
            .map(|c| parse_variant_name(&name_of(c)))
            .collect();
        if parsed.iter().any(Vec::is_empty) {
            return None;
        }
        let names = uniq_units(parsed.iter().flatten().map(|(k, _)| k.clone()));
        let value_of = |values: &Vec<(Vec<u16>, Vec<u16>)>, name: &Vec<u16>| {
            values
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.clone())
                .unwrap_or_default()
        };
        let mut definitions = Vec::new();
        for name in &names {
            let options = uniq_units(parsed.iter().map(|values| value_of(values, name)));
            let id = self.mint_property_id();
            definitions.push(variant_definition(id, JsString(name.clone()), options));
        }
        let variants = components
            .iter()
            .zip(&parsed)
            .map(|(component, values)| {
                let entries: Vec<(JsString, JsString)> = names
                    .iter()
                    .map(|n| (JsString(n.clone()), JsString(value_of(values, n))))
                    .collect();
                let pairs: Vec<Vec<u16>> = entries
                    .iter()
                    .map(|(k, v)| {
                        let mut pair = k.0.clone();
                        pair.push(u16::from(b'='));
                        pair.extend(&v.0);
                        pair
                    })
                    .collect();
                (node_id(component), Record(entries), join_units(pairs, ", "))
            })
            .collect();
        Some(Derived {
            definitions,
            variants,
        })
    }

    /// `derivePlainNameVariantProperties`.
    fn derive_plain(&mut self, components: &[SceneNode]) -> Option<Derived> {
        if components.is_empty() {
            return None;
        }
        let mut seen: Vec<(Vec<u16>, usize)> = Vec::new();
        let mut values: Vec<Vec<u16>> = Vec::new();
        for component in components {
            let name = name_of(component);
            let trimmed = js_trim(&name.0).to_vec();
            let base = if trimmed.is_empty() {
                "Variant".encode_utf16().collect()
            } else {
                trimmed
            };
            let count = match seen.iter_mut().find(|(b, _)| *b == base) {
                Some(entry) => {
                    entry.1 += 1;
                    entry.1
                }
                None => {
                    seen.push((base.clone(), 1));
                    1
                }
            };
            values.push(if count == 1 {
                base
            } else {
                let mut out = base;
                out.extend(format!(" {count}").encode_utf16());
                out
            });
        }
        let id = self.mint_property_id();
        let definition = variant_definition(
            id,
            JsString::from("Property 1"),
            uniq_units(values.iter().cloned()),
        );
        let variants = components
            .iter()
            .zip(values)
            .map(|(component, value)| {
                (
                    node_id(component),
                    Record(vec![(
                        JsString::from("Property 1"),
                        JsString(value.clone()),
                    )]),
                    JsString(value),
                )
            })
            .collect();
        Some(Derived {
            definitions: vec![definition],
            variants,
        })
    }

    /// `applyVariantProperties(graph, components, setId)` (variant-set.ts:48).
    fn apply_variant_properties(
        &mut self,
        g: &mut Graph,
        components: &[SceneNode],
        set_id: &JsString,
    ) -> R<()> {
        let derived = self
            .derive_slash(components)
            .or_else(|| self.derive_named(components))
            .or_else(|| self.derive_plain(components));
        let Some(derived) = derived else {
            return Ok(());
        };
        for (id, values, name) in derived.variants {
            g.update_node(
                &id,
                patch(vec![
                    NodeField::Componentpropertyvalues(Slot::Value(values)),
                    NodeField::Name(Slot::Value(name)),
                ]),
            )?;
        }
        g.update_node(
            set_id,
            patch(vec![NodeField::Componentpropertydefinitions(Slot::Value(
                derived.definitions,
            ))]),
        )
    }

    /// `variantSetProps(graph, components, parentId, 'canvas')` (variant-set.ts:24).
    pub(super) fn variant_set_props(
        &self,
        g: &Graph,
        components: &[SceneNode],
        parent_id: &JsString,
    ) -> R<NodePatch> {
        let refs: Vec<&SceneNode> = components.iter().collect();
        let bounds = g.axis_aligned_bounds_in_parent(&refs, parent_id);
        let padding = 20.0;
        let first = components
            .first()
            .map(|c| {
                let name = name_of(c);
                let head = name
                    .0
                    .split(|u| *u == u16::from(b'/'))
                    .next()
                    .unwrap_or(&[]);
                js_trim(head).to_vec()
            })
            .unwrap_or_default();
        let name = if first.is_empty() {
            JsString::from("Component Set")
        } else {
            JsString(first)
        };
        let mut props = decode_node_patch(&format!(
            r#"{{"fills":[],"strokes":[{{"type":"SOLID","color":{{"r":{},"g":{},"b":{},"a":1}},"opacity":1,"visible":true,"weight":1,"align":"INSIDE","dashPattern":[10,5]}}],"cornerRadius":5}}"#,
            138.0 / 255.0,
            56.0 / 255.0,
            245.0 / 255.0
        ))?;
        for field in [
            NodeField::Name(Slot::Value(name)),
            NodeField::X(Slot::Value(bounds.x - padding)),
            NodeField::Y(Slot::Value(bounds.y - padding)),
            NodeField::Width(Slot::Value(bounds.width + padding * 2.0)),
            NodeField::Height(Slot::Value(bounds.height + padding * 2.0)),
        ] {
            props.0.push(field);
        }
        Ok(props)
    }

    /// `createComponentFromSelection(selectedNodes, wrapSelectionInContainer)` (components.ts:21).
    pub fn create_component_from_selection(&mut self, g: &mut Graph) -> R<()> {
        let selected = self.selected_nodes(g);
        let Some(first) = selected.first() else {
            return Ok(());
        };
        let prev_selection = self.state.selected_ids.clone();
        if selected.len() == 1 {
            let node = first.clone();
            let id = node_id(&node);
            if kind(&node) == "COMPONENT" {
                return Ok(());
            }
            // `assertComponentSourceScope(..., { instancesOnly: true })`.
            let mut parent = truthy_parent(&node).and_then(|p| g.node(p));
            let mut steps = 0;
            while let Some(p) = parent {
                if kind(p) == "INSTANCE" {
                    return Err(format!(
                        "Error: in Create component: Cannot create component from node. Instance \"{}\" keeps its own layers; detach it or create the component outside it.",
                        String::from_utf16_lossy(&name_of(p).0)
                    ));
                }
                steps += 1;
                if steps > 1_000_000 {
                    break;
                }
                parent = truthy_parent(p).and_then(|id| g.node(id));
            }
            if matches!(kind(&node), "FRAME" | "GROUP") {
                let component = patch(vec![NodeField::Type(Slot::Value(NodeType::Component))]);
                let previous = patch(vec![NodeField::Type(Slot::Value(
                    node.type_.value().copied().unwrap_or(NodeType::Frame),
                ))]);
                g.update_node(&id, component.clone())?;
                self.set_selected_ids(vec![id.clone()]);
                self.push(
                    g,
                    &JsString::from("Create component"),
                    Program::Seq(vec![
                        root(RootAct::Update(id.clone(), component)),
                        root(RootAct::Select(vec![id.clone()])),
                    ]),
                    Program::Seq(vec![
                        root(RootAct::Update(id, previous)),
                        root(RootAct::Select(prev_selection)),
                    ]),
                );
                return Ok(());
            }
        }
        let mut extra = component_defaults()?;
        if selected.len() == 1 {
            extra
                .0
                .push(NodeField::Name(Slot::Value(name_of(&selected[0]))));
        }
        self.wrap_selection_with(g, crate::ContainerType::Component, &extra)?;
        Ok(())
    }

    /// `canCombineComponentsAsVariants(nodes)` (components.ts:63).
    pub fn can_combine_as_variants(&self, g: &Graph, nodes: &[SceneNode]) -> bool {
        if nodes.len() < 2 {
            return false;
        }
        if !nodes
            .iter()
            .all(|n| kind(n) == "COMPONENT" && !matches!(n.internal_only.value(), Some(true)))
        {
            return false;
        }
        self.wrappable_parent_id(g, nodes).is_some()
    }

    /// `createComponentSetFromComponents(selectedNodes, wrap)` (components.ts:71).
    pub fn create_component_set_from_components(&mut self, g: &mut Graph) -> R<()> {
        let selected = self.selected_nodes(g);
        if !self.can_combine_as_variants(g, &selected) {
            return Ok(());
        }
        let parent_id = crate::parent_or(&selected[0], &self.state.current_page_id);
        let props = self.variant_set_props(g, &selected, &parent_id)?;
        let Some(container) =
            self.wrap_selection_with(g, crate::ContainerType::ComponentSet, &props)?
        else {
            return Ok(());
        };
        self.apply_variant_properties(g, &selected, &container)
    }

    /// `createInstanceFromComponent(componentId, x, y, parentId)` (instances.ts:106).
    pub fn create_instance_from_component(
        &mut self,
        g: &mut Graph,
        component_id: &JsString,
        x: Option<f64>,
        y: Option<f64>,
        parent_id: Option<JsString>,
    ) -> R<Option<JsString>> {
        let parent_id = parent_id.unwrap_or_else(|| self.state.current_page_id.clone());
        self.run_batch(g, &JsString::from("Create instance"), |e, g| {
            e.create_instance(g, component_id, x, y, &parent_id)
        })
    }

    /// `createInstance` (instances.ts:75).
    fn create_instance(
        &mut self,
        g: &mut Graph,
        component_id: &JsString,
        x: Option<f64>,
        y: Option<f64>,
        parent_id: &JsString,
    ) -> R<Option<JsString>> {
        let Some(component) = g.node(component_id).cloned() else {
            return Ok(None);
        };
        if kind(&component) != "COMPONENT" {
            return Ok(None);
        }
        if !g.can_create_instance(component_id, parent_id) {
            return Ok(None);
        }
        if !self.prepare_slot_edits(g, std::slice::from_ref(parent_id))? {
            return Ok(None);
        }
        let previous = self.state.selected_ids.clone();
        // `defaultInstancePlacement`.
        let bounds = g.axis_aligned_world_bounds(&component);
        let world = (bounds.x + bounds.width + 40.0, bounds.y);
        let local = match g.node(parent_id) {
            None => world,
            Some(parent) => match matrix::invert(&g.world_matrix_of(parent)) {
                Some(inverse) => matrix::map_point(&inverse, world.0, world.1),
                None => world,
            },
        };
        let overrides = patch(vec![
            NodeField::X(Slot::Value(x.unwrap_or(local.0))),
            NodeField::Y(Slot::Value(y.unwrap_or(local.1))),
        ]);
        let Some(instance_id) = g.create_instance(component_id, parent_id, &overrides)? else {
            return Ok(None);
        };
        if x.is_none() && y.is_none() {
            self.align_instance_world_bounds(g, &instance_id, parent_id, world)?;
        }
        self.set_selected_ids(vec![instance_id.clone()]);
        let subtree = Rc::new(snapshot_subtree(g, &instance_id));
        self.push(
            g,
            &JsString::from("Create instance"),
            run(Act::Recreate {
                id: instance_id.clone(),
                parent: parent_id.clone(),
                subtree,
            }),
            run(Act::Remove {
                id: instance_id.clone(),
                select: previous,
            }),
        );
        Ok(Some(instance_id))
    }

    /// `alignInstanceWorldBounds` (instances.ts:54).
    fn align_instance_world_bounds(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        parent_id: &JsString,
        target: (f64, f64),
    ) -> R<()> {
        let Some(instance) = g.node(id).cloned() else {
            return Ok(());
        };
        let bounds = g.axis_aligned_world_bounds(&instance);
        let delta = (target.0 - bounds.x, target.1 - bounds.y);
        let inverse = g
            .node(parent_id)
            .and_then(|p| matrix::invert(&g.world_matrix_of(p)));
        let (x, y) = (
            instance.x.value().copied().unwrap_or(f64::NAN),
            instance.y.value().copied().unwrap_or(f64::NAN),
        );
        let (dx, dy) = match inverse {
            None => delta,
            Some(inverse) => {
                let origin = matrix::map_point(&inverse, 0.0, 0.0);
                let moved = matrix::map_point(&inverse, delta.0, delta.1);
                (moved.0 - origin.0, moved.1 - origin.1)
            }
        };
        g.update_node(
            id,
            patch(vec![
                NodeField::X(Slot::Value(x + dx)),
                NodeField::Y(Slot::Value(y + dy)),
            ]),
        )
    }

    /// `detachInstance(selectedNode)` (instances.ts:117).
    pub fn detach_selected_instance(&mut self, g: &mut Graph) -> R<()> {
        let Some(node) = self.selected_node(g) else {
            return Ok(());
        };
        if kind(&node) != "INSTANCE" {
            return Ok(());
        }
        let id = node_id(&node);
        let previous =
            Detached {
                id: id.clone(),
                component_id: node.component_id.value().cloned().flatten(),
                overrides: node.instance_overrides.value().cloned().unwrap_or(
                    InstanceOverrideState {
                        descendants: Vec::new(),
                        self_: Vec::new(),
                    },
                ),
                nested: nested_instance_overrides(g, &id),
            };
        g.detach_instance(&id)?;
        self.set_selected_ids(vec![id.clone()]);
        self.push(
            g,
            &JsString::from("Detach instance"),
            run(Act::Detach(id)),
            run(Act::Reattach(Rc::new(previous))),
        );
        Ok(())
    }

    /// The undo of a detach (instances.ts:134).
    pub(super) fn reattach(&mut self, g: &mut Graph, previous: &Detached) -> R<()> {
        g.update_node(
            &previous.id,
            patch(vec![
                NodeField::Type(Slot::Value(NodeType::Instance)),
                NodeField::Componentid(Slot::Value(previous.component_id.clone())),
                NodeField::Instanceoverrides(Slot::Value(previous.overrides.clone())),
            ]),
        )?;
        for (id, overrides) in &previous.nested {
            g.update_node(
                id,
                patch(vec![NodeField::Instanceoverrides(Slot::Value(
                    overrides.clone(),
                ))]),
            )?;
        }
        Ok(())
    }

    /// `restoreSubtree` for a redone instance creation (instances.ts:96).
    pub(super) fn recreate(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        parent: &JsString,
        subtree: &Subtree,
    ) -> R<()> {
        if g.node(id).is_none()
            && let Some(node) = subtree.0.get(id)
        {
            restore_subtree(g, node, parent, subtree)?;
        }
        self.set_selected_ids(vec![id.clone()]);
        Ok(())
    }

    pub(super) fn remove_and_select(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        select: &[JsString],
    ) -> R<()> {
        g.delete_node(id)?;
        self.set_selected_ids(select.to_vec());
        Ok(())
    }
}

/// `nestedInstanceOverrides(ctx, instanceId)`: the states of the instances an instance holds,
/// down to the first instance on each branch.
fn nested_instance_overrides(g: &Graph, id: &JsString) -> Vec<(JsString, InstanceOverrideState)> {
    let mut states = Vec::new();
    fn visit(g: &Graph, parent: &JsString, states: &mut Vec<(JsString, InstanceOverrideState)>) {
        let Some(node) = g.node(parent) else { return };
        for child in child_ids(node) {
            let Some(child_node) = g.node(child) else {
                continue;
            };
            if kind(child_node) == "INSTANCE" {
                let state = child_node.instance_overrides.value().cloned().unwrap_or(
                    InstanceOverrideState {
                        descendants: Vec::new(),
                        self_: Vec::new(),
                    },
                );
                match states.iter_mut().find(|(k, _)| k == child) {
                    Some(entry) => entry.1 = state,
                    None => states.push((child.clone(), state)),
                }
            } else {
                visit(g, child, states);
            }
        }
    }
    visit(g, id, &mut states);
    states
}
