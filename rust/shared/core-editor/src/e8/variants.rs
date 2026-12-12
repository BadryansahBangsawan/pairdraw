//! `figma.combineAsVariants` (index.ts:776) with `combineComponentsAsVariants`
//! (figma-api/variants.ts:40): the plugin API's set wraps its variants exactly (`variantSetProps`
//! in `'script'` style) and takes their names as variant properties (`applyVariantProperties`,
//! variant-set.ts:48). The derivation is copied from `e4/components.rs`, whose copy is private.

use scene_graph::scene::Graph;
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyType, JsString, NodeField, Record, SceneNode,
    Slot,
};

use super::methods::read_internal_id;
use super::value::{V, s};
use super::{error, type_error, unported};
use crate::text::js_trim;
use crate::{Editor, R, kind, node_id, patch};

fn name_of(node: &SceneNode) -> JsString {
    node.name.value().cloned().unwrap_or_default()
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
    /// `deriveSlashVariantProperties`.
    fn variants_derive_slash(&mut self, components: &[SceneNode]) -> Option<Derived> {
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
    fn variants_derive_named(&mut self, components: &[SceneNode]) -> Option<Derived> {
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
    fn variants_derive_plain(&mut self, components: &[SceneNode]) -> Option<Derived> {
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
    pub(super) fn variants_apply_properties(
        &mut self,
        g: &mut Graph,
        components: &[SceneNode],
        set_id: &JsString,
    ) -> R<()> {
        let derived = self
            .variants_derive_slash(components)
            .or_else(|| self.variants_derive_named(components))
            .or_else(|| self.variants_derive_plain(components));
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

    /// `figma.combineAsVariants(nodes, parent, index)`.
    pub(super) fn figma_combine_as_variants(&mut self, g: &mut Graph, args: &[V]) -> R<V> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(V::Undef);
        // `this._nodeId(node)`: a proxy's id, `undefined` for any other value.
        let id_of = |value: &V| -> R<Option<JsString>> {
            match value {
                V::Node(id) => Ok(Some(id.clone())),
                V::Undef | V::Null => Err(read_internal_id(value)),
                V::Obj(_) | V::Arr(_) | V::Str(_) | V::Num(_) | V::Bool(_) => Ok(None),
                _ => Err(unported("combineAsVariants with host values")),
            }
        };
        let nodes = arg(0);
        let items = match &nodes {
            V::Arr(items) => items.clone(),
            V::Undef | V::Null => {
                return Err(type_error(format!(
                    "Cannot read properties of {} (reading 'map')",
                    nodes.js_string()
                )));
            }
            _ => return Err(unported("combineAsVariants with nodes that are not a list")),
        };
        let ids = items.iter().map(id_of).collect::<R<Vec<_>>>()?;
        let parent_id = id_of(&arg(1))?;
        // `requireDistinctComponents` (variants.ts:27), whose reads are fresh.
        if ids.is_empty() {
            return Err(error("Need at least 1 component to combine as variants"));
        }
        let distinct = ids.iter().enumerate().all(|(i, id)| !ids[..i].contains(id));
        if !distinct {
            return Err(error("combineAsVariants requires distinct COMPONENT nodes"));
        }
        let mut components = Vec::new();
        let mut all = true;
        for id in &ids {
            self.flush_pending_layout(g)?;
            match id.as_ref().and_then(|id| g.node(id)) {
                Some(node) if kind(node) == "COMPONENT" => components.push(node.clone()),
                _ => all = false,
            }
        }
        if !all {
            return Err(error("combineAsVariants requires COMPONENT nodes"));
        }
        self.flush_pending_layout(g)?;
        let Some(parent) = parent_id.filter(|id| g.node(id).is_some()) else {
            return Err(error("Parent node not found"));
        };
        let index = match arg(2) {
            V::Undef => None,
            V::Num(n) => Some(n),
            _ => {
                return Err(unported(
                    "combineAsVariants at an index that is not a number",
                ));
            }
        };
        // `variantSetProps(graph, components, parentId, 'script')`: no padding, fill or stroke.
        self.flush_pending_layout(g)?;
        let refs: Vec<&SceneNode> = components.iter().collect();
        let bounds = g.axis_aligned_bounds_in_parent(&refs, &parent);
        let head = components
            .first()
            .map(|c| {
                let name = name_of(c);
                let first = name
                    .0
                    .split(|u| *u == u16::from(b'/'))
                    .next()
                    .unwrap_or(&[]);
                js_trim(first).to_vec()
            })
            .unwrap_or_default();
        let name = if head.is_empty() {
            s("Component Set")
        } else {
            V::Str(head)
        };
        let props = vec![
            ("name", name),
            ("x", V::Num(bounds.x)),
            ("y", V::Num(bounds.y)),
            ("width", V::Num(bounds.width)),
            ("height", V::Num(bounds.height)),
            ("fills", V::Arr(Vec::new())),
            ("strokes", V::Arr(Vec::new())),
            ("cornerRadius", V::Num(0.0)),
        ];
        let set = self.fresh_wrap_nodes(g, "COMPONENT_SET", &components, &parent, index, props)?;
        self.variants_apply_properties(g, &components, &set)?;
        self.wrap_node(g, &set)
    }
}

/// `buildVariantName(values)` (variant-name.ts): `Name=Value, Name=Value` in entry order.
fn build_variant_name(values: &Record<JsString>) -> JsString {
    let mut out: Vec<u16> = Vec::new();
    for (index, (name, value)) in values.0.iter().enumerate() {
        if index > 0 {
            out.extend(", ".encode_utf16());
        }
        out.extend(name.0.iter().copied());
        out.push(u16::from(b'='));
        out.extend(value.0.iter().copied());
    }
    JsString(out)
}

/// `getVariantDefinitions(graph, setId)`: the set's definitions of type `VARIANT`.
fn variant_definitions(g: &Graph, set: &JsString) -> Vec<ComponentPropertyDefinition> {
    g.node(set)
        .and_then(|node| {
            (kind(node) == "COMPONENT_SET")
                .then(|| node.component_property_definitions.value().cloned())
                .flatten()
        })
        .unwrap_or_default()
        .into_iter()
        .filter(|definition| definition.type_ == ComponentPropertyType::Variant)
        .collect()
}

fn variant_values_of(node: &SceneNode) -> Record<JsString> {
    node.component_property_values
        .value()
        .cloned()
        .unwrap_or_default()
}

fn lookup_value<'a>(values: &'a Record<JsString>, key: &JsString) -> Option<&'a JsString> {
    values.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// `getComponentSetVariants(graph, setId)` in the set's child order.
fn set_variants(g: &Graph, set: &JsString) -> Vec<SceneNode> {
    g.node(set)
        .and_then(|node| node.child_ids.value().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|id| g.node(&id))
        .filter(|node| kind(node) == "COMPONENT")
        .cloned()
        .collect()
}

/// `collectVariantOptions(graph, setId)`: the values variants use, by definition name.
fn collect_options(g: &Graph, set: &JsString) -> Vec<(JsString, Vec<JsString>)> {
    let definitions = variant_definitions(g, set);
    let mut options: Vec<(JsString, Vec<JsString>)> = definitions
        .iter()
        .map(|definition| (definition.name.clone(), Vec::new()))
        .collect();
    for variant in set_variants(g, set) {
        let values = variant_values_of(&variant);
        for definition in &definitions {
            if let Some(value) = lookup_value(&values, &definition.name).filter(|v| !v.0.is_empty())
                && let Some((_, list)) = options.iter_mut().find(|(n, _)| *n == definition.name)
                && !list.contains(value)
            {
                list.push(value.clone());
            }
        }
    }
    options
}

/// `refreshVariantOptions(graph, setId, { dropUnused: true })`.
fn refresh_variant_options(g: &mut Graph, set: &JsString) -> R<()> {
    let Some(node) = g.node(set).cloned() else {
        return Ok(());
    };
    let collected = collect_options(g, set);
    let fallback = {
        let fallback_id = g.default_variant(set);
        fallback_id
            .and_then(|id| g.node(&id).cloned())
            .map(|variant| variant_values_of(&variant))
    };
    let definitions: Vec<ComponentPropertyDefinition> = node
        .component_property_definitions
        .value()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|definition| {
            if definition.type_ != ComponentPropertyType::Variant {
                return definition;
            }
            let present: Vec<JsString> = collected
                .iter()
                .find(|(n, _)| *n == definition.name)
                .map(|(_, list)| list.clone())
                .unwrap_or_default();
            let kept: Vec<JsString> = definition
                .variant_options
                .value()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|value| present.contains(value))
                .collect();
            let mut options = kept.clone();
            for value in &present {
                if !options.contains(value) {
                    options.push(value.clone());
                }
            }
            let replacement = fallback
                .as_ref()
                .and_then(|values| lookup_value(values, &definition.name))
                .cloned();
            let default_value = if options.contains(&definition.default_value) {
                definition.default_value.clone()
            } else {
                replacement
                    .or_else(|| options.first().cloned())
                    .unwrap_or_default()
            };
            ComponentPropertyDefinition {
                default_value,
                variant_options: scene_graph::types::Field::Value(options),
                ..definition
            }
        })
        .collect();
    g.update_node(
        set,
        patch(vec![NodeField::Componentpropertydefinitions(Slot::Value(
            definitions,
        ))]),
    )?;
    Ok(())
}

/// `setVariantValues(graph, setId, variantId, values)` with `updateVariantName`.
fn set_variant_values(
    g: &mut Graph,
    set: &JsString,
    variant: &JsString,
    values: Record<JsString>,
) -> R<()> {
    g.update_node(
        variant,
        patch(vec![NodeField::Componentpropertyvalues(Slot::Value(
            values,
        ))]),
    )?;
    let Some(updated) = g.node(variant).cloned() else {
        return Ok(());
    };
    let definitions = variant_definitions(g, set);
    let named: Record<JsString> = Record(
        definitions
            .iter()
            .map(|definition| {
                (
                    definition.name.clone(),
                    lookup_value(&variant_values_of(&updated), &definition.name)
                        .cloned()
                        .unwrap_or_default(),
                )
            })
            .collect(),
    );
    if !named.0.is_empty() {
        g.update_node(
            variant,
            patch(vec![NodeField::Name(Slot::Value(build_variant_name(
                &named,
            )))]),
        )?;
    }
    Ok(())
}

/// `syncVariantName(graph, node)` (variants.ts:157): a renamed variant takes its values from its
/// name, and the set's value lists follow.
pub(super) fn sync_variant_name(g: &mut Graph, node: &SceneNode) -> R<()> {
    let Some(set) = node.parent_id.value().cloned().flatten() else {
        return Ok(());
    };
    if g.node(&set)
        .is_none_or(|parent| kind(parent) != "COMPONENT_SET")
    {
        return Ok(());
    }
    let definitions = variant_definitions(g, &set);
    let axes: Vec<JsString> = definitions.iter().map(|d| d.name.clone()).collect();
    let parsed = parse_variant_name(&node.name.value().cloned().unwrap_or_default());
    if parsed.len() != axes.len()
        || !axes.iter().all(|axis| {
            parsed
                .iter()
                .find(|(key, _)| **key == axis.0)
                .is_some_and(|(_, value)| !js_trim(value).is_empty())
        })
    {
        return Ok(());
    }
    // `{ ...node.componentPropertyValues, ...parsed }`: existing keys keep their place.
    let mut values = variant_values_of(node);
    for (key, value) in &parsed {
        let key = JsString(key.clone());
        match values.0.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = JsString(value.clone()),
            None => values.0.push((key, JsString(value.clone()))),
        }
    }
    // A twin holding the new values leaves the set in error; the values stay as they are.
    let twin = {
        let mut variants = set_variants(g, &set);
        variants.sort_by(|a, b| {
            scene_graph::scene::components::compare_canvas_position(a, b)
                .partial_cmp(&0.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        variants.into_iter().find(|variant| {
            definitions.iter().all(|definition| {
                variant_values_of(variant)
                    .0
                    .iter()
                    .find(|(k, _)| *k == definition.name)
                    .is_some_and(|(_, v)| {
                        Some(v)
                            == values
                                .0
                                .iter()
                                .find(|(k, _)| *k == definition.name)
                                .map(|(_, v)| v)
                    })
            })
        })
    };
    if twin.is_some_and(|twin| twin.id.value() != node.id.value()) {
        return Ok(());
    }
    let id = node.id.value().cloned().unwrap_or_default();
    set_variant_values(g, &set, &id, values)?;
    refresh_variant_options(g, &set)
}
