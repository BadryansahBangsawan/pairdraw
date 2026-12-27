//! Context, GUID allocation, style references, and paint serialization for `sceneNodeToKiwi`.
//! Ports `packages/fig/src/node-change/export/context.ts`, `bytes.ts`, and `fillToKiwiPaint`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use indexmap::IndexMap;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::types::{
    BlendMode, Color, ComponentPropertyDefinition, Fill, FillType, ImageFilters, ImageScaleMode,
    JsString, Matrix, NoiseType, PatternAlignment, PatternTileType, PluginDataEntry, SceneNode,
    Stroke, Vector,
};

use crate::export_index::build_component_prop_index;
use crate::guid::{Guid, guid_to_string, string_to_guid};
use crate::source_metadata::effective_figma_raw_node_fields;
use crate::variable_bindings::{build_asset_ref_to_var_guid_map, variable_alias};

pub const MAX_FIGMA_GUID_PART: f64 = 0x7fff_ffff_u32 as f64;
pub const UNSET_GUID: Guid = Guid {
    session_id: 4_294_967_295.0,
    local_id: 4_294_967_295.0,
};
pub const DEFAULT_SLOT_CONTENT: Guid = UNSET_GUID;

#[derive(Default)]
pub struct SceneNodeToKiwiOptions {
    pub node_id_to_guid: Option<IndexMap<JsString, Guid>>,
    pub font_digest_map: Option<IndexMap<JsString, Vec<u8>>>,
    pub var_id_to_guid: Option<IndexMap<JsString, Guid>>,
    pub glyph_blob_map: Option<HashMap<String, usize>>,
    pub blob_index_by_hex: Option<HashMap<String, usize>>,
    pub assigned_guid_values: Option<HashSet<String>>,
    pub component_property_definitions_by_id:
        Option<IndexMap<JsString, ComponentPropertyDefinition>>,
    pub mode_id_to_guid: Option<IndexMap<JsString, Guid>>,
    pub property_id_to_guid: Option<IndexMap<JsString, Guid>>,
    pub collect_slot_content_records: bool,
    pub plugin_data_overrides: Option<IndexMap<JsString, Vec<PluginDataEntry>>>,
    pub record_owners: Option<Rc<IndexMap<JsString, JsString>>>,
    pub order_keys: Option<Rc<IndexMap<JsString, JsString>>>,
    pub write_children: Option<bool>,
    /// What an earlier record of the same write already read from the whole graph.
    pub asset_ref_to_var_guid: Option<IndexMap<JsString, Guid>>,
    pub overlay_placements: Option<HashMap<JsString, &'static str>>,
}

pub struct SceneNodeToKiwiContext<'g> {
    pub graph: &'g Graph,
    pub blobs: Vec<Vec<u8>>,
    pub blob_index_by_hex: Option<HashMap<String, usize>>,
    pub node_id_to_guid: Option<IndexMap<JsString, Guid>>,
    pub assigned_guid_values: Option<HashSet<String>>,
    pub font_digest_map: Option<IndexMap<JsString, Vec<u8>>>,
    pub glyph_blob_map: HashMap<String, usize>,
    pub var_id_to_guid: Option<IndexMap<JsString, Guid>>,
    pub mode_id_to_guid: Option<IndexMap<JsString, Guid>>,
    pub asset_ref_to_var_guid: Option<IndexMap<JsString, Guid>>,
    pub property_id_to_guid: IndexMap<JsString, Guid>,
    pub component_property_definitions_by_id: IndexMap<JsString, ComponentPropertyDefinition>,
    pub record_owners: Option<Rc<IndexMap<JsString, JsString>>>,
    pub order_keys: Option<Rc<IndexMap<JsString, JsString>>>,
    pub write_children: Option<bool>,
    pub slot_content_records: Option<Vec<JsObject>>,
    pub plugin_data_overrides: Option<IndexMap<JsString, Vec<PluginDataEntry>>>,
    pub style_references: Option<IndexMap<JsString, JsObject>>,
    pub style_node_ids: Option<IndexMap<JsString, JsString>>,
    pub sibling_order_key_cache: HashMap<JsString, HashMap<JsString, String>>,
    pub overlay_placements: Option<HashMap<JsString, &'static str>>,
    /// `pluginData` the export wrote onto live graph nodes (as property assignments, no events),
    /// for the caller to apply: a generated frame's text label is serialized as it stands.
    pub live_plugin_data: Vec<(JsString, Vec<PluginDataEntry>)>,
    /// `withFigExportRuntime`'s `shapeText`: text the write has no saved glyphs for is shaped
    /// by the caller's shaper; without one such text is written without derived data.
    pub shape_text: Option<&'g ShapeTextFn<'g>>,
}

/// `shapeText(node)`: the glyphs a text node draws with at its own width and the lines it lays
/// out to (`packages/core/src/canvas/text/shape.ts`).
pub type ShapeTextFn<'a> = dyn Fn(&SceneNode) -> Option<crate::export::text::ShapedText> + 'a;

impl<'g> SceneNodeToKiwiContext<'g> {
    pub fn new(graph: &'g Graph, blobs: Vec<Vec<u8>>, options: SceneNodeToKiwiOptions) -> Self {
        Self::new_with_shaper(graph, blobs, options, None)
    }

    pub fn new_with_shaper(
        graph: &'g Graph,
        blobs: Vec<Vec<u8>>,
        options: SceneNodeToKiwiOptions,
        shape_text: Option<&'g ShapeTextFn<'g>>,
    ) -> Self {
        let component_property_definitions_by_id = options
            .component_property_definitions_by_id
            .unwrap_or_else(|| build_component_prop_index(graph));
        let asset_ref_to_var_guid = options.asset_ref_to_var_guid.or_else(|| {
            options
                .var_id_to_guid
                .as_ref()
                .map(|m| build_asset_ref_to_var_guid_map(graph, m))
        });
        Self {
            graph,
            blobs,
            blob_index_by_hex: options.blob_index_by_hex,
            node_id_to_guid: options.node_id_to_guid,
            assigned_guid_values: options.assigned_guid_values,
            font_digest_map: options.font_digest_map,
            glyph_blob_map: options.glyph_blob_map.unwrap_or_default(),
            var_id_to_guid: options.var_id_to_guid,
            mode_id_to_guid: options.mode_id_to_guid,
            asset_ref_to_var_guid,
            property_id_to_guid: options.property_id_to_guid.unwrap_or_default(),
            component_property_definitions_by_id,
            record_owners: options.record_owners,
            order_keys: options.order_keys,
            write_children: options.write_children,
            slot_content_records: if options.collect_slot_content_records {
                Some(Vec::new())
            } else {
                None
            },
            plugin_data_overrides: options.plugin_data_overrides,
            style_references: None,
            style_node_ids: None,
            sibling_order_key_cache: HashMap::new(),
            overlay_placements: options.overlay_placements,
            live_plugin_data: Vec::new(),
            shape_text,
        }
    }
}

pub fn parse_guid_or_null(value: &str) -> Option<Guid> {
    let (a, b) = value.split_once(':')?;
    if a.is_empty()
        || b.is_empty()
        || !a.bytes().all(|c| c.is_ascii_digit())
        || !b.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let guid = string_to_guid(value);
    if guid.session_id <= MAX_FIGMA_GUID_PART && guid.local_id <= MAX_FIGMA_GUID_PART {
        Some(guid)
    } else {
        None
    }
}

pub fn resolve_instance_component_id(graph: &Graph, component_id: &JsString) -> JsString {
    let mut seen: HashSet<JsString> = HashSet::new();
    let mut current_id = component_id.clone();
    while seen.insert(current_id.clone()) {
        let Some(node) = graph.node(&current_id) else {
            return current_id;
        };
        if !matches!(
            node.type_.value(),
            Some(scene_graph::types::NodeType::Instance)
        ) {
            return current_id;
        }
        let Some(next) = node
            .component_id
            .value()
            .and_then(|c| c.as_ref())
            .filter(|c| !c.0.is_empty())
        else {
            return current_id;
        };
        current_id = next.clone();
    }
    component_id.clone()
}

pub fn get_or_create_node_guid(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node_id: &JsString,
    local_id_counter: &mut f64,
) -> Option<Guid> {
    let node = ctx.graph.node(node_id)?;
    if let Some(existing) = ctx.node_id_to_guid.as_ref().and_then(|m| m.get(node_id)) {
        return Some(*existing);
    }
    let source_id = node
        .source
        .value()
        .and_then(|s| s.id.as_ref())
        .filter(|s| !s.0.is_empty());
    let owns_source = match (source_id, ctx.record_owners.as_ref()) {
        (None, _) | (_, None) => true,
        (Some(sid), Some(owners)) => owners.get(sid) == Some(node_id),
    };
    let imported_guid = if owns_source {
        source_id.and_then(|sid| parse_guid_or_null(&sid.to_string()))
    } else {
        None
    };

    if let (Some(ig), Some(assigned)) = (imported_guid, ctx.assigned_guid_values.as_mut()) {
        let key = guid_to_string(&ig);
        if assigned.contains(&key) {
            let guid = Guid {
                session_id: 1.0,
                local_id: *local_id_counter,
            };
            *local_id_counter += 1.0;
            if let Some(map) = ctx.node_id_to_guid.as_mut() {
                map.insert(node_id.clone(), guid);
            }
            assigned.insert(guid_to_string(&guid));
            return Some(guid);
        }
    }

    let guid = imported_guid.unwrap_or_else(|| {
        let g = Guid {
            session_id: 1.0,
            local_id: *local_id_counter,
        };
        *local_id_counter += 1.0;
        g
    });
    if let Some(map) = ctx.node_id_to_guid.as_mut() {
        map.insert(node_id.clone(), guid);
    }
    if let Some(assigned) = ctx.assigned_guid_values.as_mut() {
        assigned.insert(guid_to_string(&guid));
    }
    Some(guid)
}

pub fn get_or_create_property_guid(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    property_id: &JsString,
    local_id_counter: &mut f64,
) -> Guid {
    if let Some(existing) = ctx.property_id_to_guid.get(property_id) {
        return *existing;
    }
    if let Some(parsed) = parse_guid_or_null(&property_id.to_string()) {
        return parsed;
    }
    let guid = Guid {
        session_id: 1.0,
        local_id: *local_id_counter,
    };
    *local_id_counter += 1.0;
    ctx.property_id_to_guid.insert(property_id.clone(), guid);
    if let Some(assigned) = ctx.assigned_guid_values.as_mut() {
        assigned.insert(guid_to_string(&guid));
    }
    guid
}

pub fn is_descendant_of(graph: &Graph, node_id: &JsString, ancestor_id: &JsString) -> bool {
    let mut current = graph.node(node_id);
    while let Some(node) = current {
        let Some(parent_id) = node
            .parent_id
            .value()
            .and_then(|p| p.as_ref())
            .filter(|p| !p.0.is_empty())
        else {
            return false;
        };
        if parent_id == ancestor_id {
            return true;
        }
        current = graph.node(parent_id);
    }
    false
}

fn build_style_references(graph: &Graph) -> IndexMap<JsString, JsObject> {
    let mut references = IndexMap::new();
    for node in graph.nodes() {
        let has_style = node.shared_style_type.value().is_some_and(|s| s.is_some());
        if !has_style {
            continue;
        }
        let Some(source_id) = node
            .source
            .value()
            .and_then(|s| s.id.as_ref())
            .filter(|s| !s.0.is_empty())
        else {
            continue;
        };
        let raw = effective_figma_raw_node_fields(node);
        let Some(JsValue::String(key)) = raw.get("key") else {
            continue;
        };
        let mut asset_ref = JsObject::new();
        asset_ref.insert("key", JsValue::String(key.clone()));
        if let Some(JsValue::String(version)) = raw.get("version") {
            asset_ref.insert("version", JsValue::String(version.clone()));
        }
        let mut entry = JsObject::new();
        entry.insert("assetRef", JsValue::Object(asset_ref));
        references.insert(source_id.clone(), entry);
    }
    references
}

fn style_reference_guid(ctx: &mut SceneNodeToKiwiContext<'_>, id: &JsString) -> Guid {
    if ctx.style_node_ids.is_none() {
        let mut map = IndexMap::new();
        for node in ctx.graph.nodes() {
            let has_style = node.shared_style_type.value().is_some_and(|s| s.is_some());
            if !has_style {
                continue;
            }
            if let (Some(source_id), Some(node_id)) = (
                node.source
                    .value()
                    .and_then(|s| s.id.as_ref())
                    .filter(|s| !s.0.is_empty()),
                node.id.value(),
            ) {
                map.insert(source_id.clone(), node_id.clone());
            }
        }
        ctx.style_node_ids = Some(map);
    }
    let style_node_id = ctx.style_node_ids.as_ref().and_then(|m| m.get(id)).cloned();
    let written = style_node_id
        .as_ref()
        .and_then(|snid| ctx.node_id_to_guid.as_ref().and_then(|m| m.get(snid)))
        .copied();
    written
        .or_else(|| {
            ctx.node_id_to_guid
                .as_ref()
                .and_then(|m| m.get(id))
                .copied()
        })
        .unwrap_or_else(|| string_to_guid(&id.to_string()))
}

pub fn exported_style_reference(ctx: &mut SceneNodeToKiwiContext<'_>, id: &JsString) -> JsObject {
    if ctx.style_references.is_none() {
        ctx.style_references = Some(build_style_references(ctx.graph));
    }
    if let Some(found) = ctx.style_references.as_ref().and_then(|m| m.get(id)) {
        return found.clone();
    }
    let guid = style_reference_guid(ctx, id);
    let mut obj = JsObject::new();
    obj.insert("guid", JsValue::Object(guid.to_js_object()));
    obj
}

pub fn color_to_js(c: &Color) -> JsObject {
    let mut obj = JsObject::new();
    obj.insert("r", JsValue::Number(c.r));
    obj.insert("g", JsValue::Number(c.g));
    obj.insert("b", JsValue::Number(c.b));
    obj.insert("a", JsValue::Number(c.a));
    obj
}

pub fn vector_to_js(v: &Vector) -> JsObject {
    let mut obj = JsObject::new();
    obj.insert("x", JsValue::Number(v.x));
    obj.insert("y", JsValue::Number(v.y));
    obj
}

pub fn matrix_to_js(m: &Matrix) -> JsObject {
    let mut obj = JsObject::new();
    obj.insert("m00", JsValue::Number(m.m00));
    obj.insert("m01", JsValue::Number(m.m01));
    obj.insert("m02", JsValue::Number(m.m02));
    obj.insert("m10", JsValue::Number(m.m10));
    obj.insert("m11", JsValue::Number(m.m11));
    obj.insert("m12", JsValue::Number(m.m12));
    obj
}

pub fn bytes_to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn hex_to_bytes(hex: &str) -> Result<Vec<u8>, String> {
    // `hexToBytes` parses each pair with `Number.parseInt(pair, 16)`, which skips leading white
    // space and a sign, so `" 8"` reads as 8 where a hex-digit test would reject it.
    let units: Vec<u16> = hex.encode_utf16().collect();
    if !units.len().is_multiple_of(2) {
        return Err("Error: Hex string must contain an even number of characters".to_string());
    }
    let mut out = Vec::with_capacity(units.len() / 2);
    for pair in units.chunks(2) {
        let byte = js_value::ops::parse_int(pair, 16);
        if byte.is_nan() {
            return Err("Error: Hex string contains invalid characters".to_string());
        }
        out.push(byte as i64 as u8);
    }
    Ok(out)
}

fn fill_type_to_kiwi(t: FillType) -> &'static str {
    match t {
        FillType::Mesh | FillType::Solid => "SOLID",
        FillType::GradientLinear => "GRADIENT_LINEAR",
        FillType::GradientRadial => "GRADIENT_RADIAL",
        FillType::GradientAngular => "GRADIENT_ANGULAR",
        FillType::GradientDiamond => "GRADIENT_DIAMOND",
        FillType::Image => "IMAGE",
        FillType::Pattern => "PATTERN",
        FillType::Noise => "NOISE",
        FillType::Custom => "CUSTOM",
        FillType::Video => "VIDEO",
    }
}

fn image_scale_mode_to_kiwi(mode: ImageScaleMode) -> &'static str {
    match mode {
        ImageScaleMode::Crop => "STRETCH",
        ImageScaleMode::Fill => "FILL",
        ImageScaleMode::Fit => "FIT",
        ImageScaleMode::Tile => "TILE",
    }
}

fn write_paint_filter(paint: &mut JsObject, filters: Option<&ImageFilters>) {
    let Some(f) = filters else {
        return;
    };
    const PAINT_FILTER_CONTRAST: f64 = 0.3;
    let mut pf = JsObject::new();
    let fields: [(&str, Option<f64>); 7] = [
        ("exposure", f.exposure.value().copied()),
        ("contrast", f.contrast.value().copied()),
        ("vibrance", f.saturation.value().copied()),
        ("temperature", f.temperature.value().copied()),
        ("tint", f.tint.value().copied()),
        ("highlights", f.highlights.value().copied()),
        ("shadows", f.shadows.value().copied()),
    ];
    for (to, val) in fields {
        if let Some(v) = val
            && v != 0.0
            && !v.is_nan()
        {
            let final_v = if to == "contrast" {
                v * PAINT_FILTER_CONTRAST
            } else {
                v
            };
            pf.insert(to, JsValue::Number(final_v));
        }
    }
    if !pf.is_empty() {
        paint.insert("paintFilter", JsValue::Object(pf));
    }
}

#[allow(clippy::too_many_arguments)]
fn build_kiwi_paint(
    type_: FillType,
    color: &Color,
    opacity: f64,
    visible: bool,
    blend_mode: Option<BlendMode>,
    gradient_stops: Option<&[scene_graph::types::GradientStop]>,
    gradient_transform: Option<&Matrix>,
    image_hash: Option<&JsString>,
    image_scale_mode: Option<ImageScaleMode>,
    image_transform: Option<&Matrix>,
    image_rotation: Option<f64>,
    filters: Option<&ImageFilters>,
    source_node_id: Option<&JsString>,
    scale: Option<f64>,
    spacing: Option<f64>,
    pattern_spacing: Option<&Vector>,
    pattern_tile_type: Option<PatternTileType>,
    vertical_alignment: Option<PatternAlignment>,
    horizontal_alignment: Option<PatternAlignment>,
    noise_type: Option<NoiseType>,
    density: Option<f64>,
    noise_size: Option<&Vector>,
    custom_effect_id: Option<&JsString>,
) -> Result<JsObject, String> {
    let mut paint = JsObject::new();
    paint.insert("type", JsValue::string(fill_type_to_kiwi(type_)));
    paint.insert("color", JsValue::Object(color_to_js(color)));
    paint.insert("opacity", JsValue::Number(opacity));
    paint.insert("visible", JsValue::Bool(visible));
    paint.insert(
        "blendMode",
        JsValue::string(blend_mode.map_or("NORMAL", BlendMode::as_str)),
    );
    if let Some(stops) = gradient_stops {
        let arr: Vec<JsValue> = stops
            .iter()
            .map(|s| {
                let mut o = JsObject::new();
                o.insert("color", JsValue::Object(color_to_js(&s.color)));
                o.insert("position", JsValue::Number(s.position));
                JsValue::Object(o)
            })
            .collect();
        paint.insert("stops", JsValue::Array(arr));
    }
    if let Some(gt) = gradient_transform {
        paint.insert("transform", JsValue::Object(matrix_to_js(gt)));
    }
    if let Some(hash) = image_hash.filter(|h| !h.0.is_empty()) {
        let mut img = JsObject::new();
        img.insert("hash", JsValue::Bytes(hex_to_bytes(&hash.to_string())?));
        paint.insert("image", JsValue::Object(img));
    }
    if let Some(mode) = image_scale_mode {
        paint.insert(
            "imageScaleMode",
            JsValue::string(image_scale_mode_to_kiwi(mode)),
        );
    }
    if let Some(it) = image_transform {
        paint.insert("transform", JsValue::Object(matrix_to_js(it)));
    }
    if let Some(rot) = image_rotation
        && rot != 0.0
        && !rot.is_nan()
    {
        paint.insert("rotation", JsValue::Number(rot));
    }
    write_paint_filter(&mut paint, filters);
    if let Some(snid) = source_node_id.filter(|s| !s.0.is_empty()) {
        paint.insert(
            "sourceNodeId",
            JsValue::Object(string_to_guid(&snid.to_string()).to_js_object()),
        );
    }
    if let Some(s) = scale
        && s != 0.0
        && !s.is_nan()
    {
        paint.insert("scale", JsValue::Number(s));
    }
    if let Some(sp) = spacing
        && sp != 0.0
        && !sp.is_nan()
    {
        paint.insert("spacing", JsValue::Number(sp));
    }
    if let Some(ps) = pattern_spacing {
        paint.insert("patternSpacing", JsValue::Object(vector_to_js(ps)));
    }
    if let Some(pt) = pattern_tile_type {
        paint.insert("patternTileType", JsValue::string(pt.as_str()));
    }
    if let Some(va) = vertical_alignment {
        paint.insert("verticalAlignment", JsValue::string(va.as_str()));
    }
    if let Some(ha) = horizontal_alignment {
        paint.insert("horizontalAlignment", JsValue::string(ha.as_str()));
    }
    if let Some(nt) = noise_type {
        paint.insert("noiseType", JsValue::string(nt.as_str()));
    }
    if let Some(d) = density {
        paint.insert("density", JsValue::Number(d));
    }
    if let Some(ns) = noise_size {
        paint.insert("noiseSize", JsValue::Object(vector_to_js(ns)));
    }
    if let Some(ce) = custom_effect_id.filter(|s| !s.0.is_empty()) {
        let mut wrap = JsObject::new();
        wrap.insert(
            "guid",
            JsValue::Object(string_to_guid(&ce.to_string()).to_js_object()),
        );
        paint.insert("customEffectId", JsValue::Object(wrap));
    }
    Ok(paint)
}

pub fn fill_to_kiwi_paint(fill: &Fill) -> Result<JsObject, String> {
    build_kiwi_paint(
        fill.type_,
        &fill.color,
        fill.opacity,
        fill.visible,
        fill.blend_mode.value().copied(),
        fill.gradient_stops.value().map(Vec::as_slice),
        fill.gradient_transform.value(),
        fill.image_hash.value(),
        fill.image_scale_mode.value().copied(),
        fill.image_transform.value(),
        fill.image_rotation.value().copied(),
        fill.filters.value(),
        fill.source_node_id.value(),
        fill.scale.value().copied(),
        fill.spacing.value().copied(),
        fill.pattern_spacing.value(),
        fill.pattern_tile_type.value().copied(),
        fill.vertical_alignment.value().copied(),
        fill.horizontal_alignment.value().copied(),
        fill.noise_type.value().copied(),
        fill.density.value().copied(),
        fill.noise_size.value(),
        fill.custom_effect_id.value(),
    )
}

pub fn stroke_to_kiwi_paint(stroke: &Stroke) -> Result<JsObject, String> {
    build_kiwi_paint(
        stroke.type_,
        &stroke.color,
        stroke.opacity,
        stroke.visible,
        stroke.blend_mode.value().copied(),
        stroke.gradient_stops.value().map(Vec::as_slice),
        stroke.gradient_transform.value(),
        stroke.image_hash.value(),
        stroke.image_scale_mode.value().copied(),
        stroke.image_transform.value(),
        stroke.image_rotation.value().copied(),
        stroke.filters.value(),
        stroke.source_node_id.value(),
        stroke.scale.value().copied(),
        stroke.spacing.value().copied(),
        stroke.pattern_spacing.value(),
        stroke.pattern_tile_type.value().copied(),
        stroke.vertical_alignment.value().copied(),
        stroke.horizontal_alignment.value().copied(),
        stroke.noise_type.value().copied(),
        stroke.density.value().copied(),
        stroke.noise_size.value(),
        stroke.custom_effect_id.value(),
    )
}

pub fn bound_variable_of<'a>(node: &'a SceneNode, field: &str) -> Option<&'a JsString> {
    node.bound_variables.value()?.0.iter().find_map(|(k, v)| {
        if k == field && !v.0.is_empty() {
            Some(v)
        } else {
            None
        }
    })
}

pub fn apply_color_variable_binding(
    ctx: &SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    mut paint: JsObject,
    field: &str,
) -> JsObject {
    let Some(var_id) = bound_variable_of(node, field) else {
        paint.remove("colorVar");
        return paint;
    };
    let alias = variable_alias(ctx.graph, var_id, ctx.var_id_to_guid.as_ref());
    let mut val = JsObject::new();
    val.insert("alias", JsValue::Object(alias));
    let mut color_var = JsObject::new();
    color_var.insert("dataType", JsValue::string("ALIAS"));
    color_var.insert("resolvedDataType", JsValue::string("COLOR"));
    color_var.insert("value", JsValue::Object(val));
    paint.insert("colorVar", JsValue::Object(color_var));
    paint
}

pub fn create_fill_paints(
    ctx: &SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
) -> Result<Vec<JsValue>, String> {
    let Some(fills) = node.fills.value() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(fills.len());
    for (index, fill) in fills.iter().enumerate() {
        let paint = fill_to_kiwi_paint(fill)?;
        let field = format!("fills/{index}/color");
        out.push(JsValue::Object(apply_color_variable_binding(
            ctx, node, paint, &field,
        )));
    }
    Ok(out)
}

pub fn create_stroke_paints(
    ctx: &SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
) -> Result<Vec<JsValue>, String> {
    let Some(strokes) = node.strokes.value() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(strokes.len());
    for (index, stroke) in strokes.iter().enumerate() {
        let paint = stroke_to_kiwi_paint(stroke)?;
        let field = format!("strokes/{index}/color");
        out.push(JsValue::Object(apply_color_variable_binding(
            ctx, node, paint, &field,
        )));
    }
    Ok(out)
}

pub fn resolve_instance_guid(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    id: &JsString,
    local_id_counter: &mut f64,
) -> Option<Guid> {
    if let Some(ok) = ctx
        .graph
        .node(id)
        .and_then(|n| n.override_key.value())
        .and_then(|o| o.as_ref())
        .filter(|s| !s.0.is_empty())
        && let Some(g) = parse_guid_or_null(&ok.to_string())
    {
        return Some(g);
    }
    get_or_create_node_guid(ctx, id, local_id_counter)
}

pub fn js_stringify(val: &JsValue) -> JsString {
    JsString(js_json::stringify(&js_value::to_json(val)))
}

pub fn set_plugin_data_raw(entries: &mut Vec<PluginDataEntry>, key: &str, value: Option<JsString>) {
    let key_js = JsString::from(key);
    let pid_js = JsString::from(scene_graph::scene::plugin_data::PAIRDRAW_PLUGIN_ID);
    entries.retain(|e| {
        let pid = e.plugin_id.to_string();
        !((pid == scene_graph::scene::plugin_data::PAIRDRAW_PLUGIN_ID || pid == "open-pencil")
            && e.key == key_js)
    });
    if let Some(v) = value {
        entries.push(PluginDataEntry {
            key: key_js,
            plugin_id: pid_js,
            value: v,
        });
    }
}
