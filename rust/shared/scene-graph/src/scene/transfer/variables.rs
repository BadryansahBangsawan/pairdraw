//! `transfer/variables.ts`, `transfer/identity.ts`, and `variables/value.ts`
//! (`mapVariableValueReferences`).

use std::collections::HashSet;

use indexmap::IndexMap;

use super::super::GraphResult;
use super::super::variables::formula::tree::{FormulaFold, FormulaNode, Literal, fold_formula};
use super::super::variables::model::{Collection, Mode, Operand, VarValue, Variable};
use super::require_transfer_reference;
use crate::types::{JsString, Record};

/// `VariableTransferReferences` (`transfer/variables.ts:5`).
#[derive(Clone, Debug, Default)]
pub struct VariableTransferReferences {
    pub variables: IndexMap<JsString, JsString>,
    pub collections: IndexMap<JsString, JsString>,
    pub modes: IndexMap<JsString, JsString>,
}

/// `variableIdentityReferences(variables, collections)` (`transfer/identity.ts:3`).
pub fn variable_identity_references(
    variables: &[Variable],
    collections: &[Collection],
) -> VariableTransferReferences {
    let mut vars = IndexMap::new();
    for variable in variables {
        vars.insert(variable.id.clone(), variable.id.clone());
    }
    let mut cols = IndexMap::new();
    let mut modes = IndexMap::new();
    for collection in collections {
        cols.insert(collection.id.clone(), collection.id.clone());
        for mode in &collection.modes {
            modes.insert(mode.mode_id.clone(), mode.mode_id.clone());
        }
    }
    VariableTransferReferences {
        variables: vars,
        collections: cols,
        modes,
    }
}

fn map_formula_references<F>(node: &FormulaNode, map: &mut F) -> GraphResult<FormulaNode>
where
    F: FnMut(&JsString) -> GraphResult<JsString>,
{
    struct Mapper<'a, F>(&'a mut F);
    impl<F> FormulaFold<FormulaNode> for Mapper<'_, F>
    where
        F: FnMut(&JsString) -> GraphResult<JsString>,
    {
        fn literal(&mut self, value: &Literal) -> Result<FormulaNode, String> {
            Ok(FormulaNode::Lit(value.clone()))
        }
        fn reference(&mut self, id: &JsString) -> Result<FormulaNode, String> {
            Ok(FormulaNode::Alias((self.0)(id)?))
        }
        fn operation(
            &mut self,
            operator: &JsString,
            operands: Vec<FormulaNode>,
        ) -> Result<FormulaNode, String> {
            Ok(FormulaNode::Op {
                operator: operator.clone(),
                operands,
            })
        }
    }
    let mut mapper = Mapper(map);
    fold_formula(node, &mut mapper, 0)
}

/// `mapVariableValueReferences(value, map, mapMode)` (`variables/value.ts:35`).
pub fn map_variable_value_references<FV, FM>(
    value: &VarValue,
    map_var: &mut FV,
    map_mode: &mut FM,
) -> GraphResult<VarValue>
where
    FV: FnMut(&JsString) -> GraphResult<JsString>,
    FM: FnMut(&JsString) -> JsString,
{
    match value {
        VarValue::Unsupported {
            function,
            value: payload,
            references,
            modes,
        } => {
            let mut next_refs = Vec::with_capacity(references.len());
            for reference in references {
                next_refs.push(match reference {
                    None => None,
                    Some(id) => Some(map_var(id)?),
                });
            }
            let next_modes = modes.iter().map(map_mode).collect();
            Ok(VarValue::Unsupported {
                function: function.clone(),
                value: payload.clone(),
                references: next_refs,
                modes: next_modes,
            })
        }
        VarValue::Alias(id) => Ok(VarValue::Alias(map_var(id)?)),
        VarValue::Formula { type_, node } => Ok(VarValue::Formula {
            type_: *type_,
            node: map_formula_references(node, map_var)?,
        }),
        VarValue::Compose { color, opacity } => {
            let next_color = match color {
                Operand::Alias(id) => Operand::Alias(map_var(id)?),
                Operand::Value(c) => Operand::Value(c.clone()),
            };
            let next_opacity = match opacity {
                Operand::Alias(id) => Operand::Alias(map_var(id)?),
                Operand::Value(n) => Operand::Value(*n),
            };
            Ok(VarValue::Compose {
                color: next_color,
                opacity: next_opacity,
            })
        }
        other => Ok(other.clone()),
    }
}

fn assert_unique_mappings(ids: &IndexMap<JsString, JsString>, kind: &str) -> GraphResult<()> {
    let unique: HashSet<&JsString> = ids.values().collect();
    if unique.len() != ids.len() {
        return Err(format!("Error: Colliding {kind} transfer mappings"));
    }
    Ok(())
}

fn assert_resource_ownership(
    variables: &[Variable],
    collections: &[Collection],
) -> GraphResult<()> {
    let mut sets: IndexMap<&JsString, &Collection> = IndexMap::new();
    for collection in collections {
        sets.insert(&collection.id, collection);
    }
    let mut tokens: IndexMap<&JsString, &Variable> = IndexMap::new();
    for variable in variables {
        tokens.insert(&variable.id, variable);
    }
    if sets.len() != collections.len() || tokens.len() != variables.len() {
        return Err("Error: Duplicate source variable resource".into());
    }
    for collection in collections {
        let modes: HashSet<&JsString> = collection.modes.iter().map(|m| &m.mode_id).collect();
        if !modes.contains(&collection.default_mode_id) || modes.len() != collection.modes.len() {
            return Err(format!(
                "Error: Invalid modes for collection {}",
                collection.id.spelled()
            ));
        }
        for id in &collection.variable_ids {
            if tokens.get(id).map(|v| &v.collection_id) != Some(&collection.id) {
                return Err(format!(
                    "Error: Invalid variable membership {} in {}",
                    id.spelled(),
                    collection.id.spelled()
                ));
            }
        }
    }
    for variable in variables {
        let Some(collection) = sets.get(&variable.collection_id) else {
            return Err(format!(
                "Error: Missing collection membership for {}",
                variable.id.spelled()
            ));
        };
        if !variable.is_deleted() && !collection.variable_ids.contains(&variable.id) {
            return Err(format!(
                "Error: Missing collection membership for {}",
                variable.id.spelled()
            ));
        }
        let modes: HashSet<&JsString> = collection.modes.iter().map(|m| &m.mode_id).collect();
        for (mode, _) in &variable.values_by_mode.0 {
            if !modes.contains(mode) {
                return Err(format!(
                    "Error: Unknown mode {} for {}",
                    mode.spelled(),
                    variable.id.spelled()
                ));
            }
        }
    }
    Ok(())
}

/// `prepareVariableTransfer(variables, collections, references)` (`transfer/variables.ts:46`).
pub fn prepare_variable_transfer(
    variables: &[Variable],
    collections: &[Collection],
    references: &VariableTransferReferences,
) -> GraphResult<(Vec<Variable>, Vec<Collection>)> {
    assert_resource_ownership(variables, collections)?;
    assert_unique_mappings(&references.variables, "variable")?;
    assert_unique_mappings(&references.collections, "collection")?;
    assert_unique_mappings(&references.modes, "mode")?;

    let mut out_collections = Vec::with_capacity(collections.len());
    for collection in collections {
        let id = require_transfer_reference(&references.collections, &collection.id, "collection")?;
        let default_mode_id =
            require_transfer_reference(&references.modes, &collection.default_mode_id, "mode")?;
        let mut modes = Vec::with_capacity(collection.modes.len());
        for mode in &collection.modes {
            modes.push(Mode {
                mode_id: require_transfer_reference(&references.modes, &mode.mode_id, "mode")?,
                name: mode.name.clone(),
                condition: mode.condition.clone(),
                sort_position: mode.sort_position.clone(),
            });
        }
        let mut variable_ids = Vec::with_capacity(collection.variable_ids.len());
        for var_id in &collection.variable_ids {
            variable_ids.push(require_transfer_reference(
                &references.variables,
                var_id,
                "variable",
            )?);
        }
        out_collections.push(Collection {
            id,
            name: collection.name.clone(),
            modes,
            default_mode_id,
            variable_ids,
            deleted: collection.deleted.clone(),
            rest: collection.rest.clone(),
        });
    }

    let mut out_variables = Vec::with_capacity(variables.len());
    for variable in variables {
        let id = require_transfer_reference(&references.variables, &variable.id, "variable")?;
        let collection_id = require_transfer_reference(
            &references.collections,
            &variable.collection_id,
            "collection",
        )?;
        let mut values_by_mode: Record<VarValue> = Record::default();
        for (mode, input) in &variable.values_by_mode.0 {
            let mapped_mode = require_transfer_reference(&references.modes, mode, "mode")?;
            let mapped_value = map_variable_value_references(
                input,
                &mut |alias_id| {
                    require_transfer_reference(&references.variables, alias_id, "variable alias")
                },
                &mut |mode_id| {
                    references
                        .modes
                        .get(mode_id)
                        .cloned()
                        .unwrap_or_else(|| mode_id.clone())
                },
            )?;
            values_by_mode.insert(mapped_mode, mapped_value);
        }
        out_variables.push(Variable {
            id,
            name: variable.name.clone(),
            type_: variable.type_,
            collection_id,
            values_by_mode,
            description: variable.description.clone(),
            hidden_from_publishing: variable.hidden_from_publishing,
            deleted: variable.deleted.clone(),
            rest: variable.rest.clone(),
        });
    }

    Ok((out_variables, out_collections))
}
