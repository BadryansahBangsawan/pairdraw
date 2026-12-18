//! Corner radii, auto-layout, grid layout, vector geometry, and variable bindings serialization.
//! Ports `packages/fig/src/node-change/serialize.ts` helpers and `vector/network.ts` encoder.

use std::collections::HashMap;

use indexmap::IndexMap;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::plugin_data::{
    fields as pd_fields, has_plugin_data, read_plugin_data, with_plugin_data,
};
use scene_graph::types::{
    AxisSizingMode, Field, FigmaLayoutMetadata, FigmaLayoutMetadataEntry, GridTrack,
    GridTrackSizing, HandleMirroring, JsString, LayoutAlign, LayoutAlignSelf, LayoutCounterAlign,
    LayoutMode, LayoutWrap, MaskType, NodeType, SceneNode, SceneNodeLayoutPositioning, Slot,
    VectorNetwork, VectorVertex, WindingRule,
};

use crate::export::context::{fill_to_kiwi_paint, set_plugin_data_raw};
use crate::fill_sizing::{OwnSizingField, fills_own_sizing_axis};
use crate::guid::{Guid, guid_to_string, string_to_guid};
use crate::source_metadata::{effective_figma_raw_node_fields, read_effective_figma_raw_field};
use crate::variable_bindings::{
    exported_variable_consumption_entries, merge_variable_consumption_maps,
};

const NO_GRID_TRACK: Guid = Guid {
    session_id: 0.0,
    local_id: 0.0,
};

pub fn serialize_corner_radii(node: &SceneNode, nc: &mut JsObject) {
    let tl = node.top_left_radius.value().copied().unwrap_or(0.0);
    let tr = node.top_right_radius.value().copied().unwrap_or(0.0);
    let bl = node.bottom_left_radius.value().copied().unwrap_or(0.0);
    let br = node.bottom_right_radius.value().copied().unwrap_or(0.0);
    let cr = node.corner_radius.value().copied().unwrap_or(0.0);
    let ind = node.independent_corners.value().copied().unwrap_or(false);
    let any_individual = tl > 0.0 || tr > 0.0 || bl > 0.0 || br > 0.0;
    if cr > 0.0 {
        nc.insert("cornerRadius", JsValue::Number(cr));
    }
    let raw = effective_figma_raw_node_fields(node);
    if any_individual || ind {
        let has_source_id = node
            .source
            .value()
            .and_then(|s| s.id.as_ref())
            .is_some_and(|s| !s.0.is_empty());
        let raw_ind = if has_source_id {
            match raw.get("rectangleCornerRadiiIndependent") {
                Some(JsValue::Bool(b)) => Some(*b),
                _ => None,
            }
        } else {
            None
        };
        nc.insert(
            "rectangleCornerRadiiIndependent",
            JsValue::Bool(raw_ind.unwrap_or(ind)),
        );
        nc.insert("rectangleTopLeftCornerRadius", JsValue::Number(tl));
        nc.insert("rectangleTopRightCornerRadius", JsValue::Number(tr));
        nc.insert("rectangleBottomLeftCornerRadius", JsValue::Number(bl));
        nc.insert("rectangleBottomRightCornerRadius", JsValue::Number(br));
    }
    let cs = node.corner_smoothing.value().copied().unwrap_or(0.0);
    if cs > 0.0 || raw.contains_key("cornerSmoothing") {
        nc.insert("cornerSmoothing", JsValue::Number(cs));
    }
}

fn normalize_stack_mode(value: Option<&str>) -> Option<&'static str> {
    match value {
        Some("HORIZONTAL") => Some("HORIZONTAL"),
        Some("VERTICAL") => Some("VERTICAL"),
        Some("GRID") => Some("GRID"),
        Some("NONE") => Some("NONE"),
        _ => None,
    }
}

fn normalize_stack_sizing(value: Option<&str>) -> Option<&'static str> {
    match value {
        Some("FIXED") => Some("FIXED"),
        Some("RESIZE_TO_FIT") => Some("RESIZE_TO_FIT"),
        Some("RESIZE_TO_FIT_WITH_IMPLICIT_SIZE") => Some("RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"),
        _ => None,
    }
}

fn normalize_stack_justify(value: Option<&str>) -> Option<String> {
    match value {
        Some("SPACE_EVENLY" | "SPACE_AROUND") => Some("SPACE_BETWEEN".to_string()),
        Some(v) => Some(v.to_string()),
        None => None,
    }
}

fn normalize_stack_counter_align(value: Option<&str>) -> Option<String> {
    match value {
        Some("SPACE_EVENLY") => Some("SPACE_BETWEEN".to_string()),
        Some(v) => Some(v.to_string()),
        None => None,
    }
}

fn normalize_stack_counter_align_items(value: Option<&str>) -> Option<String> {
    let norm = normalize_stack_counter_align(value);
    if norm.as_deref() == Some("STRETCH") {
        Some("MIN".to_string())
    } else {
        norm
    }
}

fn export_sizing(value: AxisSizingMode) -> &'static str {
    if value == AxisSizingMode::Hug {
        "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
    } else {
        "FIXED"
    }
}

fn serialize_inherited_counter_axis_stretch(node: &SceneNode, nc: &mut JsObject, graph: &Graph) {
    let Some(parent_id) = node
        .parent_id
        .value()
        .and_then(|p| p.as_ref())
        .filter(|p| !p.0.is_empty())
    else {
        return;
    };
    if node.layout_align_self.value().copied() != Some(LayoutAlignSelf::Auto)
        || node.layout_positioning.value().copied() == Some(SceneNodeLayoutPositioning::Absolute)
    {
        return;
    }
    let Some(parent) = graph.node(parent_id) else {
        return;
    };
    let parent_stretch =
        parent.counter_axis_align.value().copied() == Some(LayoutCounterAlign::Stretch);
    let parent_stack = matches!(
        parent.layout_mode.value().copied(),
        Some(LayoutMode::Horizontal | LayoutMode::Vertical)
    );
    if parent_stretch && parent_stack {
        nc.insert("stackChildAlignSelf", JsValue::string("STRETCH"));
    }
}

fn preserve_trailing_padding(
    explicit_value: Option<f64>,
    leading_value: Option<f64>,
    base_value: Option<f64>,
    normalized_value: f64,
) -> Option<f64> {
    if explicit_value.is_some() {
        return explicit_value;
    }
    let inherited = leading_value.or(base_value).unwrap_or(normalized_value);
    if normalized_value != inherited {
        Some(normalized_value)
    } else {
        None
    }
}

fn serialize_size_constraints(node: &SceneNode, nc: &mut JsObject) {
    if let Some(Some(ar)) = node.target_aspect_ratio.value() {
        let mut inner = JsObject::new();
        inner.insert("x", JsValue::Number(ar.x));
        inner.insert("y", JsValue::Number(ar.y));
        let mut wrap = JsObject::new();
        wrap.insert("value", JsValue::Object(inner));
        nc.insert("targetAspectRatio", JsValue::Object(wrap));
    }
    let min_w = node.min_width.value().and_then(|v| *v);
    let min_h = node.min_height.value().and_then(|v| *v);
    if min_w.is_some() || min_h.is_some() {
        let mut inner = JsObject::new();
        inner.insert("x", JsValue::Number(min_w.unwrap_or(0.0)));
        inner.insert("y", JsValue::Number(min_h.unwrap_or(0.0)));
        let mut wrap = JsObject::new();
        wrap.insert("value", JsValue::Object(inner));
        nc.insert("minSize", JsValue::Object(wrap));
    }
    let max_w = node.max_width.value().and_then(|v| *v);
    let max_h = node.max_height.value().and_then(|v| *v);
    if max_w.is_some() || max_h.is_some() {
        let mut inner = JsObject::new();
        inner.insert("x", JsValue::Number(max_w.unwrap_or(f64::INFINITY)));
        inner.insert("y", JsValue::Number(max_h.unwrap_or(f64::INFINITY)));
        let mut wrap = JsObject::new();
        wrap.insert("value", JsValue::Object(inner));
        nc.insert("maxSize", JsValue::Object(wrap));
    }
}

fn is_own_sizing_field(field: &str) -> bool {
    matches!(
        field,
        "layoutMode"
            | "primaryAxisSizing"
            | "counterAxisSizing"
            | "layoutGrow"
            | "layoutAlignSelf"
            | "layoutPositioning"
    )
}

fn fix_filled_own_sizing(node: &SceneNode, nc: &mut JsObject, graph: &Graph) {
    let imported = node.source.value().is_some_and(|s| s.fig.layout.is_some());
    if imported {
        let edited = node.source.value().is_some_and(|s| {
            s.edited_fields
                .iter()
                .any(|f| is_own_sizing_field(&f.to_string()))
        });
        if !edited {
            return;
        }
    }
    if fills_own_sizing_axis(graph, node, OwnSizingField::StackPrimarySizing) {
        nc.insert("stackPrimarySizing", JsValue::string("FIXED"));
    }
    if fills_own_sizing_axis(graph, node, OwnSizingField::StackCounterSizing) {
        nc.insert("stackCounterSizing", JsValue::string("FIXED"));
    }
}

fn write_layout_direction(node: &mut SceneNode) -> Result<(), String> {
    // `withPluginData(node.pluginData, layoutDirection, node.layoutDirection)`: an undefined
    // direction (a design-JSX layer with no `flow`/`dir`) removes the entry instead of writing AUTO.
    let current = node.plugin_data.value().map(Vec::as_slice);
    let value = node
        .layout_direction
        .value()
        .copied()
        .map(|d| JsValue::string(d.as_str()));
    let updated = with_plugin_data(current, &pd_fields::LAYOUT_DIRECTION, value.as_ref());
    node.plugin_data = Field::Value(updated?);
    Ok(())
}

fn write_primary_axis_align(node: &mut SceneNode) -> Result<(), String> {
    let val = if node.primary_axis_align.value().copied() == Some(LayoutAlign::SpaceAround) {
        Some(JsValue::string("SPACE_AROUND"))
    } else {
        None
    };
    let current = node.plugin_data.value().map(Vec::as_slice);
    let stored = read_plugin_data(current, &pd_fields::PRIMARY_AXIS_ALIGN);
    if stored == val
        && (val.is_some() || !has_plugin_data(current, pd_fields::PRIMARY_AXIS_ALIGN.key))
    {
        return Ok(());
    }
    let updated = with_plugin_data(current, &pd_fields::PRIMARY_AXIS_ALIGN, val.as_ref());
    node.plugin_data = Field::Value(updated?);
    Ok(())
}

fn lm_slot<'a>(l: &'a FigmaLayoutMetadata, key: &str) -> Option<&'a FigmaLayoutMetadataEntry> {
    l.0.iter().find(|e| e.key() == key)
}

fn lm_num(l: &FigmaLayoutMetadata, key: &str) -> Option<f64> {
    use FigmaLayoutMetadataEntry as E;
    match lm_slot(l, key)? {
        E::Stackchildprimarygrow(Slot::Value(n))
        | E::Stackcounterspacing(Slot::Value(n))
        | E::Stackhorizontalpadding(Slot::Value(n))
        | E::Stackpadding(Slot::Value(n))
        | E::Stackpaddingbottom(Slot::Value(n))
        | E::Stackpaddingright(Slot::Value(n))
        | E::Stackspacing(Slot::Value(n))
        | E::Stackverticalpadding(Slot::Value(n)) => Some(*n),
        _ => None,
    }
}

fn lm_bool(l: &FigmaLayoutMetadata, key: &str) -> Option<bool> {
    use FigmaLayoutMetadataEntry as E;
    match lm_slot(l, key)? {
        E::Borderstakespace(Slot::Value(b)) | E::Stackreversezindex(Slot::Value(b)) => Some(*b),
        _ => None,
    }
}

fn lm_str(l: &FigmaLayoutMetadata, key: &str) -> Option<String> {
    use FigmaLayoutMetadataEntry as E;
    match lm_slot(l, key)? {
        E::Stackchildalignself(Slot::Value(s))
        | E::Stackcounteralign(Slot::Value(s))
        | E::Stackcounteralignitems(Slot::Value(s))
        | E::Stackcountersizing(Slot::Value(s))
        | E::Stackjustify(Slot::Value(s))
        | E::Stackmode(Slot::Value(s))
        | E::Stackpositioning(Slot::Value(s))
        | E::Stackprimaryalignitems(Slot::Value(s))
        | E::Stackprimarysizing(Slot::Value(s))
        | E::Stackwrap(Slot::Value(s)) => Some(s.to_string()),
        _ => None,
    }
}

fn insert_opt_str(nc: &mut JsObject, key: &str, val: Option<&str>) {
    match val {
        Some(s) => {
            nc.insert(key, JsValue::string(s));
        }
        None => {
            nc.insert(key, JsValue::Undefined);
        }
    }
}

fn insert_opt_num(nc: &mut JsObject, key: &str, val: Option<f64>) {
    match val {
        Some(n) => {
            nc.insert(key, JsValue::Number(n));
        }
        None => {
            nc.insert(key, JsValue::Undefined);
        }
    }
}

fn insert_opt_bool(nc: &mut JsObject, key: &str, val: Option<bool>) {
    match val {
        Some(b) => {
            nc.insert(key, JsValue::Bool(b));
        }
        None => {
            nc.insert(key, JsValue::Undefined);
        }
    }
}

fn apply_edited_layout_fields(node: &mut SceneNode, nc: &mut JsObject) -> Result<(), String> {
    let edited: Vec<String> = node
        .source
        .value()
        .map(|s| s.edited_fields.iter().map(ToString::to_string).collect())
        .unwrap_or_default();
    for field in &edited {
        match field.as_str() {
            "layoutMode" => {
                let m = node.layout_mode.value().map(|v| v.as_str());
                insert_opt_str(nc, "stackMode", normalize_stack_mode(m));
            }
            "itemSpacing" => {
                nc.insert(
                    "stackSpacing",
                    JsValue::Number(node.item_spacing.value().copied().unwrap_or(0.0)),
                );
            }
            "paddingLeft" => {
                nc.insert(
                    "stackHorizontalPadding",
                    JsValue::Number(node.padding_left.value().copied().unwrap_or(0.0)),
                );
            }
            "paddingRight" => {
                nc.insert(
                    "stackPaddingRight",
                    JsValue::Number(node.padding_right.value().copied().unwrap_or(0.0)),
                );
            }
            "paddingTop" => {
                nc.insert(
                    "stackVerticalPadding",
                    JsValue::Number(node.padding_top.value().copied().unwrap_or(0.0)),
                );
            }
            "paddingBottom" => {
                nc.insert(
                    "stackPaddingBottom",
                    JsValue::Number(node.padding_bottom.value().copied().unwrap_or(0.0)),
                );
            }
            "primaryAxisSizing" => {
                let s = node
                    .primary_axis_sizing
                    .value()
                    .copied()
                    .unwrap_or(AxisSizingMode::Fixed);
                nc.insert("stackPrimarySizing", JsValue::string(export_sizing(s)));
            }
            "counterAxisSizing" => {
                let s = node
                    .counter_axis_sizing
                    .value()
                    .copied()
                    .unwrap_or(AxisSizingMode::Fixed);
                nc.insert("stackCounterSizing", JsValue::string(export_sizing(s)));
            }
            "primaryAxisAlign" => {
                let a = node.primary_axis_align.value().map(|v| v.as_str());
                insert_opt_str(
                    nc,
                    "stackPrimaryAlignItems",
                    normalize_stack_justify(a).as_deref(),
                );
            }
            "counterAxisAlign" => {
                let a = node.counter_axis_align.value().map(|v| v.as_str());
                insert_opt_str(
                    nc,
                    "stackCounterAlignItems",
                    normalize_stack_counter_align_items(a).as_deref(),
                );
            }
            "layoutGrow" => {
                nc.insert(
                    "stackChildPrimaryGrow",
                    JsValue::Number(node.layout_grow.value().copied().unwrap_or(0.0)),
                );
            }
            "layoutAlignSelf" => {
                let a = node
                    .layout_align_self
                    .value()
                    .copied()
                    .map_or("AUTO", LayoutAlignSelf::as_str);
                nc.insert("stackChildAlignSelf", JsValue::string(a));
            }
            "layoutPositioning" => {
                let p = node
                    .layout_positioning
                    .value()
                    .copied()
                    .map_or("AUTO", SceneNodeLayoutPositioning::as_str);
                nc.insert("stackPositioning", JsValue::string(p));
            }
            "layoutWrap" => {
                let w = node
                    .layout_wrap
                    .value()
                    .copied()
                    .map_or("NO_WRAP", LayoutWrap::as_str);
                nc.insert("stackWrap", JsValue::string(w));
            }
            "counterAxisSpacing" => {
                nc.insert(
                    "stackCounterSpacing",
                    JsValue::Number(node.counter_axis_spacing.value().copied().unwrap_or(0.0)),
                );
            }
            "strokesIncludedInLayout" => {
                nc.insert(
                    "bordersTakeSpace",
                    JsValue::Bool(
                        node.strokes_included_in_layout
                            .value()
                            .copied()
                            .unwrap_or(false),
                    ),
                );
            }
            "itemReverseZIndex" => {
                nc.insert(
                    "stackReverseZIndex",
                    JsValue::Bool(node.item_reverse_z_index.value().copied().unwrap_or(false)),
                );
            }
            _ => {}
        }
    }
    if edited.iter().any(|f| f == "layoutDirection") {
        write_layout_direction(node)?;
    }
    Ok(())
}

pub fn serialize_layout_props(
    node: &mut SceneNode,
    nc: &mut JsObject,
    graph: &Graph,
) -> Result<(), String> {
    let has_source_id = node
        .source
        .value()
        .and_then(|s| s.id.as_ref())
        .is_some_and(|s| !s.0.is_empty());
    if !has_source_id {
        write_layout_direction(node)?;
    }
    write_primary_axis_align(node)?;
    serialize_size_constraints(node, nc);

    if let Some(fig_layout) = node
        .source
        .value()
        .and_then(|s| s.fig.layout.as_ref())
        .cloned()
    {
        let sm = lm_str(&fig_layout, "stackMode");
        insert_opt_str(nc, "stackMode", normalize_stack_mode(sm.as_deref()));
        insert_opt_num(nc, "stackSpacing", lm_num(&fig_layout, "stackSpacing"));
        insert_opt_num(nc, "stackPadding", lm_num(&fig_layout, "stackPadding"));
        let pr = preserve_trailing_padding(
            lm_num(&fig_layout, "stackPaddingRight"),
            lm_num(&fig_layout, "stackHorizontalPadding"),
            lm_num(&fig_layout, "stackPadding"),
            node.padding_right.value().copied().unwrap_or(0.0),
        );
        insert_opt_num(nc, "stackPaddingRight", pr);
        let pb = preserve_trailing_padding(
            lm_num(&fig_layout, "stackPaddingBottom"),
            lm_num(&fig_layout, "stackVerticalPadding"),
            lm_num(&fig_layout, "stackPadding"),
            node.padding_bottom.value().copied().unwrap_or(0.0),
        );
        insert_opt_num(nc, "stackPaddingBottom", pb);
        let sca = lm_str(&fig_layout, "stackCounterAlign");
        insert_opt_str(
            nc,
            "stackCounterAlign",
            normalize_stack_counter_align(sca.as_deref()).as_deref(),
        );
        let sj = lm_str(&fig_layout, "stackJustify");
        insert_opt_str(
            nc,
            "stackJustify",
            normalize_stack_justify(sj.as_deref()).as_deref(),
        );
        let scai = lm_str(&fig_layout, "stackCounterAlignItems");
        insert_opt_str(
            nc,
            "stackCounterAlignItems",
            normalize_stack_counter_align_items(scai.as_deref()).as_deref(),
        );
        let spai = lm_str(&fig_layout, "stackPrimaryAlignItems");
        insert_opt_str(
            nc,
            "stackPrimaryAlignItems",
            normalize_stack_justify(spai.as_deref()).as_deref(),
        );
        let sps = lm_str(&fig_layout, "stackPrimarySizing");
        if let Some(v) = normalize_stack_sizing(sps.as_deref()) {
            nc.insert("stackPrimarySizing", JsValue::string(v));
        }
        let scs = lm_str(&fig_layout, "stackCounterSizing");
        if let Some(v) = normalize_stack_sizing(scs.as_deref()) {
            nc.insert("stackCounterSizing", JsValue::string(v));
        }
        insert_opt_num(
            nc,
            "stackVerticalPadding",
            lm_num(&fig_layout, "stackVerticalPadding"),
        );
        insert_opt_num(
            nc,
            "stackHorizontalPadding",
            lm_num(&fig_layout, "stackHorizontalPadding"),
        );
        let sw = lm_str(&fig_layout, "stackWrap");
        insert_opt_str(nc, "stackWrap", sw.as_deref());
        let sp = lm_str(&fig_layout, "stackPositioning");
        insert_opt_str(nc, "stackPositioning", sp.as_deref());
        insert_opt_num(
            nc,
            "stackChildPrimaryGrow",
            lm_num(&fig_layout, "stackChildPrimaryGrow"),
        );
        let scas = lm_str(&fig_layout, "stackChildAlignSelf");
        insert_opt_str(nc, "stackChildAlignSelf", scas.as_deref());
        insert_opt_num(
            nc,
            "stackCounterSpacing",
            lm_num(&fig_layout, "stackCounterSpacing"),
        );
        insert_opt_bool(
            nc,
            "bordersTakeSpace",
            lm_bool(&fig_layout, "bordersTakeSpace"),
        );
        if lm_bool(&fig_layout, "stackReverseZIndex") == Some(true) {
            nc.insert("stackReverseZIndex", JsValue::Bool(true));
        }
        serialize_inherited_counter_axis_stretch(node, nc, graph);
        apply_edited_layout_fields(node, nc)?;
        fix_filled_own_sizing(node, nc, graph);
        return Ok(());
    }

    let layout_mode = node
        .layout_mode
        .value()
        .copied()
        .unwrap_or(LayoutMode::None);
    if layout_mode != LayoutMode::None && layout_mode != LayoutMode::Grid {
        nc.insert("stackMode", JsValue::string(layout_mode.as_str()));
        nc.insert(
            "stackSpacing",
            JsValue::Number(node.item_spacing.value().copied().unwrap_or(0.0)),
        );
        nc.insert(
            "stackVerticalPadding",
            JsValue::Number(node.padding_top.value().copied().unwrap_or(0.0)),
        );
        nc.insert(
            "stackHorizontalPadding",
            JsValue::Number(node.padding_left.value().copied().unwrap_or(0.0)),
        );
        nc.insert(
            "stackPaddingBottom",
            JsValue::Number(node.padding_bottom.value().copied().unwrap_or(0.0)),
        );
        nc.insert(
            "stackPaddingRight",
            JsValue::Number(node.padding_right.value().copied().unwrap_or(0.0)),
        );
        let pas = node
            .primary_axis_sizing
            .value()
            .copied()
            .unwrap_or(AxisSizingMode::Fixed);
        let cas = node
            .counter_axis_sizing
            .value()
            .copied()
            .unwrap_or(AxisSizingMode::Fixed);
        nc.insert("stackPrimarySizing", JsValue::string(export_sizing(pas)));
        nc.insert("stackCounterSizing", JsValue::string(export_sizing(cas)));
        let paa = node.primary_axis_align.value().map(|v| v.as_str());
        insert_opt_str(
            nc,
            "stackPrimaryAlignItems",
            normalize_stack_justify(paa).as_deref(),
        );
        let caa = node.counter_axis_align.value().map(|v| v.as_str());
        insert_opt_str(
            nc,
            "stackCounterAlignItems",
            normalize_stack_counter_align_items(caa).as_deref(),
        );
        if node.layout_wrap.value().copied() == Some(LayoutWrap::Wrap) {
            nc.insert("stackWrap", JsValue::string("WRAP"));
        }
        let cas_spacing = node.counter_axis_spacing.value().copied().unwrap_or(0.0);
        if cas_spacing > 0.0 {
            nc.insert("stackCounterSpacing", JsValue::Number(cas_spacing));
        }
        nc.insert(
            "bordersTakeSpace",
            JsValue::Bool(
                node.strokes_included_in_layout
                    .value()
                    .copied()
                    .unwrap_or(false),
            ),
        );
    }
    if node.item_reverse_z_index.value().copied() == Some(true) {
        nc.insert("stackReverseZIndex", JsValue::Bool(true));
    }
    if node.layout_positioning.value().copied() == Some(SceneNodeLayoutPositioning::Absolute) {
        nc.insert("stackPositioning", JsValue::string("ABSOLUTE"));
    }
    let grow = node.layout_grow.value().copied().unwrap_or(0.0);
    if grow > 0.0 {
        nc.insert("stackChildPrimaryGrow", JsValue::Number(grow));
    }
    let align_self = node
        .layout_align_self
        .value()
        .copied()
        .unwrap_or(LayoutAlignSelf::Auto);
    if align_self != LayoutAlignSelf::Auto {
        nc.insert("stackChildAlignSelf", JsValue::string(align_self.as_str()));
    } else {
        serialize_inherited_counter_axis_stretch(node, nc, graph);
    }
    fix_filled_own_sizing(node, nc, graph);
    Ok(())
}

fn grid_fields_edited(node: &SceneNode) -> bool {
    let Some(source) = node.source.value() else {
        return true;
    };
    if source.id.as_ref().is_none_or(|s| s.0.is_empty()) {
        return true;
    }
    source.edited_fields.iter().any(|f| {
        matches!(
            f.to_string().as_str(),
            "gridTemplateColumns"
                | "gridTemplateRows"
                | "gridColumnGap"
                | "gridRowGap"
                | "gridPosition"
        )
    })
}

fn grid_track_guid(parent_guid: Guid, is_rows: bool, index: f64) -> Guid {
    Guid {
        session_id: parent_guid.session_id,
        local_id: f64::from(0x7f00_0000_u32 + if is_rows { 0x10000 } else { 0 }) + index,
    }
}

fn raw_grid_track_guid(parent: &SceneNode, is_rows: bool, index: usize) -> Option<Guid> {
    let key = if is_rows { "gridRows" } else { "gridColumns" };
    let source = parent.source.value()?;
    let map = source
        .fig
        .raw_node_fields
        .0
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)?;
    let JsValue::Object(obj) = map else {
        return None;
    };
    let JsValue::Array(entries) = obj.get("entries")? else {
        return None;
    };
    let mut tracks: Vec<(Guid, String)> = entries
        .iter()
        .filter_map(|e| {
            let JsValue::Object(eo) = e else {
                return None;
            };
            let JsValue::Object(id_obj) = eo.get("id")? else {
                return None;
            };
            let guid = Guid::from_js_object(id_obj)?;
            let pos = match eo.get("position") {
                Some(JsValue::String(u)) => String::from_utf16_lossy(u),
                _ => String::new(),
            };
            Some((guid, pos))
        })
        .collect();
    tracks.sort_by(|(_, a), (_, b)| a.encode_utf16().cmp(b.encode_utf16()));
    tracks.get(index).map(|(g, _)| *g)
}

fn write_grid_tracks(
    tracks: &[GridTrack],
    parent_guid: Guid,
    is_rows: bool,
) -> (JsObject, JsObject) {
    let mut pos_entries = Vec::with_capacity(tracks.len());
    let mut size_entries = Vec::with_capacity(tracks.len());
    for (index, track) in tracks.iter().enumerate() {
        let id = grid_track_guid(parent_guid, is_rows, index as f64);
        let pos = sg_order_keys::fractional_position(index as f64).unwrap_or_default();
        let mut pe = JsObject::new();
        pe.insert("id", JsValue::Object(id.to_js_object()));
        pe.insert("position", JsValue::string(&pos));
        pos_entries.push(JsValue::Object(pe));

        let sizing_type = match track.sizing {
            GridTrackSizing::Fr => "FLEX",
            GridTrackSizing::Auto => "HUG",
            GridTrackSizing::Fixed => "FIXED",
        };
        let mut min_s = JsObject::new();
        min_s.insert("type", JsValue::string(sizing_type));
        min_s.insert("value", JsValue::Number(track.value));
        let mut max_s = JsObject::new();
        max_s.insert("type", JsValue::string(sizing_type));
        max_s.insert("value", JsValue::Number(track.value));
        let mut ts = JsObject::new();
        ts.insert("minSizing", JsValue::Object(min_s));
        ts.insert("maxSizing", JsValue::Object(max_s));
        let mut se = JsObject::new();
        se.insert("id", JsValue::Object(id.to_js_object()));
        se.insert("trackSize", JsValue::Object(ts));
        size_entries.push(JsValue::Object(se));
    }
    let mut positions = JsObject::new();
    positions.insert("entries", JsValue::Array(pos_entries));
    let mut sizing = JsObject::new();
    sizing.insert("entries", JsValue::Array(size_entries));
    (positions, sizing)
}

fn has_raw_grid_fields(node: &SceneNode) -> bool {
    let Some(source) = node.source.value() else {
        return false;
    };
    source.fig.raw_node_fields.0.iter().any(|(k, _)| {
        matches!(
            k.to_string().as_str(),
            "gridRows"
                | "gridColumns"
                | "gridRowGap"
                | "gridColumnGap"
                | "gridRowAnchor"
                | "gridColumnAnchor"
        )
    })
}

fn write_grid_child_align(nc: &mut JsObject, node: &SceneNode) {
    let raw = effective_figma_raw_node_fields(node);
    let h = node
        .grid_child_horizontal_align
        .value()
        .map_or("AUTO", |v| v.as_str());
    if h != "AUTO" || raw.contains_key("gridChildHorizontalAlign") {
        nc.insert("gridChildHorizontalAlign", JsValue::string(h));
    }
    let v = node
        .grid_child_vertical_align
        .value()
        .map_or("AUTO", |v| v.as_str());
    if v != "AUTO" || raw.contains_key("gridChildVerticalAlign") {
        nc.insert("gridChildVerticalAlign", JsValue::string(v));
    }
}

pub fn serialize_grid_layout(
    node: &SceneNode,
    nc: &mut JsObject,
    guid: Guid,
    parent_guid: Guid,
    graph: &Graph,
) {
    let parent = node
        .parent_id
        .value()
        .and_then(|p| p.as_ref())
        .filter(|p| !p.0.is_empty())
        .and_then(|p| graph.node(p));
    let parent_in_grid =
        parent.is_some_and(|p| p.layout_mode.value().copied() == Some(LayoutMode::Grid));
    let parent_grid_edited = parent.is_some_and(grid_fields_edited);

    if parent_in_grid {
        write_grid_child_align(nc, node);
        if parent_grid_edited {
            if let Some(Some(gp)) = node.grid_position.value() {
                nc.insert(
                    "gridColumnAnchor",
                    JsValue::Object(grid_track_guid(parent_guid, false, gp.column).to_js_object()),
                );
                nc.insert(
                    "gridRowAnchor",
                    JsValue::Object(grid_track_guid(parent_guid, true, gp.row).to_js_object()),
                );
                nc.insert("gridColumnSpan", JsValue::Number(gp.column_span));
                nc.insert("gridRowSpan", JsValue::Number(gp.row_span));
            } else {
                nc.insert(
                    "gridColumnAnchor",
                    JsValue::Object(NO_GRID_TRACK.to_js_object()),
                );
                nc.insert(
                    "gridRowAnchor",
                    JsValue::Object(NO_GRID_TRACK.to_js_object()),
                );
                nc.insert("gridColumnSpan", JsValue::Number(1.0));
                nc.insert("gridRowSpan", JsValue::Number(1.0));
            }
        } else if let Some(Some(gp)) = node.grid_position.value()
            && node
                .source
                .value()
                .is_some_and(|s| s.edited_fields.iter().any(|f| f == "gridPosition"))
            && let Some(p) = parent
        {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "grid index"
            )]
            let row_idx = gp.row as usize;
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "grid index"
            )]
            let col_idx = gp.column as usize;
            if let Some(row) = raw_grid_track_guid(p, true, row_idx) {
                nc.insert("gridRowAnchor", JsValue::Object(row.to_js_object()));
            }
            if let Some(col) = raw_grid_track_guid(p, false, col_idx) {
                nc.insert("gridColumnAnchor", JsValue::Object(col.to_js_object()));
            }
            nc.insert("gridRowSpan", JsValue::Number(gp.row_span));
            nc.insert("gridColumnSpan", JsValue::Number(gp.column_span));
        }
    } else {
        let parent_left_grid = parent.is_some_and(|p| {
            p.layout_mode.value().copied() != Some(LayoutMode::Grid)
                && p.source
                    .value()
                    .is_some_and(|s| s.edited_fields.iter().any(|f| f == "layoutMode"))
        });
        if parent_left_grid || has_raw_grid_fields(node) {
            nc.insert(
                "gridColumnAnchor",
                JsValue::Object(NO_GRID_TRACK.to_js_object()),
            );
            nc.insert(
                "gridRowAnchor",
                JsValue::Object(NO_GRID_TRACK.to_js_object()),
            );
            nc.insert("gridRowSpan", JsValue::Number(1.0));
            nc.insert("gridColumnSpan", JsValue::Number(1.0));
        }
    }

    if node.layout_mode.value().copied() != Some(LayoutMode::Grid) {
        if has_raw_grid_fields(node) {
            nc.insert("gridRows", JsValue::Undefined);
            nc.insert("gridColumns", JsValue::Undefined);
            nc.insert("gridRowsSizing", JsValue::Undefined);
            nc.insert("gridColumnsSizing", JsValue::Undefined);
            nc.insert("gridRowGap", JsValue::Number(0.0));
            nc.insert("gridColumnGap", JsValue::Number(0.0));
            nc.insert("gridAutoTracks", JsValue::Undefined);
        }
        return;
    }

    nc.insert("stackMode", JsValue::string("GRID"));
    nc.insert(
        "stackSpacing",
        JsValue::Number(node.item_spacing.value().copied().unwrap_or(0.0)),
    );
    if !grid_fields_edited(node) {
        return;
    }
    let rows_slice = node
        .grid_template_rows
        .value()
        .map_or(&[][..], Vec::as_slice);
    let cols_slice = node
        .grid_template_columns
        .value()
        .map_or(&[][..], Vec::as_slice);
    let (rows_pos, rows_sizing) = write_grid_tracks(rows_slice, guid, true);
    let (cols_pos, cols_sizing) = write_grid_tracks(cols_slice, guid, false);
    nc.insert("gridRows", JsValue::Object(rows_pos));
    nc.insert("gridRowsSizing", JsValue::Object(rows_sizing));
    nc.insert("gridColumns", JsValue::Object(cols_pos));
    nc.insert("gridColumnsSizing", JsValue::Object(cols_sizing));
    nc.insert(
        "gridRowGap",
        JsValue::Number(node.grid_row_gap.value().copied().unwrap_or(0.0)),
    );
    nc.insert(
        "gridColumnGap",
        JsValue::Number(node.grid_column_gap.value().copied().unwrap_or(0.0)),
    );
    let raw_auto = node.source.value().and_then(|s| {
        s.fig
            .raw_node_fields
            .0
            .iter()
            .find(|(k, _)| k == "gridAutoTracks")
            .and_then(|(_, v)| match v {
                JsValue::String(u) => Some(JsValue::String(u.clone())),
                _ => None,
            })
    });
    nc.insert(
        "gridAutoTracks",
        raw_auto.unwrap_or_else(|| JsValue::string("NONE")),
    );
}

fn to_kiwi_winding_rule(rule: WindingRule) -> &'static str {
    if rule == WindingRule::Evenodd {
        "ODD"
    } else {
        "NONZERO"
    }
}

fn vertex_style_key(v: &VectorVertex) -> String {
    let mirroring = v
        .handle_mirroring
        .value()
        .copied()
        .map_or("NONE", HandleMirroring::as_str);
    let cap = v
        .stroke_cap
        .value()
        .map_or_else(String::new, ToString::to_string);
    let join = v
        .stroke_join
        .value()
        .map_or_else(String::new, ToString::to_string);
    let cr = v
        .corner_radius
        .value()
        .copied()
        .map_or_else(String::new, js_json::number_to_string);
    format!("{mirroring}|{cap}|{join}|{cr}")
}

fn build_style_override_table(network: &VectorNetwork) -> (Vec<JsObject>, HashMap<String, u32>) {
    let mut style_to_id: HashMap<String, u32> = HashMap::new();
    let mut table: Vec<JsObject> = Vec::new();
    let mut next_id: u32 = 1;
    for vertex in &network.vertices {
        let mirroring = vertex
            .handle_mirroring
            .value()
            .copied()
            .unwrap_or(HandleMirroring::None);
        if mirroring == HandleMirroring::None
            && vertex.stroke_cap.value().is_none()
            && vertex.stroke_join.value().is_none()
            && vertex.corner_radius.value().is_none()
        {
            continue;
        }
        let key = vertex_style_key(vertex);
        if style_to_id.contains_key(&key) {
            continue;
        }
        style_to_id.insert(key, next_id);
        let mut entry = JsObject::new();
        entry.insert("styleID", JsValue::Number(f64::from(next_id)));
        if mirroring != HandleMirroring::None {
            entry.insert("handleMirroring", JsValue::string(mirroring.as_str()));
        }
        if let Some(cap) = vertex.stroke_cap.value() {
            entry.insert("strokeCap", JsValue::String(cap.0.clone()));
        }
        if let Some(join) = vertex.stroke_join.value() {
            entry.insert("strokeJoin", JsValue::String(join.0.clone()));
        }
        if let Some(cr) = vertex.corner_radius.value().copied() {
            entry.insert("cornerRadius", JsValue::Number(cr));
        }
        table.push(entry);
        next_id += 1;
    }
    (table, style_to_id)
}

fn encode_vector_network_blob(
    network: &VectorNetwork,
    style_to_id: &HashMap<String, u32>,
    region_style_ids: Option<&[u32]>,
) -> Vec<u8> {
    let mut region_bytes = 0usize;
    for region in &network.regions {
        region_bytes += 8;
        for l in &region.loops {
            region_bytes += 4 + l.len() * 4;
        }
    }
    let total = 12 + network.vertices.len() * 12 + network.segments.len() * 28 + region_bytes;
    let mut buf = Vec::with_capacity(total);
    #[expect(clippy::cast_possible_truncation, reason = "vector counts fit in u32")]
    {
        buf.extend_from_slice(&(network.vertices.len() as u32).to_le_bytes());
        buf.extend_from_slice(&(network.segments.len() as u32).to_le_bytes());
        buf.extend_from_slice(&(network.regions.len() as u32).to_le_bytes());
    }
    for v in &network.vertices {
        let sid = style_to_id.get(&vertex_style_key(v)).copied().unwrap_or(0);
        buf.extend_from_slice(&sid.to_le_bytes());
        #[expect(clippy::cast_possible_truncation, reason = "Kiwi stores f32")]
        {
            buf.extend_from_slice(&(v.x as f32).to_le_bytes());
            buf.extend_from_slice(&(v.y as f32).to_le_bytes());
        }
    }
    for s in &network.segments {
        buf.extend_from_slice(&0u32.to_le_bytes());
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "indices/f32"
        )]
        {
            buf.extend_from_slice(&(s.start as u32).to_le_bytes());
            buf.extend_from_slice(&(s.tangent_start.x as f32).to_le_bytes());
            buf.extend_from_slice(&(s.tangent_start.y as f32).to_le_bytes());
            buf.extend_from_slice(&(s.end as u32).to_le_bytes());
            buf.extend_from_slice(&(s.tangent_end.x as f32).to_le_bytes());
            buf.extend_from_slice(&(s.tangent_end.y as f32).to_le_bytes());
        }
    }
    for (idx, r) in network.regions.iter().enumerate() {
        let sid = region_style_ids
            .and_then(|s| s.get(idx).copied())
            .unwrap_or(0);
        let word = (sid << 1) | u32::from(r.winding_rule != WindingRule::Evenodd);
        buf.extend_from_slice(&word.to_le_bytes());
        #[expect(clippy::cast_possible_truncation, reason = "loop counts fit in u32")]
        buf.extend_from_slice(&(r.loops.len() as u32).to_le_bytes());
        for l in &r.loops {
            #[expect(clippy::cast_possible_truncation, reason = "loop length fits in u32")]
            buf.extend_from_slice(&(l.len() as u32).to_le_bytes());
            for &seg_idx in l {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "seg index"
                )]
                buf.extend_from_slice(&(seg_idx as u32).to_le_bytes());
            }
        }
    }
    buf
}

pub fn serialize_geometry(
    node: &SceneNode,
    nc: &mut JsObject,
    blobs: &mut Vec<Vec<u8>>,
) -> Result<(), String> {
    if node.is_mask.value().copied() == Some(true) {
        nc.insert("mask", JsValue::Bool(true));
        let mt = match node.mask_type.value().copied() {
            Some(MaskType::Alpha) => "ALPHA",
            Some(MaskType::Luminance) => "LUMINANCE",
            _ => "OUTLINE",
        };
        nc.insert("maskType", JsValue::string(mt));
        if node.mask_is_outline.value().copied() == Some(true) {
            nc.insert("maskIsOutline", JsValue::Bool(true));
        }
    }

    let network = if node.type_.value().copied() == Some(NodeType::Vector) {
        node.vector_network.value().and_then(|v| v.as_ref())
    } else {
        None
    };
    let (mut style_overrides, style_to_id) = match network {
        Some(net) => build_style_override_table(net),
        None => (Vec::new(), HashMap::new()),
    };

    let fill_geoms = node.fill_geometry.value().map_or(&[][..], Vec::as_slice);
    let mut fill_style_ids = Vec::with_capacity(fill_geoms.len());
    for g in fill_geoms {
        if let Some(fills) = g.fills.value().filter(|f| !f.is_empty()) {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "style override table length"
            )]
            let style_id = (style_overrides.len() + 1) as u32;
            let mut paints = Vec::with_capacity(fills.len());
            for f in fills {
                paints.push(JsValue::Object(fill_to_kiwi_paint(f)?));
            }
            let mut entry = JsObject::new();
            entry.insert("styleID", JsValue::Number(f64::from(style_id)));
            entry.insert("fillPaints", JsValue::Array(paints));
            style_overrides.push(entry);
            fill_style_ids.push(style_id);
        } else {
            fill_style_ids.push(0);
        }
    }

    let mut vector_data = JsObject::new();
    if let Some(net) = network {
        let region_style_ids = if net.regions.len() == fill_style_ids.len() {
            Some(fill_style_ids.as_slice())
        } else {
            None
        };
        let blob_idx = blobs.len();
        blobs.push(encode_vector_network_blob(
            net,
            &style_to_id,
            region_style_ids,
        ));
        vector_data.insert("vectorNetworkBlob", JsValue::Number(blob_idx as f64));
        let mut norm = JsObject::new();
        norm.insert(
            "x",
            JsValue::Number(node.width.value().copied().unwrap_or(0.0)),
        );
        norm.insert(
            "y",
            JsValue::Number(node.height.value().copied().unwrap_or(0.0)),
        );
        vector_data.insert("normalizedSize", JsValue::Object(norm));
    }

    if !fill_geoms.is_empty() {
        let mut arr = Vec::with_capacity(fill_geoms.len());
        for (idx, g) in fill_geoms.iter().enumerate() {
            let blob_idx = blobs.len();
            blobs.push(g.commands_blob.clone());
            let mut entry = JsObject::new();
            entry.insert(
                "windingRule",
                JsValue::string(to_kiwi_winding_rule(g.winding_rule)),
            );
            entry.insert("commandsBlob", JsValue::Number(blob_idx as f64));
            let sid = fill_style_ids[idx];
            if sid != 0 {
                entry.insert("styleID", JsValue::Number(f64::from(sid)));
            }
            arr.push(JsValue::Object(entry));
        }
        nc.insert("fillGeometry", JsValue::Array(arr));
    }

    if !style_overrides.is_empty() {
        vector_data.insert(
            "styleOverrideTable",
            JsValue::Array(style_overrides.into_iter().map(JsValue::Object).collect()),
        );
    }
    if !vector_data.is_empty() {
        nc.insert("vectorData", JsValue::Object(vector_data));
    }

    let stroke_geoms = node.stroke_geometry.value().map_or(&[][..], Vec::as_slice);
    if !stroke_geoms.is_empty() {
        let mut arr = Vec::with_capacity(stroke_geoms.len());
        for g in stroke_geoms {
            let blob_idx = blobs.len();
            blobs.push(g.commands_blob.clone());
            let mut entry = JsObject::new();
            entry.insert(
                "windingRule",
                JsValue::string(to_kiwi_winding_rule(g.winding_rule)),
            );
            entry.insert("commandsBlob", JsValue::Number(blob_idx as f64));
            arr.push(JsValue::Object(entry));
        }
        nc.insert("strokeGeometry", JsValue::Array(arr));
    }
    Ok(())
}

pub fn modeled_effect_indexes(effects: &[JsValue]) -> Vec<Option<usize>> {
    let mut out = Vec::with_capacity(effects.len());
    let mut modeled = 0usize;
    for item in effects {
        let is_modeled = match item {
            JsValue::Object(obj) => match obj.get("type") {
                Some(JsValue::String(u)) => matches!(
                    String::from_utf16_lossy(u).as_str(),
                    "DROP_SHADOW"
                        | "INNER_SHADOW"
                        | "LAYER_BLUR"
                        | "BACKGROUND_BLUR"
                        | "FOREGROUND_BLUR"
                        | "NOISE"
                        | "GRAIN"
                ),
                _ => false,
            },
            _ => false,
        };
        if is_modeled {
            out.push(Some(modeled));
            modeled += 1;
        } else {
            out.push(None);
        }
    }
    out
}

pub fn has_unmodeled_effects(node: &SceneNode) -> bool {
    match read_effective_figma_raw_field(node, "effects") {
        Some(JsValue::Array(effects)) => {
            modeled_effect_indexes(&effects).iter().any(Option::is_none)
        }
        _ => false,
    }
}

fn remap_effect_bindings_to_raw(
    bindings: &[(JsString, JsString)],
    effects: Option<&[JsValue]>,
) -> Vec<(JsString, JsString)> {
    let Some(effects) = effects else {
        return bindings.to_vec();
    };
    let mut raw_of_modeled: HashMap<usize, usize> = HashMap::new();
    for (raw, modeled) in modeled_effect_indexes(effects).into_iter().enumerate() {
        if let Some(m) = modeled {
            raw_of_modeled.insert(m, raw);
        }
    }
    let mut out = Vec::new();
    for (field, var_id) in bindings {
        let s = field.to_string();
        if let Some(rest) = s.strip_prefix("effects/")
            && let Some((idx_str, suffix)) = rest.split_once('/')
            && !idx_str.is_empty()
            && idx_str.bytes().all(|b| b.is_ascii_digit())
            && !suffix.is_empty()
        {
            if let Ok(idx) = idx_str.parse::<usize>()
                && let Some(&raw_idx) = raw_of_modeled.get(&idx)
            {
                out.push((
                    JsString::from(format!("effects/{raw_idx}/{suffix}").as_str()),
                    var_id.clone(),
                ));
            }
            continue;
        }
        out.push((field.clone(), var_id.clone()));
    }
    out
}

pub fn serialize_variable_bindings(
    node: &mut SceneNode,
    nc: &mut JsObject,
    graph: &Graph,
    var_id_to_guid: Option<&IndexMap<JsString, Guid>>,
) -> Result<(), String> {
    let entries = exported_variable_consumption_entries(node, graph, var_id_to_guid)?;
    let raw_fields = effective_figma_raw_node_fields(node);
    let raw_effects = match raw_fields.get("effects") {
        Some(JsValue::Array(arr)) => Some(arr.as_slice()),
        _ => None,
    };
    let raw_bindings: Vec<(JsString, JsString)> = node
        .bound_variables
        .value()
        .map(|bv| bv.0.clone())
        .unwrap_or_default();
    let bindings = if has_unmodeled_effects(node) {
        remap_effect_bindings_to_raw(&raw_bindings, raw_effects)
    } else {
        raw_bindings
    };
    let mut roundtrip = JsObject::new();
    for (field, var_id) in bindings {
        if graph.vars().variables().get(&var_id).is_none() {
            continue;
        }
        let var_guid = var_id_to_guid
            .and_then(|m| m.get(&var_id))
            .copied()
            .unwrap_or_else(|| string_to_guid(&var_id.to_string()));
        roundtrip.insert(
            field.0.as_slice(),
            JsValue::string(&guid_to_string(&var_guid)),
        );
    }
    let mut plugin_data = node.plugin_data.value().cloned().unwrap_or_default();
    let encoded = if roundtrip.is_empty() {
        None
    } else {
        let s = crate::export::context::js_stringify(&JsValue::Object(roundtrip));
        Some(s)
    };
    set_plugin_data_raw(&mut plugin_data, "boundVariables", encoded);
    node.plugin_data = Field::Value(plugin_data);

    if !entries.is_empty() {
        let mut map_obj = JsObject::new();
        map_obj.insert(
            "entries",
            JsValue::Array(entries.iter().cloned().map(JsValue::Object).collect()),
        );
        nc.insert("variableConsumptionMap", JsValue::Object(map_obj.clone()));

        let mut param_wrap = JsObject::new();
        param_wrap.insert("parameterConsumptionMap", JsValue::Object(map_obj));
        let merged = merge_variable_consumption_maps(&raw_fields, &param_wrap);
        let final_merged = if let Some(existing_refs) = nc.get("parameterConsumptionMap").cloned() {
            let mut ref_wrap = JsObject::new();
            ref_wrap.insert("parameterConsumptionMap", existing_refs);
            merge_variable_consumption_maps(&merged, &ref_wrap)
        } else {
            merged
        };
        for (k, v) in final_merged.iter() {
            nc.insert(k, v.clone());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene_graph::scene::defaults::create_default_node;
    use scene_graph::types::{Field, LayoutDirection, NodePatch};

    #[test]
    fn undefined_layout_direction_writes_no_plugin_data() {
        let mut node = create_default_node(
            scene_graph::types::JsString::from("1:1"),
            "FRAME",
            &NodePatch::default(),
        )
        .expect("node");
        node.layout_direction = Field::Undefined;
        node.plugin_data = Field::Value(Vec::new());
        write_layout_direction(&mut node).expect("write");
        let entries = node.plugin_data.value().map(Vec::as_slice);
        assert!(!has_plugin_data(entries, pd_fields::LAYOUT_DIRECTION.key));
        node.layout_direction = Field::Value(LayoutDirection::Auto);
        write_layout_direction(&mut node).expect("write");
        let entries = node.plugin_data.value().map(Vec::as_slice);
        assert!(has_plugin_data(entries, pd_fields::LAYOUT_DIRECTION.key));
    }
}
