//! Reading variables in modes: `variables/resolution.ts` and the parts of `variables/resolver.ts`
//! the graph members and the bound paints use, with formulas and color expressions evaluated.

use std::collections::HashMap;

use indexmap::IndexSet;

use super::formula::check::value_type;
use super::formula::evaluate::evaluate;
use super::formula::tree::{Literal, formula_error};
use super::model::{Operand, VarType, VarValue};
use crate::scene::{Graph, truthy_id};
use crate::types::{Color, JsString, Record, SceneNode};

/// `MAX_FORMULA_DEPTH` (formula/tree.ts:8).
const MAX_DEPTH: usize = 64;

/// One reader's completed values, shared across its lookups (`resolver.ts`'s `memo`).
pub(crate) type ReaderMemo = HashMap<JsString, Literal>;

/// `createBatchVariableResolver(graph)` as a struct (resolution.ts:271): the collections in
/// insertion order and one memo per mode context, as `contexts` holds in TS.
pub struct BatchVariableResolver<'a> {
    graph: &'a Graph,
    collections: Vec<JsString>,
    contexts: HashMap<Vec<JsString>, ReaderMemo>,
}

impl BatchVariableResolver<'_> {
    /// The resolver's `(nodeId, variableId)` call: a value the canvas draws, or nothing.
    pub fn resolve(&mut self, node_id: &JsString, variable_id: &JsString) -> Option<VarValue> {
        let BatchVariableResolver {
            graph,
            collections,
            contexts,
        } = self;
        let modes: Vec<JsString> = collections
            .iter()
            .map(|collection| {
                graph.get_node_variable_mode_id(node_id, collection, Fallback::Active)
            })
            .collect();
        let memo = contexts.entry(modes.clone()).or_default();
        let mode_for = move |_g: &Graph, collection: &JsString| {
            collections
                .iter()
                .position(|id| id == collection)
                .and_then(|index| modes.get(index))
                .cloned()
                .unwrap_or_default()
        };
        graph.resolve_in_modes_memo(variable_id, &mode_for, memo)
    }
}

/// One strict reader's mode context: `modeFor`, its memo of completed values, and a draft value
/// standing in for one variable (`overrides`).
pub struct Strict<'a> {
    pub mode_for: &'a dyn Fn(&Graph, &JsString) -> JsString,
    pub memo: HashMap<JsString, Literal>,
    pub overrides: Option<(&'a JsString, &'a VarValue)>,
}

/// `new VariableResolutionError(code, id, message)` as the drivers print it.
fn resolution_error(message: &str) -> String {
    format!("VariableResolutionError: {message}")
}

/// `Math.min` / `Math.max` for the finite values a color expression clamps.
fn js_min(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn js_max(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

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
                pending.extend(value.references());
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
    /// canvas draws, or nothing. An expression on the way takes the strict resolver.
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
            let result = match value {
                Some(
                    value @ (VarValue::Formula { .. }
                    | VarValue::Compose { .. }
                    | VarValue::Unsupported { .. }),
                ) => {
                    // resolveExpression: a fresh memo, the caller's visiting set, no diagnostics.
                    let mut visiting = visiting.map(<[JsString]>::to_vec).unwrap_or_default();
                    let mut ctx = Strict {
                        mode_for,
                        memo: HashMap::new(),
                        overrides: None,
                    };
                    self.evaluate_definition(&id, &value, &mut ctx, &mut visiting)
                        .ok()
                        .map(VarValue::from_literal)
                }
                other => other,
            };
            // drawable(value, initial.type) (resolution.ts:258)
            let value = result?;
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

    /// `resolveInModes` with a reader's memo across calls (`createBatchVariableResolver`,
    /// resolution.ts:271): a completed value comes back before the depth limit, and formulas
    /// reuse and fill the same memo.
    pub(crate) fn resolve_in_modes_memo(
        &self,
        variable_id: &JsString,
        mode_for: &dyn Fn(&Graph, &JsString) -> JsString,
        memo: &mut ReaderMemo,
    ) -> Option<VarValue> {
        if let Some(cached) = memo.get(variable_id) {
            return Some(VarValue::from_literal(cached.clone()));
        }
        let initial = self.vars.variables.get(variable_id)?;
        let mut id = variable_id.clone();
        let mut depth = 0;
        while depth < MAX_DEPTH {
            let variable = self.vars.variables.get(&id)?;
            let mode = mode_for(self, &variable.collection_id);
            let value = self.variable_value_in_mode(&id, &mode);
            if let Some(VarValue::Alias(target)) = value {
                id = target;
                depth += 1;
                continue;
            }
            let result = match value {
                Some(
                    value @ (VarValue::Formula { .. }
                    | VarValue::Compose { .. }
                    | VarValue::Unsupported { .. }),
                ) => {
                    let mut ctx = Strict {
                        mode_for,
                        memo: std::mem::take(memo),
                        overrides: None,
                    };
                    let result = self
                        .evaluate_definition(&id, &value, &mut ctx, &mut Vec::new())
                        .ok()
                        .map(VarValue::from_literal);
                    *memo = std::mem::take(&mut ctx.memo);
                    result
                }
                other => other,
            };
            let value = result?;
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

    /// `createBatchVariableResolver(graph)` (resolution.ts:271): one read/reconcile operation's
    /// node variable reader, sharing results between equal mode contexts.
    pub fn create_batch_variable_resolver(&self) -> BatchVariableResolver<'_> {
        BatchVariableResolver {
            graph: self,
            collections: self.vars.collections.keys().cloned().collect(),
            contexts: HashMap::new(),
        }
    }

    /// `resolveVariableInModes(graph, variableId, modeFor, visiting, memo, overrides)`
    /// (resolution.ts:121): the strict resolution, with `VariableResolutionError` messages.
    pub fn resolve_strict(
        &self,
        variable_id: &JsString,
        ctx: &mut Strict<'_>,
        visiting: &mut Vec<JsString>,
    ) -> Result<Literal, String> {
        if let Some(cached) = ctx.memo.get(variable_id) {
            return Ok(cached.clone());
        }
        if visiting.contains(variable_id) {
            return Err(resolution_error("Circular variable reference"));
        }
        if visiting.len() >= MAX_DEPTH {
            return Err(resolution_error("Too many linked variables"));
        }
        let Some(variable) = self.vars.variables.get(variable_id) else {
            return Err(resolution_error(&format!(
                "Missing variable: {}",
                String::from_utf16_lossy(&variable_id.0)
            )));
        };
        let value = match ctx.overrides {
            Some((id, value)) if id == variable_id => Some(value.clone()),
            _ => {
                let mode = (ctx.mode_for)(self, &variable.collection_id);
                self.variable_value_in_mode(variable_id, &mode)
            }
        };
        let Some(value) = value else {
            return Err(resolution_error(&format!(
                "Missing value: {}",
                String::from_utf16_lossy(&variable.name.0)
            )));
        };
        self.evaluate_definition(variable_id, &value, ctx, visiting)
    }

    /// `evaluateDefinition(...)` (resolution.ts:157).
    fn evaluate_definition(
        &self,
        variable_id: &JsString,
        value: &VarValue,
        ctx: &mut Strict<'_>,
        visiting: &mut Vec<JsString>,
    ) -> Result<Literal, String> {
        let Some(variable) = self.vars.variables.get(variable_id) else {
            return Err(resolution_error("Missing variable"));
        };
        let name = String::from_utf16_lossy(&variable.name.0);
        let type_ = variable.type_;
        visiting.push(variable_id.clone());
        let result = self.resolve_value(value, ctx, visiting);
        visiting.pop();
        let result = result?;
        let fits = result
            .as_ref()
            .is_some_and(|r| has_result_type(&VarValue::from_literal(r.clone()), type_));
        let Some(result) = result.filter(|_| fits) else {
            return Err(resolution_error(&format!("Wrong result type: {name}")));
        };
        if let Literal::Num(n) = result
            && !n.is_finite()
        {
            return Err(resolution_error(&format!("Non-finite value: {name}")));
        }
        ctx.memo.insert(variable_id.clone(), result.clone());
        Ok(result)
    }

    /// `resolveVariableValue(value, resolve)` (value.ts:61) with the strict resolver.
    fn resolve_value(
        &self,
        value: &VarValue,
        ctx: &mut Strict<'_>,
        visiting: &mut Vec<JsString>,
    ) -> Result<Option<Literal>, String> {
        match value {
            VarValue::Undefined | VarValue::Unsupported { .. } => Ok(None),
            VarValue::Alias(id) => self.resolve_strict(id, ctx, visiting).map(Some),
            VarValue::Formula { type_, node } => {
                let mut resolve = |id: &JsString| self.resolve_strict(id, ctx, visiting).map(Some);
                let result = evaluate(node, &mut resolve)?;
                if value_type(&result)? != *type_ {
                    return Err(formula_error("Wrong formula result type"));
                }
                Ok(Some(result))
            }
            VarValue::Compose { color, opacity } => {
                let color = match color {
                    Operand::Value(c) => Literal::Color(c.clone()),
                    Operand::Alias(id) => self.resolve_strict(id, ctx, visiting)?,
                };
                let opacity = match opacity {
                    Operand::Value(n) => Literal::Num(*n),
                    Operand::Alias(id) => self.resolve_strict(id, ctx, visiting)?,
                };
                let (Literal::Color(c), Literal::Num(o)) = (color, opacity) else {
                    return Ok(None);
                };
                if ![c.r, c.g, c.b, c.a].iter().all(|x| x.is_finite()) || !o.is_finite() {
                    return Ok(None);
                }
                let a = js_min(1.0, js_max(0.0, o / 100.0));
                Ok(Some(Literal::Color(Color { a, ..c })))
            }
            literal => Ok(literal.as_literal()),
        }
    }

    /// `reader.value(variableId)` of `createVariableResolver(graph).forNode(nodeId, fallback)`:
    /// the strict resolution in the node's modes, or nothing when it fails.
    pub(crate) fn node_value(
        &self,
        node_id: &JsString,
        variable_id: &JsString,
        fallback: Fallback,
    ) -> Option<Literal> {
        let mut memo = ReaderMemo::new();
        self.node_value_memo(node_id, variable_id, fallback, &mut memo)
    }

    /// The same read, sharing one reader's memo (`new Map` in `resolver.ts`) across lookups for
    /// one node and mode context: a completed value is returned before the depth check, as TS does.
    pub(crate) fn node_value_memo(
        &self,
        node_id: &JsString,
        variable_id: &JsString,
        fallback: Fallback,
        memo: &mut ReaderMemo,
    ) -> Option<Literal> {
        let node = node_id.clone();
        let mode_for =
            move |g: &Graph, c: &JsString| g.get_node_variable_mode_id(&node, c, fallback);
        let mut ctx = Strict {
            mode_for: &mode_for,
            memo: std::mem::take(memo),
            overrides: None,
        };
        let result = self
            .resolve_strict(variable_id, &mut ctx, &mut Vec::new())
            .ok();
        *memo = std::mem::take(&mut ctx.memo);
        result
    }

    /// `reader.color(variableId)` with a reader's memo.
    pub(crate) fn node_color_memo(
        &self,
        node_id: &JsString,
        variable_id: &JsString,
        fallback: Fallback,
        memo: &mut ReaderMemo,
    ) -> Option<Color> {
        match self.node_value_memo(node_id, variable_id, fallback, memo) {
            Some(Literal::Color(color)) => Some(color),
            _ => None,
        }
    }

    /// `reader.color(variableId)` of `createVariableResolver(graph).forNode(nodeId)`.
    pub(crate) fn node_color(&self, node_id: &JsString, variable_id: &JsString) -> Option<Color> {
        match self.node_value(node_id, variable_id, Fallback::Active) {
            Some(Literal::Color(color)) => Some(color),
            _ => None,
        }
    }

    /// `reader.number(variableId)` of `createVariableResolver(graph).forNode(nodeId, fallback)`.
    pub(crate) fn node_number(
        &self,
        node_id: &JsString,
        variable_id: &JsString,
        fallback: Fallback,
    ) -> Option<f64> {
        match self.node_value(node_id, variable_id, fallback) {
            Some(Literal::Num(n)) => Some(n),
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
