//! The S3 variable operations of the scene-graph parity drivers (`variableOps` of
//! `rust/parity/scene-graph/variables.ts`), on the graph's variable tables in
//! `rust/shared/scene-graph`. `sg-variables-graph-rs` runs them alone and `sg-instances-graph-rs`
//! chains them after the instance operations.

use js_json::Json;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::token_sources::{
    read_token_sources, rekey_token_sources, token_sources_plugin_data, token_sources_schema,
};
use scene_graph::scene::variables::formula::check::infer_type;
use scene_graph::scene::variables::formula::evaluate::evaluate;
use scene_graph::scene::variables::formula::print::DisplayName;
use scene_graph::scene::variables::formula::schema::is_variable_formula;
use scene_graph::scene::variables::formula::tokens::tokens;
use scene_graph::scene::variables::model::{
    enc_collection, enc_literal, enc_modes, enc_value, enc_variable, read_collection,
    read_formula_node, read_value, read_variable,
};
use scene_graph::scene::variables::{
    Collection, Fallback, PaintList, VarType, VarValue, Variable, has_bound_paints,
    modes_default_first, modes_in_listed_order, paint_binding_target,
};
use scene_graph::types::value::{dec_unknown, enc_unknown};
use scene_graph::types::{Field, JsString, NodeField, NodePatch, Slot, Val};
use sg_script::encode::{UNDEFINED, enc_ids, enc_js, enc_num, enc_patch, enc_str};
use sg_script::read::{field, invalid, optional_num, optional_text, text, text_list};
use sg_script::{Op, Script};

type R<T> = Result<T, String>;

/// An `update` callback of `updateVariable` or `updateVariableCollection`.
type Mutator<T> = Box<dyn FnOnce(&mut T) -> R<()>>;

fn units(text: &JsString) -> String {
    String::from_utf16_lossy(&text.0)
}

/// `decode(op[key])` as the typed readers take it; `None` for a missing key.
fn decoded(op: Op<'_>, key: &str) -> Option<Val> {
    field(op, key).map(|json| Val::revive(json.clone()))
}

fn string_field<'a>(op: Op<'a>, key: &str) -> Option<&'a [u16]> {
    match field(op, key) {
        Some(Json::Str(s)) => Some(s),
        _ => None,
    }
}

/// `variableType(op)`.
fn variable_type(op: Op<'_>) -> R<VarType> {
    string_field(op, "type")
        .and_then(VarType::parse)
        .ok_or_else(|| invalid("\"type\" must be a VariableType"))
}

/// `fallback(op)`.
fn fallback(op: Op<'_>) -> R<Fallback> {
    match field(op, "fallback") {
        None => Ok(Fallback::Active),
        Some(_) => match string_field(op, "fallback")
            .map(String::from_utf16_lossy)
            .as_deref()
        {
            Some("active") => Ok(Fallback::Active),
            Some("default") => Ok(Fallback::Default),
            _ => Err(invalid("\"fallback\" must be \"active\" or \"default\"")),
        },
    }
}

/// `paintList(op)`.
fn paint_list(op: Op<'_>) -> R<PaintList> {
    match string_field(op, "list")
        .map(String::from_utf16_lossy)
        .as_deref()
    {
        Some("fills") => Ok(PaintList::Fills),
        Some("strokes") => Ok(PaintList::Strokes),
        _ => Err(invalid("\"list\" must be \"fills\" or \"strokes\"")),
    }
}

fn value_arg(op: Op<'_>, key: &str) -> R<VarValue> {
    read_value(decoded(op, key).unwrap_or(Val::Undefined), "(value)")
}

/// `encodeValue(text)`: a string, with a lone surrogate written as `{"$utf16":[...]}`.
fn value_units(units: &[u16]) -> String {
    let mut out = Vec::new();
    scene_graph::types::value::enc_units(units, &mut out);
    text_of(out)
}

fn to_unknown(value: Val) -> JsValue {
    dec_unknown(value, &scene_graph::types::value::Path::Root, "unknown")
        .unwrap_or(JsValue::Undefined)
}

/// `encode(values)` of plain values.
fn enc_values(values: &[JsValue]) -> String {
    let mut out = Vec::new();
    enc_unknown(&JsValue::Array(values.to_vec()), &mut out);
    text_of(out)
}

/// A script's `sources`: the links `tokenSourcesSchema` reads from it.
fn token_sources_arg(op: Op<'_>) -> R<Vec<JsValue>> {
    let value = to_unknown(decoded(op, "sources").unwrap_or(Val::Undefined));
    match token_sources_schema(&value) {
        Some(JsValue::Array(items)) => Ok(items),
        _ => Err(invalid("\"sources\" must be an array")),
    }
}

fn text_of(buffer: Vec<u16>) -> String {
    String::from_utf16_lossy(&buffer)
}

fn value_text(value: Option<&VarValue>) -> String {
    let mut out = Vec::new();
    enc_value(value.unwrap_or(&VarValue::Undefined), &mut out);
    text_of(out)
}

/// `encode(value)` of one resolved value: plain JSON with the key order the evaluator makes
/// (`{r, g, b, a}`), unlike `encodeVariableValue`'s sorted keys.
fn batch_value_text(value: &VarValue) -> String {
    match value {
        VarValue::Num(n) => enc_num(*n),
        VarValue::Str(s) => enc_js(s),
        VarValue::Bool(b) => bool_text(*b),
        VarValue::Color(c) => format!(
            "{{\"r\":{},\"g\":{},\"b\":{},\"a\":{}}}",
            enc_num(c.r),
            enc_num(c.g),
            enc_num(c.b),
            enc_num(c.a)
        ),
        other => value_text(Some(other)),
    }
}

fn opt_id(id: Option<&JsString>) -> String {
    id.map_or_else(|| UNDEFINED.to_owned(), enc_js)
}

fn bool_text(b: bool) -> String {
    if b { "true" } else { "false" }.to_owned()
}

fn node_of(g: &Graph, op: Op<'_>) -> R<JsString> {
    let id = text(op, "id")?;
    if g.node(&id).is_none() {
        return Err(invalid("no such node"));
    }
    Ok(id)
}

fn collection_of<'a>(g: &'a Graph, op: Op<'_>) -> R<&'a Collection> {
    let id = text(op, "collectionId")?;
    g.vars()
        .collections()
        .get(&id)
        .ok_or_else(|| invalid("no such collection"))
}

/// `variableMutator(op)`.
fn variable_mutator(op: Op<'_>) -> R<Mutator<Variable>> {
    let given = text(op, "mutator")?;
    let name = units(&given);
    Ok(match name.as_str() {
        "rename" => {
            let value = text(op, "name")?;
            Box::new(move |v: &mut Variable| {
                v.name = value;
                Ok(())
            })
        }
        "setValue" => {
            let mode = text(op, "modeId")?;
            let value = value_arg(op, "value")?;
            Box::new(move |v: &mut Variable| {
                v.values_by_mode.insert(mode, value);
                Ok(())
            })
        }
        "markDeleted" => Box::new(|v: &mut Variable| {
            v.deleted = Field::Value(true);
            Ok(())
        }),
        "throws" => Box::new(|_: &mut Variable| Err("Error: update threw".to_owned())),
        _ => return Err(invalid(format!("unknown mutator \"{}\"", given.spelled()))),
    })
}

/// `collectionMutator(op)`.
fn collection_mutator(op: Op<'_>) -> R<Mutator<Collection>> {
    let given = text(op, "mutator")?;
    let name = units(&given);
    Ok(match name.as_str() {
        "rename" => {
            let value = text(op, "name")?;
            Box::new(move |c: &mut Collection| {
                c.name = value;
                Ok(())
            })
        }
        "setDefaultModeId" => {
            let value = text(op, "modeId")?;
            Box::new(move |c: &mut Collection| {
                c.default_mode_id = value;
                Ok(())
            })
        }
        "throws" => Box::new(|_: &mut Collection| Err("Error: update threw".to_owned())),
        _ => return Err(invalid(format!("unknown mutator \"{}\"", given.spelled()))),
    })
}

/// `variablesState(graph)`.
fn variables_state(g: &Graph) -> String {
    let mut variables = Vec::new();
    for (i, variable) in g.vars().variables().values().enumerate() {
        if i > 0 {
            variables.push(u16::from(b','));
        }
        enc_variable(variable, &mut variables);
    }
    let mut collections = Vec::new();
    for (i, collection) in g.vars().collections().values().enumerate() {
        if i > 0 {
            collections.push(u16::from(b','));
        }
        enc_collection(collection, &mut collections);
    }
    let active: Vec<String> = g
        .vars()
        .active_mode()
        .iter()
        .map(|(k, v)| format!("[{},{}]", enc_js(k), enc_js(v)))
        .collect();
    let mut applied = Vec::new();
    for node in g.nodes() {
        let Some(id) = node.id.value() else { continue };
        let fields: Vec<&JsString> = node
            .bound_variables
            .value()
            .map(|b| {
                b.0.iter()
                    .map(|(f, _)| f)
                    .filter(|f| {
                        paint_binding_target(&units(f)).is_some() && g.paint_color_applied(id, f)
                    })
                    .collect()
            })
            .unwrap_or_default();
        if !fields.is_empty() {
            applied.push(format!("[{},{}]", enc_js(id), enc_ids(fields)));
        }
    }
    format!(
        "{{\"variables\":[{}],\"collections\":[{}],\"activeMode\":[{}],\"applied\":[{}]}}",
        text_of(variables),
        text_of(collections),
        active.join(","),
        applied.join(",")
    )
}

/// `variableOps` of `variables.ts`.
pub fn variable_ops(_: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    match apply(g, name, op) {
        Err(error) if error.is_empty() => None,
        result => Some(result),
    }
}

fn undefined() -> R<String> {
    Ok(UNDEFINED.to_owned())
}

/// One S3 operation; an empty error leaves the op to S1.
#[expect(
    clippy::too_many_lines,
    reason = "one case per operation, as in variables.ts"
)]
fn apply(g: &mut Graph, name: &str, op: Op<'_>) -> R<String> {
    match name {
        "addVariable" => {
            let variable = read_variable(decoded(op, "variable").unwrap_or(Val::Undefined))?;
            g.add_variable(variable)?;
            undefined()
        }
        "removeVariable" => {
            g.remove_variable(&text(op, "id")?)?;
            undefined()
        }
        "updateVariable" => {
            let id = text(op, "id")?;
            let update = variable_mutator(op)?;
            g.update_variable(&id, update).map(bool_text)
        }
        "updateVariableCollection" => {
            let id = text(op, "id")?;
            let update = collection_mutator(op)?;
            g.update_variable_collection(&id, update).map(bool_text)
        }
        "addCollection" => {
            let collection = read_collection(decoded(op, "collection").unwrap_or(Val::Undefined))?;
            g.add_collection(collection)?;
            undefined()
        }
        "createVariable" => {
            let value = match field(op, "value") {
                None => None,
                Some(_) => Some(value_arg(op, "value")?),
            };
            let name = text(op, "name")?;
            let type_ = variable_type(op)?;
            let collection = text(op, "collectionId")?;
            g.create_variable(name, type_, collection, value)
                .map(|id| enc_js(&id))
        }
        "createCollection" => g.create_collection(text(op, "name")?).map(|id| enc_js(&id)),
        "createMode" => {
            let collection = text(op, "collectionId")?;
            let name = text(op, "name")?;
            let source = optional_text(op, "sourceModeId")?;
            g.create_mode(&collection, name, source)
                .map(|id| opt_id(id.as_ref()))
        }
        "removeCollection" => {
            g.remove_collection(&text(op, "id")?)?;
            undefined()
        }
        "getActiveModeId" => Ok(enc_js(&g.get_active_mode_id(&text(op, "collectionId")?))),
        "getNodeVariableModeId" => {
            let node = text(op, "nodeId")?;
            let collection = text(op, "collectionId")?;
            Ok(enc_js(&g.get_node_variable_mode_id(
                &node,
                &collection,
                Fallback::Active,
            )))
        }
        "setActiveMode" => {
            let collection = text(op, "collectionId")?;
            g.set_active_mode(collection, text(op, "modeId")?);
            undefined()
        }
        "addMode" => {
            let collection = text(op, "collectionId")?;
            let mode = text(op, "modeId")?;
            let name = text(op, "name")?;
            let source = optional_text(op, "sourceMode")?;
            g.add_mode(&collection, mode, name, source)?;
            undefined()
        }
        "removeMode" => {
            let collection = text(op, "collectionId")?;
            g.remove_mode(&collection, &text(op, "modeId")?)?;
            undefined()
        }
        "renameMode" => {
            let collection = text(op, "collectionId")?;
            let mode = text(op, "modeId")?;
            g.rename_mode(&collection, &mode, text(op, "name")?)?;
            undefined()
        }
        "setDefaultMode" => {
            let collection = text(op, "collectionId")?;
            g.set_default_mode(&collection, &text(op, "modeId")?)?;
            undefined()
        }
        "resolveVariable" => {
            let visited = match field(op, "visited") {
                None => None,
                Some(_) => Some(
                    text_list(op, "visited")?
                        .iter()
                        .map(|s| JsString::from(s.as_str()))
                        .collect::<Vec<_>>(),
                ),
            };
            let variable = text(op, "variableId")?;
            let mode = optional_text(op, "modeId")?;
            let mut unique: Vec<JsString> = Vec::new();
            for id in visited.iter().flatten() {
                if !unique.contains(id) {
                    unique.push(id.clone());
                }
            }
            let visited = visited.map(|_| unique);
            Ok(value_text(
                g.resolve_variable(&variable, mode.as_ref(), visited.as_deref())
                    .as_ref(),
            ))
        }
        "resolveColorVariable" => {
            let value = g.resolve_variable(&text(op, "variableId")?, None, None);
            Ok(value_text(
                value.filter(|v| matches!(v, VarValue::Color(_))).as_ref(),
            ))
        }
        "resolveNumberVariable" => {
            let value = g.resolve_variable(&text(op, "variableId")?, None, None);
            Ok(value_text(
                value.filter(|v| matches!(v, VarValue::Num(_))).as_ref(),
            ))
        }
        "resolveColorVariableForNode"
        | "resolveNumberVariableForNode"
        | "resolveVariableForNode"
        | "resolveStringVariableForNode" => {
            let node = text(op, "nodeId")?;
            let variable = text(op, "variableId")?;
            let fallback = fallback(op)?;
            let value = g.resolve_variable_for_node(&node, &variable, fallback);
            let keep = |v: &VarValue| match name {
                "resolveColorVariableForNode" => matches!(v, VarValue::Color(_)),
                "resolveNumberVariableForNode" => matches!(v, VarValue::Num(_)),
                "resolveStringVariableForNode" => matches!(v, VarValue::Str(_)),
                _ => true,
            };
            Ok(value_text(value.filter(keep).as_ref()))
        }
        "getVariablesForCollection" => Ok(enc_ids(
            &g.get_variables_for_collection(&text(op, "collectionId")?),
        )),
        "getVariablesByType" => Ok(enc_ids(&g.get_variables_by_type(variable_type(op)?))),
        "getLiveVariables" | "liveVariables" => Ok(enc_ids(&g.live_variables())),
        "getLiveCollections" => Ok(enc_ids(&g.live_collections())),
        "bindVariable" => {
            let field_name = units(&text(op, "field")?);
            let node = text(op, "nodeId")?;
            let variable = text(op, "variableId")?;
            g.bind_variable(&node, &field_name, &variable)?;
            undefined()
        }
        "unbindVariable" => {
            let node = text(op, "nodeId")?;
            g.unbind_variable(&node, &units(&text(op, "field")?))?;
            undefined()
        }
        "findInstanceAncestor" => Ok(opt_id(g.find_instance_ancestor(&text(op, "id")?).as_ref())),
        "variableBindingOwner" => {
            let id = node_of(g, op)?;
            Ok(opt_id(g.variable_binding_owner(&id).as_ref()))
        }
        "resolvedVariableModes" => {
            let modes = g.resolved_variable_modes(&text(op, "id")?);
            let items: Vec<String> = modes
                .0
                .iter()
                .map(|(k, v)| format!("{}:{}", enc_js(k), enc_js(v)))
                .collect();
            Ok(format!("{{{}}}", items.join(",")))
        }
        "getNodeExplicitVariableModeId" => {
            let node = text(op, "nodeId")?;
            let collection = text(op, "collectionId")?;
            Ok(g.get_node_explicit_variable_mode_id(&node, &collection)
                .map_or_else(|| "null".to_owned(), |m| enc_js(&m)))
        }
        "collectionsResolving" => {
            let ids: Vec<JsString> = text_list(op, "ids")?
                .iter()
                .map(|s| JsString::from(s.as_str()))
                .collect();
            Ok(enc_ids(&g.collections_resolving(&ids)))
        }
        "variableValueInMode" => {
            let variable = text(op, "variableId")?;
            if !g.vars().variables().contains_key(&variable) {
                return Err(invalid("no such variable"));
            }
            let mode = text(op, "modeId")?;
            Ok(value_text(
                g.variable_value_in_mode(&variable, &mode).as_ref(),
            ))
        }
        "modesInListedOrder" | "modesDefaultFirst" => {
            let collection = collection_of(g, op)?;
            let modes = if name == "modesInListedOrder" {
                modes_in_listed_order(&collection.modes)
            } else {
                modes_default_first(collection)
            };
            let mut out = Vec::new();
            enc_modes(&modes, &mut out);
            Ok(text_of(out))
        }
        "deletedVariablesOf" => Ok(enc_ids(&g.deleted_variables_of(&text(op, "collectionId")?))),
        "hasBoundPaints" => {
            let id = node_of(g, op)?;
            Ok(bool_text(g.node(&id).is_some_and(has_bound_paints)))
        }
        "paintColorApplied" => {
            let id = node_of(g, op)?;
            Ok(bool_text(g.paint_color_applied(&id, &text(op, "field")?)))
        }
        "copiesComponentPaints" => {
            let id = node_of(g, op)?;
            let list = paint_list(op)?;
            Ok(bool_text(g.copies_component_paints(&id, list)))
        }
        "refreshBoundPaints" => {
            let id = node_of(g, op)?;
            g.refresh_bound_paints(&id)?;
            undefined()
        }
        "applyBoundPaintColor" => {
            let id = node_of(g, op)?;
            g.apply_bound_paint_color(&id, &text(op, "field")?)?;
            undefined()
        }
        "applyBoundPaintColorsIn" => {
            g.apply_bound_paint_colors_in(&text(op, "id")?)?;
            undefined()
        }
        "refreshBoundPaintsIn" => {
            g.refresh_bound_paints_in(&text(op, "id")?)?;
            undefined()
        }
        "shownPaintBindings" => {
            let id = node_of(g, op)?;
            Ok(enc_patch(&g.shown_paint_bindings(&id)))
        }
        "batchResolve" => {
            let Some(Val::Arr(reads)) = decoded(op, "reads") else {
                return Err(invalid("\"reads\" must be an array"));
            };
            let mut resolver = g.create_batch_variable_resolver();
            let mut parts: Vec<String> = Vec::with_capacity(reads.len());
            for read in reads {
                let Val::Arr(pair) = read else {
                    return Err(invalid("a read must be [nodeId, variableId]"));
                };
                let [node, variable] = <[Val; 2]>::try_from(pair)
                    .map_err(|_| invalid("a read must be [nodeId, variableId]"))?;
                let (Val::Str(node), Val::Str(variable)) = (node, variable) else {
                    return Err(invalid("a read must name a node and a variable"));
                };
                parts.push(
                    resolver
                        .resolve(&JsString(node), &JsString(variable))
                        .map_or_else(|| UNDEFINED.to_owned(), |value| batch_value_text(&value)),
                );
            }
            Ok(format!("[{}]", parts.join(",")))
        }
        "subtreeNodes" => {
            let ids: Vec<JsString> = text_list(op, "ids")?
                .iter()
                .map(|s| JsString::from(s.as_str()))
                .collect();
            Ok(enc_ids(&g.subtree_nodes(&ids)))
        }
        "formulaTokens" => {
            let source = text(op, "source")?;
            let items: Vec<String> = tokens(&source.0)
                .iter()
                .map(|t| {
                    format!(
                        "{{\"from\":{},\"kind\":\"{}\",\"text\":{},\"to\":{}}}",
                        t.from,
                        t.kind.as_str(),
                        value_units(&t.text),
                        t.to
                    )
                })
                .collect();
            Ok(format!("[{}]", items.join(",")))
        }
        "parseVariableFormula" => {
            let variable = text(op, "variableId")?;
            let mode = text(op, "modeId")?;
            let source = text(op, "source")?;
            let (value, resolved) = g.parse_variable_formula(&variable, &mode, &source.0)?;
            let mut resolved_text = Vec::new();
            enc_literal(&resolved, &mut resolved_text);
            let mut value_text = Vec::new();
            enc_value(&value, &mut value_text);
            Ok(format!(
                "{{\"resolved\":{},\"value\":{}}}",
                text_of(resolved_text),
                text_of(value_text)
            ))
        }
        "formatVariableFormula" => {
            let value = value_arg(op, "value")?;
            let width = optional_num(op, "width")?;
            let names = |id: &JsString| {
                g.vars()
                    .variables()
                    .get(id)
                    .map_or_else(|| id.0.clone(), |v| v.name.0.clone())
            };
            let display: Option<DisplayName<'_>> =
                if matches!(field(op, "display"), Some(Json::Bool(true))) {
                    Some(&names)
                } else {
                    None
                };
            let printed = g.format_variable_formula(&value, width, display)?;
            Ok(value_units(&printed))
        }
        "variableFormulaReference" => {
            Ok(value_units(&g.variable_formula_reference(&text(op, "id")?)))
        }
        "inferFormulaType" => {
            let node = read_formula_node(decoded(op, "node").unwrap_or(Val::Undefined), "(node)")?;
            let types = |id: &JsString| g.vars().variables().get(id).map(|v| v.type_);
            let none = |_: &JsString| None;
            let reference: &dyn Fn(&JsString) -> Option<VarType> =
                if matches!(field(op, "typed"), Some(Json::Bool(true))) {
                    &types
                } else {
                    &none
                };
            Ok(infer_type(&node, reference)?
                .map_or_else(|| UNDEFINED.to_owned(), |t| enc_str(t.as_str())))
        }
        "evaluateVariableFormula" => {
            let node = read_formula_node(decoded(op, "node").unwrap_or(Val::Undefined), "(node)")?;
            let mut resolve = |id: &JsString| {
                Ok(g.resolve_variable(id, None, None)
                    .and_then(|v| v.as_literal()))
            };
            let result = evaluate(&node, &mut resolve)?;
            let mut out = Vec::new();
            enc_literal(&result, &mut out);
            Ok(text_of(out))
        }
        "isVariableFormula" => Ok(bool_text(is_variable_formula(
            &decoded(op, "value").unwrap_or(Val::Undefined),
        ))),
        "readTokenSources" => Ok(enc_values(&read_token_sources(g))),
        "rekeyTokenSources" => {
            let sources = token_sources_arg(op)?;
            Ok(enc_values(&rekey_token_sources(g, &sources)))
        }
        "setTokenSources" => {
            let paths = match decoded(op, "paths") {
                Some(value @ Val::Arr(_)) => match to_unknown(value) {
                    JsValue::Array(items) => items,
                    _ => Vec::new(),
                },
                _ => Vec::new(),
            };
            let sources: Vec<JsValue> = token_sources_arg(op)?
                .into_iter()
                .enumerate()
                .map(|(index, source)| match (paths.get(index), source) {
                    (None | Some(JsValue::Undefined | JsValue::Null), source) => source,
                    (Some(path), JsValue::Object(mut fields)) => {
                        fields.insert("path", path.clone());
                        JsValue::Object(fields)
                    }
                    (_, source) => source,
                })
                .collect();
            let entries = token_sources_plugin_data(g, &sources)?;
            let root = g.root_id().clone();
            g.update_node(
                &root,
                NodePatch(vec![NodeField::Plugindata(Slot::Value(entries))]),
            )?;
            Ok(UNDEFINED.to_owned())
        }
        "variablesState" => Ok(variables_state(g)),
        _ => Err(String::new()),
    }
}
