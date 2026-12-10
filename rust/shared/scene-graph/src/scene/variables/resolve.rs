//! Reading variables in modes: `variables/resolution.ts` and the parts of `variables/resolver.ts`
//! the graph members and the bound paints use. Formula expressions are out of S3's driver, so a
//! definition is a literal or an alias.

use indexmap::IndexSet;

use super::model::{VarType, VarValue};
use crate::scene::{Graph, truthy_id};
use crate::types::{Color, JsString, Record, SceneNode};

/// `MAX_FORMULA_DEPTH` (formula/tree.ts:8).
const MAX_DEPTH: usize = 64;

/// `VariableModeFallback`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fallback {
    Active,
    Default,
}

fn truthy(text: &JsString) -> bool {
    !text.0.is_empty()
}

/// `typeof value === RESULT_TYPES[type]`.
fn has_result_type(value: &VarValue, type_: VarType) -> bool {
    matches!(
        (value, type_),
        (VarValue::Num(_), VarType::Float)
            | (VarValue::Bool(_), VarType::Boolean)
            | (VarValue::Str(_), VarType::String)
            | (VarValue::Color(_) | VarValue::Alias(_), VarType::Color)
    )
}

impl Graph {
    fn parent_of(&self, node: &SceneNode) -> Option<&SceneNode> {
        truthy_id(&node.parent_id).and_then(|p| self.nodes.get(p))
    }

    /// `resolvedVariableModes(graph, nodeId)` (resolution.ts:12).
    pub fn resolved_variable_modes(&self, node_id: &JsString) -> Record<JsString> {
        let mut chain = Vec::new();
        let mut node = self.nodes.get(node_id);
        while let Some(current) = node {
            chain.push(current);
            node = self.parent_of(current);
        }
        let mut modes = Record::default();
        for ancestor in chain.into_iter().rev() {
            if let Some(own) = ancestor.variable_modes.value() {
                for (k, v) in &own.0 {
                    modes.insert(k.clone(), v.clone());
                }
            }
        }
        modes
    }

    /// `getActiveModeId(graph, collectionId)` (resolution.ts:25).
    pub fn get_active_mode_id(&self, collection_id: &JsString) -> JsString {
        if let Some(mode) = self.vars.active_mode.get(collection_id)
            && truthy(mode)
        {
            return mode.clone();
        }
        self.vars
            .collections
            .get(collection_id)
            .map(|c| c.default_mode_id.clone())
            .unwrap_or_default()
    }

    /// `getNodeVariableModeId(graph, nodeId, collectionId, fallback)` (resolution.ts:38).
    pub fn get_node_variable_mode_id(
        &self,
        node_id: &JsString,
        collection_id: &JsString,
        fallback: Fallback,
    ) -> JsString {
        if let Some(explicit) = self.get_node_explicit_variable_mode_id(node_id, collection_id) {
            return explicit;
        }
        if fallback == Fallback::Default {
            return self
                .vars
                .collections
                .get(collection_id)
                .map(|c| c.default_mode_id.clone())
                .unwrap_or_default();
        }
        self.get_active_mode_id(collection_id)
    }

    /// `getNodeExplicitVariableModeId(graph, nodeId, collectionId)` (resolution.ts:52).
    pub fn get_node_explicit_variable_mode_id(
        &self,
        node_id: &JsString,
        collection_id: &JsString,
    ) -> Option<JsString> {
        let mut node = self.nodes.get(node_id);
        while let Some(current) = node {
            if let Some(mode) = current
                .variable_modes
                .value()
                .and_then(|m| m.0.iter().find(|(k, _)| k == collection_id))
                .map(|(_, v)| v)
                && truthy(mode)
            {
                return Some(mode.clone());
            }
            node = self.parent_of(current);
        }
        None
    }

    /// `collectionsResolving(graph, variableIds)` (resolution.ts:68).
    pub fn collections_resolving(&self, ids: &[JsString]) -> IndexSet<JsString> {
        let mut pending: Vec<JsString> = ids.to_vec();
        let mut seen = IndexSet::new();
        let mut collections = IndexSet::new();
        while let Some(id) = pending.pop() {
            if !seen.insert(id.clone()) {
                continue;
            }
            let Some(variable) = self.vars.variables.get(&id) else {
                continue;
            };
            collections.insert(variable.collection_id.clone());
            for (_, value) in &variable.values_by_mode.0 {
                if let VarValue::Alias(target) = value {
                    pending.push(target.clone());
                }
            }
        }
        collections
    }

    /// `variableValueInMode(graph, variable, modeId)` (resolution.ts:267): `None` for
    /// `undefined`.
    pub fn variable_value_in_mode(
        &self,
        variable_id: &JsString,
        mode: &JsString,
    ) -> Option<VarValue> {
        let variable = self.vars.variables.get(variable_id)?;
        let values = &variable.values_by_mode.0;
        let found = values
            .iter()
            .find(|(k, _)| k == mode)
            .map(|(_, v)| v)
            .or_else(|| {
                let default = self
                    .vars
                    .collections
                    .get(&variable.collection_id)
                    .map(|c| c.default_mode_id.clone())
                    .unwrap_or_default();
                values
                    .iter()
                    .find(|(k, _)| *k == default)
                    .map(|(_, v)| v)
                    .or_else(|| values.first().map(|(_, v)| v))
            });
        match found {
            None | Some(VarValue::Undefined) => None,
            Some(value) => Some(value.clone()),
        }
    }

    /// `resolveInModes(graph, variableId, modeFor, visiting)` (resolution.ts:190): what the
    /// canvas draws, or nothing.
    pub(crate) fn resolve_in_modes(
        &self,
        variable_id: &JsString,
        mode_for: &dyn Fn(&Graph, &JsString) -> JsString,
        visiting: Option<&[JsString]>,
    ) -> Option<VarValue> {
        let initial = self.vars.variables.get(variable_id)?;
        let mut id = variable_id.clone();
        let mut depth = visiting.map_or(0, <[JsString]>::len);
        while depth < MAX_DEPTH {
            let variable = self.vars.variables.get(&id)?;
            if visiting.is_some_and(|v| v.contains(&id)) {
                return None;
            }
            let mode = mode_for(self, &variable.collection_id);
            let value = self.variable_value_in_mode(&id, &mode);
            if let Some(VarValue::Alias(target)) = value {
                id = target;
                depth += 1;
                continue;
            }
            // drawable(value, initial.type) (resolution.ts:258)
            let value = value?;
            if !has_result_type(&value, initial.type_) {
                return None;
            }
            return match value {
                VarValue::Num(n) if !n.is_finite() => None,
                value => Some(value),
            };
        }
        None
    }

    /// `resolveVariableInModes(graph, variableId, modeFor, visiting)` (resolution.ts:115): the
    /// strict resolution a resolver's reader runs; `None` where it throws.
    pub(crate) fn resolve_strict(
        &self,
        variable_id: &JsString,
        mode_for: &dyn Fn(&Graph, &JsString) -> JsString,
        visiting: &mut Vec<JsString>,
    ) -> Option<VarValue> {
        if visiting.contains(variable_id) || visiting.len() >= MAX_DEPTH {
            return None;
        }
        let variable = self.vars.variables.get(variable_id)?;
        let mode = mode_for(self, &variable.collection_id);
        let value = self.variable_value_in_mode(variable_id, &mode)?;
        visiting.push(variable_id.clone());
        let result = match value {
            VarValue::Alias(target) => self.resolve_strict(&target, mode_for, visiting),
            literal => Some(literal),
        };
        visiting.pop();
        let result = result?;
        if !has_result_type(&result, variable.type_) {
            return None;
        }
        match result {
            VarValue::Num(n) if !n.is_finite() => None,
            result => Some(result),
        }
    }

    /// `reader.color(variableId)` of `createVariableResolver(graph).forNode(nodeId)`.
    pub(crate) fn node_color(&self, node_id: &JsString, variable_id: &JsString) -> Option<Color> {
        let node = node_id.clone();
        let mode_for =
            move |g: &Graph, c: &JsString| g.get_node_variable_mode_id(&node, c, Fallback::Active);
        match self.resolve_strict(variable_id, &mode_for, &mut Vec::new()) {
            Some(VarValue::Color(color)) => Some(color),
            _ => None,
        }
    }

    /// `resolveVariable(graph, variableId, modeId, visited)` (resolution.ts:88).
    pub fn resolve_variable(
        &self,
        variable_id: &JsString,
        mode_id: Option<&JsString>,
        visited: Option<&[JsString]>,
    ) -> Option<VarValue> {
        let initial = self
            .vars
            .variables
            .get(variable_id)
            .map(|v| v.collection_id.clone());
        let mode = mode_id.filter(|m| truthy(m)).cloned();
        let mode_for = move |g: &Graph, c: &JsString| match &mode {
            Some(mode) if initial.as_ref() == Some(c) => mode.clone(),
            _ => g.get_active_mode_id(c),
        };
        self.resolve_in_modes(variable_id, &mode_for, visited)
    }

    /// `resolveVariableForNode(graph, nodeId, variableId, fallback)` (resolution.ts:327).
    pub fn resolve_variable_for_node(
        &self,
        node_id: &JsString,
        variable_id: &JsString,
        fallback: Fallback,
    ) -> Option<VarValue> {
        let node = node_id.clone();
        let mode_for =
            move |g: &Graph, c: &JsString| g.get_node_variable_mode_id(&node, c, fallback);
        self.resolve_in_modes(variable_id, &mode_for, None)
    }
}
