//! Copying component layers into instances: `copyProp` and `cloneChildrenWithMapping`
//! (instances/sync.ts), `sourceInTargetCoordinates`, and `cloneNodeProps` with a component id
//! (copy.ts).

use super::super::defaults::create_default_node;
use super::super::fields::{PatchExt, assign, get, to_patch, undefined_field};
use super::super::rules::normalize_effects;
use super::super::values::num;
use super::super::{Graph, GraphResult, child_ids, kind_of};
use crate::types::{
    ComponentPropertyDefinition, Effect, Field, JsString, LayoutGrid, NodeField, NodePatch,
    OrderedLength, Record, SceneNode, Slot,
};

/// `NodeCloneMode` (copy.ts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloneMode {
    Deep,
    FigImport,
}

const MAP_ERROR: &str = "TypeError: Cannot read properties of undefined (reading 'map')";

fn map_error() -> String {
    MAP_ERROR.to_owned()
}

/// `{...record}`: a copy, or `{}` for `undefined` or an absent key.
fn record<T: Clone>(field: &Field<Record<T>>) -> Record<T> {
    field.value().cloned().unwrap_or_default()
}

/// `source[key]` as a patch field; an absent key reads as `undefined`.
fn read(source: &SceneNode, key: &str) -> Option<NodeField> {
    get(source, key).or_else(|| undefined_field(key))
}

/// A list `.map` copies: the list, or the TS `TypeError` for `undefined`.
fn mapped<T: Clone>(field: &Field<Vec<T>>) -> GraphResult<Vec<T>> {
    field.value().cloned().ok_or_else(map_error)
}

/// `copyOpt(list, copy)`: a copy, or `undefined`.
fn optional<T: Clone>(field: &Field<Vec<T>>) -> Slot<Vec<T>> {
    field.value().cloned().map_or(Slot::Undefined, Slot::Value)
}

/// A run style's optional list as `copyStyleRun` writes it: the list, or `undefined`.
fn given<T>(f: &mut Field<T>) {
    if !matches!(f, Field::Value(_)) {
        *f = Field::Undefined;
    }
}

/// `copyOpt(src.styleRuns, copyStyleRuns)` (copy.ts:88): each run's optional paint and font lists
/// a copy, or written as `undefined`.
fn style_runs(field: &Field<Vec<crate::types::StyleRun>>) -> Slot<Vec<crate::types::StyleRun>> {
    match field.value() {
        None => Slot::Undefined,
        Some(runs) => Slot::Value(
            runs.iter()
                .cloned()
                .map(|mut run| {
                    given(&mut run.style.fills);
                    given(&mut run.style.text_decoration_fills);
                    given(&mut run.style.font_variations);
                    given(&mut run.style.font_features);
                    run
                })
                .collect(),
        ),
    }
}

/// `copyEffects(effects)` (copy.ts:136) on a list already cloned: a noise effect's second colour
/// is written as `undefined` when it has none.
fn copied_effects(effects: &mut [Effect]) {
    normalize_effects(effects);
    for effect in effects {
        if let Effect::NoiseEffect(noise) = effect {
            given(&mut noise.noise.secondary_color);
        }
    }
}

/// `copyOpt(src.layoutGrids, copyLayoutGrids)` (copy.ts:140): each grid's colour a copy, or
/// written as `undefined`. A value a script stored in place of a grid stays as it is.
fn layout_grids(field: &Field<Vec<LayoutGrid>>) -> Slot<Vec<LayoutGrid>> {
    let mut grids = optional(field);
    if let Slot::Value(list) = &mut grids {
        for grid in list.iter_mut().filter(|grid| grid.raw.is_none()) {
            given(&mut grid.color);
        }
    }
    grids
}

/// `copySpread(list)`: a copy, or `[]`.
fn spread<T: Clone>(field: &Field<Vec<T>>) -> Vec<T> {
    field.value().cloned().unwrap_or_default()
}

/// `copyPropertyDefs(src.componentPropertyDefinitions)` (copy.ts:234): the optional lists and
/// slot settings each a copy, or written as undefined.
fn property_definitions(src: &SceneNode) -> Vec<ComponentPropertyDefinition> {
    let given = |field: &Field<_>| match field {
        Field::Value(value) => Field::Value(Clone::clone(value)),
        _ => Field::Undefined,
    };
    spread(&src.component_property_definitions)
        .into_iter()
        .map(|definition| ComponentPropertyDefinition {
            variant_options: given(&definition.variant_options),
            preferred_values: given(&definition.preferred_values),
            slot_settings: match &definition.slot_settings {
                Field::Value(settings) => Field::Value(settings.clone()),
                _ => Field::Undefined,
            },
            ..definition
        })
        .collect()
}

/// `value ? copy(value) : null` for a nullable object field.
fn nullable<T: Clone>(field: &Field<Option<T>>) -> Option<T> {
    field.value().cloned().flatten()
}

fn default_source() -> GraphResult<NodeField> {
    let node = create_default_node(JsString::default(), "RECTANGLE", &NodePatch::default())?;
    Ok(NodeField::Source(match node.source {
        Field::Value(source) => Slot::Value(source),
        _ => Slot::Undefined,
    }))
}

/// `copyProp(target, source, key)` (sync.ts:65).
pub(super) fn copy_prop(target: &mut NodePatch, source: &SceneNode, key: &str) -> GraphResult<()> {
    use NodeField as F;
    use Slot::Value as V;
    match key {
        "fills" => target.put(F::Fills(V(mapped(&source.fills)?))),
        "strokes" => target.put(F::Strokes(V(mapped(&source.strokes)?))),
        "effects" => {
            let mut effects = mapped(&source.effects)?;
            copied_effects(&mut effects);
            target.put(F::Effects(V(effects)));
        }
        "styleRuns" => {
            mapped(&source.style_runs)?;
            target.put(F::Styleruns(style_runs(&source.style_runs)));
        }
        "boundVariables" => {
            target.put(F::Boundvariables(V(record(&source.bound_variables))));
            target.put(F::Variablebindingscales(V(record(
                &source.variable_binding_scales,
            ))));
        }
        "variableModes" => target.put(F::Variablemodes(V(record(&source.variable_modes)))),
        "gridPosition" => target.put(F::Gridposition(V(nullable(&source.grid_position)))),
        "targetAspectRatio" => target.put(F::Targetaspectratio(V(nullable(
            &source.target_aspect_ratio,
        )))),
        _ => {
            if let Some(field) = read(source, key) {
                target.put(field);
            }
        }
    }
    Ok(())
}

/// `cloneInstanceOverrideState(src.instanceOverrides)` as a field.
fn cloned_overrides(src: &SceneNode) -> GraphResult<NodeField> {
    match &src.instance_overrides {
        Field::Value(state) => Ok(NodeField::Instanceoverrides(Slot::Value(state.clone()))),
        _ => Err("TypeError: Cannot read properties of undefined (reading 'self')".into()),
    }
}

/// `cloneNodeProps(src, componentId, mode)` (copy.ts:279); `None` is a `null` component id,
/// which keeps the layer's own component id and source.
pub(crate) fn clone_node_props(
    src: &SceneNode,
    component_id: Option<&JsString>,
    mode: CloneMode,
) -> GraphResult<NodePatch> {
    use NodeField as F;
    use Slot::Value as V;
    let mut p = to_patch(src);
    for key in ["id", "parentId", "childIds"] {
        p.drop_key(key);
    }
    if let Some(component_id) = component_id {
        p.put(F::Componentid(V(Some(component_id.clone()))));
    }
    if mode == CloneMode::FigImport {
        p.put(default_source()?);
    }
    p.put(F::Boundvariables(V(record(&src.bound_variables))));
    p.put(F::Variablebindingscales(V(record(
        &src.variable_binding_scales,
    ))));
    p.put(F::Variableassignmentscales(V(record(
        &src.variable_assignment_scales,
    ))));
    p.put(F::Variablemodes(V(record(&src.variable_modes))));
    p.put(cloned_overrides(src)?);
    if mode == CloneMode::FigImport {
        p.put(F::Componentpropertyassignments(V(record(
            &src.component_property_assignments,
        ))));
        p.put(F::Componentpropertyvalues(V(record(
            &src.component_property_values,
        ))));
        return Ok(p);
    }
    let mut effects = optional(&src.effects);
    if let Slot::Value(list) = &mut effects {
        copied_effects(list);
    }
    p.put(F::Fills(optional(&src.fills)));
    p.put(F::Strokes(optional(&src.strokes)));
    p.put(F::Effects(effects));
    p.put(F::Layoutgrids(layout_grids(&src.layout_grids)));
    p.put(F::Guides(optional(&src.guides)));
    p.put(F::Styleruns(style_runs(&src.style_runs)));
    if component_id.is_some() {
        p.put(default_source()?);
    }
    p.put(F::Dashpattern(optional(&src.dash_pattern)));
    p.put(F::Fontvariations(optional(&src.font_variations)));
    p.put(F::Lineheight(match &src.line_height {
        Field::Value(v) => V(v.clone().map(|length| OrderedLength {
            length,
            key_order: src.text_length_orders.line_height.clone(),
        })),
        _ => Slot::Undefined,
    }));
    p.put(F::Letterspacing(match &src.letter_spacing {
        Field::Value(v) => V(OrderedLength {
            length: v.clone(),
            key_order: src.text_length_orders.letter_spacing.clone(),
        }),
        _ => Slot::Undefined,
    }));
    p.put(F::Fontfeatures(optional(&src.font_features)));
    p.put(F::Textparagraphs(optional(&src.text_paragraphs)));
    p.put(F::Textdecorationfills(optional(&src.text_decoration_fills)));
    p.put(F::Fillgeometry(optional(&src.fill_geometry)));
    p.put(F::Strokegeometry(optional(&src.stroke_geometry)));
    p.put(F::Gridtemplatecolumns(V(spread(
        &src.grid_template_columns,
    ))));
    for key in ["gridChildHorizontalAlign", "gridChildVerticalAlign"] {
        if let Some(field) = read(src, key) {
            p.put(field);
        }
    }
    p.put(F::Gridtemplaterows(V(spread(&src.grid_template_rows))));
    p.put(F::Componentpropertydefinitions(V(property_definitions(
        src,
    ))));
    p.put(F::Componentpropertyreferences(V(spread(
        &src.component_property_references,
    ))));
    p.put(F::Componentpropertyassignments(V(record(
        &src.component_property_assignments,
    ))));
    p.put(F::Symbollinks(V(spread(&src.symbol_links))));
    p.put(F::Annotations(V(mapped(&src.annotations)?)));
    p.put(F::Measurements(V(mapped(&src.measurements)?)));
    p.put(F::Variantpropspecs(V(spread(&src.variant_prop_specs))));
    p.put(F::Plugindata(V(spread(&src.plugin_data))));
    p.put(F::Pluginrelaunchdata(V(spread(&src.plugin_relaunch_data))));
    p.put(F::Prototypereactions(V(mapped(&src.prototype_reactions)?)));
    p.put(F::Exportsettings(V(spread(&src.export_settings))));
    if component_id.is_some() {
        p.put(F::Status(V(None)));
    }
    p.put(F::Componentpropertyvalues(V(record(
        &src.component_property_values,
    ))));
    p.put(F::Derivedlayout(V(nullable(&src.derived_layout))));
    p.put(F::Arcdata(V(nullable(&src.arc_data))));
    let mut network = nullable(&src.vector_network);
    if let Some(network) = &mut network {
        network.rebuild_regions();
    }
    p.put(F::Vectornetwork(V(network)));
    p.put(F::Textpicture(V(nullable(&src.text_picture))));
    p.put(F::Derivedtextglyphs(V(nullable(&src.derived_text_glyphs))));
    p.put(F::Textpathdata(V(nullable(&src.text_path_data))));
    p.put(F::Textpathbox(V(nullable(&src.text_path_box))));
    p.put(F::Gridposition(V(nullable(&src.grid_position))));
    p.put(F::Targetaspectratio(V(nullable(&src.target_aspect_ratio))));
    p.put(F::Connectorstart(V(nullable(&src.connector_start))));
    p.put(F::Connectorend(V(nullable(&src.connector_end))));
    for key in ["connectorControlPoints", "connectorCurveHandles"] {
        if let Some(field) = read(src, key) {
            p.put(field);
        }
    }
    p.put(F::Connectorlabelposition(V(nullable(
        &src.connector_label_position,
    ))));
    Ok(p)
}

impl Graph {
    /// `sourceInTargetCoordinates(source, targetScale)` (sync.ts:156) for a layer of the graph.
    pub(super) fn source_in_target_coordinates(
        &self,
        source: &SceneNode,
        target_scale: f64,
    ) -> GraphResult<SceneNode> {
        let factor = target_scale / num(&source.component_scale);
        if !factor.is_finite() || factor <= 0.0 {
            return Err("Error: Invalid component coordinate scale".into());
        }
        if factor == 1.0 {
            return Ok(source.clone());
        }
        let id = source.id.value().cloned().unwrap_or_default();
        // Not the root, so positions scale too; the component scale stays the source's own.
        let mut not_root = id.clone();
        not_root.0.push(0);
        let mut scaled = source.clone();
        for (_, mut changes) in self.rescale_node_tree_changes(&[id], &not_root, factor)? {
            changes.drop_key("componentScale");
            assign(&mut scaled, &changes);
        }
        Ok(scaled)
    }

    /// `cloneChildInCoordinates(graph, src, sourceParent, targetParent, mode)` (sync.ts:356).
    pub(super) fn clone_child_in_coordinates(
        &mut self,
        src_id: &JsString,
        source_parent: &JsString,
        target_parent: &JsString,
        mode: CloneMode,
    ) -> GraphResult<Option<JsString>> {
        let (Some(src), Some(sp), Some(tp)) = (
            self.nodes.get(src_id),
            self.nodes.get(source_parent),
            self.nodes.get(target_parent),
        ) else {
            return Ok(None);
        };
        let component_scale =
            (num(&src.component_scale) * num(&tp.component_scale)) / num(&sp.component_scale);
        let scaled = self.source_in_target_coordinates(src, component_scale)?;
        let mut props = clone_node_props(&scaled, Some(src_id), mode)?;
        props.put(NodeField::Componentscale(Slot::Value(component_scale)));
        let kind = kind_of(src);
        let clone = self.create_node(kind, target_parent, &props)?;
        self.copy_applied_bound_paints(src_id, &clone);
        Ok(Some(clone))
    }

    /// `cloneChildrenWithMapping(graph, sourceParentId, destParentId, mode)` (sync.ts:373).
    pub(crate) fn clone_children_with_mapping(
        &mut self,
        source_parent: &JsString,
        dest_parent: &JsString,
        mode: CloneMode,
    ) -> GraphResult<()> {
        if source_parent == dest_parent || self.is_descendant(dest_parent, source_parent) {
            return Ok(());
        }
        let (Some(sp), true) = (
            self.nodes.get(source_parent),
            self.nodes.contains_key(dest_parent),
        ) else {
            return Ok(());
        };
        for child in child_ids(sp).to_vec() {
            if !self.nodes.contains_key(&child) {
                continue;
            }
            let Some(clone) =
                self.clone_child_in_coordinates(&child, source_parent, dest_parent, mode)?
            else {
                continue;
            };
            if self
                .nodes
                .get(&child)
                .is_some_and(|c| !child_ids(c).is_empty())
            {
                self.clone_children_with_mapping(&child, &clone, mode)?;
            }
        }
        Ok(())
    }
}
