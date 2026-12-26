//! Generated frames (`SHAPE_WITH_TEXT`, `STICKY`, `CONNECTOR`), annotations, status,
//! canvas guides, and plugin data helpers for `sceneNodeToKiwi`.

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::plugin_data::{fields as pd_fields, has_plugin_data, with_plugin_data};
use scene_graph::types::{
    Annotation, AnnotationMeasurement, AnnotationPropertyName, CanvasGuide, CanvasGuideAxis,
    ConnectorControlPoint, ConnectorControlPointDirection, ConnectorEndpoint, Field, JsString,
    NodeType, PluginDataEntry, PluginRelaunchDataEntry, SceneNode, Vector,
};

use crate::export::context::{
    SceneNodeToKiwiContext, UNSET_GUID, create_fill_paints, create_stroke_paints, matrix_to_js,
    set_plugin_data_raw, vector_to_js,
};
use crate::export::layout::serialize_geometry;
use crate::export::text::serialize_text;
use crate::guid::{Guid, string_to_guid};
use crate::source_metadata::read_effective_figma_raw_field;

const GENERATED_SESSION_ID: f64 = 40_000_000.0;

fn generated_slot_path(slot: f64) -> JsObject {
    let mut guid = JsObject::new();
    guid.insert("sessionID", JsValue::Number(GENERATED_SESSION_ID));
    guid.insert("localID", JsValue::Number(slot));
    let mut path = JsObject::new();
    path.insert("guids", JsValue::Array(vec![JsValue::Object(guid)]));
    path
}

fn pick_fields(nc: &JsObject, fields: &[&str]) -> JsObject {
    let mut out = JsObject::new();
    for &f in fields {
        if let Some(v) = nc.get(f) {
            out.insert(f, v.clone());
        }
    }
    out
}

fn placement_fields(width: f64, height: f64, x: f64, y: f64) -> (JsObject, JsObject) {
    let mut size = JsObject::new();
    size.insert("x", JsValue::Number(width));
    size.insert("y", JsValue::Number(height));
    let mut tr = JsObject::new();
    tr.insert("m00", JsValue::Number(1.0));
    tr.insert("m01", JsValue::Number(0.0));
    tr.insert("m02", JsValue::Number(x));
    tr.insert("m10", JsValue::Number(0.0));
    tr.insert("m11", JsValue::Number(1.0));
    tr.insert("m12", JsValue::Number(y));
    (size, tr)
}

fn shaped(node: &SceneNode, derived: &JsObject) -> bool {
    let empty_text = node.text.value().is_none_or(|t| t.0.is_empty());
    if empty_text {
        return true;
    }
    match derived.get("derivedTextData") {
        Some(JsValue::Object(dtd)) => match dtd.get("glyphs") {
            Some(JsValue::Array(g)) => !g.is_empty(),
            _ => false,
        },
        _ => false,
    }
}

fn text_sublayer(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    slot: f64,
    node: &SceneNode,
) -> Result<(JsObject, JsObject), String> {
    let mut clone = node.clone();
    let mut fields = JsObject::new();
    serialize_text(ctx, &mut clone, &mut fields)?;
    if clone.plugin_data != node.plugin_data
        && let (Some(id), Some(entries)) = (node.id.value(), clone.plugin_data.value())
    {
        ctx.live_plugin_data.push((id.clone(), entries.clone()));
    }
    let dtd = fields.remove("derivedTextData");
    let mut entry = fields;
    entry.insert("guidPath", JsValue::Object(generated_slot_path(slot)));
    entry.insert(
        "visible",
        JsValue::Bool(node.visible.value().copied().unwrap_or(true)),
    );
    entry.insert("fillPaints", JsValue::Array(create_fill_paints(ctx, node)?));

    let (size, tr) = placement_fields(
        node.width.value().copied().unwrap_or(0.0),
        node.height.value().copied().unwrap_or(0.0),
        node.x.value().copied().unwrap_or(0.0),
        node.y.value().copied().unwrap_or(0.0),
    );
    let mut derived = JsObject::new();
    derived.insert("guidPath", JsValue::Object(generated_slot_path(slot)));
    derived.insert("size", JsValue::Object(size));
    derived.insert("transform", JsValue::Object(tr));
    if let Some(d) = dtd {
        derived.insert("derivedTextData", d);
    }
    Ok((entry, derived))
}

fn shape_with_text_label<'g>(graph: &'g Graph, node: &SceneNode) -> Option<&'g SceneNode> {
    let id = node.id.value()?;
    let children = graph.get_children(id);
    if children.len() != 1 {
        return None;
    }
    let child = graph.node(&children[0])?;
    if child.type_.value().copied() == Some(NodeType::Text) {
        Some(child)
    } else {
        None
    }
}

pub fn is_generated_frame(node: &SceneNode) -> bool {
    matches!(
        node.type_.value().copied(),
        Some(NodeType::ShapeWithText | NodeType::Sticky | NodeType::Connector)
    )
}

pub fn writes_generated_frame(graph: &Graph, node: &SceneNode) -> bool {
    match node.type_.value().copied() {
        Some(NodeType::ShapeWithText) => shape_with_text_label(graph, node).is_some(),
        Some(NodeType::Sticky) => node
            .id
            .value()
            .and_then(|id| graph.sticky_sublayers(id))
            .is_some(),
        Some(NodeType::Connector) => graph.connector_sublayers(node).is_some(),
        _ => false,
    }
}

const SHAPE_WITH_TEXT_RECORD_FIELDS: &[&str] = &[
    "guid",
    "parentIndex",
    "phase",
    "type",
    "name",
    "visible",
    "opacity",
    "blendMode",
    "locked",
    "size",
    "transform",
    "autoRename",
    "frameMaskDisabled",
    "exportSettings",
    "pluginData",
    "pluginRelaunchData",
];
const SHAPE_WITH_TEXT_BACKGROUND_FIELDS: &[&str] = &[
    "fillPaints",
    "strokePaints",
    "strokeWeight",
    "strokeAlign",
    "strokeCap",
    "strokeJoin",
    "dashPattern",
    "effects",
    "styleIdForFill",
    "styleIdForStrokeFill",
    "styleIdForEffect",
];
const STICKY_RECORD_FIELDS: &[&str] = &[
    "guid",
    "parentIndex",
    "phase",
    "type",
    "name",
    "visible",
    "opacity",
    "blendMode",
    "locked",
    "size",
    "transform",
    "effects",
    "autoRename",
    "frameMaskDisabled",
    "exportSettings",
    "pluginData",
    "pluginRelaunchData",
];
const CONNECTOR_RECORD_FIELDS: &[&str] = &[
    "guid",
    "parentIndex",
    "phase",
    "type",
    "name",
    "visible",
    "opacity",
    "blendMode",
    "locked",
    "size",
    "transform",
    "autoRename",
    "frameMaskDisabled",
    "exportSettings",
    "pluginData",
    "pluginRelaunchData",
];

fn write_shape_with_text(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    nc: &JsObject,
) -> Result<JsObject, String> {
    let Some(label) = shape_with_text_label(ctx.graph, node) else {
        return Ok(nc.clone());
    };
    let mut record = pick_fields(nc, SHAPE_WITH_TEXT_RECORD_FIELDS);
    if let Some(st) = node.shape_with_text_type.value() {
        record.insert("shapeWithTextType", JsValue::string(st.as_str()));
    }
    let suh = node.shape_user_height.value().copied().unwrap_or(0.0);
    if suh > 0.0 {
        record.insert("shapeUserHeight", JsValue::Number(suh));
    }
    if node.shape_truncates.value().copied() == Some(true) {
        record.insert("shapeTruncates", JsValue::Bool(true));
    }
    let mut bg = JsObject::new();
    bg.insert("guidPath", JsValue::Object(generated_slot_path(0.0)));
    for (k, v) in pick_fields(nc, SHAPE_WITH_TEXT_BACKGROUND_FIELDS).iter() {
        bg.insert(k, v.clone());
    }
    bg.insert(
        "cornerRadius",
        JsValue::Number(node.corner_radius.value().copied().unwrap_or(0.0)),
    );
    let (mut text_entry, text_derived) = text_sublayer(ctx, 1.0, label)?;
    text_entry.remove("textAutoResize");
    text_entry.remove("textTruncation");
    text_entry.remove("maxLines");

    let mut ngd = JsObject::new();
    ngd.insert(
        "overrides",
        JsValue::Array(vec![JsValue::Object(bg), JsValue::Object(text_entry)]),
    );
    ngd.insert("useFineGrainedSyncing", JsValue::Bool(false));
    ngd.insert("diffOnlyRemovals", JsValue::Array(Vec::new()));
    record.insert("nodeGenerationData", JsValue::Object(ngd));

    if shaped(label, &text_derived) {
        let (size, tr) = placement_fields(
            node.width.value().copied().unwrap_or(0.0),
            node.height.value().copied().unwrap_or(0.0),
            0.0,
            0.0,
        );
        let mut bg_p = JsObject::new();
        bg_p.insert("guidPath", JsValue::Object(generated_slot_path(0.0)));
        bg_p.insert("size", JsValue::Object(size));
        bg_p.insert("transform", JsValue::Object(tr));
        let mut difd = JsObject::new();
        difd.insert(
            "overrides",
            JsValue::Array(vec![JsValue::Object(bg_p), JsValue::Object(text_derived)]),
        );
        difd.insert("version", JsValue::Number(1.0));
        record.insert("derivedImmutableFrameData", JsValue::Object(difd));
    }
    Ok(record)
}

fn write_sticky(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    nc: &JsObject,
) -> Result<JsObject, String> {
    let Some((body_id, author_id)) = node
        .id
        .value()
        .and_then(|id| ctx.graph.sticky_sublayers(id))
    else {
        return Ok(nc.clone());
    };
    let (Some(body_node), Some(author_node)) = (
        ctx.graph.node(&body_id).cloned(),
        ctx.graph.node(&author_id).cloned(),
    ) else {
        return Ok(nc.clone());
    };
    let mut record = pick_fields(nc, STICKY_RECORD_FIELDS);
    let fill_paints = create_fill_paints(ctx, node)?;
    let mut bg = JsObject::new();
    bg.insert("guidPath", JsValue::Object(generated_slot_path(0.0)));
    bg.insert("fillPaints", JsValue::Array(fill_paints));
    bg.insert("cornerRadius", JsValue::Number(0.0));

    let (size, tr) = placement_fields(
        node.width.value().copied().unwrap_or(0.0),
        node.height.value().copied().unwrap_or(0.0),
        0.0,
        0.0,
    );
    let mut bg_p = JsObject::new();
    bg_p.insert("guidPath", JsValue::Object(generated_slot_path(0.0)));
    bg_p.insert("size", JsValue::Object(size));
    bg_p.insert("transform", JsValue::Object(tr));

    let mut overrides = vec![JsValue::Object(bg)];
    let mut derived = vec![JsValue::Object(bg_p)];
    let mut complete = true;
    for (slot, layer) in [(1.0, &body_node), (2.0, &author_node)] {
        let (entry, der) = text_sublayer(ctx, slot, layer)?;
        complete = complete && shaped(layer, &der);
        overrides.push(JsValue::Object(entry));
        derived.push(JsValue::Object(der));
    }
    let mut ngd = JsObject::new();
    ngd.insert("overrides", JsValue::Array(overrides));
    ngd.insert("useFineGrainedSyncing", JsValue::Bool(false));
    ngd.insert("diffOnlyRemovals", JsValue::Array(Vec::new()));
    record.insert("nodeGenerationData", JsValue::Object(ngd));
    if complete {
        let mut difd = JsObject::new();
        difd.insert("overrides", JsValue::Array(derived));
        difd.insert("version", JsValue::Number(1.0));
        record.insert("derivedImmutableFrameData", JsValue::Object(difd));
    }
    Ok(record)
}

fn kiwi_connector_endpoint(
    ctx: &SceneNodeToKiwiContext<'_>,
    endpoint: Option<&ConnectorEndpoint>,
    drawn: Option<&Vector>,
) -> JsObject {
    let guid = endpoint
        .and_then(|e| e.node_id.as_ref())
        .filter(|id| !id.0.is_empty())
        .and_then(|id| {
            ctx.node_id_to_guid
                .as_ref()
                .and_then(|m| m.get(id))
                .copied()
        });
    let mut obj = JsObject::new();
    if let Some(ep) = endpoint
        && (guid.is_some() || ep.node_id.as_ref().is_none_or(|id| id.0.is_empty()))
    {
        obj.insert(
            "endpointNodeID",
            JsValue::Object(guid.unwrap_or(UNSET_GUID).to_js_object()),
        );
        obj.insert("position", JsValue::Object(vector_to_js(&ep.position)));
        obj.insert("magnet", JsValue::string(ep.magnet.as_str()));
    } else {
        obj.insert("endpointNodeID", JsValue::Object(UNSET_GUID.to_js_object()));
        let pos = drawn.cloned().unwrap_or(Vector { x: 0.0, y: 0.0 });
        obj.insert("position", JsValue::Object(vector_to_js(&pos)));
        obj.insert("magnet", JsValue::string("NONE"));
    }
    obj
}

fn kiwi_control_points(points: &[ConnectorControlPoint], ox: f64, oy: f64) -> Vec<JsValue> {
    points
        .iter()
        .map(|p| {
            let mut pos = JsObject::new();
            pos.insert("x", JsValue::Number(p.position.x + ox));
            pos.insert("y", JsValue::Number(p.position.y + oy));
            let mut axis = JsObject::new();
            if p.direction == ConnectorControlPointDirection::Horizontal {
                axis.insert("x", JsValue::Number(1.0));
                axis.insert("y", JsValue::Number(0.0));
            } else {
                axis.insert("x", JsValue::Number(0.0));
                axis.insert("y", JsValue::Number(1.0));
            }
            let mut o = JsObject::new();
            o.insert("position", JsValue::Object(pos));
            o.insert("axis", JsValue::Object(axis));
            JsValue::Object(o)
        })
        .collect()
}

/// `connectorRouteEnds(graph, connector)` (`sublayers.ts:160`).
fn connector_route_ends(
    graph: &Graph,
    connector: &SceneNode,
    parts: &scene_graph::scene::connectors::ConnectorSublayers,
) -> Option<(Vector, Vector)> {
    let line = graph.node(&parts.line)?;
    let vertices = match &line.vector_network {
        Field::Value(Some(network)) => &network.vertices,
        _ => return None,
    };
    let (first, last) = (vertices.first()?, vertices.last()?);
    let n = |f: &Field<f64>| f.value().copied().unwrap_or(0.0);
    let at = |x: f64, y: f64| Vector {
        x: n(&connector.x) + n(&line.x) + x,
        y: n(&connector.y) + n(&line.y) + y,
    };
    Some((at(first.x, first.y), at(last.x, last.y)))
}

fn write_connector(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    nc: &JsObject,
) -> Result<JsObject, String> {
    let mut record = pick_fields(nc, CONNECTOR_RECORD_FIELDS);
    let Some(sub) = ctx.graph.connector_sublayers(node) else {
        return Ok(record);
    };
    let drawn = connector_route_ends(ctx.graph, node, &sub);
    record.insert(
        "connectorStart",
        JsValue::Object(kiwi_connector_endpoint(
            ctx,
            node.connector_start.value().and_then(|v| v.as_ref()),
            drawn.as_ref().map(|d| &d.0),
        )),
    );
    record.insert(
        "connectorEnd",
        JsValue::Object(kiwi_connector_endpoint(
            ctx,
            node.connector_end.value().and_then(|v| v.as_ref()),
            drawn.as_ref().map(|d| &d.1),
        )),
    );
    if let Some(lt) = node.connector_line_type.value() {
        record.insert("connectorLineStyle", JsValue::string(lt.as_str()));
    }
    if let Some(sc) = node.connector_start_cap.value() {
        record.insert("connectorStartCap", JsValue::string(sc.as_str()));
    }
    if let Some(ec) = node.connector_end_cap.value() {
        record.insert("connectorEndCap", JsValue::string(ec.as_str()));
    }
    let ox = node.x.value().copied().unwrap_or(0.0);
    let oy = node.y.value().copied().unwrap_or(0.0);
    if let Some(cps) = node
        .connector_control_points
        .value()
        .filter(|c| !c.is_empty())
    {
        record.insert(
            "connectorControlPoints",
            JsValue::Array(kiwi_control_points(cps, ox, oy)),
        );
    }
    if let Some(Some((h0, h1))) = node.connector_curve_handles.value() {
        let pts = vec![
            ConnectorControlPoint {
                direction: ConnectorControlPointDirection::Horizontal,
                position: h0.clone(),
            },
            ConnectorControlPoint {
                direction: ConnectorControlPointDirection::Horizontal,
                position: h1.clone(),
            },
        ];
        record.insert(
            "connectorBezierControlPoints",
            JsValue::Array(kiwi_control_points(&pts, ox, oy)),
        );
    }
    if let Some(Some(lp)) = node.connector_label_position.value() {
        let mut mid = JsObject::new();
        mid.insert("section", JsValue::string(lp.section.as_str()));
        mid.insert("offset", JsValue::Number(lp.offset));
        mid.insert("offAxisOffset", JsValue::string(lp.off_axis.as_str()));
        record.insert("connectorTextMidpoint", JsValue::Object(mid));
    }
    record.insert("connectorType", JsValue::string("MANUAL"));
    record.insert("connectorVersion", JsValue::Number(1.0));

    let (Some(line), Some(label), Some(plate)) = (
        ctx.graph.node(&sub.line).cloned(),
        ctx.graph.node(&sub.label).cloned(),
        ctx.graph.node(&sub.label_background).cloned(),
    ) else {
        return Ok(record);
    };
    let line = &line;
    let label = &label;
    let plate = &plate;

    let mut line_entry = JsObject::new();
    line_entry.insert("guidPath", JsValue::Object(generated_slot_path(0.0)));
    line_entry.insert(
        "strokePaints",
        JsValue::Array(create_stroke_paints(ctx, line)?),
    );
    let lw = line
        .strokes
        .value()
        .and_then(|s| s.first())
        .map(|s| s.weight)
        .unwrap_or_else(|| line.stroke_weight.value().copied().unwrap_or(1.0));
    line_entry.insert("strokeWeight", JsValue::Number(lw));
    line_entry.insert("strokeCap", JsValue::string("ROUND"));
    line_entry.insert(
        "cornerRadius",
        JsValue::Number(line.corner_radius.value().copied().unwrap_or(0.0)),
    );
    line_entry.insert(
        "dashPattern",
        JsValue::Array(
            line.dash_pattern
                .value()
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .copied()
                .map(JsValue::Number)
                .collect(),
        ),
    );

    let (label_entry, mut label_derived) = text_sublayer(ctx, 1.0, label)?;
    let mut plate_entry = JsObject::new();
    plate_entry.insert("guidPath", JsValue::Object(generated_slot_path(2.0)));
    plate_entry.insert(
        "visible",
        JsValue::Bool(plate.visible.value().copied().unwrap_or(true)),
    );
    plate_entry.insert(
        "fillPaints",
        JsValue::Array(create_fill_paints(ctx, plate)?),
    );
    plate_entry.insert(
        "cornerRadius",
        JsValue::Number(plate.corner_radius.value().copied().unwrap_or(0.0)),
    );

    let mut ngd = JsObject::new();
    ngd.insert(
        "overrides",
        JsValue::Array(vec![
            JsValue::Object(line_entry),
            JsValue::Object(label_entry),
            JsValue::Object(plate_entry),
        ]),
    );
    ngd.insert("useFineGrainedSyncing", JsValue::Bool(false));
    ngd.insert("diffOnlyRemovals", JsValue::Array(Vec::new()));
    record.insert("nodeGenerationData", JsValue::Object(ngd));

    let mut line_geom = JsObject::new();
    serialize_geometry(line, &mut line_geom, &mut ctx.blobs)?;
    let lx = label.x.value().copied().unwrap_or(0.0) - plate.x.value().copied().unwrap_or(0.0);
    let ly = label.y.value().copied().unwrap_or(0.0) - plate.y.value().copied().unwrap_or(0.0);
    let (_, ltr) = placement_fields(0.0, 0.0, lx, ly);
    label_derived.insert("transform", JsValue::Object(ltr));

    if let Some(vd) = line_geom.get("vectorData").cloned()
        && shaped(label, &label_derived)
    {
        let (lsz, l_tr) = placement_fields(
            line.width.value().copied().unwrap_or(0.0),
            line.height.value().copied().unwrap_or(0.0),
            line.x.value().copied().unwrap_or(0.0),
            line.y.value().copied().unwrap_or(0.0),
        );
        let mut line_der = JsObject::new();
        line_der.insert("guidPath", JsValue::Object(generated_slot_path(0.0)));
        line_der.insert("size", JsValue::Object(lsz));
        line_der.insert("transform", JsValue::Object(l_tr));
        line_der.insert("vectorData", vd);

        let (psz, ptr) = placement_fields(
            plate.width.value().copied().unwrap_or(0.0),
            plate.height.value().copied().unwrap_or(0.0),
            plate.x.value().copied().unwrap_or(0.0),
            plate.y.value().copied().unwrap_or(0.0),
        );
        let mut plate_der = JsObject::new();
        plate_der.insert("guidPath", JsValue::Object(generated_slot_path(2.0)));
        plate_der.insert("size", JsValue::Object(psz));
        plate_der.insert("transform", JsValue::Object(ptr));

        let mut difd = JsObject::new();
        difd.insert(
            "overrides",
            JsValue::Array(vec![
                JsValue::Object(line_der),
                JsValue::Object(label_derived),
                JsValue::Object(plate_der),
            ]),
        );
        difd.insert("version", JsValue::Number(1.0));
        record.insert("derivedImmutableFrameData", JsValue::Object(difd));
        // The route is placed in the box the connector has now. TS writes it beside the box the
        // file had, which moves a line that was routed as the file opened.
        let number = |field: &Field<f64>| field.value().copied().unwrap_or(0.0);
        let size = Vector {
            x: number(&node.width),
            y: number(&node.height),
        };
        record.insert("size", JsValue::Object(vector_to_js(&size)));
        let transform = super::node::compute_export_transform(node);
        record.insert("transform", JsValue::Object(matrix_to_js(&transform)));
    }
    Ok(record)
}

pub fn generated_frame_record(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    nc: &JsObject,
) -> Result<Option<JsObject>, String> {
    if !writes_generated_frame(ctx.graph, node) {
        return Ok(None);
    }
    match node.type_.value().copied() {
        Some(NodeType::ShapeWithText) => write_shape_with_text(ctx, node, nc).map(Some),
        Some(NodeType::Sticky) => write_sticky(ctx, node, nc).map(Some),
        Some(NodeType::Connector) => write_connector(ctx, node, nc).map(Some),
        _ => Ok(None),
    }
}

fn annotation_prop_to_kiwi(p: AnnotationPropertyName) -> &'static str {
    match p.as_str() {
        "fills" => "FILL",
        "strokes" => "STROKE",
        "width" => "WIDTH",
        "height" => "HEIGHT",
        "minWidth" => "MIN_WIDTH",
        "minHeight" => "MIN_HEIGHT",
        "maxWidth" => "MAX_WIDTH",
        "maxHeight" => "MAX_HEIGHT",
        "strokeWeight" => "STROKE_WIDTH",
        "cornerRadius" => "CORNER_RADIUS",
        "effects" => "EFFECT",
        "textStyleId" => "TEXT_STYLE",
        "textAlignHorizontal" => "TEXT_ALIGN_HORIZONTAL",
        "fontFamily" => "FONT_FAMILY",
        "fontSize" => "FONT_SIZE",
        "fontWeight" => "FONT_WEIGHT",
        "lineHeight" => "LINE_HEIGHT",
        "letterSpacing" => "LETTER_SPACING",
        "itemSpacing" => "STACK_SPACING",
        "padding" => "STACK_PADDING",
        "layoutMode" => "STACK_MODE",
        "alignItems" => "STACK_ALIGNMENT",
        "opacity" => "OPACITY",
        "mainComponent" => "COMPONENT",
        "fontStyle" => "FONT_STYLE",
        "gridRowGap" => "GRID_ROW_GAP",
        "gridColumnGap" => "GRID_COLUMN_GAP",
        "gridRowCount" => "GRID_ROW_COUNT",
        "gridColumnCount" => "GRID_COLUMN_COUNT",
        "gridRowAnchorIndex" => "GRID_ROW_ANCHOR_INDEX",
        "gridColumnAnchorIndex" => "GRID_COLUMN_ANCHOR_INDEX",
        "gridRowSpan" => "GRID_ROW_SPAN",
        "gridColumnSpan" => "GRID_COLUMN_SPAN",
        _ => "",
    }
}

pub fn annotation_to_change(ann: &Annotation) -> JsObject {
    let label = if !ann.label.0.is_empty() {
        ann.label.0.clone()
    } else {
        ann.label_markdown.0.clone()
    };
    let markdown = if !ann.label_markdown.0.is_empty() {
        ann.label_markdown.0.clone()
    } else {
        ann.label.0.clone()
    };
    let props: Vec<JsValue> = ann
        .properties
        .iter()
        .map(|p| {
            let mut o = JsObject::new();
            o.insert("type", JsValue::string(annotation_prop_to_kiwi(*p)));
            JsValue::Object(o)
        })
        .collect();
    let mut obj = JsObject::new();
    obj.insert("label", JsValue::String(label.clone()));
    obj.insert("properties", JsValue::Array(props));
    if markdown != label {
        obj.insert("labelV2", JsValue::String(markdown));
    }
    if let Some(cid) = ann.category_id.as_ref().filter(|s| !s.0.is_empty()) {
        obj.insert(
            "categoryId",
            JsValue::Object(string_to_guid(&cid.to_string()).to_js_object()),
        );
    }
    obj
}

pub fn measurement_to_change(
    m: &AnnotationMeasurement,
    guid_for: &dyn Fn(&JsString) -> Guid,
) -> JsObject {
    let mut obj = JsObject::new();
    obj.insert("id", JsValue::Object(guid_for(&m.id).to_js_object()));
    obj.insert(
        "fromNode",
        JsValue::Object(guid_for(&m.from_node_id).to_js_object()),
    );
    obj.insert(
        "toNode",
        JsValue::Object(guid_for(&m.to_node_id).to_js_object()),
    );
    obj.insert("fromNodeSide", JsValue::string(m.from_node_side.as_str()));
    obj.insert("toSameSide", JsValue::Bool(m.to_same_side));
    obj.insert(
        "innerOffsetRelative",
        JsValue::Number(m.inner_offset_relative),
    );
    obj.insert("outerOffsetFixed", JsValue::Number(m.outer_offset_fixed));
    obj.insert("freeText", JsValue::String(m.free_text.0.clone()));
    obj
}

pub fn export_canvas_guides(guides: &[CanvasGuide]) -> Vec<JsValue> {
    guides
        .iter()
        .map(|g| {
            let mut obj = JsObject::new();
            obj.insert(
                "axis",
                JsValue::string(if g.axis == CanvasGuideAxis::X {
                    "X"
                } else {
                    "Y"
                }),
            );
            obj.insert("offset", JsValue::Number(g.position));
            if let Some(fg) = g.fig_guid.value() {
                let mut gobj = JsObject::new();
                gobj.insert("sessionID", JsValue::Number(fg.session_id));
                gobj.insert("localID", JsValue::Number(fg.local_id));
                obj.insert("guid", JsValue::Object(gobj));
            }
            JsValue::Object(obj)
        })
        .collect()
}

pub fn serialize_node_status(node: &mut SceneNode, nc: &mut JsObject) -> Result<(), String> {
    let status = node
        .status
        .value()
        .and_then(|s| s.as_ref())
        .filter(|s| !s.0.is_empty())
        .cloned();
    let val = status.as_ref().map(|s| JsValue::String(s.0.clone()));
    let updated = with_plugin_data(
        node.plugin_data.value().map(Vec::as_slice),
        &pd_fields::STATUS,
        val.as_ref(),
    );
    node.plugin_data = Field::Value(updated?);
    if read_effective_figma_raw_field(node, "sectionStatusInfo").is_some() {
        return Ok(());
    }
    if let Some(st) = status {
        let figma = match st.to_string().as_str() {
            "ready-for-dev" => Some("BUILD"),
            "completed" => Some("COMPLETED"),
            _ => None,
        };
        if let Some(f) = figma {
            let mut obj = JsObject::new();
            obj.insert("status", JsValue::string(f));
            nc.insert("sectionStatusInfo", JsValue::Object(obj));
        }
    }
    Ok(())
}

pub fn apply_export_settings_plugin_data(node: &mut SceneNode) {
    let Some(settings) = node.export_settings.value().filter(|s| !s.is_empty()) else {
        return;
    };
    let current = node.plugin_data.value().map(Vec::as_slice);
    if !has_plugin_data(current, "exportSettings")
        && matches!(
            read_effective_figma_raw_field(node, "exportSettings"),
            Some(JsValue::Array(_))
        )
    {
        return;
    }
    let arr: Vec<JsValue> = settings
        .iter()
        .map(|s| {
            let mut o = JsObject::new();
            o.insert("scale", JsValue::Number(s.scale));
            o.insert("format", JsValue::string(s.format.as_str()));
            if let Some(q) = s.quality.value().copied() {
                o.insert("quality", JsValue::Number(q));
            }
            JsValue::Object(o)
        })
        .collect();
    let encoded = crate::export::context::js_stringify(&JsValue::Array(arr));
    let mut pd = node.plugin_data.value().cloned().unwrap_or_default();
    set_plugin_data_raw(&mut pd, "exportSettings", Some(encoded));
    node.plugin_data = Field::Value(pd);
}

pub fn apply_library_source_plugin_data(node: &mut SceneNode) {
    let encoded = node
        .library_source
        .value()
        .and_then(|ls| ls.as_ref())
        .map(|ls| {
            let mut identity = JsObject::new();
            identity.insert("assetKey", JsValue::String(ls.identity.asset_key.0.clone()));
            identity.insert(
                "libraryId",
                JsValue::String(ls.identity.library_id.0.clone()),
            );
            identity.insert(
                "revisionId",
                JsValue::String(ls.identity.revision_id.0.clone()),
            );
            let mut o = JsObject::new();
            o.insert("identity", JsValue::Object(identity));
            o.insert(
                "sourceNodeId",
                ls.source_node_id
                    .as_ref()
                    .map_or(JsValue::Null, |id| JsValue::String(id.0.clone())),
            );
            o.insert("readOnly", JsValue::Bool(ls.read_only));
            crate::export::context::js_stringify(&JsValue::Object(o))
        });
    let mut pd = node.plugin_data.value().cloned().unwrap_or_default();
    set_plugin_data_raw(&mut pd, "librarySource", encoded);
    node.plugin_data = Field::Value(pd);
}

pub fn apply_text_path_box_plugin_data(node: &mut SceneNode, saved_in_figma_box: bool) {
    let Some(Some(tpb)) = node.text_path_box.value() else {
        return;
    };
    let encoded = if saved_in_figma_box {
        None
    } else {
        let mut o = JsObject::new();
        o.insert("x", JsValue::Number(tpb.x));
        o.insert("y", JsValue::Number(tpb.y));
        o.insert("width", JsValue::Number(tpb.width));
        o.insert("height", JsValue::Number(tpb.height));
        let s = crate::export::context::js_stringify(&JsValue::Object(o));
        Some(s)
    };
    let mut pd = node.plugin_data.value().cloned().unwrap_or_default();
    set_plugin_data_raw(&mut pd, "textPathBox", encoded);
    node.plugin_data = Field::Value(pd);
}

pub fn merge_plugin_data(entries: &[PluginDataEntry]) -> Vec<JsValue> {
    entries
        .iter()
        .map(|e| {
            let mut o = JsObject::new();
            o.insert("pluginID", JsValue::String(e.plugin_id.0.clone()));
            o.insert("key", JsValue::String(e.key.0.clone()));
            o.insert("value", JsValue::String(e.value.0.clone()));
            JsValue::Object(o)
        })
        .collect()
}

pub fn serialize_plugin_relaunch_data(entries: &[PluginRelaunchDataEntry]) -> Vec<JsValue> {
    entries
        .iter()
        .map(|e| {
            let mut o = JsObject::new();
            o.insert("pluginID", JsValue::String(e.plugin_id.0.clone()));
            o.insert("command", JsValue::String(e.command.0.clone()));
            o.insert("message", JsValue::String(e.message.0.clone()));
            o.insert("isDeleted", JsValue::Bool(e.is_deleted));
            JsValue::Object(o)
        })
        .collect()
}
