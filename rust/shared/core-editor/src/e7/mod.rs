//! Slice E7 of the Core engine (`MAP.md` row 2.1): the editor's variable actions
//! (`editor/variables.ts`) and design memory action (`editor/design-memory.ts`), and the parity
//! driver's operations for them (`rust/parity/core-engine/e7.ts`).
//!
//! The slice keeps no state of its own, so `Editor` has no field for it; its undo steps are the
//! [`Act`]s below.

pub(crate) mod bindings;
mod design;
pub mod fixes;
mod icon_render;
pub mod icons;

pub use icon_render::{IconData, IconPath, parse_icons};
pub(crate) use icon_render::{decode_network as decode_icon_network, place_icon};

pub mod lint;
mod memory;
mod styles;
mod variables;

use indexmap::IndexMap;
use js_json::Json;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::variables::model::{read_collection, read_value, read_variable};
use scene_graph::types::value::{Path, dec_unknown, enc_unknown};
use scene_graph::types::{Color, JsString, Val};
use sg_script::encode::{UNDEFINED, enc_ids, enc_js};
use sg_script::read::{field, invalid, node_fields, num, optional_text, text};
use sg_script::{Op, Script};

use crate::driver::with_editor;
use crate::{Editor, R};

pub use bindings::Scope;
pub(crate) use design::{
    EditEntry, Findings, GuardEdit, GuardOptions, MEMORY_CHANGE_REFUSED, Rules, check_design_edit,
    design_rules, refusal_message, warnings_message,
};
pub use design::{describe_design_memory, design_memory_check};
pub use lint::{LINT_RULES, LintOptions, lint};
pub use variables::TokenFields;

/// What an undo step of this slice does.
#[derive(Clone, Debug)]
pub enum Act {
    Variable(variables::Act),
    Memory(memory::Act),
    Icon(icons::Act),
    /// A style node's creation: redo (`true`) or undo (`false`) (styles.ts:33).
    Style(std::rc::Rc<styles::StyleNode>, bool),
    /// A variable binding: redo (`true`) or undo (`false`) (variable-bindings.ts:84).
    Binding(std::rc::Rc<fixes::Binding>, bool),
    /// A layer type change: the fields it writes (layer-type.ts:67).
    LayerType(JsString, scene_graph::types::NodePatch),
}

/// Slice E7's editor state.
#[derive(Debug, Default)]
pub struct State {
    /// How many times the counted `crypto.randomUUID` ran (the driver's `withCountedUuids`).
    pub uuids: u64,
    /// `editorCreate`'s `icons`: the icon data the driver's scripts draw by name.
    pub icons: IndexMap<JsString, IconData>,
    /// The icon frames `loadBoundIcons` redraws: `(frame id, icon name)`, queued until the
    /// driver's microtask drain as TS's awaited provider is.
    pub pending_icon_redraws: Vec<(JsString, String)>,
}

impl Editor {
    pub(crate) fn run_e7_act(&mut self, g: &mut Graph, act: &Act) -> R<()> {
        match act {
            Act::Variable(a) => self.run_variable_act(g, a),
            Act::Memory(a) => self.run_memory_act(g, a),
            Act::Icon(a) => self.run_icon_act(g, a),
            Act::Style(step, redo) => self.run_style_act(g, step, *redo),
            Act::Binding(step, redo) => self.run_binding_act(g, step, *redo),
            Act::LayerType(id, changes) => self.run_layer_type_act(g, id, changes),
        }
    }
}

/// `decode(op[key])` for a field that may be missing.
fn decoded(op: Op<'_>, key: &str) -> Val {
    field(op, key).map_or(Val::Undefined, |json| Val::revive(json.clone()))
}

/// `textList(op, key)`, keeping every UTF-16 unit of each id.
fn id_list(op: Op<'_>, key: &str) -> R<Vec<JsString>> {
    let bad = || invalid(format!("\"{key}\" must be a list of strings"));
    match field(op, key) {
        None | Some(Json::Null) => Ok(Vec::new()),
        Some(Json::Arr(items)) => items
            .iter()
            .map(|item| match item {
                Json::Str(units) => Ok(JsString(units.clone())),
                _ => Err(bad()),
            })
            .collect(),
        Some(_) => Err(bad()),
    }
}

fn unknown_of(value: Val) -> JsValue {
    dec_unknown(value, &Path::Root, "unknown").unwrap_or(JsValue::Undefined)
}

/// `tokenPatch(op)`: the six token fields, each of the type it holds.
fn token_patch(op: Op<'_>) -> R<TokenFields> {
    let bad = |what: String| invalid(format!("\"patch\" {what}"));
    let Val::Obj(entries) = decoded(op, "patch") else {
        return Err(bad("must be an object".to_owned()));
    };
    let mut patch = TokenFields {
        fields: Vec::new(),
        description: None,
        hidden: None,
    };
    for (key, value) in entries {
        let key_text = String::from_utf16_lossy(&key);
        let known: Option<&'static str> = ["unit", "expressions", "scopes", "codeSyntax"]
            .into_iter()
            .find(|k| *k == key_text);
        match key_text.as_str() {
            "unit" | "description" => match &value {
                Val::Undefined => {}
                Val::Str(_) => {}
                _ => return Err(bad(format!(".{key_text} must be a string or undefined"))),
            },
            "scopes" => {
                if !matches!(value, Val::Undefined | Val::Arr(_)) {
                    return Err(bad(".scopes must be a list or undefined".to_owned()));
                }
            }
            "expressions" | "codeSyntax" => {
                if !matches!(value, Val::Undefined | Val::Obj(_)) {
                    return Err(bad(format!(".{key_text} must be an object or undefined")));
                }
            }
            "hiddenFromPublishing" => {
                let Val::Bool(flag) = value else {
                    return Err(bad(".hiddenFromPublishing must be a boolean".to_owned()));
                };
                patch.hidden = Some(flag);
                continue;
            }
            _ => return Err(bad(format!(".{key_text} is not a token field"))),
        }
        if key_text == "description" {
            patch.description = Some(match value {
                Val::Str(s) => Some(JsString(s)),
                _ => None,
            });
        } else if let Some(name) = known {
            let stored = match unknown_of(value) {
                JsValue::Undefined => None,
                other => Some(other),
            };
            patch.fields.push((name, stored));
        }
    }
    Ok(patch)
}

/// `bindingScope(op)`.
fn binding_scope(op: Op<'_>) -> R<Scope> {
    if field(op, "variables").is_some() && field(op, "subtrees").is_some() {
        return Err(invalid("give \"variables\" or \"subtrees\", not both"));
    }
    if field(op, "subtrees").is_some() {
        return Ok(Scope::Subtrees(id_list(op, "subtrees")?));
    }
    Ok(Scope::Variables(id_list(op, "variables")?))
}

fn opt_id(id: Option<&JsString>) -> String {
    id.map_or_else(|| UNDEFINED.to_owned(), enc_js)
}

/// The operations of this slice (`e7Ops` of `e7.ts`).
const OPS: [&str; 38] = [
    "editorAddCollection",
    "editorRenameCollection",
    "editorRemoveCollection",
    "editorAddVariable",
    "editorRemoveVariable",
    "editorSetVariableOrder",
    "editorDuplicateVariable",
    "editorRenameVariable",
    "editorAddMode",
    "editorRemoveMode",
    "editorRenameMode",
    "editorSetDefaultMode",
    "editorDuplicateMode",
    "editorSetActiveMode",
    "editorUpdateVariableValue",
    "editorUpdateVariableToken",
    "editorSetModeCondition",
    "editorSetModeAttribute",
    "editorRefreshVariables",
    "editorVariableCounts",
    "editorSetDesignMemory",
    "editorDesignMemory",
    "editorDetachIcon",
    "editorSetIconColor",
    "editorPlaceIcon",
    "editorSwapIcon",
    "editorInsertIcon",
    "editorSwapIconGlyph",
    "editorResetIcon",
    "editorSetIconOptions",
    "lint",
    "editorCreateStyleFromSelection",
    "editorCanCreateStyle",
    "editorUpdateSharedStyle",
    "editorUnlinkTokenSource",
    "editorApplyLintFixes",
    "designMemoryDescribe",
    "designMemoryCheck",
];

/// The fields a `set` lint fix may write (`SET_FIELDS` of `e7.ts`).
const SET_FIELDS: [&str; 12] = [
    "x",
    "y",
    "width",
    "height",
    "itemSpacing",
    "counterAxisSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "cornerRadius",
    "fontSize",
];

/// `lintFixRequests(op)`: the `requests` of `editorApplyLintFixes`, each `{nodeId, fix}`.
fn lint_fix_requests(op: Op<'_>) -> R<Vec<(JsString, fixes::LintFix)>> {
    let bad = || invalid("\"requests\" must be a list of lint fixes".to_owned());
    let Some(Json::Arr(items)) = field(op, "requests") else {
        return Err(bad());
    };
    let is = |units: &[u16], text: &str| units.iter().copied().eq(text.encode_utf16());
    items
        .iter()
        .map(|item| {
            let Json::Obj(entries) = item else {
                return Err(bad());
            };
            let (Some(Json::Str(node_id)), Some(Json::Obj(fix))) =
                (field(entries, "nodeId"), field(entries, "fix"))
            else {
                return Err(bad());
            };
            let Some(Json::Str(kind)) = field(fix, "kind") else {
                return Err(bad());
            };
            let fix = if is(kind, "set") {
                let Some(Json::Obj(changes)) = field(fix, "changes") else {
                    return Err(bad());
                };
                let allowed = changes
                    .iter()
                    .all(|(k, v)| SET_FIELDS.iter().any(|f| is(k, f)) && matches!(v, Json::Num(_)));
                if !allowed {
                    return Err(bad());
                }
                fixes::LintFix::Set(node_fields(fix, "changes")?)
            } else if is(kind, "bind-variable") {
                let (Some(Json::Str(path)), Some(Json::Str(variable_id))) =
                    (field(fix, "path"), field(fix, "variableId"))
                else {
                    return Err(bad());
                };
                let path = String::from_utf16(path).map_err(|_| bad())?;
                let paint = path
                    .strip_suffix("/color")
                    .and_then(|rest| rest.split_once('/'))
                    .is_some_and(|(list, digits)| {
                        matches!(list, "fills" | "strokes")
                            && !digits.is_empty()
                            && digits.bytes().all(|b| b.is_ascii_digit())
                    });
                if !paint && !fixes::NUMBER_PATHS.contains(&path.as_str()) {
                    return Err(bad());
                }
                fixes::LintFix::BindVariable {
                    path,
                    variable_id: JsString(variable_id.clone()),
                }
            } else if is(kind, "convert-to-frame") {
                fixes::LintFix::ConvertToFrame
            } else if is(kind, "delete") {
                fixes::LintFix::Delete
            } else {
                return Err(bad());
            };
            Ok((JsString(node_id.clone()), fix))
        })
        .collect()
}

/// `styleKind(op)`: the `kind` of a style operation.
fn style_kind_arg(op: Op<'_>) -> R<String> {
    let value = String::from_utf16_lossy(&text(op, "kind")?.0);
    match styles::style_kind(&value) {
        Some(_) => Ok(value),
        None => Err(invalid(
            "\"kind\" must be one of fill, stroke, text, effect, grid".to_owned(),
        )),
    }
}

/// An icon from `editorCreate`'s `icons` table, or `Icon "<name>" not found`. The driver's stub
/// provider applies the asked-for `options` over a set's own defaults, as Material Symbols does.
fn table_icon(e: &Editor, name: &str, options: Option<&JsValue>) -> R<icon_render::IconData> {
    let key = JsString(name.encode_utf16().collect());
    let Some(icon) = e.e7.icons.get(&key) else {
        return Err(format!("Error: Icon \"{name}\" not found"));
    };
    if icon.paths.is_empty() {
        return Err(format!("Error: Icon \"{name}\" not found"));
    }
    let mut icon = icon.clone();
    if icon.options.is_some()
        && let Some(options) = options
    {
        icon.options = Some(icons::merge_icon_options(icon.options.as_ref(), options));
    }
    Ok(icon)
}

/// The optional `r, g, b, a` color of a driver op; absent is `None` (the editor's default).
fn optional_color(op: Op<'_>) -> R<Option<Color>> {
    if field(op, "r").is_none() {
        for key in ["g", "b", "a"] {
            if field(op, key).is_some() {
                return Err(invalid(format!("\"{key}\" given without \"r\"")));
            }
        }
        return Ok(None);
    }
    Ok(Some(Color {
        r: num(op, "r")?,
        g: num(op, "g")?,
        b: num(op, "b")?,
        a: num(op, "a")?,
    }))
}

/// The parity driver's E7 operations, as a slice's `ExtraOps` (`recipe`: `core_editor::e7::ops`).
pub fn ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    if !OPS.contains(&name) {
        return None;
    }
    Some(call(script, g, name, op))
}

fn undefined() -> R<String> {
    Ok(UNDEFINED.to_owned())
}

#[expect(clippy::too_many_lines, reason = "one case per operation, as in e7.ts")]
fn call(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> R<String> {
    match name {
        "editorAddCollection" => {
            let collection = read_collection(decoded(op, "collection"))?;
            with_editor(script, |e| {
                e.guard("addCollection")?;
                e.add_collection(g, collection)?;
                undefined()
            })
        }
        "editorRenameCollection" => {
            let (id, new_name) = (text(op, "id")?, text(op, "name")?);
            with_editor(script, |e| {
                e.guard("renameCollection")?;
                e.rename_collection(g, &id, &new_name)?;
                undefined()
            })
        }
        "editorRemoveCollection" => {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("removeCollection")?;
                e.remove_collection(g, &id)?;
                undefined()
            })
        }
        "editorAddVariable" => {
            let variable = read_variable(decoded(op, "variable"))?;
            with_editor(script, |e| {
                e.guard("addVariable")?;
                e.add_variable(g, variable)?;
                undefined()
            })
        }
        "editorRemoveVariable" => {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("removeVariable")?;
                e.remove_variable(g, &id)?;
                undefined()
            })
        }
        "editorSetVariableOrder" => {
            let collection_id = text(op, "collectionId")?;
            let order = id_list(op, "order")?;
            with_editor(script, |e| {
                e.guard("setVariableOrder")?;
                e.set_variable_order(g, &collection_id, &order)?;
                undefined()
            })
        }
        "editorDuplicateVariable" => {
            let (id, new_name) = (text(op, "id")?, text(op, "name")?);
            with_editor(script, |e| {
                e.guard("duplicateVariable")?;
                Ok(opt_id(e.duplicate_variable(g, &id, &new_name)?.as_ref()))
            })
        }
        "editorRenameVariable" => {
            let (id, new_name) = (text(op, "id")?, text(op, "name")?);
            with_editor(script, |e| {
                e.guard("renameVariable")?;
                e.rename_variable(g, &id, &new_name)?;
                undefined()
            })
        }
        "editorAddMode" => {
            let collection_id = text(op, "collectionId")?;
            let mode_name = optional_text(op, "name")?;
            with_editor(script, |e| {
                e.guard("addMode")?;
                Ok(opt_id(
                    e.add_mode(g, &collection_id, mode_name.as_ref())?.as_ref(),
                ))
            })
        }
        "editorRemoveMode" | "editorSetDefaultMode" | "editorSetActiveMode" => {
            let (collection_id, mode_id) = (text(op, "collectionId")?, text(op, "modeId")?);
            with_editor(script, |e| match name {
                "editorRemoveMode" => {
                    e.guard("removeMode")?;
                    e.remove_mode(g, &collection_id, &mode_id)?;
                    undefined()
                }
                "editorSetDefaultMode" => {
                    e.guard("setDefaultMode")?;
                    e.set_default_mode(g, &collection_id, &mode_id)?;
                    undefined()
                }
                _ => {
                    e.guard("setActiveMode")?;
                    e.set_active_mode(g, &collection_id, &mode_id)?;
                    undefined()
                }
            })
        }
        "editorRenameMode" => {
            let collection_id = text(op, "collectionId")?;
            let mode_id = text(op, "modeId")?;
            let new_name = text(op, "name")?;
            with_editor(script, |e| {
                e.guard("renameMode")?;
                e.rename_mode(g, &collection_id, &mode_id, &new_name)?;
                undefined()
            })
        }
        "editorDuplicateMode" => {
            let (collection_id, mode_id) = (text(op, "collectionId")?, text(op, "modeId")?);
            with_editor(script, |e| {
                e.guard("duplicateMode")?;
                Ok(opt_id(
                    e.duplicate_mode(g, &collection_id, &mode_id)?.as_ref(),
                ))
            })
        }
        "editorUpdateVariableValue" => {
            let (id, mode_id) = (text(op, "id")?, text(op, "modeId")?);
            let value = read_value(decoded(op, "value"), "(value)")?;
            let coalesce_key = optional_text(op, "coalesceKey")?;
            with_editor(script, |e| {
                e.guard("updateVariableValue")?;
                e.update_variable_value(g, &id, &mode_id, value, coalesce_key)?;
                undefined()
            })
        }
        "editorUpdateVariableToken" => {
            let id = text(op, "id")?;
            let patch = token_patch(op)?;
            with_editor(script, |e| {
                e.guard("updateVariableToken")?;
                e.update_variable_token(g, &id, patch)?;
                undefined()
            })
        }
        "editorSetModeCondition" => {
            let (collection_id, mode_id) = (text(op, "collectionId")?, text(op, "modeId")?);
            let condition = optional_text(op, "condition")?;
            with_editor(script, |e| {
                e.guard("setModeCondition")?;
                e.set_mode_condition(g, &collection_id, &mode_id, condition.as_ref())?;
                undefined()
            })
        }
        "lint" => {
            let mut options = lint::LintOptions {
                preset: optional_text(op, "preset")?.map(|p| String::from_utf16_lossy(&p.0)),
                ..lint::LintOptions::default()
            };
            if !matches!(field(op, "rules"), None | Some(Json::Null)) {
                options.rules = Some(
                    id_list(op, "rules")?
                        .iter()
                        .map(|id| String::from_utf16_lossy(&id.0))
                        .collect(),
                );
            }
            lint::read_config(decoded(op, "config"), &mut options)?;
            options.root_ids = id_list(op, "rootIds")?;
            lint::lint(g, &options)
        }
        "editorCreateStyleFromSelection" => {
            let style = style_kind_arg(op)?;
            let name = text(op, "name")?;
            with_editor(script, |e| {
                e.guard("createStyleFromSelection")?;
                Ok(e.create_style_from_selection(g, &style, &name)?
                    .map_or_else(|| "null".to_owned(), |id| enc_js(&id)))
            })
        }
        "editorCanCreateStyle" => {
            let style = style_kind_arg(op)?;
            with_editor(script, |e| {
                e.guard("canCreateStyle")?;
                Ok(e.can_create_style(g, &style).to_string())
            })
        }
        "editorUpdateSharedStyle" => {
            let style_id = text(op, "styleId")?;
            let style = style_kind_arg(op)?;
            let changes = node_fields(op, "changes")?;
            with_editor(script, |e| {
                e.guard("updateSharedStyle")?;
                Ok(
                    match e.update_shared_style(g, &style_id, &style, &changes)? {
                        Some(ids) => format!(
                            r#"{{"styleId":{},"layerIds":{}}}"#,
                            enc_js(&style_id),
                            enc_ids(&ids)
                        ),
                        None => "null".to_owned(),
                    },
                )
            })
        }
        "editorApplyLintFixes" => {
            let requests = lint_fix_requests(op)?;
            with_editor(script, |e| {
                e.guard("applyLintFixes")?;
                Ok(sg_script::encode::enc_num(
                    e.apply_lint_fixes(g, &requests)?,
                ))
            })
        }
        "editorUnlinkTokenSource" => {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("unlinkTokenSource")?;
                e.unlink_token_source(g, &id)?;
                undefined()
            })
        }
        "editorPlaceIcon" => with_editor(script, |e| {
            e.guard("placeIcon")?;
            let name = text(op, "name")?;
            let icon = e.e7.icons.get(&name).cloned().ok_or_else(|| {
                invalid(format!(
                    "unknown icon \"{}\"",
                    String::from_utf16_lossy(&name.0)
                ))
            })?;
            let parent = text(op, "parentId")?;
            let size = num(op, "size")?;
            let color = Color {
                r: num(op, "r")?,
                g: num(op, "g")?,
                b: num(op, "b")?,
                a: num(op, "a")?,
            };
            let overrides = if field(op, "overrides").is_some() {
                node_fields(op, "overrides")?
            } else {
                scene_graph::types::NodePatch(Vec::new())
            };
            let identity = sg_script::read::optional_bool(op, "identity")?.unwrap_or(true);
            {
                let id =
                    icon_render::place_icon(g, &parent, &icon, size, &color, &overrides, identity)?;
                let node = g
                    .node(&id)
                    .cloned()
                    .ok_or_else(|| "Icon frame not created".to_owned())?;
                Ok(scene_graph::types::encode_node(&node))
            }
        }),
        "editorSwapIcon" => with_editor(script, |e| {
            e.guard("swapIcon")?;
            let name = text(op, "name")?;
            let icon = e.e7.icons.get(&name).cloned().ok_or_else(|| {
                invalid(format!(
                    "unknown icon \"{}\"",
                    String::from_utf16_lossy(&name.0)
                ))
            })?;
            let frame_id = text(op, "frameId")?;
            {
                icon_render::swap_icon(g, &frame_id, &icon)?;
                let node = g.node(&frame_id).cloned().ok_or_else(|| {
                    invalid(format!(
                        "Icon frame \"{}\" not found",
                        String::from_utf16_lossy(&frame_id.0)
                    ))
                })?;
                Ok(scene_graph::types::encode_node(&node))
            }
        }),
        "editorInsertIcon" => with_editor(script, |e| {
            let name_value = text(op, "name")?;
            let name = String::from_utf16_lossy(&name_value.0);
            let color = optional_color(op)?;
            let icon = table_icon(e, &name, None)?;
            let color = color.unwrap_or(core_html_import::style::BLACK);
            Ok(match e.insert_icon(g, &icon, &color)? {
                Some(id) => enc_js(&id),
                None => "null".to_owned(),
            })
        }),
        "editorSwapIconGlyph" => with_editor(script, |e| {
            let frame_id = text(op, "frameId")?;
            let name_value = text(op, "name")?;
            let name = String::from_utf16_lossy(&name_value.0);
            if icons::frame_icon(g, &frame_id).is_none() {
                return undefined();
            }
            let options = e.swap_icon_options(g, &frame_id, &name);
            let icon = table_icon(e, &name, options.as_ref())?;
            e.swap_icon_glyph(g, &frame_id, &icon)?;
            undefined()
        }),
        "editorResetIcon" => with_editor(script, |e| {
            let frame_id = text(op, "frameId")?;
            let Some((name, _)) = icons::frame_icon(g, &frame_id) else {
                return undefined();
            };
            let options = e.icon_options(g, &frame_id);
            let icon = table_icon(e, &name, options.as_ref())?;
            e.reset_icon(g, &frame_id, &icon)?;
            undefined()
        }),
        "editorSetIconOptions" => with_editor(script, |e| {
            let frame_id = text(op, "frameId")?;
            let options = match decoded(op, "options") {
                Val::Obj(entries) => unknown_of(Val::Obj(entries)),
                _ => return Err(invalid("\"options\" must be an object".to_owned())),
            };
            let Some((name, _)) = icons::frame_icon(g, &frame_id) else {
                return undefined();
            };
            let merged = e.merged_icon_options(g, &frame_id, &options);
            let icon = table_icon(e, &name, merged.as_ref())?;
            e.set_icon_options(g, &frame_id, &icon)?;
            undefined()
        }),
        "editorDetachIcon" => with_editor(script, |e| {
            e.guard("detachIcon")?;
            let frame_id = text(op, "frameId")?;
            e.detach_icon(g, &frame_id)?;
            undefined()
        }),
        "editorSetIconColor" => {
            let frame_id = text(op, "frameId")?;
            let color = Color {
                r: num(op, "r")?,
                g: num(op, "g")?,
                b: num(op, "b")?,
                a: num(op, "a")?,
            };
            with_editor(script, |e| {
                e.guard("setIconColor")?;
                e.set_icon_color(g, &frame_id, &color)?;
                undefined()
            })
        }
        "editorSetModeAttribute" => {
            let collection_id = text(op, "collectionId")?;
            let attribute = optional_text(op, "name")?;
            with_editor(script, |e| {
                e.guard("setModeAttribute")?;
                e.set_mode_attribute(g, &collection_id, attribute.as_ref())?;
                undefined()
            })
        }
        "editorRefreshVariables" => {
            let scope = binding_scope(op)?;
            with_editor(script, |e| {
                e.guard("refreshVariables")?;
                e.refresh_variables(g, &scope)?;
                undefined()
            })
        }
        "editorVariableCounts" => with_editor(script, |e| {
            e.guard("getCollectionCount")?;
            let (collections, variables) = Editor::variable_counts(g);
            Ok(format!("[{collections},{variables}]"))
        }),
        "editorSetDesignMemory" => {
            let memory = match decoded(op, "memory") {
                Val::Null => None,
                Val::Obj(entries) => Some(unknown_of(Val::Obj(entries))),
                _ => return Err(invalid("\"memory\" must be an object or null")),
            };
            let label = optional_text(op, "label")?;
            with_editor(script, |e| {
                e.guard("setDesignMemory")?;
                e.set_design_memory(g, memory, label)?;
                undefined()
            })
        }
        "designMemoryDescribe" => {
            let limit = match decoded(op, "limit") {
                Val::Undefined => design::LISTED_VALUES,
                Val::Num(n) if n > 0.0 => n as usize,
                Val::Num(_) => 0,
                _ => return Err(invalid("\"limit\" must be a number")),
            };
            if g.read_design_memory().is_none() {
                return undefined();
            }
            design::describe_design_memory(g, limit).map(|value| {
                let mut out = Vec::new();
                enc_unknown(&value, &mut out);
                String::from_utf16_lossy(&out)
            })
        }
        "designMemoryCheck" => {
            let proposal = unknown_of(decoded(op, "proposal"));
            design::design_memory_check(g, &proposal)
                .map_err(invalid)
                .map(|value| {
                    let mut out = Vec::new();
                    enc_unknown(&value, &mut out);
                    String::from_utf16_lossy(&out)
                })
        }
        // "editorDesignMemory"
        _ => with_editor(script, |e| {
            e.guard("designMemory")?;
            Ok(match Editor::design_memory(g) {
                None => UNDEFINED.to_owned(),
                Some(memory) => {
                    let mut out = Vec::new();
                    enc_unknown(&memory, &mut out);
                    String::from_utf16_lossy(&out)
                }
            })
        }),
    }
}
