//! `figma.variables` (`figma-api/variables/index.ts`, `variable.ts`, `values.ts`): the calls the
//! tool layer makes on the document's variables and collections, as Rust calls on the graph.
//! The E8 driver lists no `variables` member, so these are reached from the tools (slice E10).

use scene_graph::scene::Graph;
use scene_graph::scene::variables::{VarType, VarValue};
use scene_graph::types::{Color, JsString};

use super::{error, type_error};
use crate::e7::Scope;
use crate::{Editor, R};

/// `FIGMA_DEFAULT_VALUES`: what `createVariable` starts every mode with.
fn default_value(type_: VarType) -> VarValue {
    match type_ {
        VarType::Float => VarValue::Num(0.0),
        VarType::String => VarValue::Str(JsString::from("String value")),
        VarType::Boolean => VarValue::Bool(false),
        VarType::Color => VarValue::Color(Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        }),
    }
}

/// `assertVariableName(graph, method, name, collectionId, self)`.
fn assert_variable_name(g: &Graph, method: &str, name: &JsString, collection: &JsString) -> R<()> {
    if name.0.is_empty() {
        return Err(error(format!("in {method}: name cannot be empty")));
    }
    // `/[.{}]/`
    if name.0.iter().any(|u| matches!(*u, 0x2e | 0x7b | 0x7d)) {
        return Err(error(format!("in {method}: invalid variable name")));
    }
    let taken = g.vars().collections().get(collection).is_some_and(|c| {
        c.variable_ids.iter().any(|id| {
            g.vars()
                .variables()
                .get(id)
                .is_some_and(|variable| variable.name == *name)
        })
    });
    if taken {
        return Err(error(format!("in {method}: duplicate variable name")));
    }
    Ok(())
}

/// `updateTokenExpression(variable, modeId, value)` on the variable's `expressions` member.
fn update_token_expression(
    rest: &mut Vec<(JsString, js_value::JsValue)>,
    mode: &JsString,
    value: &VarValue,
) {
    use js_value::{JsObject, JsValue};
    let current = match rest.iter().find(|(k, _)| k == "expressions") {
        Some((_, JsValue::Object(object))) => Some(object.clone()),
        _ => None,
    };
    let expression = current
        .as_ref()
        .and_then(|object| object.get(&mode.0))
        .and_then(|found| match found {
            JsValue::Object(source) => {
                let mut next = JsObject::new();
                next.insert(
                    "css",
                    source.get("css").cloned().unwrap_or(JsValue::Undefined),
                );
                if let VarValue::Num(n) = value {
                    next.insert("resolved", JsValue::Number(*n));
                }
                Some(JsValue::Object(next))
            }
            _ => None,
        });
    let mut expressions = current.unwrap_or_else(JsObject::new);
    expressions.remove(&mode.0);
    if let Some(expression) = expression {
        expressions.insert(&mode.0, expression);
    }
    if expressions.is_empty() {
        rest.retain(|(k, _)| k != "expressions");
    } else {
        let value = JsValue::Object(expressions);
        match rest.iter_mut().find(|(k, _)| k == "expressions") {
            Some(slot) => slot.1 = value,
            None => rest.push((JsString::from("expressions"), value)),
        }
    }
}

impl Editor {
    /// `figma.variables.createVariableCollection(name)`.
    pub(crate) fn fv_create_collection(&mut self, g: &mut Graph, name: &JsString) -> R<JsString> {
        g.create_collection(name.clone())
    }

    /// `figma.variables.createVariable(name, collection, type)`.
    pub(crate) fn fv_create_variable(
        &mut self,
        g: &mut Graph,
        name: &JsString,
        collection: &JsString,
        type_: VarType,
    ) -> R<JsString> {
        if !g.vars().collections().contains_key(collection) {
            return Err(error(
                "in createVariable: Could not find variable collection",
            ));
        }
        assert_variable_name(g, "createVariable", name, collection)?;
        g.create_variable(
            name.clone(),
            type_,
            collection.clone(),
            Some(default_value(type_)),
        )
    }

    /// `variable.setValueForMode(modeId, value)` for a literal value (`storedVariableValue`,
    /// `writeVariableValue`).
    pub(crate) fn fv_set_value_for_mode(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        mode: &JsString,
        value: VarValue,
    ) -> R<()> {
        let Some(variable) = g.vars().variables().get(id) else {
            return Err(error(format!("Variable {} has been removed", id.spelled())));
        };
        if variable.values_by_mode.get(&mode.spelled()).is_none() {
            return Err(error(format!(
                "in setValueForMode: mode with id {} not defined for variable",
                mode.spelled()
            )));
        }
        if matches!(value, VarValue::Num(n) if !n.is_finite()) {
            return Err(type_error(
                "in setValueForMode: Property \"newValue\" failed validation",
            ));
        }
        let fits = matches!(
            (variable.type_, &value),
            (VarType::Color, VarValue::Color(_))
                | (VarType::Float, VarValue::Num(_))
                | (VarType::String, VarValue::Str(_))
                | (VarType::Boolean, VarValue::Bool(_))
        );
        if !fits {
            return Err(type_error(format!(
                "in setValueForMode: Mismatched variable resolved type for mode {}",
                mode.spelled()
            )));
        }
        g.update_variable(id, |stored| {
            stored.values_by_mode.insert(mode.clone(), value.clone());
            update_token_expression(&mut stored.rest, mode, &value);
            Ok(())
        })?;
        self.reconcile_variable_layouts(g, &Scope::Variables(vec![id.clone()]))?;
        Ok(())
    }

    /// `figma.variables.getVariableById(id)?.remove()`.
    pub(crate) fn fv_remove_variable(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        g.remove_variable(id)
    }

    /// `figma.variables.getVariableCollectionById(id)?.remove()`.
    pub(crate) fn fv_remove_collection(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        g.remove_collection(id)
    }

    /// `figma.variables.getLocalVariables(type)`: the live variables of a type, or all.
    pub(crate) fn fv_local_variables(g: &Graph, type_: Option<VarType>) -> Vec<JsString> {
        g.live_variables()
            .into_iter()
            .filter(|id| {
                type_.is_none_or(|wanted| {
                    g.vars()
                        .variables()
                        .get(id)
                        .is_some_and(|variable| variable.type_ == wanted)
                })
            })
            .collect()
    }
}

/// `field` helper for the tools: a stored colour from `r`, `g`, `b`, `a` (alpha 1 when absent).
pub(crate) fn color_value(r: f64, g: f64, b: f64, a: Option<f64>) -> VarValue {
    VarValue::Color(Color {
        r,
        g,
        b,
        a: a.unwrap_or(1.0),
    })
}
