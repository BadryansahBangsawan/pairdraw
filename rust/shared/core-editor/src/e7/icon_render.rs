//! `icons/render.ts` for the E7 driver: `placeIcon` and `swapIcon` (with the private
//! `addPath`, `recordIcon`, `scaledPaths`, `fitPaths`, `iconColor` and the path stroke helpers),
//! on the scene-graph icon, resize and vector-network ports. The icon provider stays the host's
//! network service: the driver hands icon data in through `editorCreate`'s `icons` table.

use indexmap::IndexMap;
use js_json::Json;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::icons::{read_icon, read_icon_tint, with_icon, with_icon_tint};
use scene_graph::scene::resize::{
    create_resize_snapshot, layout_constrained_child_rect, scaled_geometry_changes,
};
use scene_graph::types::{
    Color, ConstraintType, Field, Fill, FillType, JsString, NodeField, NodePatch, Slot, Stroke,
    StrokeCap, StrokeJoin, VectorNetwork,
};

use crate::R;
use crate::patch;

/// `IconPath` (`icons/types.ts:4`): one path of an icon.
#[derive(Clone, Debug)]
pub struct IconPath {
    pub vector_network: VectorNetwork,
    pub fill: Option<String>,
    pub fill_opacity: f64,
    pub stroke: Option<String>,
    pub stroke_width: f64,
    pub stroke_cap: String,
    pub stroke_join: String,
}

/// `IconData` (`icons/types.ts:18`): the paths an icon set serves for one name.
#[derive(Clone, Debug)]
pub struct IconData {
    pub prefix: String,
    pub name: String,
    pub width: f64,
    pub paths: Vec<IconPath>,
    pub options: Option<JsValue>,
}

impl IconData {
    /// Whether the icon draws anything: `loadBoundIcons` skips one with no paths.
    pub fn has_paths(&self) -> bool {
        !self.paths.is_empty()
    }
}

fn json_text(value: Option<&Json>) -> Option<String> {
    match value {
        Some(Json::Str(units)) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

fn json_num(value: Option<&Json>) -> Option<f64> {
    match value {
        Some(Json::Num(number)) => Some(*number),
        _ => None,
    }
}

fn json_field<'a>(entries: &'a [(Vec<u16>, Json)], key: &str) -> Option<&'a Json> {
    let wanted: Vec<u16> = key.encode_utf16().collect();
    entries
        .iter()
        .find(|(name, _)| *name == wanted)
        .map(|(_, value)| value)
}

/// A `vectorNetwork` from the driver's JSON, through the typed node-field decoder.
pub(crate) fn decode_network(value: &Json) -> R<VectorNetwork> {
    let entries = vec![(
        "icon".encode_utf16().collect::<Vec<u16>>(),
        Json::Obj(vec![(
            "vectorNetwork".encode_utf16().collect(),
            value.clone(),
        )]),
    )];
    let fields = sg_script::read::node_fields(&entries, "icon")?;
    match fields.0.into_iter().next() {
        Some(NodeField::Vectornetwork(Slot::Value(Some(network)))) => Ok(network),
        _ => Err("InvalidOp: \"vectorNetwork\" must be a vector network".to_owned()),
    }
}

/// `parseIconData`: one entry of the driver's `icons` table.
pub fn parse_icon_data(value: &Json) -> R<IconData> {
    let Json::Obj(entries) = value else {
        return Err("InvalidOp: an icon must be an object".to_owned());
    };
    let bad = |what: &str| format!("InvalidOp: an icon's \"{what}\" is invalid");
    let text = |key: &str| json_text(json_field(entries, key)).ok_or_else(|| bad(key));
    let prefix = text("prefix")?;
    let name = text("name")?;
    let width = json_num(json_field(entries, "width")).ok_or_else(|| bad("width"))?;
    if json_num(json_field(entries, "height")).is_none() {
        return Err(bad("height"));
    }
    let paths = match json_field(entries, "paths") {
        Some(Json::Arr(items)) => items,
        _ => return Err(bad("paths")),
    };
    let mut parsed = Vec::with_capacity(paths.len());
    for path in paths {
        let Json::Obj(path) = path else {
            return Err(bad("paths"));
        };
        let path_text = |key: &str| json_text(json_field(path, key)).ok_or_else(|| bad(key));
        let vector_network =
            decode_network(json_field(path, "vectorNetwork").ok_or_else(|| bad("vectorNetwork"))?)?;
        let fill = match json_field(path, "fill") {
            Some(Json::Str(units)) => Some(String::from_utf16_lossy(units)),
            Some(Json::Null) | None => None,
            Some(_) => return Err(bad("fill")),
        };
        let stroke = match json_field(path, "stroke") {
            Some(Json::Str(units)) => Some(String::from_utf16_lossy(units)),
            Some(Json::Null) | None => None,
            Some(_) => return Err(bad("stroke")),
        };
        let fill_opacity = match json_field(path, "fillOpacity") {
            None => 1.0,
            Some(value) => json_num(Some(value)).ok_or_else(|| bad("fillOpacity"))?,
        };
        parsed.push(IconPath {
            vector_network,
            fill,
            fill_opacity,
            stroke,
            stroke_width: json_num(json_field(path, "strokeWidth"))
                .ok_or_else(|| bad("strokeWidth"))?,
            stroke_cap: path_text("strokeCap")?,
            stroke_join: path_text("strokeJoin")?,
        });
    }
    let options = json_field(entries, "options").and_then(|value| js_value::from_json(value).ok());
    Ok(IconData {
        prefix,
        name,
        width,
        paths: parsed,
        options,
    })
}

/// `editorCreate`'s `icons`: the set names the driver's scripts draw.
pub fn parse_icons(value: Option<&Json>) -> R<IndexMap<JsString, IconData>> {
    let entries = match value {
        None => return Ok(IndexMap::new()),
        Some(Json::Obj(entries)) => entries,
        Some(_) => return Err("InvalidOp: \"icons\" must be an object".to_owned()),
    };
    let mut icons = IndexMap::new();
    for (name, data) in entries {
        icons.insert(JsString(name.clone()), parse_icon_data(data)?);
    }
    Ok(icons)
}

fn string(text: &str) -> JsString {
    JsString(text.encode_utf16().collect())
}

/// `parseColor(value)`: a CSS color as the scene color, or black when it is not one.
fn color_text(value: &str) -> R<Color> {
    let parsed = sg_color::parse_color(value.to_owned(), None)?;
    let channel = |key: &str| parsed.get(key).and_then(serde_json::Value::as_f64);
    Ok(Color {
        r: channel("r").unwrap_or(f64::NAN),
        g: channel("g").unwrap_or(f64::NAN),
        b: channel("b").unwrap_or(f64::NAN),
        a: channel("a").unwrap_or(f64::NAN),
    })
}

/// `solid(color, opacity)`: a `SOLID` fill as the icon imports write one.
fn solid(color: &Color, opacity: f64) -> Fill {
    Fill {
        opacity,
        visible: true,
        type_: FillType::Solid,
        ..core_html_import::style::solid_fill(color.clone())
    }
}

fn cap(value: &str) -> StrokeCap {
    match value {
        "round" => StrokeCap::Round,
        "square" => StrokeCap::Square,
        _ => StrokeCap::None,
    }
}

fn join(value: &str) -> StrokeJoin {
    match value {
        "round" => StrokeJoin::Round,
        "bevel" => StrokeJoin::Bevel,
        _ => StrokeJoin::Miter,
    }
}

/// `createPathStroke` (`icons/path-style.ts:18`).
fn path_stroke(path: &IconPath, color: &Color) -> Stroke {
    Stroke {
        opacity: 1.0,
        visible: true,
        join: Field::Value(join(&path.stroke_join)),
        cap: Field::Value(cap(&path.stroke_cap)),
        ..core_html_import::style::solid_stroke(
            color.clone(),
            path.stroke_width,
            scene_graph::types::SceneNodeStrokeAlign::Center,
        )
    }
}

/// `iconPlay`'s paint: `currentColor` becomes `color` and is tinted, anything else parses.
fn paint(value: &str, kind: &str, tint: &mut Vec<JsValue>, color: &Color) -> R<Color> {
    if value == "currentColor" {
        tint.push(JsValue::String(kind.encode_utf16().collect()));
        return Ok(color.clone());
    }
    color_text(value)
}

/// `withIconTint(node, tint)` for a new vector: its plugin data with the tinted paints.
fn tint_plugin_data(
    node: &scene_graph::types::SceneNode,
    tint: &[JsValue],
) -> R<Vec<scene_graph::types::PluginDataEntry>> {
    with_icon_tint(node, tint).map_err(|error| format!("{error:?}"))
}

/// `addPath`: one path of an icon as a vector filling the icon's box.
fn add_path(
    g: &mut Graph,
    frame_id: &JsString,
    path: &IconPath,
    size: f64,
    color: &Color,
) -> R<()> {
    let mut tint = Vec::new();
    let fills = match &path.fill {
        Some(value) if !value.is_empty() => {
            let value = value.clone();
            vec![solid(
                &paint(&value, "fill", &mut tint, color)?,
                path.fill_opacity,
            )]
        }
        None | Some(_) => Vec::new(),
    };
    let vector = g.create_node(
        "VECTOR",
        frame_id,
        &patch(vec![
            NodeField::Name(Slot::Value(string("path"))),
            NodeField::X(Slot::Value(0.0)),
            NodeField::Y(Slot::Value(0.0)),
            NodeField::Width(Slot::Value(size)),
            NodeField::Height(Slot::Value(size)),
            NodeField::Vectornetwork(Slot::Value(Some(path.vector_network.clone()))),
            NodeField::Horizontalconstraint(Slot::Value(ConstraintType::Scale)),
            NodeField::Verticalconstraint(Slot::Value(ConstraintType::Scale)),
            NodeField::Fills(Slot::Value(fills)),
        ]),
    )?;
    if let Some(value) = &path.stroke
        && !value.is_empty()
    {
        let value = value.clone();
        let stroke = path_stroke(path, &paint(&value, "stroke", &mut tint, color)?);
        let cap = cap(&path.stroke_cap);
        let join = join(&path.stroke_join);
        g.update_node(
            &vector,
            patch(vec![
                NodeField::Strokes(Slot::Value(vec![stroke])),
                NodeField::Strokecap(Slot::Value(cap)),
                NodeField::Strokejoin(Slot::Value(join)),
            ]),
        )?;
    }
    if !tint.is_empty()
        && let Some(painted) = g.node(&vector).cloned()
    {
        let entries = tint_plugin_data(&painted, &tint)?;
        g.update_node(
            &vector,
            patch(vec![NodeField::Plugindata(Slot::Value(entries))]),
        )?;
    }
    Ok(())
}

/// `iconLayerName(name)`: what follows the first `:`.
fn icon_layer_name(name: &str) -> String {
    name.split_once(':')
        .map_or_else(|| name.to_owned(), |(_, rest)| rest.to_owned())
}

/// `isPlacedIconName(layerName, name)`.
fn is_placed_icon_name(layer_name: &str, name: &str) -> bool {
    layer_name == icon_layer_name(name) || layer_name == format!("Icon / {name}")
}

/// `recordIcon`: writes the icon name, glyph and options on the frame's plugin data.
fn record_icon(g: &mut Graph, frame_id: &JsString, name: &str, options: Option<&JsValue>) -> R<()> {
    let Some(frame) = g.node(frame_id).cloned() else {
        return Ok(());
    };
    let glyph = g.icon_glyph(&frame, &mut |a, b| a.cmp(b))?;
    let mut icon = js_value::JsObject::new();
    icon.insert("name", JsValue::String(string(name).0));
    icon.insert("glyph", JsValue::String(string(&glyph).0));
    if let Some(options) = options.filter(|options| js_value::ops::truthy(options)) {
        icon.insert("options", options.clone());
    }
    let value = JsValue::Object(icon);
    let entries = with_icon(&frame, Some(&value)).map_err(|error| format!("{error:?}"))?;
    g.update_node(
        frame_id,
        patch(vec![NodeField::Plugindata(Slot::Value(entries))]),
    )
}

/// `placeIcon`: an icon as a frame of vector paths that keeps the icon's name.
pub fn place_icon(
    g: &mut Graph,
    parent: &JsString,
    icon: &IconData,
    size: f64,
    color: &Color,
    overrides: &NodePatch,
    identity: bool,
) -> R<JsString> {
    let name = format!("{}:{}", icon.prefix, icon.name);
    let frame_name = if identity {
        icon_layer_name(&name)
    } else {
        icon.name.clone()
    };
    let mut fields = vec![
        NodeField::Name(Slot::Value(string(&frame_name))),
        NodeField::Width(Slot::Value(size)),
        NodeField::Height(Slot::Value(size)),
        NodeField::Fills(Slot::Value(Vec::new())),
    ];
    for field in &overrides.0 {
        fields.retain(|existing| existing.name() != field.name());
        fields.push(field.clone());
    }
    let frame_id = g.create_node("FRAME", parent, &patch(fields))?;
    for path in &icon.paths {
        add_path(g, &frame_id, path, size, color)?;
    }
    if identity {
        record_icon(g, &frame_id, &name, icon.options.as_ref())?;
    }
    Ok(frame_id)
}

/// `iconColor`: the color an icon's tinted paths have, or null when none takes it.
pub(super) fn icon_color(g: &Graph, frame: &scene_graph::types::SceneNode) -> Option<Color> {
    let frame_id = frame.id.value().cloned().unwrap_or_default();
    for id in g.get_children(&frame_id) {
        let Some(path) = g.node(&id) else { continue };
        let tint = read_icon_tint(path);
        let has = |kind: &str| match &tint {
            JsValue::Array(items) => items.iter().any(|item| match item {
                JsValue::String(units) => String::from_utf16_lossy(units) == kind,
                _ => false,
            }),
            _ => false,
        };
        if has("fill")
            && let Some(fill) = path.fills.value().and_then(|fills| fills.first())
        {
            return Some(fill.color.clone());
        }
        if has("stroke")
            && let Some(stroke) = path.strokes.value().and_then(|strokes| strokes.first())
        {
            return Some(stroke.color.clone());
        }
    }
    None
}

/// `fitPaths`: stretches paths drawn in a `size` square to their frame, as a resize would.
fn fit_paths(g: &mut Graph, frame_id: &JsString, size: f64) -> R<()> {
    let Some(frame) = g.node(frame_id).cloned() else {
        return Ok(());
    };
    let (frame_width, frame_height) = (
        frame.width.value().copied().unwrap_or(0.0),
        frame.height.value().copied().unwrap_or(0.0),
    );
    if frame_width == size && frame_height == size {
        return Ok(());
    }
    for id in g.get_children(frame_id) {
        let Some(path) = g.node(&id).cloned() else {
            continue;
        };
        let (x, y, width, height) = layout_constrained_child_rect(
            (
                path.x.value().copied().unwrap_or(0.0),
                path.y.value().copied().unwrap_or(0.0),
                path.width.value().copied().unwrap_or(0.0),
                path.height.value().copied().unwrap_or(0.0),
            ),
            (size, size),
            (frame_width, frame_height),
            Some(ConstraintType::Scale),
            Some(ConstraintType::Scale),
            None,
            None,
        );
        let snapshot = create_resize_snapshot(&path)?;
        let mut fields = vec![
            NodeField::X(Slot::Value(x)),
            NodeField::Y(Slot::Value(y)),
            NodeField::Width(Slot::Value(width)),
            NodeField::Height(Slot::Value(height)),
        ];
        fields.extend(scaled_geometry_changes(
            &snapshot,
            path.width.value().copied().unwrap_or(0.0),
            path.height.value().copied().unwrap_or(0.0),
            width,
            height,
        )?);
        g.update_node(&id, patch(fields))?;
    }
    Ok(())
}

/// `swapIcon`: draws `icon` in an icon's frame, keeping its position and color.
pub fn swap_icon(g: &mut Graph, frame_id: &JsString, icon: &IconData) -> R<()> {
    let Some(frame) = g.node(frame_id).cloned() else {
        return Ok(());
    };
    let Some(previous) = read_icon(&frame) else {
        return Ok(());
    };
    let color = icon_color(g, &frame).unwrap_or(core_html_import::style::BLACK);
    let size = icon.width;
    for child in g.get_children(frame_id) {
        g.delete_node(&child)?;
    }
    let name = format!("{}:{}", icon.prefix, icon.name);
    let previous_name = match &previous {
        JsValue::Object(entries) => entries
            .iter()
            .find(|(key, _)| *key == "name".encode_utf16().collect::<Vec<u16>>())
            .and_then(|(_, value)| match value {
                JsValue::String(units) => Some(String::from_utf16_lossy(units)),
                _ => None,
            }),
        _ => None,
    };
    let layer_name = frame
        .name
        .value()
        .map(|name| String::from_utf16_lossy(&name.0))
        .unwrap_or_default();
    let swapped_name =
        if previous_name.is_some_and(|previous| is_placed_icon_name(&layer_name, &previous)) {
            icon_layer_name(&name)
        } else {
            layer_name
        };
    g.update_node(
        frame_id,
        patch(vec![NodeField::Name(Slot::Value(string(&swapped_name)))]),
    )?;
    for path in &icon.paths {
        add_path(g, frame_id, path, size, &color)?;
    }
    fit_paths(g, frame_id, size)?;
    record_icon(g, frame_id, &name, icon.options.as_ref())
}
