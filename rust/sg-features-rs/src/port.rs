//! The Rust port of `features.ts`: the S1 interpreter of `rust/shared/sg-script` with the S5
//! part-1 ops, which call `scene_graph::scene::{plugin_data, statuses, design_memory, behaviours,
//! icons, color, figjam}`.

#![forbid(unsafe_code)]

use js_json::Json;
use js_value::JsValue;
use scene_graph::scene::plugin_data::{self as pd, PluginDataField, fields, node_entries, schema};
use scene_graph::scene::{
    Graph, behaviours, color, connectors, figjam, icons, layout, polygon, resize, scaling,
    shared_styles,
};
use scene_graph::types::{Field, JsString, NodeField, NodePatch, PluginDataEntry, SceneNode, Slot};
use sg_script::encode::{UNDEFINED, enc_ids, enc_js, enc_num, enc_patch, enc_str, enc_units};
use sg_script::read::{field, invalid, node_fields, num, optional_bool, text, text_list};
use sg_script::{Op, Script};

type R<T> = Result<T, String>;

/// `encode(value)` of `core/codec.ts` for a plain value.
fn enc(value: &JsValue) -> String {
    match value {
        JsValue::Undefined => UNDEFINED.into(),
        JsValue::Null => "null".into(),
        JsValue::Bool(b) => b.to_string(),
        JsValue::Number(n) => enc_num(*n),
        JsValue::String(s) => enc_units(s),
        JsValue::Array(items) => {
            let parts: Vec<String> = items.iter().map(enc).collect();
            format!("[{}]", parts.join(","))
        }
        JsValue::Object(object) => {
            let parts: Vec<String> = object
                .iter()
                .map(|(key, item)| format!("{}:{}", enc_units(key), enc(item)))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        // Plain JSON never holds the other kinds.
        _ => UNDEFINED.into(),
    }
}

fn enc_opt(value: Option<JsValue>) -> String {
    value.as_ref().map_or_else(|| UNDEFINED.into(), enc)
}

fn enc_or_null(value: Option<JsValue>) -> String {
    value.as_ref().map_or_else(|| "null".into(), enc)
}

/// `entries(list)`: `{key, pluginId, value}` objects.
fn enc_entries(list: &[PluginDataEntry]) -> String {
    let parts: Vec<String> = list
        .iter()
        .map(|e| {
            format!(
                "{{\"key\":{},\"pluginId\":{},\"value\":{}}}",
                enc_js(&e.key),
                enc_js(&e.plugin_id),
                enc_js(&e.value)
            )
        })
        .collect();
    format!("[{}]", parts.join(","))
}

/// `field(name)`: a ported field by its key.
fn plugin_field(name: &JsString) -> R<&'static PluginDataField> {
    name.to_rust()
        .and_then(|n| fields::by_name(&n))
        .ok_or_else(|| invalid(format!("unknown plugin-data field \"{name}\"")))
}

const TEXT_FIELDS: [&str; 5] = [
    "textDirection",
    "layoutDirection",
    "primaryAxisAlign",
    "nodeType",
    "figCompression",
];

/// `fieldValue(name, value)`: a text field takes only strings.
fn field_value(name: &JsString, value: Option<&Json>) -> R<Option<JsValue>> {
    plugin_field(name)?;
    let value = value.map(schema::plain);
    if TEXT_FIELDS.iter().any(|t| name == *t)
        && value
            .as_ref()
            .is_some_and(|v| !matches!(v, JsValue::String(_)))
    {
        return Err(invalid(format!("\"{name}\" stores strings")));
    }
    Ok(value)
}

/// `node(op, run)`.
fn node<'g>(graph: &'g Graph, op: Op<'_>) -> R<&'g SceneNode> {
    let id = text(op, "id")?;
    graph
        .node(&id)
        .ok_or_else(|| invalid(format!("no node \"{id}\"")))
}

/// `list(op, key)`.
fn list<'a>(op: Op<'a>, key: &str) -> R<&'a [Json]> {
    match field(op, key) {
        Some(Json::Arr(items)) => Ok(items),
        _ => Err(invalid(format!("\"{key}\" must be a list"))),
    }
}

fn given(op: Op<'_>, key: &str) -> Option<JsValue> {
    field(op, key).map(schema::plain)
}

/// `featureOps(name, op, run)` (features.ts:135).
fn feature_ops(_: &mut Script, graph: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    Some(match name {
        "readPluginData" | "readAllPluginData" | "hasPluginData" => (|| {
            let id = text(op, "id")?;
            let found = node_entries(graph, &id);
            let field = plugin_field(&text(op, "field")?)?;
            Ok(match name {
                "readPluginData" => enc_opt(pd::read_plugin_data(found, field)),
                "readAllPluginData" => enc(&JsValue::Array(pd::read_all_plugin_data(found, field))),
                _ => pd::has_plugin_data(found, field.key).to_string(),
            })
        })(),
        "withPluginData" => (|| {
            let name = text(op, "field")?;
            let found = node(graph, op)?;
            let known = plugin_field(&name)?;
            let value = field_value(&name, field(op, "value"))?;
            let entries = found.plugin_data.value().map(Vec::as_slice);
            Ok(enc_entries(&pd::with_plugin_data(
                entries,
                known,
                value.as_ref(),
            )?))
        })(),
        "withAllPluginData" => (|| {
            let name = text(op, "field")?;
            let values = list(op, "values")?
                .iter()
                .map(|v| field_value(&name, Some(v)).map(|v| v.unwrap_or(JsValue::Undefined)))
                .collect::<R<Vec<JsValue>>>()?;
            let found = node(graph, op)?;
            let field = plugin_field(&name)?;
            let entries = found.plugin_data.value().map(Vec::as_slice);
            Ok(enc_entries(&pd::with_all_plugin_data(
                entries, field, &values,
            )?))
        })(),
        "withoutPluginData" => (|| {
            let found = node(graph, op)?;
            let keys = text_list(op, "fields")?
                .iter()
                .map(|n| plugin_field(&JsString::from(n.as_str())).map(|f| f.key))
                .collect::<R<Vec<&str>>>()?;
            let entries = found.plugin_data.value().map(Vec::as_slice);
            Ok(enc_entries(&pd::without_plugin_data(entries, &keys)?))
        })(),
        // statuses/
        "readStatusWorkflow" | "cachedStatusWorkflow" => Ok(enc(&graph.read_status_workflow())),
        "readStoredStatusWorkflow" => Ok(enc_opt(graph.read_stored_status_workflow())),
        "writeStatusWorkflow" => graph
            .write_status_workflow(given(op, "workflow").as_ref())
            .map(|()| UNDEFINED.into()),
        "shownStatusState" => node(graph, op).map(|n| enc_or_null(graph.shown_status_state(n))),
        "statusPlacement" => node(graph, op).map(|n| enc_str(graph.status_placement(n))),
        "effectiveStatus" => node(graph, op).map(|n| {
            graph
                .effective_status(n)
                .map_or_else(|| "null".into(), |s| enc_js(&s))
        }),
        // design-memory/
        "readDesignMemory" | "cachedDesignMemory" => Ok(enc_or_null(graph.read_design_memory())),
        "writeDesignMemory" => graph
            .write_design_memory(given(op, "memory").as_ref())
            .map(|()| UNDEFINED.into()),
        // behaviours/
        "hasBehaviour" => node(graph, op).map(|n| graph.has_behaviour(n).to_string()),
        "layerPath" => (|| {
            let root = text(op, "rootId")?;
            let id = text(op, "id")?;
            Ok(enc_js(&graph.layer_path(&root, &id)?))
        })(),
        "findLayerByPath" => (|| {
            let root = text(op, "rootId")?;
            let path = text(op, "path")?;
            Ok(graph
                .find_layer_by_path(&root, &path)?
                .map_or_else(|| UNDEFINED.into(), |id| enc_js(&id)))
        })(),
        "behaviourOwner" => node(graph, op).map(|n| {
            graph
                .behaviour_owner(n)
                .and_then(|o| o.id.value())
                .map_or_else(|| UNDEFINED.into(), enc_js)
        }),
        "readBehaviour" => node(graph, op).map(|n| enc_or_null(behaviours::read_behaviour(n))),
        "withBehaviour" => node(graph, op).and_then(|n| {
            behaviours::with_behaviour(n, given(op, "behaviour").as_ref()).map(|e| enc_entries(&e))
        }),
        // icons/
        "readIcon" => node(graph, op).map(|n| enc_or_null(icons::read_icon(n))),
        "acceptsContent" => node(graph, op).map(|n| icons::accepts_content(n).to_string()),
        "withIcon" => node(graph, op)
            .and_then(|n| icons::with_icon(n, given(op, "icon").as_ref()).map(|e| enc_entries(&e))),
        "iconNames" => (|| {
            let nodes: Vec<&SceneNode> = if field(op, "ids").is_none() {
                graph.nodes().collect()
            } else {
                let mut out = Vec::new();
                for id in text_list(op, "ids")? {
                    let id = JsString::from(id.as_str());
                    out.push(
                        graph
                            .node(&id)
                            .ok_or_else(|| invalid(format!("no node \"{id}\"")))?,
                    );
                }
                out
            };
            Ok(enc(&JsValue::Array(icons::icon_names(nodes))))
        })(),
        "readIconTint" => node(graph, op).map(|n| enc(&icons::read_icon_tint(n))),
        "withIconTint" => (|| {
            let paints = list(op, "paints")?
                .iter()
                .map(|p| {
                    let p = schema::plain(p);
                    schema::picklist(&p, &["fill", "stroke"])
                        .ok_or_else(|| invalid("\"paints\" must list \"fill\" and \"stroke\""))
                })
                .collect::<R<Vec<JsValue>>>()?;
            let found = node(graph, op)?;
            Ok(enc_entries(&icons::with_icon_tint(found, &paints)?))
        })(),
        // color/okhcl.ts
        "getNodeOkHCLPayloads" => {
            node(graph, op).map(|n| enc(&JsValue::Array(color::get_node_okhcl_payloads(n))))
        }
        "getFillOkHCL" | "getStrokeOkHCL" => node(graph, op).and_then(|n| {
            let kind = if name == "getFillOkHCL" {
                "fill"
            } else {
                "stroke"
            };
            Ok(enc_or_null(color::get_paint_okhcl(
                n,
                kind,
                num(op, "index")?,
            )))
        }),
        "clearNodeFillOkHCL" | "clearNodeStrokeOkHCL" => node(graph, op).and_then(|n| {
            let kind = if name == "clearNodeFillOkHCL" {
                "fill"
            } else {
                "stroke"
            };
            Ok(enc_entries(&color::clear_node_okhcl(
                n,
                kind,
                num(op, "index")?,
            )?))
        }),
        // figjam/
        "figJamTextSize" => node(graph, op).map(|n| enc_str(figjam::fig_jam_text_size(n))),
        "figJamTypeface" => node(graph, op)
            .map(|n| figjam::fig_jam_typeface(n).map_or_else(|| "null".into(), enc_str)),
        "figJamLineStyle" => {
            node(graph, op).and_then(|n| figjam::fig_jam_line_style(n).map(enc_str))
        }
        "stampIconGlyph" => (|| {
            let target = node(graph, op)?;
            let Some(JsValue::Object(mut icon)) = icons::read_icon(target) else {
                return Err(invalid("not an icon"));
            };
            let glyph = graph.icon_glyph(target, &mut locale_order)?;
            icon.insert("glyph", JsValue::string(&glyph));
            let data = icons::with_icon(target, Some(&JsValue::Object(icon)))?;
            let id = text(op, "id")?;
            graph.update_node(
                &id,
                NodePatch(vec![NodeField::Plugindata(Slot::Value(data))]),
            )?;
            Ok("null".into())
        })(),
        "createConnector" => (|| {
            let ends = node_fields(op, "ends")?;
            let mut start = None;
            let mut end = None;
            let (mut line_type, mut start_cap, mut end_cap) = (None, None, None);
            for f in ends.0 {
                match f {
                    NodeField::Connectorstart(Slot::Value(e)) => start = e,
                    NodeField::Connectorend(Slot::Value(e)) => end = e,
                    NodeField::Connectorlinetype(Slot::Value(t)) => line_type = Some(t),
                    NodeField::Connectorstartcap(Slot::Value(c)) => start_cap = Some(c),
                    NodeField::Connectorendcap(Slot::Value(c)) => end_cap = Some(c),
                    _ => {}
                }
            }
            let (Some(start), Some(end)) = (start, end) else {
                return Err(invalid("\"ends\" needs connectorStart and connectorEnd"));
            };
            let label = match field(op, "text") {
                None => None,
                Some(_) => Some(text(op, "text")?),
            };
            let props = match field(op, "fields") {
                None => NodePatch::default(),
                Some(_) => node_fields(op, "fields")?,
            };
            let parent = text(op, "parentId")?;
            let id = graph.create_connector(
                &parent,
                start,
                end,
                line_type,
                start_cap,
                end_cap,
                label.as_ref(),
                props,
            )?;
            Ok(enc_id(&id))
        })(),
        "layoutConnector" => (|| {
            let id = node(graph, op)?.id.value().cloned().unwrap_or_default();
            let keep = optional_bool(op, "keepBox")?.unwrap_or(false);
            let capture = optional_bool(op, "capture")?.unwrap_or(false);
            Ok(graph.layout_connector(&id, keep, capture)?.to_string())
        })(),
        "rescaleNodeTree" => (|| {
            let root = text(op, "rootId")?;
            let scale = num(op, "scale")?;
            graph.rescale_node_tree(&root, scale)?;
            Ok(UNDEFINED.into())
        })(),
        _ => return part_two(graph, name, op),
    })
}

// ---------------------------------------------------------------------------------------------
// Part 2 and the part-1b leftovers.

const AXES: &[&str] = &["HORIZONTAL", "VERTICAL"];
const SIZINGS: &[&str] = &["FIXED", "HUG", "FILL"];
const STYLE_KINDS: &[&str] = &["fill", "stroke", "text", "effect", "grid"];
const COLOR_SPACES: &[&str] = &["srgb", "display-p3"];
const FILL_MODES: &[&str] = &["fill", "transparent", "none"];
const LINE_STYLES: &[&str] = &["solid", "dashed", "none"];
const TEXT_SIZES: &[&str] = &["small", "medium", "large", "extraLarge", "huge"];
const TYPEFACES: &[&str] = &["simple", "bookish", "technical", "scribbled"];

/// `oneOf(op, key, options)`.
fn one_of(op: Op<'_>, key: &str, options: &[&'static str]) -> R<&'static str> {
    let value = text(op, key)?;
    options
        .iter()
        .find(|o| value == ***o)
        .copied()
        .ok_or_else(|| invalid(format!("\"{key}\" must be one of {}", options.join(", "))))
}

fn typeface(op: Op<'_>, key: &str) -> R<&'static str> {
    let value = text(op, key)?;
    TYPEFACES
        .iter()
        .find(|o| value == ***o)
        .copied()
        .ok_or_else(|| invalid(format!("\"{key}\" must be a FigJam typeface")))
}

fn color_name(op: Op<'_>) -> R<&'static str> {
    let names: Vec<&'static str> = figjam::fig_jam_color_names().collect();
    one_of(op, "color", &names)
}

/// `paintIndex(op)`: an integer.
fn paint_index(op: Op<'_>) -> R<f64> {
    let index = num(op, "index")?;
    if !index.is_finite() || index.fract() != 0.0 {
        return Err(invalid("\"index\" must be an integer"));
    }
    Ok(index)
}

/// `okhcl(op)`: `{h, c, l, a?}` with numbers.
fn okhcl(op: Op<'_>) -> R<color::OkHcl> {
    let Some(Json::Obj(entries)) = field(op, "color") else {
        return Err(invalid("\"color\" must be an object"));
    };
    let part = |key: &str| {
        entries
            .iter()
            .rev()
            .find(|(k, _)| k.iter().copied().eq(key.encode_utf16()))
            .map(|(_, v)| v)
    };
    let number = |key: &str| match part(key) {
        Some(Json::Num(n)) => Some(*n),
        _ => None,
    };
    let (Some(h), Some(c), Some(l)) = (number("h"), number("c"), number("l")) else {
        return Err(invalid("\"color\" needs numbers h, c and l"));
    };
    let a = match part("a") {
        None => None,
        Some(Json::Num(n)) => Some(*n),
        Some(_) => return Err(invalid("\"color.a\" must be a number")),
    };
    Ok(color::OkHcl { h, c, l, a })
}

/// `previewOptions(op)` as the object `sg_color` takes.
fn preview_options(op: Op<'_>) -> R<serde_json::Value> {
    let mut options = serde_json::Map::new();
    for key in ["colorSpace", "documentColorSpace"] {
        if field(op, key).is_some() {
            options.insert(key.into(), one_of(op, key, COLOR_SPACES)?.into());
        }
    }
    Ok(serde_json::Value::Object(options))
}

fn to_serde(value: &JsValue) -> serde_json::Value {
    match value {
        JsValue::Bool(b) => (*b).into(),
        JsValue::Number(n) => {
            serde_json::Number::from_f64(*n).map_or(serde_json::Value::Null, Into::into)
        }
        JsValue::String(s) => String::from_utf16_lossy(s).into(),
        JsValue::Array(items) => items.iter().map(to_serde).collect(),
        JsValue::Object(object) => object
            .iter()
            .map(|(k, v)| (String::from_utf16_lossy(k), to_serde(v)))
            .collect::<serde_json::Map<_, _>>()
            .into(),
        _ => serde_json::Value::Null,
    }
}

/// `encode(value)` of a JSON value from `sg_color`.
fn enc_serde(value: &serde_json::Value) -> String {
    use serde_json::Value as V;
    match value {
        V::Null => "null".into(),
        V::Bool(b) => b.to_string(),
        V::Number(n) => enc_num(n.as_f64().unwrap_or(f64::NAN)),
        V::String(s) => enc_str(s),
        V::Array(items) => format!(
            "[{}]",
            items.iter().map(enc_serde).collect::<Vec<_>>().join(",")
        ),
        V::Object(map) => format!(
            "{{{}}}",
            map.iter()
                .map(|(k, v)| format!("{}:{}", enc_str(k), enc_serde(v)))
                .collect::<Vec<_>>()
                .join(",")
        ),
    }
}

fn rgba(color: &scene_graph::types::Color) -> String {
    format!(
        "{{\"r\":{},\"g\":{},\"b\":{},\"a\":{}}}",
        enc_num(color.r),
        enc_num(color.g),
        enc_num(color.b),
        enc_num(color.a)
    )
}

fn color_from(value: &serde_json::Value) -> R<scene_graph::types::Color> {
    let channel = |key: &str| {
        value[key]
            .as_f64()
            .ok_or_else(|| format!("TypeError: no color channel {key}"))
    };
    Ok(scene_graph::types::Color {
        r: channel("r")?,
        g: channel("g")?,
        b: channel("b")?,
        a: channel("a")?,
    })
}

fn vector(v: (f64, f64)) -> String {
    format!("{{\"x\":{},\"y\":{}}}", enc_num(v.0), enc_num(v.1))
}

fn enc_outline(commands: &[polygon::OutlineCommand]) -> String {
    use polygon::OutlineCommand as C;
    let parts: Vec<String> = commands
        .iter()
        .map(|c| match c {
            C::M(x, y) => format!(
                "{{\"type\":\"M\",\"x\":{},\"y\":{}}}",
                enc_num(*x),
                enc_num(*y)
            ),
            C::L(x, y) => format!(
                "{{\"type\":\"L\",\"x\":{},\"y\":{}}}",
                enc_num(*x),
                enc_num(*y)
            ),
            C::C(p) => {
                let keys = ["x1", "y1", "x2", "y2", "x", "y"];
                let fields: Vec<String> = keys
                    .iter()
                    .zip(p)
                    .map(|(k, v)| format!("\"{k}\":{}", enc_num(*v)))
                    .collect();
                format!("{{\"type\":\"C\",{}}}", fields.join(","))
            }
            C::Z => "{\"type\":\"Z\"}".into(),
        })
        .collect();
    format!("[{}]", parts.join(","))
}

/// `a.localeCompare(b)` with V8's default (ICU root) collator.
const LINE_TYPES: &[&str] = &["STRAIGHT", "ELBOWED", "CURVED"];

/// The node's layout grid `grid`, by index.
fn layout_grid<'n>(op: Op<'_>, target: &'n SceneNode) -> R<&'n scene_graph::types::LayoutGrid> {
    let index = num(op, "grid")?;
    let integral = index.is_finite() && index.fract() == 0.0;
    let grid = if integral {
        let grids = target
            .layout_grids
            .value()
            .ok_or("TypeError: Cannot read properties of undefined (reading 'at')")?;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "checked integral"
        )]
        let found = (index >= 0.0).then(|| grids.get(index as usize)).flatten();
        found
    } else {
        None
    };
    grid.ok_or_else(|| {
        invalid(format!(
            "no layout grid {}",
            js_json::number_to_string(index)
        ))
    })
}

fn pt(p: connectors::Pt) -> String {
    vector((p.x, p.y))
}

fn enc_pieces(pieces: &[connectors::Piece]) -> String {
    let parts: Vec<String> = pieces
        .iter()
        .map(|p| {
            format!(
                "{{\"from\":{},\"to\":{},\"handleFrom\":{},\"handleTo\":{}}}",
                pt(p.from),
                pt(p.to),
                pt(p.handle_from),
                pt(p.handle_to)
            )
        })
        .collect();
    format!("[{}]", parts.join(","))
}

fn enc_route_end(end: &connectors::RouteEnd) -> String {
    let b = end.r#box.as_ref().map_or_else(
        || "null".to_string(),
        |b| {
            format!(
                "{{\"x\":{},\"y\":{},\"width\":{},\"height\":{}}}",
                enc_num(b.x),
                enc_num(b.y),
                enc_num(b.width),
                enc_num(b.height)
            )
        },
    );
    format!(
        "{{\"box\":{},\"point\":{},\"magnet\":{},\"cap\":{},\"outline\":{}}}",
        b,
        pt(end.point),
        enc_str(end.magnet.as_str()),
        end.cap
            .map_or_else(|| UNDEFINED.to_string(), |c| enc_str(c.as_str())),
        enc_num(end.outline)
    )
}

fn locale_order(a: &[u16], b: &[u16]) -> std::cmp::Ordering {
    match icu_collator::Collator::try_new(Default::default(), Default::default()) {
        Ok(collator) => collator.compare_utf16(a, b),
        Err(_) => a.cmp(b),
    }
}

fn ids(op: Op<'_>) -> R<Vec<JsString>> {
    Ok(text_list(op, "ids")?
        .iter()
        .map(|s| JsString::from(s.as_str()))
        .collect())
}

fn enc_id(id: &JsString) -> String {
    enc_js(id)
}

#[expect(
    clippy::too_many_lines,
    reason = "one arm per operation, as featureOps"
)]
fn part_two(graph: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    let g: &Graph = graph;
    Some(match name {
        "figJamTextSizeFields" => (|| {
            let size = one_of(op, "size", TEXT_SIZES)?;
            let face = match field(op, "typeface") {
                None => "simple",
                Some(_) => typeface(op, "typeface")?,
            };
            Ok(enc_patch(&figjam::fig_jam_text_size_fields(size, face)?))
        })(),
        "figJamTypefaceFields" => (|| {
            let face = typeface(op, "typeface")?;
            Ok(enc_patch(&figjam::fig_jam_typeface_fields(face, node(g, op)?)?))
        })(),
        "figJamLineStyleFields" => (|| {
            let target = node(g, op)?;
            let style = one_of(op, "style", LINE_STYLES)?;
            Ok(enc_patch(&figjam::fig_jam_line_style_fields(target, style)?))
        })(),
        "figJamLineColorFields" => (|| {
            let target = node(g, op)?;
            Ok(enc_patch(&figjam::fig_jam_line_color_fields(target, color_name(op)?)?))
        })(),
        "figJamShapePaint" => (|| {
            let shape = node(g, op)?;
            let label = match field(op, "labelId") {
                None => None,
                Some(_) => {
                    let id = text(op, "labelId")?;
                    Some(g.node(&id).ok_or_else(|| invalid(format!("no node \"{id}\"")))?)
                }
            };
            let name = color_name(op)?;
            let mode = one_of(op, "mode", FILL_MODES)?;
            let (shape, label) = figjam::fig_jam_shape_paint(shape, label, name, mode)?;
            Ok(format!("{{\"shape\":{},\"label\":{}}}", enc_patch(&shape), enc_patch(&label)))
        })(),
        "setNodeFillOkHCL" | "setNodeStrokeOkHCL" => (|| {
            let target = node(g, op)?;
            let index = paint_index(op)?;
            let okhcl = okhcl(op)?;
            let space = match field(op, "colorSpace") {
                None => None,
                Some(_) => Some(one_of(op, "colorSpace", COLOR_SPACES)?.to_string()),
            };
            let fill = name == "setNodeFillOkHCL";
            let method = "TypeError: Cannot read properties of undefined (reading 'map')";
            let count = if fill {
                target.fills.value().ok_or(method)?.len()
            } else {
                target.strokes.value().ok_or(method)?.len()
            };
            let mut to_rgba = |c: color::OkHcl| {
                sg_color::okhcl_to_rgba(to_serde(&c.to_js()), space.clone())
                    .and_then(|v| color_from(&v))
            };
            let kind = if fill { "fill" } else { "stroke" };
            let set = color::set_node_okhcl(target, kind, count, index, okhcl, &mut to_rgba)?;
            // Bounds were checked, so `index` is a whole number in range.
            let at = index as usize;
            let paints = if fill {
                let mut fills = target.fills.value().cloned().unwrap_or_default();
                if let Some(paint) = fills.get_mut(at) {
                    paint.opacity = set.color.a;
                    paint.color = set.color;
                }
                NodeField::Fills(Slot::Value(fills))
            } else {
                let mut strokes = target.strokes.value().cloned().unwrap_or_default();
                if let Some(paint) = strokes.get_mut(at) {
                    paint.opacity = set.color.a;
                    paint.color = set.color;
                }
                NodeField::Strokes(Slot::Value(strokes))
            };
            Ok(enc_patch(&NodePatch(vec![
                paints,
                NodeField::Plugindata(Slot::Value(set.plugin_data)),
            ])))
        })(),
        "resolveNodeFillColor" | "resolveNodeStrokeColor" => (|| {
            let target = node(g, op)?;
            let index = paint_index(op)?;
            let options = preview_options(op)?;
            let fill = name == "resolveNodeFillColor";
            let kind = if fill { "fill" } else { "stroke" };
            if let Some(payload) = color::get_paint_okhcl(target, kind, index) {
                let okhcl = schema::member(&payload, "color").cloned().unwrap_or(JsValue::Undefined);
                return sg_color::resolve_ok_hcl_for_preview(to_serde(&okhcl), Some(options))
                    .map(|v| enc_serde(&v));
            }
            let missing = "TypeError: Cannot read properties of undefined (reading 'color')";
            let at = usize::try_from(index as i64).map_err(|_| missing.to_string())?;
            let color = if fill {
                target.fills.value().and_then(|f| f.get(at)).map(|p| p.color.clone())
            } else {
                target.strokes.value().and_then(|s| s.get(at)).map(|p| p.color.clone())
            }
            .ok_or(missing)?;
            let value = serde_json::json!({"r": color.r, "g": color.g, "b": color.b, "a": color.a});
            sg_color::resolve_rgba_for_preview(value, Some(options)).map(|v| enc_serde(&v))
        })(),
        "readWebCitation" => node(g, op).map(|n| {
            enc_or_null(pd::read_web_citation(n.plugin_data.value().map(Vec::as_slice)))
        }),
        "withWebCitation" => (|| {
            let target = node(g, op)?;
            let citation = given(op, "citation");
            let entries = target.plugin_data.value().map(Vec::as_slice);
            Ok(match pd::with_web_citation(entries, citation.as_ref())? {
                None => "null".into(),
                Some(list) => enc_entries(&list),
            })
        })(),
        "aspectRatioLockEditable" => node(g, op).map(|n| g.aspect_ratio_lock_editable(n).to_string()),
        "enforcedAspectRatio" => {
            node(g, op).map(|n| layout::enforced_aspect_ratio(n).map_or_else(|| "null".into(), enc_num))
        }
        "recapturedAspectRatio" => (|| {
            let target = node(g, op)?;
            let (w, h) = (num(op, "width")?, num(op, "height")?);
            Ok(enc_patch(&layout::recaptured_aspect_ratio(target, w, h)))
        })(),
        "layoutSizing" => (|| {
            let target = node(g, op)?;
            Ok(enc_str(g.layout_sizing(target, one_of(op, "axis", AXES)?)))
        })(),
        "layoutSizingOptions" => node(g, op).map(|n| {
            let options: Vec<String> = g.layout_sizing_options(n).into_iter().map(enc_str).collect();
            format!("[{}]", options.join(","))
        }),
        "layoutSizingError" => (|| {
            let target = node(g, op)?;
            let value = one_of(op, "value", SIZINGS)?;
            Ok(g.layout_sizing_error(target, value).map_or_else(|| UNDEFINED.into(), enc_str))
        })(),
        "layoutSizingUpdates" => (|| {
            let target = node(g, op)?;
            let axis = one_of(op, "axis", AXES)?;
            let value = one_of(op, "value", SIZINGS)?;
            Ok(enc_patch(&g.layout_sizing_updates(target, axis, value)))
        })(),
        "attachedConnectors" => ids(op).map(|ids| enc_ids(&g.attached_connectors(&ids))),
        "connectorsAffectedBy" => ids(op).map(|ids| enc_ids(&g.connectors_affected_by(&ids))),
        "connectorSublayers" => node(g, op).map(|n| match g.connector_sublayers(n) {
            None => "null".into(),
            Some(l) => format!(
                "{{\"line\":{},\"labelBackground\":{},\"label\":{}}}",
                enc_id(&l.line),
                enc_id(&l.label_background),
                enc_id(&l.label)
            ),
        }),
        "labelledConnector" => {
            node(g, op).map(|n| g.labelled_connector(n).map_or_else(|| "null".into(), |id| enc_id(&id)))
        }
        "connectorLineStyle" => (|| {
            let ([r, gr, b, a], weight, dashed) = connectors::connector_line_style(node(g, op)?)?;
            let color = scene_graph::types::Color { r, g: gr, b, a };
            Ok(format!(
                "{{\"color\":{},\"weight\":{},\"dashed\":{dashed}}}",
                rgba(&color),
                enc_num(weight)
            ))
        })(),
        "polygonCorners" => node(g, op).map(|n| {
            let parts: Vec<String> = polygon::polygon_corners(n)
                .iter()
                .map(|c| {
                    format!(
                        "{{\"vertex\":{},\"incoming\":{},\"outgoing\":{},\"turn\":{},\"radius\":{},\"extent\":{}}}",
                        vector(c.vertex),
                        vector(c.incoming),
                        vector(c.outgoing),
                        enc_num(c.turn),
                        enc_num(c.radius),
                        enc_num(c.extent)
                    )
                })
                .collect();
            format!("[{}]", parts.join(","))
        }),
        "polygonOutline" => node(g, op).map(|n| enc_outline(&polygon::polygon_outline(n))),
        "outlineSVGPath" => node(g, op).map(|n| {
            let commands = polygon::polygon_outline(n);
            enc_str(&polygon::outline_svg_path(&commands, &mut polygon::round_hundredths))
        }),
        "sharedStyleRefKey" => (|| {
            let kind = one_of(op, "kind", STYLE_KINDS)?;
            Ok(shared_styles::shared_style_ref_key(kind).map_or_else(|| UNDEFINED.into(), enc_str))
        })(),
        "sharedStyleLayers" => {
            let parts: Vec<String> = g
                .shared_style_layers()
                .iter()
                .map(|(source, layer)| format!("[{},{}]", enc_id(source), enc_id(layer)))
                .collect();
            Ok(format!("[{}]", parts.join(",")))
        }
        "getSharedStyles" => (|| {
            let kind = one_of(op, "kind", STYLE_KINDS)?;
            let mut compare = |a: &Field<JsString>, b: &Field<JsString>| {
                let empty = JsString::default();
                locale_order(&a.value().unwrap_or(&empty).0, &b.value().unwrap_or(&empty).0)
            };
            let parts: Vec<String> = g
                .get_shared_styles(kind, &mut compare)
                .iter()
                .map(|s| {
                    format!(
                        "{{\"id\":{},\"nodeId\":{},\"name\":{},\"type\":{}}}",
                        enc_id(&s.id),
                        enc_id(&s.node_id),
                        s.name.value().map_or_else(|| UNDEFINED.into(), enc_js),
                        enc_str(s.type_)
                    )
                })
                .collect();
            Ok(format!("[{}]", parts.join(",")))
        })(),
        "rangeFontStyle" => (|| {
            let target = node(g, op)?;
            let at = num(op, "run")?;
            let integer = at.is_finite() && at.fract() == 0.0;
            let runs = target.style_runs.value();
            if integer && runs.is_none() {
                return Err("TypeError: Cannot read properties of undefined (reading 'at')".into());
            }
            let found = runs
                .filter(|_| integer && at >= 0.0)
                .and_then(|r| r.get(at as usize))
                .ok_or_else(|| invalid(format!("no style run {}", js_json::number_to_string(at))))?;
            Ok(match shared_styles::range_font_style(target, &found.style) {
                Field::Value(Some(style)) => enc_js(&style),
                Field::Value(None) => "null".into(),
                _ => UNDEFINED.into(),
            })
        })(),
        "createResizeSnapshot" => (|| {
            let snapshot = resize::create_resize_snapshot(node(g, op)?)?;
            Ok(enc_patch(&resize::snapshot_fields(&snapshot)))
        })(),
        "collectResizeDescendants" => (|| {
            let root = text(op, "rootId")?;
            Ok(match g.collect_resize_descendants(&root)? {
                None => "null".into(),
                Some(snapshots) => {
                    let parts: Vec<String> = snapshots
                        .iter()
                        .map(|(id, s)| format!("[{},{}]", enc_id(id), enc_patch(&resize::snapshot_fields(s))))
                        .collect();
                    format!("[{}]", parts.join(","))
                }
            })
        })(),
        "computeConstrainedResizeChanges" => (|| {
            let root_id = text(op, "rootId")?;
            let root = g
                .node(&root_id)
                .ok_or_else(|| invalid(format!("no node \"{root_id}\"")))?;
            let after = (num(op, "width")?, num(op, "height")?);
            let size = |f: &Field<f64>| f.value().copied().unwrap_or(f64::NAN);
            let before = (size(&root.width), size(&root.height));
            let originals = g.collect_resize_descendants(&root_id)?.unwrap_or_default();
            let changes = g.compute_constrained_resize_changes(&root_id, before, after, &originals)?;
            let parts: Vec<String> = changes
                .iter()
                .map(|(id, fields)| format!("[{},{}]", enc_id(id), enc_patch(fields)))
                .collect();
            Ok(format!("[{}]", parts.join(",")))
        })(),
        "shapeGeometryChanges" => (|| {
            let target = node(g, op)?;
            let (w, h) = (num(op, "width")?, num(op, "height")?);
            Ok(enc_patch(&resize::shape_geometry_changes(target, w, h)?))
        })(),
        "layoutGridCount" => (|| {
            let target = node(g, op)?;
            Ok(enc_num(layout::layout_grid_count(layout_grid(op, target)?)))
        })(),
        "layoutGuideSections" => (|| {
            let target = node(g, op)?;
            let parts: Vec<String> = layout::layout_guide_sections(target, layout_grid(op, target)?)
                .iter()
                .map(|s| {
                    format!(
                        "{{\"axis\":\"{}\",\"start\":{},\"end\":{}}}",
                        s.axis,
                        enc_num(s.start),
                        enc_num(s.end)
                    )
                })
                .collect();
            Ok(format!("[{}]", parts.join(",")))
        })(),
        "layoutGuideLines" => (|| {
            let target = node(g, op)?;
            let parts: Vec<String> = layout::layout_guide_lines(target, layout_grid(op, target)?)
                .iter()
                .map(|(axis, at)| format!("{{\"axis\":\"{axis}\",\"position\":{}}}", enc_num(*at)))
                .collect();
            Ok(format!("[{}]", parts.join(",")))
        })(),
        "iconGlyph" => (|| Ok(enc_str(&g.icon_glyph(node(g, op)?, &mut locale_order)?)))(),
        "isIconModified" => {
            (|| Ok(g.is_icon_modified(node(g, op)?, &mut locale_order)?.to_string()))()
        }
        "connectorRoute" => (|| {
            let Some(route) = g.connector_route(node(g, op)?)? else {
                return Ok("null".into());
            };
            Ok(format!(
                "{{\"sides\":[{},{}],\"start\":{},\"end\":{},\"pieces\":{}}}",
                enc_str(route.sides.0.as_str()),
                enc_str(route.sides.1.as_str()),
                enc_route_end(&route.start),
                enc_route_end(&route.end),
                enc_pieces(&route.pieces)
            ))
        })(),
        "routeConnector" => (|| {
            let Some(route) = g.connector_route(node(g, op)?)? else {
                return Ok("null".into());
            };
            let line_type = one_of(op, "lineType", LINE_TYPES)?;
            let units: Vec<u16> = line_type.encode_utf16().collect();
            let line_type = scene_graph::types::ConnectorLineType::from_units(&units);
            let weight = num(op, "strokeWeight")?;
            let pieces = connectors::route_connector(line_type, &route.start, &route.end, weight, &route.controls)?;
            Ok(enc_pieces(&pieces))
        })(),
        "hitsConnectorLine" => (|| {
            let target = node(g, op)?;
            let pad = match field(op, "pad") {
                None => 0.0,
                Some(_) => num(op, "pad")?,
            };
            Ok(g.hits_connector_line(target, num(op, "x")?, num(op, "y")?, pad)?.to_string())
        })(),
        "isRescalable" => node(g, op).map(|n| scaling::is_rescalable(n).to_string()),
        "rescaleSubtree" => (|| {
            let root = node(g, op)?;
            let id = root.id.value().cloned().unwrap_or_default();
            Ok(enc_ids(&g.rescale_subtree(&id)))
        })(),
        "scaleNodeChanges" => (|| {
            let target = node(g, op)?;
            let scale = num(op, "scale")?;
            let position = optional_bool(op, "scalePosition")?.unwrap_or(false);
            Ok(enc_patch(&scaling::scale_node_changes(target, scale, position)?))
        })(),
        "rescaleNodeTreeChanges" => (|| {
            let root = node(g, op)?;
            let id = root.id.value().cloned().unwrap_or_default();
            let scale = num(op, "scale")?;
            let changes = g.rescale_node_tree_changes(&g.rescale_subtree(&id), &id, scale)?;
            let parts: Vec<String> = changes
                .iter()
                .map(|(id, fields)| format!("[{},{}]", enc_id(id), enc_patch(fields)))
                .collect();
            Ok(format!("[{}]", parts.join(",")))
        })(),
        "assertRescaleFactor" => num(op, "scale")
            .and_then(scaling::assert_rescale_factor)
            .map(|()| UNDEFINED.into()),
        "behaviourProperties" => {
            node(g, op).map(|n| enc_ids(g.behaviour_properties(n).iter().map(|d| &d.id)))
        }
        "missingBindings" => node(g, op).map(|n| match behaviours::read_behaviour(n) {
            None => "null".into(),
            Some(behaviour) => {
                let ids: Vec<String> = g.missing_bindings(n, &behaviour).into_iter().map(enc_str).collect();
                format!("[{}]", ids.join(","))
            }
        }),
        "styleDetachmentChanges" => (|| {
            let target = node(g, op)?;
            let changes = node_fields(op, "changes")?;
            Ok(enc_patch(&shared_styles::style_detachment_changes(target, &changes)))
        })(),
        _ => return None,
    })
}

/// Port of `runFeaturesScript` (`features.ts:658`).
pub fn run_features_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, feature_ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn results(script: &str) -> String {
        let out = run_features_script(script.into()).unwrap_or_default();
        let end = out.find(",\"events\"").unwrap_or(out.len());
        out[..end].to_owned()
    }

    #[test]
    fn a_document_without_a_workflow_reads_the_handoff_preset() {
        let out = results(r#"[{"op":"readStoredStatusWorkflow"},{"op":"readDesignMemory"}]"#);
        assert_eq!(
            out,
            r#"{"results":[{"ok":{"$undefined":true}},{"ok":null}]"#
        );
        let out = results(r#"[{"op":"readStatusWorkflow"}]"#);
        assert!(out.contains(r#""preset":"handoff""#), "{out}");
    }

    #[test]
    fn a_written_status_shows_on_a_frame_on_the_page() {
        let out = results(
            r#"[{"op":"createNode","type":"FRAME","parent":"0:2","overrides":{"status":"completed"}},{"op":"effectiveStatus","id":"0:3"},{"op":"statusPlacement","id":"0:3"},{"op":"statusPlacement","id":"0:2"}]"#,
        );
        assert_eq!(
            out,
            r#"{"results":[{"ok":"0:3"},{"ok":"completed"},{"ok":"ok"},{"ok":"type"}]"#
        );
    }

    #[test]
    fn errors_name_the_argument() {
        let out = results(
            r#"[{"op":"readIcon"},{"op":"readIcon","id":"x"},{"op":"readPluginData","id":"0:1","field":"nope"}]"#,
        );
        assert_eq!(
            out,
            r#"{"results":[{"error":"InvalidOp: \"id\" must be a string"},{"error":"InvalidOp: no node \"x\""},{"error":"InvalidOp: unknown plugin-data field \"nope\""}]"#
        );
    }
}
