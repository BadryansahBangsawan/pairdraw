//! The Rust port of `graph.ts`: the shared S1 interpreter of `rust/shared/sg-script` with the
//! S4 and S6 operations of `rust/shared/sg-instance-ops`, the S3 variable operations of
//! `rust/shared/sg-variable-ops` and one operation per design JSX export, which run the readers of
//! `rust/shared/design-jsx` on the script's graph.

#![forbid(unsafe_code)]

use design_jsx::values::node_value;
use design_jsx::{connectors, export, figjam_text, shapes, stickies};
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

fn is_record(value: &JsValue) -> bool {
    matches!(value, JsValue::Object(_))
}

fn enc(value: &JsValue) -> String {
    pen::encode(value)
}

fn enc_props(props: &[JsValue]) -> String {
    enc(&JsValue::Array(props.to_vec()))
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

fn ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    design_jsx_ops(g, name, op)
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
