//! `transfer/nodes.ts`, `text/references.ts`, and `instances/overrides.ts`
//! (`remapInstanceOverrideState`).

use indexmap::{IndexMap, IndexSet};
use js_value::JsValue;

use super::super::GraphResult;
use super::super::fields::PatchExt;
use super::super::instances::assignment_override_field;
use super::require_transfer_reference;
use super::variables::VariableTransferReferences;
use crate::types::{
    ComponentPropertyDefinition, ComponentPropertyReference, ComponentPropertyType, Field,
    GeometryPath, HyperlinkTarget, HyperlinkTargetType, InstanceOverrideState, JsMap, JsString,
    NodeField, NodePatch, PrototypeAction, PrototypeNodeAction, PrototypeReaction, Record,
    SceneNode, Slot, StyleRun, TextBoundVariables, TextBoundVariablesEntry, Unknown,
};

/// `overriddenAssignmentId(field)` (`instances/overrides.ts:55`).
fn overridden_assignment_id(field: &str) -> Option<&str> {
    field.strip_prefix("componentPropertyAssignments/")
}

/// `overriddenBindingField(field)` (`instances/overrides.ts:19`).
fn overridden_binding_field(field: &str) -> Option<&str> {
    field.strip_prefix("boundVariables/")
}

/// `overriddenVariableModeCollection(field)` (`instances/overrides.ts:32`).
fn overridden_variable_mode_collection(field: &str) -> Option<&str> {
    field.strip_prefix("variableModes/")
}

/// `variableModeOverrideField(collectionId)` (`instances/overrides.ts:27`).
fn variable_mode_override_field(collection: &str) -> JsString {
    JsString(
        "variableModes/"
            .encode_utf16()
            .chain(collection.encode_utf16())
            .collect(),
    )
}

/// `isLayerReferenceOverride(field)` (`instances/overrides.ts:69`).
fn is_layer_reference_override(field: &str) -> bool {
    matches!(field, "componentId" | "sourceComponentId" | "replacedLayer")
}

/// `StyleRunReferences` (`text/references.ts:6`).
#[derive(Clone, Debug, Default)]
pub struct StyleRunReferences {
    pub variables: Vec<JsString>,
    pub styles: Vec<JsString>,
}

fn text_bound_var_id(entry: &TextBoundVariablesEntry) -> Option<&JsString> {
    let slot = match entry {
        TextBoundVariablesEntry::Fontfamily(s)
        | TextBoundVariablesEntry::Fontsize(s)
        | TextBoundVariablesEntry::Fontstyle(s)
        | TextBoundVariablesEntry::Fontweight(s)
        | TextBoundVariablesEntry::Letterspacing(s)
        | TextBoundVariablesEntry::Lineheight(s)
        | TextBoundVariablesEntry::Paragraphindent(s)
        | TextBoundVariablesEntry::Paragraphspacing(s) => s,
    };
    match slot {
        Slot::Value(id) if !id.0.is_empty() => Some(id),
        _ => None,
    }
}

fn map_text_bound_var_entry<F>(
    entry: &TextBoundVariablesEntry,
    map_var: &mut F,
) -> GraphResult<TextBoundVariablesEntry>
where
    F: FnMut(&JsString) -> GraphResult<JsString>,
{
    let map_slot = |slot: &Slot<JsString>, f: &mut F| -> GraphResult<Slot<JsString>> {
        match slot {
            Slot::Value(id) if !id.0.is_empty() => Ok(Slot::Value(f(id)?)),
            other => Ok(other.clone()),
        }
    };
    Ok(match entry {
        TextBoundVariablesEntry::Fontfamily(s) => {
            TextBoundVariablesEntry::Fontfamily(map_slot(s, map_var)?)
        }
        TextBoundVariablesEntry::Fontsize(s) => {
            TextBoundVariablesEntry::Fontsize(map_slot(s, map_var)?)
        }
        TextBoundVariablesEntry::Fontstyle(s) => {
            TextBoundVariablesEntry::Fontstyle(map_slot(s, map_var)?)
        }
        TextBoundVariablesEntry::Fontweight(s) => {
            TextBoundVariablesEntry::Fontweight(map_slot(s, map_var)?)
        }
        TextBoundVariablesEntry::Letterspacing(s) => {
            TextBoundVariablesEntry::Letterspacing(map_slot(s, map_var)?)
        }
        TextBoundVariablesEntry::Lineheight(s) => {
            TextBoundVariablesEntry::Lineheight(map_slot(s, map_var)?)
        }
        TextBoundVariablesEntry::Paragraphindent(s) => {
            TextBoundVariablesEntry::Paragraphindent(map_slot(s, map_var)?)
        }
        TextBoundVariablesEntry::Paragraphspacing(s) => {
            TextBoundVariablesEntry::Paragraphspacing(map_slot(s, map_var)?)
        }
    })
}

/// `styleRunReferences(runs)` (`text/references.ts:12`).
pub fn style_run_references(runs: &[StyleRun]) -> StyleRunReferences {
    let mut variables: IndexSet<JsString> = IndexSet::new();
    let mut styles: IndexSet<JsString> = IndexSet::new();
    for run in runs {
        if let Field::Value(bv) = &run.style.bound_variables {
            for entry in &bv.0 {
                if let Some(id) = text_bound_var_id(entry) {
                    variables.insert(id.clone());
                }
            }
        }
        if let Field::Value(Some(id)) = &run.style.text_style_id
            && !id.0.is_empty()
        {
            styles.insert(id.clone());
        }
        if let Field::Value(Some(id)) = &run.style.fill_style_id
            && !id.0.is_empty()
        {
            styles.insert(id.clone());
        }
    }
    StyleRunReferences {
        variables: variables.into_iter().collect(),
        styles: styles.into_iter().collect(),
    }
}

/// `remapStyleRunReferences(runs, rename)` (`text/references.ts:27`).
pub fn remap_style_run_references<FV, FS, FN>(
    runs: &[StyleRun],
    mut map_var: FV,
    mut map_style: FS,
    mut map_node: Option<FN>,
) -> GraphResult<Vec<StyleRun>>
where
    FV: FnMut(&JsString) -> GraphResult<JsString>,
    FS: FnMut(&JsString) -> GraphResult<JsString>,
    FN: FnMut(&JsString) -> JsString,
{
    let mut out = Vec::with_capacity(runs.len());
    for run in runs {
        let has_bv = matches!(run.style.bound_variables, Field::Value(_));
        let has_text_style =
            matches!(&run.style.text_style_id, Field::Value(Some(id)) if !id.0.is_empty());
        let has_fill_style =
            matches!(&run.style.fill_style_id, Field::Value(Some(id)) if !id.0.is_empty());
        let links_layer = matches!(
            &run.style.hyperlink,
            Field::Value(Some(HyperlinkTarget {
                type_: HyperlinkTargetType::Node,
                ..
            }))
        ) && map_node.is_some();
        if !has_bv && !has_text_style && !has_fill_style && !links_layer {
            out.push(run.clone());
            continue;
        }
        let mut style = run.style.clone();
        if let Field::Value(Some(HyperlinkTarget {
            type_: HyperlinkTargetType::Node,
            value,
        })) = &run.style.hyperlink
            && let Some(ref mut node_fn) = map_node
        {
            style.hyperlink = Field::Value(Some(HyperlinkTarget {
                type_: HyperlinkTargetType::Node,
                value: node_fn(value),
            }));
        }
        if let Field::Value(bv) = &run.style.bound_variables {
            let mut entries = Vec::with_capacity(bv.0.len());
            for entry in &bv.0 {
                entries.push(map_text_bound_var_entry(entry, &mut map_var)?);
            }
            style.bound_variables = Field::Value(TextBoundVariables(entries));
        }
        if let Field::Value(Some(id)) = &run.style.text_style_id
            && !id.0.is_empty()
        {
            style.text_style_id = Field::Value(Some(map_style(id)?));
        }
        if let Field::Value(Some(id)) = &run.style.fill_style_id
            && !id.0.is_empty()
        {
            style.fill_style_id = Field::Value(Some(map_style(id)?));
        }
        out.push(StyleRun {
            length: run.length,
            start: run.start,
            style,
        });
    }
    Ok(out)
}

/// `remapInstanceOverrideState(state, references)` (`instances/overrides.ts:214`).
pub fn remap_instance_override_state<FN, FV, FC, FP>(
    state: &InstanceOverrideState,
    mut map_node: FN,
    mut map_var: FV,
    mut map_collection: Option<FC>,
    mut map_property: Option<FP>,
) -> GraphResult<InstanceOverrideState>
where
    FN: FnMut(&JsString) -> GraphResult<JsString>,
    FV: FnMut(&JsString) -> GraphResult<JsString>,
    FC: FnMut(&JsString) -> Option<JsString>,
    FP: FnMut(&JsString) -> Option<JsString>,
{
    let remap_entries = |entries: &JsMap<JsString, Unknown>,
                         map_node: &mut FN,
                         map_var: &mut FV,
                         map_collection: &mut Option<FC>,
                         map_property: &mut Option<FP>|
     -> GraphResult<JsMap<JsString, Unknown>> {
        let mut out: JsMap<JsString, Unknown> = Vec::with_capacity(entries.len());
        for (field_js, value) in entries {
            let field_str = String::from_utf16_lossy(&field_js.0);
            let mapped_field = if let Some(prop_id) = overridden_assignment_id(&field_str)
                && let Some(prop_fn) = map_property.as_mut()
            {
                let prop_js = JsString::from(prop_id);
                let Some(mapped) = prop_fn(&prop_js) else {
                    continue;
                };
                assignment_override_field(&mapped)
            } else if let Some(col_id) = overridden_variable_mode_collection(&field_str)
                && let Some(col_fn) = map_collection.as_mut()
            {
                let col_js = JsString::from(col_id);
                let Some(mapped) = col_fn(&col_js) else {
                    continue;
                };
                variable_mode_override_field(&String::from_utf16_lossy(&mapped.0))
            } else {
                field_js.clone()
            };

            let mapped_val = match value {
                JsValue::String(units) => {
                    let s = JsString(units.clone());
                    if is_layer_reference_override(&field_str) {
                        JsValue::String(map_node(&s)?.0)
                    } else if overridden_binding_field(&field_str).is_some() {
                        JsValue::String(map_var(&s)?.0)
                    } else {
                        value.clone()
                    }
                }
                other => other.clone(),
            };
            if let Some(slot) = out.iter_mut().find(|(k, _)| *k == mapped_field) {
                slot.1 = mapped_val;
            } else {
                out.push((mapped_field, mapped_val));
            }
        }
        Ok(out)
    };

    let mut descendants: JsMap<JsString, JsMap<JsString, Unknown>> =
        Vec::with_capacity(state.descendants.len());
    for (id, entries) in &state.descendants {
        let mapped = map_node(id)?;
        if descendants.iter().any(|(k, _)| *k == mapped) {
            return Err(format!(
                "Error: Duplicate remapped override target {}",
                mapped.spelled()
            ));
        }
        let mapped_entries = remap_entries(
            entries,
            &mut map_node,
            &mut map_var,
            &mut map_collection,
            &mut map_property,
        )?;
        descendants.push((mapped, mapped_entries));
    }
    let self_ = remap_entries(
        &state.self_,
        &mut map_node,
        &mut map_var,
        &mut map_collection,
        &mut map_property,
    )?;
    Ok(InstanceOverrideState { self_, descendants })
}

/// `semanticTransferReferences(node)` (`transfer/nodes.ts:12`).
pub fn semantic_transfer_references(node: &SceneNode) -> Vec<JsString> {
    let mut out = Vec::new();
    let runs = node
        .style_runs
        .value()
        .map(|r| style_run_references(r))
        .unwrap_or_default();
    if let Field::Value(Some(cid)) = &node.component_id
        && !cid.0.is_empty()
    {
        out.push(cid.clone());
    }
    if let Field::Value(bv) = &node.bound_variables {
        for (_, id) in &bv.0 {
            out.push(id.clone());
        }
    }
    out.extend(runs.variables);
    out.extend(runs.styles);
    for style_field in [
        &node.fill_style_id,
        &node.stroke_style_id,
        &node.text_style_id,
        &node.effect_style_id,
        &node.grid_style_id,
    ] {
        if let Field::Value(Some(id)) = style_field
            && !id.0.is_empty()
        {
            out.push(id.clone());
        }
    }
    for geom_field in [&node.fill_geometry, &node.stroke_geometry] {
        if let Field::Value(paths) = geom_field {
            for path in paths {
                if let Field::Value(id) = &path.fill_style_id
                    && !id.0.is_empty()
                {
                    out.push(id.clone());
                }
            }
        }
    }
    if let Field::Value(assignments) = &node.component_property_assignments {
        for (id, value) in &assignments.0 {
            out.push(id.clone());
            out.push(value.clone());
        }
    }
    if let Field::Value(refs) = &node.component_property_references {
        for r in refs {
            out.push(r.property_id.clone());
        }
    }
    if let Field::Value(defs) = &node.component_property_definitions {
        for def in defs {
            out.push(def.id.clone());
            if def.type_ == ComponentPropertyType::InstanceSwap && !def.default_value.0.is_empty() {
                out.push(def.default_value.clone());
            }
        }
    }
    if let Field::Value(overrides) = &node.instance_overrides {
        for (id, _) in &overrides.descendants {
            out.push(id.clone());
        }
        let all_entries = overrides
            .self_
            .iter()
            .chain(overrides.descendants.iter().flat_map(|(_, m)| m.iter()));
        for (field_js, value) in all_entries {
            if let JsValue::String(units) = value {
                let field_str = String::from_utf16_lossy(&field_js.0);
                if is_layer_reference_override(&field_str)
                    || overridden_binding_field(&field_str).is_some()
                {
                    out.push(JsString(units.clone()));
                }
            }
        }
    }
    out
}

/// `NodeTransferReferences` (`transfer/nodes.ts:49`).
#[derive(Clone, Debug, Default)]
pub struct NodeTransferReferences {
    pub variables: VariableTransferReferences,
    pub nodes: IndexMap<JsString, JsString>,
    pub styles: IndexMap<JsString, JsString>,
    pub properties: IndexMap<JsString, JsString>,
    pub property_types: IndexMap<JsString, ComponentPropertyType>,
}

/// `cloneNodeProps(src, null)` (`copy.ts:288`): all node fields except `id`, `parentId`,
/// `childIds`, keeping `source`, `status`, and `componentId`, with rebuilt vector regions.
pub fn clone_node_props_for_transfer(src: &SceneNode) -> GraphResult<NodePatch> {
    super::super::instances::clone_node_props(src, None, super::super::instances::CloneMode::Deep)
}

/// `prepareNodeTransfer(source, refs)` (`transfer/nodes.ts:57`).
pub fn prepare_node_transfer(
    source: &SceneNode,
    refs: &NodeTransferReferences,
) -> GraphResult<NodePatch> {
    let req_node = |id: &JsString| require_transfer_reference(&refs.nodes, id, "node");
    let req_var =
        |id: &JsString| require_transfer_reference(&refs.variables.variables, id, "variable");
    let req_prop = |id: &JsString| require_transfer_reference(&refs.properties, id, "property");
    let req_style = |id: &JsString| require_transfer_reference(&refs.styles, id, "style");
    let property_value = |id: &JsString, value: &JsString| -> GraphResult<JsString> {
        let Some(kind) = refs.property_types.get(id) else {
            return Err(format!(
                "Error: Missing property transfer type: {}",
                id.spelled()
            ));
        };
        if *kind == ComponentPropertyType::InstanceSwap && !value.0.is_empty() {
            req_node(value)
        } else {
            Ok(value.clone())
        }
    };

    let mut result = clone_node_props_for_transfer(source)?;

    // componentId
    let mapped_component = match &source.component_id {
        Field::Value(Some(cid)) if !cid.0.is_empty() => Some(req_node(cid)?),
        _ => None,
    };
    result.put(NodeField::Componentid(Slot::Value(mapped_component)));

    // instanceOverrides
    if let Field::Value(overrides) = &source.instance_overrides {
        let remapped = remap_instance_override_state(
            overrides,
            req_node,
            req_var,
            None::<fn(&JsString) -> Option<JsString>>,
            Some(|id: &JsString| refs.properties.get(id).cloned()),
        )?;
        result.put(NodeField::Instanceoverrides(Slot::Value(remapped)));
    }

    // boundVariables
    let mut bv: Record<JsString> = Record::default();
    if let Field::Value(src_bv) = &source.bound_variables {
        for (field, id) in &src_bv.0 {
            bv.insert(field.clone(), req_var(id)?);
        }
    }
    result.put(NodeField::Boundvariables(Slot::Value(bv)));

    // variableModes
    let mut vm: Record<JsString> = Record::default();
    if let Field::Value(src_vm) = &source.variable_modes {
        for (collection, mode) in &src_vm.0 {
            let mapped_col =
                require_transfer_reference(&refs.variables.collections, collection, "collection")?;
            let mapped_mode = require_transfer_reference(&refs.variables.modes, mode, "mode")?;
            vm.insert(mapped_col, mapped_mode);
        }
    }
    result.put(NodeField::Variablemodes(Slot::Value(vm)));

    // style IDs
    let map_opt_style = |field: &Field<Option<JsString>>| -> GraphResult<Option<JsString>> {
        match field {
            Field::Value(Some(id)) if !id.0.is_empty() => Ok(Some(req_style(id)?)),
            _ => Ok(None),
        }
    };
    result.put(NodeField::Fillstyleid(Slot::Value(map_opt_style(
        &source.fill_style_id,
    )?)));
    result.put(NodeField::Strokestyleid(Slot::Value(map_opt_style(
        &source.stroke_style_id,
    )?)));
    result.put(NodeField::Textstyleid(Slot::Value(map_opt_style(
        &source.text_style_id,
    )?)));
    result.put(NodeField::Effectstyleid(Slot::Value(map_opt_style(
        &source.effect_style_id,
    )?)));
    result.put(NodeField::Gridstyleid(Slot::Value(map_opt_style(
        &source.grid_style_id,
    )?)));

    // styleRuns
    if let Some(NodeField::Styleruns(Slot::Value(runs))) = result.field("styleRuns").cloned() {
        let remapped = remap_style_run_references(
            &runs,
            req_var,
            req_style,
            Some(|id: &JsString| refs.nodes.get(id).cloned().unwrap_or_else(|| id.clone())),
        )?;
        result.put(NodeField::Styleruns(Slot::Value(remapped)));
    }

    // prototypeReactions
    let mut reactions = Vec::new();
    if let Field::Value(src_reactions) = &source.prototype_reactions {
        for reaction in src_reactions {
            let actions = reaction
                .actions
                .iter()
                .map(|action| match action {
                    PrototypeAction::PrototypeNodeAction(node_action) => {
                        let next_node_id = node_action.node_id.as_ref().map(|nid| {
                            if nid.0.is_empty() {
                                nid.clone()
                            } else {
                                refs.nodes.get(nid).cloned().unwrap_or_else(|| nid.clone())
                            }
                        });
                        PrototypeAction::PrototypeNodeAction(PrototypeNodeAction {
                            node_id: next_node_id,
                            ..node_action.clone()
                        })
                    }
                    other => other.clone(),
                })
                .collect();
            reactions.push(PrototypeReaction {
                actions,
                id: reaction.id.clone(),
                trigger: reaction.trigger.clone(),
            });
        }
    }
    result.put(NodeField::Prototypereactions(Slot::Value(reactions)));

    // connectorStart, connectorEnd
    if let Field::Value(Some(ep)) = &source.connector_start {
        let mut ep = ep.clone();
        if let Some(nid) = &ep.node_id
            && !nid.0.is_empty()
        {
            ep.node_id = Some(refs.nodes.get(nid).cloned().unwrap_or_else(|| nid.clone()));
        }
        result.put(NodeField::Connectorstart(Slot::Value(Some(ep))));
    }
    if let Field::Value(Some(ep)) = &source.connector_end {
        let mut ep = ep.clone();
        if let Some(nid) = &ep.node_id
            && !nid.0.is_empty()
        {
            ep.node_id = Some(refs.nodes.get(nid).cloned().unwrap_or_else(|| nid.clone()));
        }
        result.put(NodeField::Connectorend(Slot::Value(Some(ep))));
    }

    // fillGeometry, strokeGeometry
    let map_geom = |field: &Field<Vec<GeometryPath>>| -> GraphResult<Option<Vec<GeometryPath>>> {
        let Field::Value(paths) = field else {
            return Ok(None);
        };
        let mut out = Vec::with_capacity(paths.len());
        for path in paths {
            let mut p = path.clone();
            if let Field::Value(id) = &path.fill_style_id
                && !id.0.is_empty()
            {
                p.fill_style_id = Field::Value(req_style(id)?);
            }
            out.push(p);
        }
        Ok(Some(out))
    };
    if let Some(fg) = map_geom(&source.fill_geometry)? {
        result.put(NodeField::Fillgeometry(Slot::Value(fg)));
    }
    if let Some(sg) = map_geom(&source.stroke_geometry)? {
        result.put(NodeField::Strokegeometry(Slot::Value(sg)));
    }

    // componentPropertyDefinitions
    let mut defs = Vec::new();
    if let Field::Value(src_defs) = &source.component_property_definitions {
        for def in src_defs {
            defs.push(ComponentPropertyDefinition {
                id: req_prop(&def.id)?,
                default_value: property_value(&def.id, &def.default_value)?,
                ..def.clone()
            });
        }
    }
    result.put(NodeField::Componentpropertydefinitions(Slot::Value(defs)));

    // componentPropertyReferences
    let mut prop_refs = Vec::new();
    if let Field::Value(src_refs) = &source.component_property_references {
        for r in src_refs {
            if let Some(mapped_id) = refs.properties.get(&r.property_id) {
                prop_refs.push(ComponentPropertyReference {
                    property_id: mapped_id.clone(),
                    ..r.clone()
                });
            }
        }
    }
    result.put(NodeField::Componentpropertyreferences(Slot::Value(
        prop_refs,
    )));

    // componentPropertyAssignments
    let mut assignments: Record<JsString> = Record::default();
    if let Field::Value(src_assigns) = &source.component_property_assignments {
        for (id, value) in &src_assigns.0 {
            assignments.insert(req_prop(id)?, property_value(id, value)?);
        }
    }
    result.put(NodeField::Componentpropertyassignments(Slot::Value(
        assignments,
    )));

    // componentPropertyValues
    if let Field::Value(vals) = &source.component_property_values {
        result.put(NodeField::Componentpropertyvalues(Slot::Value(
            vals.clone(),
        )));
    }

    Ok(result)
}
