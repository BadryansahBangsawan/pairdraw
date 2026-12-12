//! The variable members of `SceneGraph` (graph.ts:223-397) and `variables/index.ts`: commands that
//! change the variable tables, bindings and the node fields they touch, and the list readers.

use js_value::JsValue;

use super::model::{Collection, Mode, VarType, VarValue, Variable};
use super::order::sibling_order_keys;
use super::paints::paint_binding_target;
use crate::scene::fields::PatchExt;
use crate::scene::{Graph, GraphResult, NodeEvent, truthy_id};
use crate::types::{
    CharacterStyleOverrideVariableBindingScales as RunScales,
    CharacterStyleOverrideVariableBindingScalesEntry as RunScale, Color, Effect, Field,
    InstanceOverrideState, JsString, NodeField, NodePatch, Record, SceneNode, Slot, StyleRun,
    TextBoundVariablesEntry as RunBound,
};

/// `NUMERIC_FIELDS` (fields.ts:3), in set order.
pub(super) const NUMERIC_FIELDS: [&str; 34] = [
    "opacity",
    "width",
    "height",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "x",
    "y",
    "rotation",
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomLeftRadius",
    "bottomRightRadius",
    "strokeWeight",
    "borderTopWeight",
    "borderBottomWeight",
    "borderLeftWeight",
    "borderRightWeight",
    "fontSize",
    "fontWeight",
    "letterSpacing",
    "lineHeight",
    "paddingLeft",
    "paddingRight",
    "paddingTop",
    "paddingBottom",
    "itemSpacing",
    "counterAxisSpacing",
    "gridRowGap",
    "gridColumnGap",
    "paragraphSpacing",
    "paragraphIndent",
];
/// `SCALED_RUN_BINDING_FIELD_LIST` (units.ts:6).
const SCALED_RUN_FIELDS: [&str; 3] = ["fontSize", "letterSpacing", "lineHeight"];
const BINDING_OVERRIDE_PREFIX: &str = "boundVariables/";
const VARIABLE_MODE_OVERRIDE_PREFIX: &str = "variableModes/";

/// `/^<prefix>(\d+)\/(<names>)$/`: the index digits and the name.
fn list_target<'a>(field: &'a str, prefix: &str, names: &[&str]) -> Option<(&'a str, &'a str)> {
    let rest = field.strip_prefix(prefix)?;
    let (digits, name) = rest.split_once('/')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    names.contains(&name).then_some((digits, name))
}

fn index_of(digits: &str) -> f64 {
    digits.parse::<f64>().unwrap_or(f64::NAN)
}

/// `effectBindingTarget(field)` (fields.ts:54).
pub(crate) fn effect_binding_target(field: &str) -> Option<(f64, &str)> {
    list_target(
        field,
        "effects/",
        &["radius", "spread", "offsetX", "offsetY"],
    )
    .map(|(d, n)| (index_of(d), n))
}

/// `effectColorBindingTarget(field)` (fields.ts:42).
pub(crate) fn effect_color_binding_target(field: &str) -> Option<f64> {
    list_target(field, "effects/", &["color"]).map(|(d, _)| index_of(d))
}

/// `layoutGridBindingTarget(field)` (fields.ts:68).
pub(crate) fn layout_grid_binding_target(field: &str) -> Option<f64> {
    list_target(
        field,
        "layoutGrids/",
        &["count", "gutterSize", "offset", "sectionSize"],
    )
    .map(|(d, _)| index_of(d))
}

/// `uniformBindingTarget(field)` (fields.ts:144): `/^(fills|strokes)\/(\d+)\/uniforms\/([A-Za-z_]\w*)$/`.
pub fn is_uniform_binding(field: &str) -> bool {
    let rest = match field
        .strip_prefix("fills/")
        .or_else(|| field.strip_prefix("strokes/"))
    {
        Some(rest) => rest,
        None => return false,
    };
    let Some((digits, tail)) = rest.split_once('/') else {
        return false;
    };
    let Some(name) = tail.strip_prefix("uniforms/") else {
        return false;
    };
    let mut chars = name.bytes();
    !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

/// `isNumericVariableBindingField(field)` (fields.ts:77).
pub(crate) fn is_numeric_field(field: &str) -> bool {
    NUMERIC_FIELDS.contains(&field)
        || effect_binding_target(field).is_some()
        || layout_grid_binding_target(field).is_some()
}

fn num_text(n: f64) -> String {
    js_json::number_to_string(n)
}

/// `checkBindingFieldType(field, type)` (index.ts:376).
fn check_binding_field_type(field: &str, type_: VarType) -> GraphResult<()> {
    let t = type_.as_str();
    if is_numeric_field(field) && type_ != VarType::Float {
        return Err(format!(
            "Error: Cannot bind {t} variable to scalar field \"{field}\""
        ));
    }
    let text_ok = if field == "text" {
        matches!(type_, VarType::String | VarType::Float)
    } else {
        type_ == VarType::String
    };
    if (field == "text" || field == "fontFamily") && !text_ok {
        return Err(format!(
            "Error: Cannot bind {t} variable to string field \"{field}\""
        ));
    }
    if field == "visible" && !matches!(type_, VarType::Boolean | VarType::String) {
        return Err(format!(
            "Error: Cannot bind {t} variable to boolean field \"{field}\""
        ));
    }
    if field == "iconName" && type_ != VarType::String {
        return Err(format!(
            "Error: Cannot bind {t} variable to icon field \"{field}\""
        ));
    }
    if effect_color_binding_target(field).is_some() && type_ != VarType::Color {
        return Err(format!(
            "Error: Cannot bind {t} variable to shadow colour \"{field}\""
        ));
    }
    // A shader uniform takes a number, a colour, or a boolean; its shader declares which.
    let uniform = is_uniform_binding(field);
    if uniform && !matches!(type_, VarType::Float | VarType::Color | VarType::Boolean) {
        return Err(format!(
            "Error: Cannot bind {t} variable to shader input \"{field}\""
        ));
    }
    let known = is_numeric_field(field)
        || matches!(field, "text" | "fontFamily" | "visible" | "iconName")
        || paint_binding_target(field).is_some()
        || effect_color_binding_target(field).is_some()
        || uniform;
    if !known {
        let mut accepted: Vec<&str> = NUMERIC_FIELDS.to_vec();
        accepted.extend([
            "text",
            "fontFamily",
            "visible",
            "iconName",
            "fills/<n>/color",
            "fills/<n>/uniforms/<name>",
            "strokes/<n>/color",
            "strokes/<n>/uniforms/<name>",
        ]);
        return Err(format!(
            "Error: Unknown binding field \"{field}\". Accepted: {}",
            accepted.join(", ")
        ));
    }
    Ok(())
}

pub(super) fn effect_type(effect: &Effect) -> &'static str {
    match effect {
        Effect::ShadowEffect(e) => e.type_.as_str(),
        Effect::NoiseEffect(e) => e.type_.as_str(),
        Effect::ShaderEffect(e) => e.type_.as_str(),
        Effect::TextureEffect(e) => e.type_.as_str(),
    }
}

/// `effectSupportsBinding(effect, field)` (effects.ts:77).
fn effect_supports_binding(kind: &str, field: &str) -> bool {
    if field == "radius" {
        return matches!(
            kind,
            "DROP_SHADOW" | "INNER_SHADOW" | "LAYER_BLUR" | "BACKGROUND_BLUR" | "FOREGROUND_BLUR"
        );
    }
    matches!(kind, "DROP_SHADOW" | "INNER_SHADOW")
}

/// `hasInstanceOverride(state, instanceId, nodeId, field)` (overrides.ts:273).
pub(super) fn has_override(
    state: &InstanceOverrideState,
    instance: &JsString,
    node: &JsString,
    field: &str,
) -> bool {
    let fields = if node == instance {
        Some(&state.self_)
    } else {
        state
            .descendants
            .iter()
            .find(|(k, _)| k == node)
            .map(|(_, v)| v)
    };
    fields.is_some_and(|f| f.iter().any(|(k, _)| k == field))
}

fn set_entry(map: &mut Vec<(JsString, JsValue)>, key: &str, value: JsValue) {
    match map.iter_mut().find(|(k, _)| k == key) {
        Some(slot) => slot.1 = value,
        None => map.push((JsString::from(key), value)),
    }
}

/// `setInstanceOverride(ownInstanceOverrides(node), instanceId, nodeId, field, value)`.
fn set_override(
    owner: &mut SceneNode,
    node: &JsString,
    field: &str,
    value: JsValue,
) -> GraphResult<()> {
    let instance = owner.id.value().cloned().unwrap_or_default();
    let Field::Value(state) = &mut owner.instance_overrides else {
        let member = if *node == instance {
            "self"
        } else {
            "descendants"
        };
        return Err(format!(
            "TypeError: Cannot read properties of undefined (reading '{member}')"
        ));
    };
    if *node == instance {
        set_entry(&mut state.self_, field, value);
        return Ok(());
    }
    match state.descendants.iter_mut().find(|(k, _)| k == node) {
        Some((_, fields)) => set_entry(fields, field, value),
        None => {
            let mut fields = Vec::new();
            set_entry(&mut fields, field, value);
            state.descendants.push((node.clone(), fields));
        }
    }
    Ok(())
}

fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

fn bound_record(node: &SceneNode) -> Record<JsString> {
    node.bound_variables.value().cloned().unwrap_or_default()
}

fn scales_record(node: &SceneNode) -> Record<Slot<f64>> {
    node.variable_binding_scales
        .value()
        .cloned()
        .unwrap_or_default()
}

/// The keys of a record, as `Object.keys` lists them.
/// The members every plain object inherits: `key in record` finds them.
const PROTOTYPE_KEYS: [&str; 12] = [
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
    "__proto__",
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
];

/// `key in record`, the way the TypeScript tests membership: an own key or a name every plain
/// object inherits (`toString`, ...).
fn has_key<T>(record: &Record<T>, key: &str) -> bool {
    record.0.iter().any(|(k, _)| k == key) || PROTOTYPE_KEYS.contains(&key)
}

fn without<T: Clone>(record: &Record<T>, keys: &[String]) -> Record<T> {
    Record(
        record
            .0
            .iter()
            .filter(|(k, _)| !keys.iter().any(|key| k == key.as_str()))
            .cloned()
            .collect(),
    )
}

fn run_scale_entry(field: &str, value: f64) -> Option<RunScale> {
    let slot = Slot::Value(value);
    Some(match field {
        "fontSize" => RunScale::Fontsize(slot),
        "letterSpacing" => RunScale::Letterspacing(slot),
        "lineHeight" => RunScale::Lineheight(slot),
        _ => return None,
    })
}

fn run_scale_value(entry: &RunScale) -> &Slot<f64> {
    match entry {
        RunScale::Fontfamily(s)
        | RunScale::Fontsize(s)
        | RunScale::Fontstyle(s)
        | RunScale::Fontweight(s)
        | RunScale::Letterspacing(s)
        | RunScale::Lineheight(s)
        | RunScale::Paragraphindent(s)
        | RunScale::Paragraphspacing(s) => s,
    }
}

fn run_bound_value(entry: &RunBound) -> &Slot<JsString> {
    match entry {
        RunBound::Fontfamily(s)
        | RunBound::Fontsize(s)
        | RunBound::Fontstyle(s)
        | RunBound::Fontweight(s)
        | RunBound::Letterspacing(s)
        | RunBound::Lineheight(s)
        | RunBound::Paragraphindent(s)
        | RunBound::Paragraphspacing(s) => s,
    }
}

/// `pinnedRunBindingScales(node, fields)` (units.ts:84).
fn pinned_run_binding_scales(node: &SceneNode, fields: &[String]) -> Option<Vec<StyleRun>> {
    let scaled: Vec<&str> = SCALED_RUN_FIELDS
        .into_iter()
        .filter(|f| fields.iter().any(|g| g == f))
        .collect();
    if scaled.is_empty() {
        return None;
    }
    let node_scales = scales_record(node);
    let runs = node.style_runs.value()?;
    let mut changed = false;
    let next: Vec<StyleRun> = runs
        .iter()
        .map(|run| {
            let Some(bound) = run.style.bound_variables.value() else {
                return run.clone();
            };
            let mut scales: Option<RunScales> = run.style.variable_binding_scales.value().cloned();
            let mut touched = false;
            for field in &scaled {
                let is_bound = bound.0.iter().any(|e| {
                    e.key() == *field
                        && matches!(run_bound_value(e), Slot::Value(id) if !id.0.is_empty())
                });
                if !is_bound {
                    continue;
                }
                let own = scales
                    .as_ref()
                    .and_then(|s| s.0.iter().find(|e| e.key() == *field))
                    .map(run_scale_value);
                if let Some(Slot::Value(_)) = own {
                    continue;
                }
                let scale = match node_scales.get(field) {
                    Some(Slot::Value(n)) => *n,
                    _ => 1.0,
                };
                let mut list = scales.take().unwrap_or_default();
                if let Some(entry) = run_scale_entry(field, scale) {
                    match list.0.iter_mut().find(|e| e.key() == *field) {
                        Some(slot) => *slot = entry,
                        None => list.0.push(entry),
                    }
                }
                scales = Some(list);
                touched = true;
            }
            if !touched {
                return run.clone();
            }
            changed = true;
            let mut run = run.clone();
            run.style.variable_binding_scales = scales.map_or(Field::Undefined, Field::Value);
            run
        })
        .collect();
    changed.then_some(next)
}

impl Graph {
    fn emit_updated(&mut self, id: &JsString, patch: NodePatch) -> GraphResult<()> {
        self.emit(NodeEvent::Updated(id.clone(), patch))
    }

    /// `pinRunBindingScales(node, fields)` (index.ts:79): writes the runs and returns the change.
    fn pin_run_binding_scales(&mut self, id: &JsString, fields: &[String]) -> Option<NodeField> {
        let node = self.nodes.get_mut(id)?;
        let runs = pinned_run_binding_scales(node, fields)?;
        node.style_runs = Field::Value(runs.clone());
        Some(NodeField::Styleruns(Slot::Value(runs)))
    }

    /// `findInstanceAncestor(graph, nodeId)` (instances/index.ts:424).
    pub fn find_instance_ancestor(&self, node_id: &JsString) -> Option<JsString> {
        let mut current = self.nodes.get(node_id);
        while let Some(node) = current {
            if kind(node) == "INSTANCE" {
                return node.id.value().cloned();
            }
            current = truthy_id(&node.parent_id).and_then(|p| self.nodes.get(p));
        }
        None
    }

    /// `variableBindingOwner(graph, node)` (bindings.ts:35).
    pub fn variable_binding_owner(&self, node_id: &JsString) -> Option<JsString> {
        let mut owner = self.nodes.get(node_id)?.id.value().cloned();
        let mut current = self.nodes.get(node_id);
        while let Some(node) = current {
            let k = kind(node);
            if k == "COMPONENT" || k == "COMPONENT_SET" {
                break;
            }
            if k == "INSTANCE" {
                owner = node.id.value().cloned();
            }
            current = truthy_id(&node.parent_id).and_then(|p| self.nodes.get(p));
        }
        owner
    }

    /// `markBoundVariablesOverrideOnInstance(graph, nodeId, field)` (index.ts:510).
    fn mark_bound_variables_override_on_instance(
        &mut self,
        node_id: &JsString,
        field: Option<&str>,
    ) -> GraphResult<()> {
        if !self.nodes.contains_key(node_id) {
            return Ok(());
        }
        let Some(owner) = self.variable_binding_owner(node_id) else {
            return Ok(());
        };
        if self.nodes.get(&owner).map(kind) != Some("INSTANCE") {
            return Ok(());
        }
        let nearest = self.find_instance_ancestor(node_id);
        let mut instances: Vec<JsString> = Vec::new();
        for id in nearest.iter().chain(std::iter::once(&owner)) {
            if !instances.contains(id) {
                instances.push(id.clone());
            }
        }
        instances.retain(|id| id != node_id);
        for id in &instances {
            self.will_change_node(id)?;
        }
        if let Some(nearest) = &nearest
            && let Some(n) = self.nodes.get_mut(nearest)
        {
            set_override(n, node_id, "boundVariables", JsValue::Bool(true))?;
        }
        if let Some(o) = self.nodes.get_mut(&owner) {
            set_override(o, node_id, "boundVariables", JsValue::Bool(true))?;
        }
        if let Some(field) = field {
            let value = self
                .nodes
                .get(node_id)
                .and_then(|n| n.bound_variables.value())
                .and_then(|b| b.get(field))
                .map_or(JsValue::Null, |id| JsValue::String(id.0.clone()));
            let key = format!("{BINDING_OVERRIDE_PREFIX}{field}");
            for id in &instances {
                if let Some(n) = self.nodes.get_mut(id) {
                    set_override(n, node_id, &key, value.clone())?;
                }
            }
        }
        for id in &instances {
            let Some(state) = self.nodes.get(id).map(|n| n.instance_overrides.clone()) else {
                continue;
            };
            let field = match state {
                Field::Value(state) => NodeField::Instanceoverrides(Slot::Value(state)),
                Field::Absent | Field::Undefined => NodeField::Instanceoverrides(Slot::Undefined),
            };
            self.update_node(id, NodePatch(vec![field]))?;
        }
        Ok(())
    }

    // --- Variables and collections -------------------------------------------------------------

    /// `addVariable(graph, variable)` (index.ts:90).
    pub fn add_variable(&mut self, variable: Variable) -> GraphResult<()> {
        self.will_change_variables()?;
        let id = variable.id.clone();
        let deleted = variable.is_deleted();
        let collection_id = variable.collection_id.clone();
        let token = self.fresh_identity();
        self.var_identities.insert(id.clone(), token);
        self.vars.variables.insert(id.clone(), variable);
        let Some(collection) = self.vars.collections.get_mut(&collection_id) else {
            return Ok(());
        };
        if collection.variable_ids.contains(&id) == !deleted {
            return Ok(());
        }
        if deleted {
            collection.variable_ids.retain(|v| *v != id);
        } else {
            collection.variable_ids.push(id);
        }
        Ok(())
    }

    /// `removeVariable(graph, id)` (index.ts:102).
    pub fn remove_variable(&mut self, id: &JsString) -> GraphResult<()> {
        let Some(variable) = self.vars.variables.get(id) else {
            return Ok(());
        };
        let collection_id = variable.collection_id.clone();
        self.will_change_variables()?;
        self.vars.variables.shift_remove(id);
        if let Some(collection) = self.vars.collections.get_mut(&collection_id) {
            collection.variable_ids.retain(|v| v != id);
        }
        let ids: Vec<JsString> = self.nodes.keys().cloned().collect();
        for node_id in ids {
            let Some(node) = self.nodes.get(&node_id) else {
                continue;
            };
            let Some(bound) = node.bound_variables.value() else {
                if matches!(node.bound_variables, Field::Absent | Field::Undefined) {
                    return Err("TypeError: Cannot convert undefined or null to object".into());
                }
                continue;
            };
            if !bound.0.iter().any(|(_, v)| v == id) {
                continue;
            }
            self.will_change_node(&node_id)?;
            let Some(node) = self.nodes.get_mut(&node_id) else {
                continue;
            };
            let bound = Record(
                bound_record(node)
                    .0
                    .into_iter()
                    .filter(|(_, v)| v != id)
                    .collect(),
            );
            node.bound_variables = Field::Value(bound.clone());
            let scales = scales_record(node);
            let pruned: Vec<String> = scales
                .0
                .iter()
                .filter(|(k, _)| !has_key(&bound, &k.to_string()))
                .map(|(k, _)| k.to_string())
                .collect();
            let runs = self.pin_run_binding_scales(&node_id, &pruned);
            let scales = without(&scales, &pruned);
            if let Some(node) = self.nodes.get_mut(&node_id) {
                node.variable_binding_scales = Field::Value(scales.clone());
            }
            let mut patch = NodePatch(vec![
                NodeField::Boundvariables(Slot::Value(bound)),
                NodeField::Variablebindingscales(Slot::Value(scales)),
            ]);
            if let Some(runs) = runs {
                patch.put(runs);
            }
            self.emit_updated(&node_id, patch)?;
            self.mark_bound_variables_override_on_instance(&node_id, None)?;
        }
        Ok(())
    }

    /// `addCollection(graph, collection)` (index.ts:131).
    pub fn add_collection(&mut self, collection: Collection) -> GraphResult<()> {
        self.will_change_variables()?;
        let id = collection.id.clone();
        let default = collection.default_mode_id.clone();
        self.vars.collections.insert(id.clone(), collection);
        if !self.vars.active_mode.contains_key(&id) {
            self.vars.active_mode.insert(id, default);
        }
        Ok(())
    }

    /// `createVariable(name, type, collectionId, value)` (graph.ts:252, index.ts:147).
    pub fn create_variable(
        &mut self,
        name: JsString,
        type_: VarType,
        collection_id: JsString,
        value: Option<VarValue>,
    ) -> GraphResult<JsString> {
        let Some(collection) = self.vars.collections.get(&collection_id) else {
            return Err(format!(
                "Error: Collection \"{}\" not found",
                collection_id.spelled()
            ));
        };
        let modes: Vec<JsString> = collection.modes.iter().map(|m| m.mode_id.clone()).collect();
        let id = self.generate_entity_id(None)?;
        let value = value.unwrap_or(match type_ {
            VarType::Color => VarValue::Color(Color {
                a: 1.0,
                b: 0.0,
                g: 0.0,
                r: 0.0,
            }),
            VarType::Float => VarValue::Num(0.0),
            VarType::Boolean => VarValue::Bool(false),
            VarType::String => VarValue::Str(JsString::default()),
        });
        let mut values = Record::default();
        for mode in modes {
            values.insert(mode, value.clone());
        }
        self.add_variable(Variable {
            id: id.clone(),
            name,
            type_,
            collection_id,
            values_by_mode: values,
            description: JsString::default(),
            hidden_from_publishing: false,
            deleted: Field::Absent,
            rest: Vec::new(),
        })?;
        Ok(id)
    }

    /// `createCollection(name)` (graph.ts:262, index.ts:180).
    pub fn create_collection(&mut self, name: JsString) -> GraphResult<JsString> {
        let mut issued = indexmap::IndexSet::new();
        let id = self.generate_entity_id(Some(&mut issued))?;
        let mode_id = self.generate_entity_id(Some(&mut issued))?;
        self.add_collection(Collection {
            id: id.clone(),
            name,
            modes: vec![Mode {
                mode_id: mode_id.clone(),
                name: JsString::from("Mode 1"),
                condition: Field::Absent,
                sort_position: Field::Absent,
            }],
            default_mode_id: mode_id,
            variable_ids: Vec::new(),
            deleted: Field::Absent,
            rest: Vec::new(),
        })?;
        Ok(id)
    }

    /// `removeCollection(graph, id)` (index.ts:198).
    pub fn remove_collection(&mut self, id: &JsString) -> GraphResult<()> {
        if let Some(collection) = self.vars.collections.get(id) {
            let ids = collection.variable_ids.clone();
            self.will_change_variables()?;
            for variable in ids {
                self.remove_variable(&variable)?;
            }
            for variable in self.deleted_variables_of(id) {
                self.remove_variable(&variable)?;
            }
        }
        self.vars.collections.shift_remove(id);
        self.vars.active_mode.shift_remove(id);
        let ids: Vec<JsString> = self.nodes.keys().cloned().collect();
        for node_id in ids {
            let Some(modes) = self.nodes.get(&node_id).map(|n| &n.variable_modes) else {
                continue;
            };
            let modes = match modes {
                Field::Value(modes) => modes.clone(),
                _ => {
                    return Err(format!(
                        "TypeError: Cannot use 'in' operator to search for '{id}' in undefined"
                    ));
                }
            };
            if !has_key(&modes, &id.to_string()) {
                continue;
            }
            let modes = without(&modes, &[id.to_string()]);
            self.will_change_node(&node_id)?;
            if let Some(node) = self.nodes.get_mut(&node_id) {
                node.variable_modes = Field::Value(modes.clone());
            }
            self.emit_updated(
                &node_id,
                NodePatch(vec![NodeField::Variablemodes(Slot::Value(modes))]),
            )?;
        }
        Ok(())
    }

    /// `setActiveMode(graph, collectionId, modeId)` (index.ts:221).
    pub fn set_active_mode(&mut self, collection_id: JsString, mode_id: JsString) {
        self.vars.active_mode.insert(collection_id, mode_id);
    }

    /// `addMode(graph, collectionId, modeId, name, sourceMode)` (index.ts:225).
    pub fn add_mode(
        &mut self,
        collection_id: &JsString,
        mode_id: JsString,
        name: JsString,
        source_mode: Option<JsString>,
    ) -> GraphResult<()> {
        if !self.vars.collections.contains_key(collection_id) {
            return Ok(());
        }
        self.will_change_variables()?;
        let Some(collection) = self.vars.collections.get_mut(collection_id) else {
            return Ok(());
        };
        collection.modes.push(Mode {
            mode_id: mode_id.clone(),
            name,
            condition: Field::Absent,
            sort_position: Field::Absent,
        });
        let source = source_mode.unwrap_or_else(|| collection.default_mode_id.clone());
        let ids = collection.variable_ids.clone();
        for id in ids {
            let Some(variable) = self.vars.variables.get_mut(&id) else {
                continue;
            };
            let values = &variable.values_by_mode;
            let from = match values.0.iter().find(|(k, _)| *k == source).map(|(_, v)| v) {
                Some(v) if *v != VarValue::Undefined => v.clone(),
                _ => values
                    .0
                    .first()
                    .map_or(VarValue::Undefined, |(_, v)| v.clone()),
            };
            variable.values_by_mode.insert(mode_id.clone(), from);
        }
        Ok(())
    }

    /// `createMode(graph, generateId, collectionId, name, sourceMode)` (index.ts:247).
    pub fn create_mode(
        &mut self,
        collection_id: &JsString,
        name: JsString,
        source_mode: Option<JsString>,
    ) -> GraphResult<Option<JsString>> {
        if !self.vars.collections.contains_key(collection_id) {
            return Ok(None);
        }
        let mode_id = self.generate_entity_id(None)?;
        self.add_mode(collection_id, mode_id.clone(), name, source_mode)?;
        Ok(Some(mode_id))
    }

    /// `removeMode(graph, collectionId, modeId)` (index.ts:261).
    pub fn remove_mode(&mut self, collection_id: &JsString, mode_id: &JsString) -> GraphResult<()> {
        match self.vars.collections.get(collection_id) {
            Some(c) if c.modes.len() > 1 => {}
            _ => return Ok(()),
        }
        self.will_change_variables()?;
        let Some(collection) = self.vars.collections.get_mut(collection_id) else {
            return Ok(());
        };
        collection.modes.retain(|m| m.mode_id != *mode_id);
        if collection.default_mode_id == *mode_id {
            collection.default_mode_id = modes_in_listed_order(&collection.modes)
                .first()
                .map(|m| m.mode_id.clone())
                .unwrap_or_default();
        }
        let ids = collection.variable_ids.clone();
        let default = collection.default_mode_id.clone();
        for id in ids {
            if let Some(variable) = self.vars.variables.get_mut(&id) {
                variable.values_by_mode.0.retain(|(k, _)| k != mode_id);
            }
        }
        let override_field = format!("{VARIABLE_MODE_OVERRIDE_PREFIX}{collection_id}");
        let node_ids: Vec<JsString> = self.nodes.keys().cloned().collect();
        for node_id in node_ids {
            let Some(node) = self.nodes.get(&node_id) else {
                continue;
            };
            let Some(modes) = node.variable_modes.value() else {
                return Err(format!(
                    "TypeError: Cannot read properties of undefined (reading '{collection_id}')"
                ));
            };
            if modes.get(&collection_id.to_string()) != Some(mode_id) {
                continue;
            }
            let modes = without(modes, &[collection_id.to_string()]);
            self.will_change_node(&node_id)?;
            let Some(node) = self.nodes.get_mut(&node_id) else {
                continue;
            };
            node.variable_modes = Field::Value(modes.clone());
            if let Field::Value(state) = &mut node.instance_overrides {
                let claims = state.self_.iter().any(|(k, _)| *k == *override_field)
                    || state
                        .descendants
                        .iter()
                        .any(|(_, f)| f.iter().any(|(k, _)| *k == *override_field));
                if claims {
                    state.self_.retain(|(k, _)| *k != *override_field);
                    for (_, fields) in &mut state.descendants {
                        fields.retain(|(k, _)| *k != *override_field);
                    }
                }
            }
            self.emit_updated(
                &node_id,
                NodePatch(vec![NodeField::Variablemodes(Slot::Value(modes))]),
            )?;
        }
        if self.vars.active_mode.get(collection_id) == Some(mode_id) {
            self.vars.active_mode.insert(collection_id.clone(), default);
        }
        Ok(())
    }

    /// `renameMode(graph, collectionId, modeId, name)` (index.ts:302).
    pub fn rename_mode(
        &mut self,
        collection_id: &JsString,
        mode_id: &JsString,
        name: JsString,
    ) -> GraphResult<()> {
        let has = self
            .vars
            .collections
            .get(collection_id)
            .is_some_and(|c| c.modes.iter().any(|m| m.mode_id == *mode_id));
        if !has {
            return Ok(());
        }
        self.will_change_variables()?;
        if let Some(mode) = self
            .vars
            .collections
            .get_mut(collection_id)
            .and_then(|c| c.modes.iter_mut().find(|m| m.mode_id == *mode_id))
        {
            mode.name = name;
        }
        Ok(())
    }

    /// `setDefaultMode(graph, collectionId, modeId)` (index.ts:316).
    pub fn set_default_mode(
        &mut self,
        collection_id: &JsString,
        mode_id: &JsString,
    ) -> GraphResult<()> {
        let has = self
            .vars
            .collections
            .get(collection_id)
            .is_some_and(|c| c.modes.iter().any(|m| m.mode_id == *mode_id));
        if !has {
            return Ok(());
        }
        self.will_change_variables()?;
        let Some(collection) = self.vars.collections.get_mut(collection_id) else {
            return Ok(());
        };
        collection.default_mode_id = mode_id.clone();
        let positioned = |m: &Mode| matches!(&m.sort_position, Field::Value(s) if !s.0.is_empty());
        if !collection.modes.iter().any(positioned) {
            collection.modes = modes_default_first(collection);
            return Ok(());
        }
        let listed = modes_default_first(collection);
        let source: Vec<Option<Vec<u16>>> = listed
            .iter()
            .map(|m| m.sort_position.value().map(|s| s.0.clone()))
            .collect();
        let positions = sibling_order_keys(&source);
        for mode in &mut collection.modes {
            if let Some(at) = listed.iter().position(|m| m.mode_id == mode.mode_id)
                && let Some(key) = positions.get(at)
            {
                mode.sort_position = Field::Value(JsString(key.clone()));
            }
        }
        Ok(())
    }

    // --- Lists ---------------------------------------------------------------------------------

    /// `liveVariables(graph)` (index.ts:51).
    pub fn live_variables(&self) -> Vec<JsString> {
        self.vars
            .variables
            .values()
            .filter(|v| {
                !v.is_deleted()
                    && !self
                        .vars
                        .collections
                        .get(&v.collection_id)
                        .is_some_and(Collection::is_deleted)
            })
            .map(|v| v.id.clone())
            .collect()
    }

    /// `liveCollections(graph)` (index.ts:59).
    pub fn live_collections(&self) -> Vec<JsString> {
        self.vars
            .collections
            .values()
            .filter(|c| !c.is_deleted())
            .map(|c| c.id.clone())
            .collect()
    }

    /// `deletedVariablesOf(graph, collectionId)` (index.ts:67).
    pub fn deleted_variables_of(&self, collection_id: &JsString) -> Vec<JsString> {
        self.vars
            .variables
            .values()
            .filter(|v| v.collection_id == *collection_id && v.is_deleted())
            .map(|v| v.id.clone())
            .collect()
    }

    /// `getVariablesForCollection(graph, collectionId)` (index.ts:363).
    pub fn get_variables_for_collection(&self, collection_id: &JsString) -> Vec<JsString> {
        self.vars
            .collections
            .get(collection_id)
            .map(|c| {
                c.variable_ids
                    .iter()
                    .filter(|id| self.vars.variables.contains_key(*id))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// `getVariablesByType(graph, type)` (index.ts:371).
    pub fn get_variables_by_type(&self, type_: VarType) -> Vec<JsString> {
        self.live_variables()
            .into_iter()
            .filter(|id| {
                self.vars
                    .variables
                    .get(id)
                    .is_some_and(|v| v.type_ == type_)
            })
            .collect()
    }

    /// `updateVariable(id, update)` (graph.ts:235): `update` runs on the stored variable.
    pub fn update_variable(
        &mut self,
        id: &JsString,
        update: impl FnOnce(&mut Variable) -> GraphResult<()>,
    ) -> GraphResult<bool> {
        if !self.vars.variables.contains_key(id) {
            return Ok(false);
        }
        self.will_change_variables()?;
        match self.vars.variables.get_mut(id) {
            Some(variable) => update(variable).map(|()| true),
            None => Ok(false),
        }
    }

    /// Writes a collection in place without telling `willChangeVariables` observers, as the
    /// `.pen` reader's `applyModeConditions` does to a mode's condition (`variables.ts:249`).
    pub fn with_variable_collection_mut<R>(
        &mut self,
        id: &JsString,
        update: impl FnOnce(&mut Collection) -> R,
    ) -> Option<R> {
        self.vars.collections.get_mut(id).map(update)
    }

    /// `updateVariableCollection(id, update)` (graph.ts:242).
    pub fn update_variable_collection(
        &mut self,
        id: &JsString,
        update: impl FnOnce(&mut Collection) -> GraphResult<()>,
    ) -> GraphResult<bool> {
        if !self.vars.collections.contains_key(id) {
            return Ok(false);
        }
        self.will_change_variables()?;
        match self.vars.collections.get_mut(id) {
            Some(collection) => update(collection).map(|()| true),
            None => Ok(false),
        }
    }

    // --- Bindings ------------------------------------------------------------------------------

    /// `bindVariable(graph, nodeId, field, variableId)` (index.ts:430).
    pub fn bind_variable(
        &mut self,
        node_id: &JsString,
        field: &str,
        variable_id: &JsString,
    ) -> GraphResult<()> {
        let Some(node) = self.nodes.get(node_id) else {
            return Ok(());
        };
        let Some(variable) = self.vars.variables.get(variable_id) else {
            return Err(format!(
                "Error: Variable \"{}\" not found",
                variable_id.spelled()
            ));
        };
        let type_ = variable.type_;
        let paint = paint_binding_target(field);
        if let Some((list, index)) = paint {
            if type_ != VarType::Color {
                return Err(format!(
                    "Error: Cannot bind {} variable to color field \"{field}\"",
                    type_.as_str()
                ));
            }
            let length = match list {
                super::paints::PaintList::Fills => node.fills.value().map(Vec::len),
                super::paints::PaintList::Strokes => node.strokes.value().map(Vec::len),
            };
            let Some(length) = length else {
                return Err(
                    "TypeError: Cannot read properties of undefined (reading 'length')".into(),
                );
            };
            if index >= length as f64 {
                return Err(format!(
                    "Error: Index {} out of range for {} (length {length})",
                    num_text(index),
                    list.as_str()
                ));
            }
            if node
                .bound_variables
                .value()
                .is_some_and(|b| has_key(b, list.as_str()))
            {
                self.will_change_node(node_id)?;
                if let Some(node) = self.nodes.get_mut(node_id) {
                    let bound = without(&bound_record(node), &[list.as_str().to_owned()]);
                    node.bound_variables = Field::Value(bound);
                }
            }
        }
        check_binding_field_type(field, type_)?;
        if let Some(node) = self.nodes.get(node_id) {
            let numeric = effect_binding_target(field);
            let color = effect_color_binding_target(field);
            if let Some(index) = numeric.map(|(i, _)| i).or(color) {
                let effect = node.effects.value().and_then(|e| {
                    if index < e.len() as f64 {
                        e.get(index as usize)
                    } else {
                        None
                    }
                });
                if let Some(effect) = effect {
                    let bound = numeric.map_or("color", |(_, f)| f);
                    let kind = effect_type(effect);
                    if !effect_supports_binding(kind, bound) {
                        return Err(format!("Error: Cannot bind {bound} on a {kind} effect"));
                    }
                }
            }
        }
        if let Some((list, index, name)) = super::uniforms::uniform_binding_target(field) {
            return self.bind_uniform(node_id, list, index, name, variable_id);
        }
        self.will_change_node(node_id)?;
        if let Some(node) = self.nodes.get_mut(node_id) {
            let mut bound = bound_record(node);
            bound.insert(JsString::from(field), variable_id.clone());
            node.bound_variables = Field::Value(bound);
        }
        let runs = self.pin_run_binding_scales(node_id, &[field.to_owned()]);
        // assignVariableBindingUnits (bindings.ts:47)
        if is_numeric_field(field) {
            let scale = self
                .variable_binding_owner(node_id)
                .and_then(|o| self.nodes.get(&o))
                .and_then(|o| o.variable_assignment_scales.value())
                .and_then(|s| s.get(field))
                .map_or(1.0, |s| match s {
                    Slot::Value(n) => *n,
                    Slot::Undefined => 1.0,
                });
            if let Some(node) = self.nodes.get_mut(node_id) {
                let mut scales = scales_record(node);
                scales.insert(JsString::from(field), Slot::Value(scale));
                node.variable_binding_scales = Field::Value(scales);
            }
        }
        self.mark_bound_variables_override_on_instance(node_id, Some(field))?;
        let Some(node) = self.nodes.get(node_id) else {
            return Ok(());
        };
        let mut patch = NodePatch(vec![
            NodeField::Boundvariables(Slot::Value(bound_record(node))),
            NodeField::Variablebindingscales(Slot::Value(scales_record(node))),
        ]);
        if let Some(runs) = runs {
            patch.put(runs);
        }
        self.emit_updated(node_id, patch)?;
        if paint.is_some() {
            self.apply_bound_paint_color(node_id, &JsString::from(field))?;
        }
        Ok(())
    }

    /// `unbindVariable(graph, nodeId, field)` (index.ts:493).
    pub fn unbind_variable(&mut self, node_id: &JsString, field: &str) -> GraphResult<()> {
        let Some(node) = self.nodes.get(node_id) else {
            return Ok(());
        };
        let Some(bound) = node.bound_variables.value() else {
            return Err(format!(
                "TypeError: Cannot use 'in' operator to search for '{field}' in undefined"
            ));
        };
        if !has_key(bound, field) {
            return Ok(());
        }
        self.will_change_node(node_id)?;
        let keys = [field.to_owned()];
        if let Some(node) = self.nodes.get_mut(node_id) {
            node.bound_variables = Field::Value(without(&bound_record(node), &keys));
        }
        let runs = self.pin_run_binding_scales(node_id, &keys);
        if let Some(node) = self.nodes.get_mut(node_id) {
            node.variable_binding_scales = Field::Value(without(&scales_record(node), &keys));
        }
        self.mark_bound_variables_override_on_instance(node_id, Some(field))?;
        let Some(node) = self.nodes.get(node_id) else {
            return Ok(());
        };
        let mut patch = NodePatch(vec![
            NodeField::Boundvariables(Slot::Value(bound_record(node))),
            NodeField::Variablebindingscales(Slot::Value(scales_record(node))),
        ]);
        if let Some(runs) = runs {
            patch.put(runs);
        }
        self.emit_updated(node_id, patch)
    }
}

/// `modesInListedOrder(collection)` (index.ts:355): by `sortPosition`, modes without one after,
/// in saved order.
pub fn modes_in_listed_order(modes: &[Mode]) -> Vec<Mode> {
    let key = |m: &Mode| -> (bool, Vec<u16>) {
        match &m.sort_position {
            Field::Value(s) if !s.0.is_empty() => (false, s.0.clone()),
            Field::Value(s) => (true, s.0.clone()),
            _ => (true, Vec::new()),
        }
    };
    let mut listed = modes.to_vec();
    listed.sort_by_key(key);
    listed
}

/// `modesDefaultFirst(collection)` (index.ts:345).
pub fn modes_default_first(collection: &Collection) -> Vec<Mode> {
    let (defaults, rest): (Vec<Mode>, Vec<Mode>) = modes_in_listed_order(&collection.modes)
        .into_iter()
        .partition(|m| m.mode_id == collection.default_mode_id);
    defaults.into_iter().chain(rest).collect()
}
