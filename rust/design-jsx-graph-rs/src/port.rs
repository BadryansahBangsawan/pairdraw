//! The Rust port of `graph.ts`: the shared S1 interpreter of `rust/shared/sg-script` with the
//! S4 and S6 operations of `rust/shared/sg-instance-ops`, the S3 variable operations of
//! `rust/shared/sg-variable-ops` and one operation per design JSX export, which run the readers of
//! `rust/shared/design-jsx` on the script's graph.

#![forbid(unsafe_code)]

use design_jsx::export::variables::VariableExport;
use design_jsx::values::node_value;
use design_jsx::{
    component_properties, components, connectors, design_vars, export, figjam_text, overrides,
    overrides_fills, shapes, stickies,
};
use js_json::Json;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};
use sg_script::encode::{enc_ids, enc_js, enc_str};
use sg_script::read::{field, invalid, num, text, text_list};
use sg_script::{Op, Script};

type R<T> = Result<T, String>;

/// `a.localeCompare(b)` with V8's default (ICU root) collator.
fn locale_order(a: &[u16], b: &[u16]) -> std::cmp::Ordering {
    match icu_collator::Collator::try_new(Default::default(), Default::default()) {
        Ok(collator) => collator.compare_utf16(a, b),
        Err(_) => a.cmp(b),
    }
}

/// `nodeOf(op, run)`.
fn node_of<'g>(graph: &'g Graph, op: Op<'_>) -> R<&'g SceneNode> {
    let id = text(op, "id")?;
    graph
        .node(&id)
        .ok_or_else(|| invalid(format!("no node \"{id}\"")))
}

/// `given(op, key)`: the script's value with the codec markers read.
fn given(op: Op<'_>, key: &str) -> R<Option<JsValue>> {
    field(op, key).map(js_value::from_json).transpose()
}

fn profile(op: Op<'_>) -> R<String> {
    if field(op, "profile").is_none() {
        return Ok("srgb".into());
    }
    let value = text(op, "profile")?;
    match value.to_rust().as_deref() {
        Some(p @ ("srgb" | "display-p3")) => Ok(p.to_owned()),
        _ => Err(invalid("\"profile\" must be srgb or display-p3")),
    }
}

/// `variablesOf(op, g)`: `variableExport(graph, rootIds, declare)` when the op gives `declare`,
/// else `None`, which is the exports' default, `variableReferences(graph)`.
fn variables_of(g: &Graph, op: Op<'_>) -> R<Option<VariableExport>> {
    match field(op, "declare") {
        None => Ok(None),
        Some(Json::Bool(declare)) => {
            let roots: Vec<JsString> = text_list(op, "rootIds")?
                .iter()
                .map(|id| JsString::from(id.as_str()))
                .collect();
            VariableExport::new(g, &roots, *declare).map(Some)
        }
        Some(_) => Err(invalid("\"declare\" must be a boolean")),
    }
}

/// `propsOf(op)`: the props an op starts from.
fn props_of(op: Op<'_>) -> R<Vec<JsValue>> {
    if field(op, "props").is_none() {
        return Ok(Vec::new());
    }
    let Some(JsValue::Array(props)) = given(op, "props")? else {
        return Err(invalid("\"props\" must be a list"));
    };
    for item in &props {
        let named = matches!(item, JsValue::Array(parts)
            if parts.len() == 2 && matches!(parts[0], JsValue::String(_)));
        if !named {
            return Err(invalid("a prop is [name, value]"));
        }
    }
    Ok(props)
}

fn is_record(value: &JsValue) -> bool {
    matches!(value, JsValue::Object(_))
}

fn enc(value: &JsValue) -> String {
    pen::encode(value)
}

fn enc_props(props: &[JsValue]) -> String {
    enc(&JsValue::Array(props.to_vec()))
}

/// `handles(value)` of the driver: the check that every handle in `value` is well formed.
fn check_handles(value: &JsValue) -> R<()> {
    match value {
        JsValue::Array(items) => items.iter().try_for_each(check_handles),
        JsValue::Object(object) => {
            let tag = if object.get("$var").is_some() {
                Some("$var")
            } else if object.get("$mode").is_some() {
                Some("$mode")
            } else {
                None
            };
            let Some(tag) = tag else {
                return object.iter().try_for_each(|(_, item)| check_handles(item));
            };
            let collection = object.get("collection");
            let named = match collection {
                Some(JsValue::String(_)) => true,
                Some(object @ JsValue::Object(_)) => {
                    matches!(js_value::ops::get(object, "name"), Ok(JsValue::String(_)))
                }
                _ => false,
            };
            let named_or_none = named || (tag == "$var" && collection.is_none());
            if matches!(object.get(tag), Some(JsValue::String(_))) && named_or_none {
                Ok(())
            } else {
                Err(invalid(
                    "a handle needs a string name and a collection name or object",
                ))
            }
        }
        _ => Ok(()),
    }
}

fn variable_of(op: Op<'_>, key: &str) -> R<design_vars::VariableHandle> {
    let value = given(op, key)?.unwrap_or(JsValue::Undefined);
    check_handles(&value)?;
    match design_vars::variable_handle(&value)? {
        Some(handle) => Ok(handle),
        None => Err(invalid(format!("\"{key}\" must be a variable handle"))),
    }
}

fn record_of(op: Op<'_>, key: &str) -> R<JsValue> {
    match given(op, key)?.filter(is_record) {
        Some(value) => Ok(value),
        None => Err(invalid(format!("\"{key}\" must be an object"))),
    }
}

fn design_jsx_ops(g: &Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    Some(match name {
        "getNodeContext" => node_of(g, op).map(|n| enc(&export::helpers::get_node_context(g, n))),
        "collectPadding" => node_of(g, op).map(|n| enc(&export::helpers::collect_padding(n))),
        "collectCornerRadii" => {
            node_of(g, op).map(|n| enc(&export::helpers::collect_corner_radii(n)))
        }
        "formatColor" => (|| {
            let color = given(op, "color")?.filter(is_record);
            let Some(color) = color else {
                return Err(invalid("\"color\" must be an object"));
            };
            let opacity = if field(op, "opacity").is_some() {
                num(op, "opacity")?
            } else {
                1.0
            };
            Ok(enc_str(&export::helpers::format_color(
                &color,
                opacity,
                &profile(op)?,
            )?))
        })(),
        "formatShadow" => (|| {
            let effect = given(op, "effect")?.filter(is_record);
            let Some(effect) = effect else {
                return Err(invalid("\"effect\" must be an object"));
            };
            Ok(
                match export::helpers::format_shadow(&effect, &profile(op)?)? {
                    Some(shadow) => enc_str(&shadow),
                    None => "null".into(),
                },
            )
        })(),
        "formatTracks" => (|| match given(op, "tracks")? {
            Some(JsValue::Array(tracks)) => Ok(enc_str(&export::helpers::format_tracks(&tracks)?)),
            _ => Err(invalid("\"tracks\" must be a list")),
        })(),
        "fontWeightValue" => (|| {
            let weight = num(op, "weight")?;
            Ok(enc(&export::props::font_weight_value(&JsValue::Number(
                weight,
            ))))
        })(),
        "presenceProps" => node_of(g, op)
            .and_then(export::props::presence_props)
            .map(|props| enc_props(&props)),
        "positionProps" => node_of(g, op)
            .and_then(|n| export::props::position_props(n, g))
            .map(|props| enc_props(&props)),
        "collectFontSettingProps" | "collectDecorationProps" => (|| {
            let style = given(op, "style")?.filter(is_record);
            let Some(style) = style else {
                return Err(invalid("\"style\" must be an object"));
            };
            let mut props = Vec::new();
            if name == "collectFontSettingProps" {
                export::font::collect_font_setting_props(&style, &mut props)?;
            } else {
                let node = node_of(g, op)?;
                export::decoration::collect_decoration_props(
                    &style,
                    node,
                    &mut props,
                    &profile(op)?,
                )?;
            }
            Ok(enc_props(&props))
        })(),
        "collectProps" => (|| {
            let node = node_of(g, op)?;
            let variables = variables_of(g, op)?.unwrap_or(VariableExport::References);
            Ok(enc_props(&export::props::collect_props(
                node, g, &variables,
            )?))
        })(),
        "collectStateProps" | "collectBindingProps" | "collectModeProps" => (|| {
            let node = node_of(g, op)?;
            let mut props = props_of(op)?;
            let variables = variables_of(g, op)?.unwrap_or(VariableExport::References);
            let value = node_value(node)?;
            match name {
                "collectStateProps" => export::state::collect_state_props(
                    g,
                    &value,
                    &export::helpers::get_node_context(g, node),
                    &mut props,
                    &variables,
                )?,
                "collectBindingProps" => {
                    export::bindings::collect_binding_props(g, &value, &mut props, &variables)?;
                }
                _ => export::bindings::collect_mode_props(g, &value, &mut props, &variables),
            }
            Ok(enc_props(&props))
        })(),
        "variableExportCalls" => (|| {
            let variables = variables_of(g, op)?.unwrap_or(VariableExport::References);
            let Some(Json::Arr(calls)) = field(op, "calls") else {
                return Err(invalid("\"calls\" must be a list"));
            };
            let mut results = Vec::new();
            for call in calls {
                let text_of = |value: Option<&Json>| match value {
                    Some(Json::Str(units)) => Some(JsString(units.clone())),
                    _ => None,
                };
                if let Some(id) = text_of(call.get("variable")) {
                    results.push(variables.variable(g, &id));
                    continue;
                }
                let pair = match call.get("mode") {
                    Some(Json::Arr(items)) => items.as_slice(),
                    _ => &[],
                };
                match (text_of(pair.first()), text_of(pair.get(1))) {
                    (Some(collection), Some(mode)) => {
                        results.push(variables.mode(g, &collection, &mode));
                    }
                    _ => {
                        return Err(invalid(
                            "a call is {variable} or {mode: [collectionId, modeId]}",
                        ));
                    }
                }
            }
            Ok(enc_props(&results))
        })(),
        "iconProps" => (|| {
            let node = node_of(g, op)?;
            Ok(
                match export::icons::icon_props(g, node, &mut locale_order)? {
                    Some(props) => enc_props(&props),
                    None => "null".into(),
                },
            )
        })(),
        "collectFillProps" | "collectStrokeProps" | "collectEffectProps" => (|| {
            let node = node_of(g, op)?;
            let profile = profile(op)?;
            let mut props = Vec::new();
            match name {
                "collectFillProps" => {
                    export::paint::collect_fill_props(node, &mut props, &profile)?
                }
                "collectStrokeProps" => {
                    export::paint::collect_stroke_props(node, &mut props, &profile)?;
                }
                _ => export::paint::collect_effect_props(node, &mut props, &profile)?,
            }
            Ok(enc_props(&props))
        })(),
        "paintPropValue" => (|| {
            let node = node_of(g, op)?;
            let index = num(op, "index")?;
            let value = node_value(node)?;
            let fills = js_value::ops::get(&value, "fills")?;
            let fill = js_value::ops::get_at(&fills, index)?;
            if matches!(fill, JsValue::Undefined) {
                return Err(invalid(format!(
                    "no fill {}",
                    js_json::number_to_string(index)
                )));
            }
            Ok(enc(&export::paint::paint_prop_value(
                &fill,
                node,
                &profile(op)?,
            )?))
        })(),
        "shapeWithTextProps" => node_of(g, op)
            .and_then(|n| shapes::shape_with_text_props(g, n, "srgb"))
            .map(|props| enc_props(&props)),
        "figJamTextProps" => node_of(g, op).map(|n| enc_props(&figjam_text::fig_jam_text_props(n))),
        "stickyProps" => node_of(g, op)
            .and_then(|n| stickies::sticky_props(g, n))
            .map(|props| enc_props(&props)),
        "stickyBody" => node_of(g, op).map(|n| enc(&stickies::sticky_body(g, n))),
        "shapeWithTextLabelText" => {
            node_of(g, op).map(|n| enc(&shapes::shape_with_text_label_text(g, n)))
        }
        "connectorLabel" => node_of(g, op).map(|n| enc(&connectors::connector_label(g, n))),
        "connectorBindingTarget" => (|| {
            let node = node_of(g, op)?;
            let field = text(op, "field")?;
            Ok(enc_js(&connectors::connector_binding_target(
                g, node, &field.0,
            )))
        })(),
        "layersUnder" => (|| {
            let roots: Vec<JsString> = text_list(op, "rootIds")?
                .iter()
                .map(|id| JsString::from(id.as_str()))
                .collect();
            let layers = connectors::layers_under(g, &roots);
            let ids: Vec<JsString> = layers
                .iter()
                .map(|layer| layer.id.value().cloned().unwrap_or_default())
                .collect();
            Ok(enc_ids(&ids))
        })(),
        "applySizeOverrides" => (|| {
            let props = record_of(op, "props")?;
            let parent_layout = given(op, "parentLayout")?.unwrap_or(JsValue::Undefined);
            let mut o = js_value::JsObject::new();
            let (w, h) = overrides::apply_size_overrides(&props, &mut o, &parent_layout)?;
            let mut out = js_value::JsObject::new();
            out.insert("o", JsValue::Object(o));
            out.insert("w", w);
            out.insert("h", h);
            Ok(enc(&JsValue::Object(out)))
        })(),
        "applyStateOverrides" | "applyStrokeOverrides" => (|| {
            let props = record_of(op, "props")?;
            let mut o = js_value::JsObject::new();
            if name == "applyStateOverrides" {
                overrides::apply_state_overrides(&props, &mut o)?;
            } else {
                overrides::apply_stroke_overrides(&props, &mut o, &profile(op)?)?;
            }
            Ok(enc(&JsValue::Object(o)))
        })(),
        "fillFromValue" => (|| {
            let value = given(op, "value")?.unwrap_or(JsValue::Undefined);
            Ok(enc(&overrides_fills::fill_from_value(
                &value,
                &profile(op)?,
            )?))
        })(),
        "applyTextDetailOverrides" => (|| {
            let props = record_of(op, "props")?;
            let mut o = js_value::JsObject::new();
            overrides_fills::apply_text_detail_overrides(&props, &mut o, &profile(op)?)?;
            Ok(enc(&JsValue::Object(o)))
        })(),
        "shapeOverrides" => (|| {
            let props = record_of(op, "props")?;
            let node_type = text(op, "nodeType")?;
            let o = overrides::shape_overrides(&String::from_utf16_lossy(&node_type.0), &props)?;
            Ok(enc(&JsValue::Object(o)))
        })(),
        "componentPropNames" => node_of(g, op).map(|n| {
            let names = components::component_prop_names(g, n);
            enc(&JsValue::Array(
                names
                    .into_iter()
                    .map(|name| JsValue::String(name.0))
                    .collect(),
            ))
        }),
        "componentReferenceWarnings" => (|| {
            let props = record_of(op, "props")?;
            let warnings = components::component_reference_warnings(g, &props)?;
            Ok(enc(&JsValue::Array(warnings)))
        })(),
        "collectionNamed" => (|| {
            let name = text(op, "name")?;
            Ok(match design_vars::collection_named(g, &name)? {
                Some(found) => enc(&JsValue::String(found.id.0.clone())),
                None => enc(&JsValue::Undefined),
            })
        })(),
        "resolveVariableId" => (|| {
            let variable = variable_of(op, "variable")?;
            Ok(match design_vars::resolve_variable_id(g, &variable)? {
                Some(id) => enc(&JsValue::String(id.0)),
                None => enc(&JsValue::Undefined),
            })
        })(),
        "requireVariableId" => (|| {
            let variable = variable_of(op, "variable")?;
            Ok(enc(&JsValue::String(
                design_vars::require_variable_id(g, &variable)?.0,
            )))
        })(),
        "variableModes" => (|| {
            let value = given(op, "value")?.unwrap_or(JsValue::Undefined);
            check_handles(&value)?;
            Ok(enc(
                &design_vars::variable_modes(g, &value)?.unwrap_or(JsValue::Undefined)
            ))
        })(),
        "connectorExportScope" => (|| {
            let Some(Json::Bool(declare)) = field(op, "declare") else {
                return Err(invalid("\"declare\" must be a boolean"));
            };
            let roots: Vec<JsString> = text_list(op, "rootIds")?
                .iter()
                .map(|id| JsString::from(id.as_str()))
                .collect();
            Ok(enc(&connectors::connector_export_scope(
                g, &roots, *declare,
            )))
        })(),
        "textChildren" => (|| {
            let node = node_of(g, op)?;
            let depth = num(op, "depth")?;
            let (children, inline) = export::text::text_children(node, depth, &profile(op)?)?;
            let mut out = js_value::JsObject::new();
            out.insert("children", JsValue::Array(children));
            out.insert("inline", JsValue::Bool(inline));
            Ok(enc(&JsValue::Object(out)))
        })(),
        "connectorProps" => (|| {
            let node = node_of(g, op)?;
            let scope = match given(op, "scope")? {
                Some(value) => connectors::Scope::read(&value)?,
                None => None,
            };
            Ok(enc_props(&connectors::connector_props(
                g,
                node,
                scope.as_ref(),
            )?))
        })(),
        _ => return None,
    })
}

/// The operations that write the graph: the property assignments of an `<Instance>`.
fn design_jsx_writes(g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    Some(match name {
        "exposeInstance" => (|| {
            let id = node_of(g, op)?.id.value().cloned().unwrap_or_default();
            component_properties::expose_instance(g, &id)?;
            Ok(enc(&JsValue::Undefined))
        })(),
        "assignNamedProperties" => (|| {
            let props = record_of(op, "props")?;
            let id = node_of(g, op)?.id.value().cloned().unwrap_or_default();
            let lookup =
                |graph: &Graph, name: &JsString| component_properties::lookup_by_name(graph, name);
            component_properties::assign_named_properties(g, &id, &props, &lookup)?;
            Ok(enc(&JsValue::Undefined))
        })(),
        "assignComponentProperties" => (|| {
            let id = node_of(g, op)?.id.value().cloned().unwrap_or_default();
            let input = given(op, "input")?.unwrap_or(JsValue::Undefined);
            let lookup =
                |graph: &Graph, name: &JsString| component_properties::lookup_by_name(graph, name);
            component_properties::assign_component_properties(g, &id, &input, &lookup)?;
            Ok(enc(&JsValue::Undefined))
        })(),
        _ => return None,
    })
}

fn ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    design_jsx_writes(g, name, op)
        .or_else(|| design_jsx_ops(g, name, op))
        .or_else(|| sg_instance_ops::instance_ops(script, g, name, op))
        .or_else(|| sg_variable_ops::variable_ops(script, g, name, op))
}

/// Port of `runDesignJSXScript` (`graph.ts`).
pub fn run_design_jsx_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_context_of_the_root() {
        let out = run_design_jsx_script(r#"[{"op":"getNodeContext","id":"0:1"}]"#.into())
            .unwrap_or_default();
        assert!(
            out.starts_with(
                r#"{"results":[{"ok":{"isAutoLayout":false,"isGrid":false,"isFlex":false,"parentIsAutoLayout":false,"parentIsGrid":false}}]"#
            ),
            "{out}"
        );
    }

    #[test]
    fn formats_colors_and_tracks() {
        let out = run_design_jsx_script(
            r#"[{"op":"formatColor","color":{"r":1,"g":0,"b":0,"a":1},"opacity":0.5},{"op":"formatTracks","tracks":[{"sizing":"FR","value":1},{"sizing":"FIXED","value":20},{"sizing":"AUTO","value":0}]},{"op":"nope"}]"#.into(),
        )
        .unwrap_or_default();
        assert!(
            out.starts_with(
                r##"{"results":[{"ok":"#FF000080"},{"ok":"1fr 20px auto"},{"error":"InvalidOp: unknown operation"}]"##
            ),
            "{out}"
        );
    }
}
