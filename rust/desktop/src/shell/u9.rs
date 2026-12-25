//! Milestone 4 slice U9: Assets panel, Library Manager, Publish Library, Library Update Review,
//! and `InstanceUpdateAction` (`AssetsPanel.vue`, `LibraryManagerDialog.vue`,
//! `PublishLibraryDialog.vue`, `LibraryUpdateReviewDialog.vue`, `MissingLibraries.vue`,
//! `InstanceUpdateAction.vue`).
//!
//! Uses `app-libraries::service::LibraryService` over a `StringStore` adapter backed by the
//! window's `Workspace::storage` (`LocalStorage`), and public `core-library` / `core-editor` /
//! `scene-graph` APIs. Per ADR-003 (Cloud dropped) and ADR-006 (S3/outbox sync dropped), the
//! desktop app uses the Local + Built-in library catalog.

use crate::shell::language::{fill as fill_slots, tr, tr_count};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use app_libraries::preferences::read_library_priority;
use app_libraries::relink::MissingLibrary;
use app_libraries::revision::{Revision, Summary};
use app_libraries::service::{EnabledLibraryAsset, PublishSelectedInput};
use app_libraries::store::{Clock, SharedStore, StringStore};
use app_libraries::update_groups::LibraryAssetUpdateGroup;
use core_library::asset_keys::{ensure_library_asset_keys, publishable_library_roots};
use core_library::builtin::BUILTIN_LIBRARY_ID;
use core_library::instance_updates::library_asset_key_for_component;
use core_library::materialize::{copy_library_tree, library_dependency_roots};
use core_library::source_publication::read_source_library_publication;
use indexmap::IndexMap;
use js_value::JsValue;
use pairdraw_renderer::SkiaState;
use pairdraw_renderer::scene::{RenderOverlays, render_node};
use scene_graph::scene::Graph;
use scene_graph::scene::fields::PatchExt as _;
use scene_graph::scene::transfer::clone_node_props_for_transfer;
use scene_graph::types::{JsString, NodeField, SceneNode, Slot};
use slint::{ComponentHandle as _, ModelRc, SharedPixelBuffer, VecModel};

use super::{Shell, ToastTone};
use crate::workspace::Workspace;
use crate::{
    App, AssetGridRowData, AssetGroupData, AssetItemData, AssetVariantRowData,
    LibrarySummaryRowData, LibraryUpdateGroupRowData, MainWindow, MissingLibraryRowData, Panels,
    PublishChangeRowData, U9,
};

const ASSET_GRID_THUMBNAIL_SIZE: f64 = 96.0;
const ASSET_LIST_THUMBNAIL_SIZE: f64 = 40.0;
const DETAIL_PREVIEW_MAX_SIZE: f64 = 176.0;
const REVIEW_PREVIEW_MAX_SIZE: f64 = 320.0;

/// Adapts `Workspace::storage` (`LocalStorage`) to `app_libraries::store::StringStore`.
/// Each call holds the `RefCell` borrow only for the map operation, so `LibraryService`
/// never deadlocks or panics on re-entrant access.
struct WorkspaceStringStore {
    workspace: Rc<RefCell<Workspace>>,
}

impl StringStore for WorkspaceStringStore {
    fn get(&self, key: &str) -> Option<String> {
        self.workspace.borrow().storage.get(key)
    }

    fn set(&mut self, key: &str, value: String) {
        self.workspace.borrow_mut().storage.set(key, &value);
    }

    fn remove(&mut self, key: &str) {
        self.workspace.borrow_mut().storage.remove(key);
    }

    fn keys(&self) -> Vec<String> {
        self.workspace.borrow().storage.keys()
    }
}

#[derive(Clone)]
struct ResolvedAsset {
    id: String,
    name: String,
    is_set: bool,
    component_id: Option<String>,
    variants: Vec<(String, Vec<String>)>,
    variant_count: usize,
    has_conflicts: bool,
    source_library_key: Option<String>,
    description: String,
    docs_url: Option<String>,
    library_id: Option<String>,
    revision_id: Option<String>,
    asset_key: Option<String>,
    page_id: String,
    page_name: String,
}

#[derive(Clone)]
struct PublishChangeItem {
    key: String,
    name: String,
    is_set: bool,
    kind: String,
}

#[derive(Clone)]
struct ReviewSession {
    library_id: String,
    asset_key: String,
    instance_ids: Vec<String>,
    index: usize,
    mode: String,
    opacity: i32,
    origin_page_id: String,
    origin_selected_ids: Vec<String>,
    origin_pan_x: f64,
    origin_pan_y: f64,
    origin_zoom: f64,
    accepted: bool,
}

/// Preview graph + node ids returned by `create_library_update_preview`.
pub struct LibraryUpdatePreview {
    pub graph: Graph,
    pub current_node_id: JsString,
    pub updated_node_id: JsString,
    pub fallback: bool,
}

pub struct U9UiState {
    pub service: app_libraries::service::LibraryService,
    store: SharedStore,
    pub query: String,
    pub asset_view: String,
    assets_loading: bool,
    assets_error: String,
    assets: Vec<ResolvedAsset>,
    details_open: bool,
    details_id: Option<String>,
    manager_open: bool,
    manager_section: String,
    manager_loading: bool,
    manager_error: String,
    manager_applying: String,
    show_all_pages: bool,
    update_groups: Vec<LibraryAssetUpdateGroup>,
    visible_update_groups: Vec<LibraryAssetUpdateGroup>,
    missing_libraries: Vec<MissingLibrary>,
    summaries: Vec<Summary>,
    relink_from_id: Option<String>,
    relink_targets: Vec<(String, String)>,
    publish_open: bool,
    publish_existing: bool,
    publish_loading: bool,
    publish_busy: bool,
    publish_library_id: String,
    publish_library_name: String,
    publish_description: String,
    publish_query: String,
    publish_error: String,
    publish_changes: Vec<PublishChangeItem>,
    publish_selected_keys: BTreeSet<String>,
    review: Option<ReviewSession>,
    thumb_cache: HashMap<(String, u64, u32), slint::Image>,
    dragging_asset_id: Option<String>,
    dragging_asset_name: String,
    /// The tab and document the Assets panel is mounted on, `None` while another view shows.
    mounted: Option<(String, usize)>,
    /// The documents that were in front before, whichever view showed.
    seen: HashSet<(String, usize)>,
    /// The panel was mounted before its document was read, so it knows of no update until the
    /// next refresh (`refresh_u9`).
    mounted_unread: bool,
    last_summary_sig: Vec<(String, String)>,
    instance_update_menu_open: bool,
    asset_menu_open: bool,
    asset_menu_id: String,
    asset_menu_is_remote: bool,
}

impl U9UiState {
    pub fn new(workspace: Rc<RefCell<Workspace>>) -> Self {
        let store: SharedStore = Rc::new(RefCell::new(WorkspaceStringStore { workspace }));
        let service = app_libraries::service::LibraryService::new(Rc::clone(&store), Clock::real());
        Self {
            service,
            store,
            query: String::new(),
            asset_view: "grid".to_owned(),
            assets_loading: false,
            assets_error: String::new(),
            assets: Vec::new(),
            details_open: false,
            details_id: None,
            manager_open: false,
            manager_section: "browse".to_owned(),
            manager_loading: false,
            manager_error: String::new(),
            manager_applying: String::new(),
            show_all_pages: false,
            update_groups: Vec::new(),
            visible_update_groups: Vec::new(),
            missing_libraries: Vec::new(),
            summaries: Vec::new(),
            relink_from_id: None,
            relink_targets: Vec::new(),
            publish_open: false,
            publish_existing: false,
            publish_loading: false,
            publish_busy: false,
            publish_library_id: String::new(),
            publish_library_name: String::new(),
            publish_description: String::new(),
            publish_query: String::new(),
            publish_error: String::new(),
            publish_changes: Vec::new(),
            publish_selected_keys: BTreeSet::new(),
            review: None,
            thumb_cache: HashMap::new(),
            dragging_asset_id: None,
            dragging_asset_name: String::new(),
            mounted: None,
            seen: HashSet::new(),
            mounted_unread: false,
            last_summary_sig: Vec::new(),
            instance_update_menu_open: false,
            asset_menu_open: false,
            asset_menu_id: String::new(),
            asset_menu_is_remote: false,
        }
    }

    /// Replaces the backing clock (used by deterministic tests / shots).
    pub fn set_service_with_clock(&mut self, clock: Clock) {
        self.service = app_libraries::service::LibraryService::new(Rc::clone(&self.store), clock);
        self.mounted = None;
    }

    /// True if any U9 modal or popup menu is currently open.
    pub fn has_open_overlay(&self) -> bool {
        self.details_open
            || self.manager_open
            || self.publish_open
            || self.review.is_some()
            || self.relink_from_id.is_some()
            || self.instance_update_menu_open
            || self.asset_menu_open
    }
}

fn s_of(js: &JsString) -> String {
    String::from_utf16_lossy(&js.0)
}

fn js_str(s: &str) -> JsString {
    JsString::from(s)
}

fn kind_of(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

fn name_of(node: &SceneNode) -> String {
    node.name.value().map(s_of).unwrap_or_default()
}

fn id_of(node: &SceneNode) -> String {
    node.id.value().map(s_of).unwrap_or_default()
}

fn prop_val(value: &JsValue, key: &str) -> Option<JsValue> {
    let key_u16: Vec<u16> = key.encode_utf16().collect();
    match value {
        JsValue::Object(map) => map
            .iter()
            .find(|(k, _)| *k == key_u16.as_slice())
            .map(|(_, v)| v.clone()),
        _ => None,
    }
}

fn prop_str(value: &JsValue, key: &str) -> String {
    match prop_val(value, key) {
        Some(JsValue::String(u)) => String::from_utf16_lossy(&u),
        _ => String::new(),
    }
}

fn find_asset_page(node: &SceneNode, graph: &Graph) -> Option<(String, String)> {
    let mut current = Some(node);
    while let Some(n) = current {
        if kind_of(n) == "CANVAS" {
            return Some((id_of(n), name_of(n)));
        }
        current = n
            .parent_id
            .value()
            .and_then(Option::as_ref)
            .and_then(|pid| graph.node(pid));
    }
    None
}

fn variant_info_for_set(graph: &Graph, set_id: &JsString) -> (Vec<(String, Vec<String>)>, bool) {
    let Some(set_node) = graph.node(set_id) else {
        return (Vec::new(), false);
    };
    let child_ids: Vec<JsString> = set_node.child_ids.value().cloned().unwrap_or_default();
    let mut by_prop: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut seen_combos: HashSet<Vec<(String, String)>> = HashSet::new();
    let mut has_conflicts = false;
    for cid in &child_ids {
        let Some(child) = graph.node(cid) else {
            continue;
        };
        if kind_of(child) != "COMPONENT" {
            continue;
        }
        let mut combo = Vec::new();
        if let Some(vals) = child.component_property_values.value() {
            for (k, v) in &vals.0 {
                let key = s_of(k);
                let val = s_of(v);
                by_prop.entry(key.clone()).or_default().insert(val.clone());
                combo.push((key, val));
            }
        }
        combo.sort();
        if !combo.is_empty() && !seen_combos.insert(combo) {
            has_conflicts = true;
        }
    }
    let variants = by_prop
        .into_iter()
        .map(|(k, vals)| {
            let mut list: Vec<String> = vals.into_iter().collect();
            list.sort_by_key(|a| a.to_lowercase());
            (k, list)
        })
        .collect();
    (variants, has_conflicts)
}

fn default_variant_id(graph: &Graph, set_id: &JsString) -> Option<String> {
    let set_node = graph.node(set_id)?;
    let children = set_node.child_ids.value()?;
    let mut candidates: Vec<&SceneNode> = children
        .iter()
        .filter_map(|cid| graph.node(cid))
        .filter(|n| kind_of(n) == "COMPONENT")
        .collect();
    candidates.sort_by(|a, b| {
        let ay = a.y.value().copied().unwrap_or(0.0);
        let by = b.y.value().copied().unwrap_or(0.0);
        let ax = a.x.value().copied().unwrap_or(0.0);
        let bx = b.x.value().copied().unwrap_or(0.0);
        ay.total_cmp(&by).then_with(|| ax.total_cmp(&bx))
    });
    candidates.first().map(|n| id_of(n))
}

pub(super) fn render_node_thumbnail(
    graph: &Graph,
    node_id: &JsString,
    target_px: f64,
    max_scale: Option<f64>,
) -> Option<slint::Image> {
    let node = graph.node(node_id)?;
    let bounds = graph.axis_aligned_world_bounds(node);
    let w = bounds.width.max(1.0);
    let h = bounds.height.max(1.0);
    let max_dim = w.max(h);
    let mut scale = target_px / max_dim;
    if let Some(cap) = max_scale {
        scale = scale.min(cap);
    }
    let out_w = ((w * scale).ceil().max(1.0) as i32).clamp(1, 512);
    let out_h = ((h * scale).ceil().max(1.0) as i32).clamp(1, 512);
    let mut surface = skia_safe::surfaces::raster_n32_premul((out_w, out_h))?;
    surface.canvas().clear(skia_safe::Color::TRANSPARENT);
    surface.canvas().scale((scale as f32, scale as f32));
    // The layer draws from its parent's origin, and what lies outside the viewport is skipped.
    let (parent_x, parent_y) = node
        .parent_id
        .value()
        .and_then(Option::as_ref)
        .and_then(|parent| graph.node(parent))
        .map_or((0.0, 0.0), |parent| graph.absolute_position_of(parent));
    surface
        .canvas()
        .translate(((parent_x - bounds.x) as f32, (parent_y - bounds.y) as f32));
    let mut state = SkiaState::new();
    state.world_viewport = pairdraw_renderer::Viewport {
        x: bounds.x,
        y: bounds.y,
        w: bounds.width,
        h: bounds.height,
    };
    let overlays = RenderOverlays::default();
    let _ = render_node(
        &mut state,
        surface.canvas(),
        graph,
        node_id,
        &overlays,
        parent_x,
        parent_y,
        false,
    );
    let pixmap = surface.canvas().peek_pixels()?;
    let row_bytes = pixmap.row_bytes();
    let bytes = pixmap.bytes()?;
    let row_len = usize::try_from(out_w).ok()? * 4;
    let rows = usize::try_from(out_h).ok()?;
    let mut rgba = Vec::with_capacity(row_len * rows);
    for row in 0..rows {
        rgba.extend_from_slice(&bytes[row * row_bytes..row * row_bytes + row_len]);
    }
    let buf = SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
        &rgba,
        u32::try_from(out_w).ok()?,
        u32::try_from(out_h).ok()?,
    );
    Some(slint::Image::from_rgba8_premultiplied(buf))
}

fn copy_preview_definitions(
    source: &Graph,
    target: &mut Graph,
    root_ids: &[JsString],
    page_id: &JsString,
) -> Result<IndexMap<JsString, JsString>, String> {
    let mut mapped: IndexMap<JsString, JsString> = IndexMap::new();
    for root in root_ids {
        copy_library_tree(source, target, root, page_id, &mut mapped)?;
    }
    let pairs: Vec<(JsString, JsString)> =
        mapped.iter().map(|(s, t)| (s.clone(), t.clone())).collect();
    for (src_id, dst_id) in pairs {
        let comp_id = source
            .node(&src_id)
            .and_then(|n| n.component_id.value().and_then(Option::as_ref).cloned());
        if let Some(cid) = comp_id
            && let Some(remapped) = mapped.get(&cid).cloned()
        {
            let mut patch = scene_graph::types::NodePatch::default();
            patch.put(NodeField::Componentid(Slot::Value(Some(remapped))));
            let _ = target.update_node(&dst_id, patch);
        }
    }
    Ok(mapped)
}

fn consumer_dependency_roots(graph: &Graph, component_id: &JsString) -> Vec<JsString> {
    let mut roots: IndexMap<JsString, ()> = IndexMap::new();
    roots.insert(component_id.clone(), ());
    let mut visited: HashSet<JsString> = HashSet::new();
    let mut pending = vec![component_id.clone()];
    while let Some(id) = pending.pop() {
        if !visited.insert(id.clone()) {
            continue;
        }
        let Some(node) = graph.node(&id) else {
            continue;
        };
        if let Some(children) = node.child_ids.value() {
            for cid in children {
                pending.push(cid.clone());
            }
        }
        let Some(dep_id) = node.component_id.value().and_then(Option::as_ref) else {
            continue;
        };
        let Some(dep) = graph.node(dep_id) else {
            continue;
        };
        let parent_set = dep
            .parent_id
            .value()
            .and_then(Option::as_ref)
            .and_then(|pid| graph.node(pid))
            .filter(|p| kind_of(p) == "COMPONENT_SET")
            .and_then(|p| p.id.value().cloned());
        let root = parent_set.unwrap_or_else(|| dep_id.clone());
        roots.insert(root.clone(), ());
        pending.push(root);
    }
    roots.into_keys().collect()
}

fn revision_components(revision: &Revision, asset_key: &str) -> Vec<JsString> {
    let Some(descriptor) = revision
        .assets()
        .into_iter()
        .find(|a| prop_str(a, "key") == asset_key)
    else {
        return Vec::new();
    };
    let source_id = js_str(&prop_str(&descriptor, "sourceNodeId"));
    let Some(root) = revision.graph.node(&source_id) else {
        return Vec::new();
    };
    if kind_of(root) == "COMPONENT" {
        return vec![source_id];
    }
    root.child_ids
        .value()
        .map(|children| {
            children
                .iter()
                .filter(|cid| {
                    revision
                        .graph
                        .node(cid)
                        .is_some_and(|n| kind_of(n) == "COMPONENT")
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

fn same_variant(left: &SceneNode, right: &SceneNode) -> bool {
    let lv = left.component_property_values.value();
    let rv = right.component_property_values.value();
    match (lv, rv) {
        (None, None) => true,
        (Some(l), None) => l.0.is_empty(),
        (None, Some(r)) => r.0.is_empty(),
        (Some(l), Some(r)) => {
            l.0.len() == r.0.len()
                && l.0
                    .iter()
                    .all(|(k, v)| r.0.iter().find(|(rk, _)| rk == k).map(|(_, rv)| rv) == Some(v))
        }
    }
}

fn merged_property_definitions(
    graph: &Graph,
    component_id: &JsString,
) -> Vec<scene_graph::types::ComponentPropertyDefinition> {
    let mut defs = Vec::new();
    let Some(comp) = graph.node(component_id) else {
        return defs;
    };
    if let Some(pid) = comp.parent_id.value().and_then(Option::as_ref)
        && let Some(parent) = graph.node(pid)
        && kind_of(parent) == "COMPONENT_SET"
        && let Some(pdefs) = parent.component_property_definitions.value()
    {
        defs.extend(pdefs.iter().cloned());
    }
    if let Some(cdefs) = comp.component_property_definitions.value() {
        defs.extend(cdefs.iter().cloned());
    }
    defs
}

/// Port of `packages/core/src/library/preview.ts:createLibraryUpdatePreview` over public
/// `core-library`, `core-editor`, and `scene-graph` APIs.
pub fn create_library_update_preview(
    consumer: &Graph,
    instance_id: &JsString,
    latest: &Revision,
) -> Result<LibraryUpdatePreview, String> {
    let instance = consumer
        .node(instance_id)
        .filter(|n| kind_of(n) == "INSTANCE")
        .ok_or_else(|| "Linked instance not found".to_owned())?;
    let current_comp_id = instance
        .component_id
        .value()
        .and_then(Option::as_ref)
        .cloned()
        .ok_or_else(|| "Linked component not found".to_owned())?;
    let current_comp = consumer
        .node(&current_comp_id)
        .ok_or_else(|| "Linked component not found".to_owned())?;
    let asset_key = library_asset_key_for_component(consumer, &current_comp_id)
        .ok_or_else(|| "Linked library asset not found".to_owned())?;
    let asset_key_str = s_of(&asset_key);
    let candidates = revision_components(latest, &asset_key_str);
    if candidates.is_empty() {
        return Err("Updated library component not found".to_owned());
    }
    let exact = candidates.iter().find(|cid| {
        latest
            .graph
            .node(cid)
            .is_some_and(|c| same_variant(current_comp, c))
    });
    let fallback_flag = exact.is_none();
    let updated_comp_id = match exact {
        Some(cid) => cid.clone(),
        None => {
            let mut sorted = candidates;
            sorted.sort_by(|a, b| {
                let na = latest.graph.node(a);
                let nb = latest.graph.node(b);
                let ya = na.and_then(|n| n.y.value().copied()).unwrap_or(0.0);
                let yb = nb.and_then(|n| n.y.value().copied()).unwrap_or(0.0);
                let xa = na.and_then(|n| n.x.value().copied()).unwrap_or(0.0);
                let xb = nb.and_then(|n| n.x.value().copied()).unwrap_or(0.0);
                ya.total_cmp(&yb).then_with(|| xa.total_cmp(&xb))
            });
            sorted[0].clone()
        }
    };

    let mut next_id = 0u64;
    let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        next_id += 1;
        format!("preview:{next_id}")
    }));
    let mut preview_graph = Graph::new(ids)?;
    let page_id = preview_graph
        .get_pages(false)
        .into_iter()
        .next()
        .ok_or_else(|| "Preview page could not be created".to_owned())?;

    let mut latest_roots: Vec<JsString> = Vec::new();
    for desc in latest.assets() {
        let mut found = library_dependency_roots(&latest.graph, &desc)?;
        latest_roots.append(&mut found);
    }
    let current_roots = consumer_dependency_roots(consumer, &current_comp_id);
    let current_mapped =
        copy_preview_definitions(consumer, &mut preview_graph, &current_roots, &page_id)?;
    let preview_current_comp_id = current_mapped
        .get(&current_comp_id)
        .cloned()
        .ok_or_else(|| "Current preview definition could not be copied".to_owned())?;
    let latest_mapped =
        copy_preview_definitions(&latest.graph, &mut preview_graph, &latest_roots, &page_id)?;
    let preview_updated_comp_id = latest_mapped
        .get(&updated_comp_id)
        .cloned()
        .ok_or_else(|| "Updated preview definition could not be copied".to_owned())?;

    let mut cur_defs_patch = scene_graph::types::NodePatch::default();
    cur_defs_patch.put(NodeField::Componentpropertydefinitions(Slot::Value(
        merged_property_definitions(consumer, &current_comp_id),
    )));
    let _ = preview_graph.update_node(&preview_current_comp_id, cur_defs_patch);

    let mut upd_defs_patch = scene_graph::types::NodePatch::default();
    upd_defs_patch.put(NodeField::Componentpropertydefinitions(Slot::Value(
        merged_property_definitions(&latest.graph, &updated_comp_id),
    )));
    let _ = preview_graph.update_node(&preview_updated_comp_id, upd_defs_patch);

    let base_props = clone_node_props_for_transfer(instance).map_err(|e| e.to_string())?;
    let make_overrides = |comp_id: &JsString| {
        let mut o = base_props.clone();
        o.put(NodeField::Componentid(Slot::Value(Some(comp_id.clone()))));
        o.put(NodeField::X(Slot::Value(0.0)));
        o.put(NodeField::Y(Slot::Value(0.0)));
        o
    };
    let current_node_id = preview_graph
        .create_instance(
            &preview_current_comp_id,
            &page_id,
            &make_overrides(&preview_current_comp_id),
        )
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Preview instance could not be created".to_owned())?;
    let updated_node_id = preview_graph
        .create_instance(
            &preview_updated_comp_id,
            &page_id,
            &make_overrides(&preview_updated_comp_id),
        )
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Preview instance could not be created".to_owned())?;

    let mut temp_editor = core_editor::Editor::new(&preview_graph)?;
    let _ = temp_editor.reapply_instance_component_properties(&mut preview_graph, &current_node_id);
    let _ = temp_editor.reapply_instance_component_properties(&mut preview_graph, &updated_node_id);

    let mut hide_patch = scene_graph::types::NodePatch::default();
    hide_patch.put(NodeField::Internalonly(Slot::Value(true)));
    let _ = preview_graph.update_node(&preview_current_comp_id, hide_patch.clone());
    let _ = preview_graph.update_node(&preview_updated_comp_id, hide_patch);

    Ok(LibraryUpdatePreview {
        graph: preview_graph,
        current_node_id,
        updated_node_id,
        fallback: fallback_flag,
    })
}

/// The absolute position of `parent_id`, or the origin for the page.
fn parent_offset_of(app: &App, parent_id: &JsString) -> (f64, f64) {
    if *parent_id == app.page_id {
        return (0.0, 0.0);
    }
    app.document
        .graph()
        .node(parent_id)
        .map(|n| app.document.graph().absolute_position_of(n))
        .unwrap_or((0.0, 0.0))
}

/// `acceptingParent(ctx, parentId)` (`packages/core/src/slots/index.ts:43`): a slice drops into
/// its parent, and a layer inside an instance outside its slots drops into the instance's parent.
fn accepting_parent(graph: &Graph, parent: &JsString) -> JsString {
    let mut id = parent.clone();
    loop {
        if let Some(node) = graph.node(&id)
            && kind_of(node) == "SLICE"
            && let Some(p) = node.parent_id.value().and_then(Option::as_ref)
        {
            id = p.clone();
            continue;
        }
        let scene_graph::scene::slots::SlotScope::Locked { owner } = graph.slot_scope(&id) else {
            return id;
        };
        match graph
            .node(&owner)
            .and_then(|n| n.parent_id.value().and_then(Option::as_ref))
        {
            Some(p) => id = p.clone(),
            None => return id,
        }
    }
}

/// `acceptsChildren(ctx, parentId)` (`packages/core/src/slots/index.ts:37`).
fn accepts_children(graph: &Graph, parent: &JsString) -> bool {
    if graph.node(parent).is_some_and(|n| kind_of(n) == "SLICE") {
        return false;
    }
    !matches!(
        graph.slot_scope(parent),
        scene_graph::scene::slots::SlotScope::Locked { .. }
    )
}

/// `cycleSafeTarget(target, ids, editor)` (`packages/vue/src/shared/input/drop-target.ts:50`).
fn cycle_safe_target(
    graph: &Graph,
    target: Option<JsString>,
    ids: &[JsString],
) -> Option<JsString> {
    let target = target?;
    let safe = graph.cycle_safe_parent(&target, ids);
    graph
        .node(&safe)
        .filter(|n| kind_of(n) != "CANVAS")
        .map(|_| safe)
}

/// `Math.round`: halves round up.
fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// `componentDropPlacement(componentId, cx, cy, editor)` (`packages/vue/src/canvas/drop/use.ts:21`)
/// with `findMoveDropTarget` (`drop-target.ts:23`): the frame under the drop point takes the
/// instance unless it would contain its own component; the page otherwise. The corner lands on
/// the pixel grid while Snap to pixel grid is on (`gridRounding`).
fn component_drop_placement(
    app: &mut App,
    component_id: &JsString,
    cx: f64,
    cy: f64,
) -> Option<(JsString, f64, f64)> {
    let page_id = app.page_id.clone();
    let snapping = app.input.snapping;
    let graph = app.document.graph_mut();
    let component = graph.node(component_id)?.clone();
    if kind_of(&component) != "COMPONENT" {
        return None;
    }
    let ids = std::slice::from_ref(component_id);
    let exclude: indexmap::IndexSet<JsString> = ids.iter().cloned().collect();
    let component_sets: indexmap::IndexSet<JsString> = component
        .parent_id
        .value()
        .and_then(Option::as_ref)
        .cloned()
        .into_iter()
        .collect();
    let hit = graph
        .hit_test_drop_target(cx, cy, &exclude, Some(&page_id), Some(&component_sets))
        .ok()
        .flatten();
    let accepting = hit.and_then(|target| {
        let accepting = accepting_parent(graph, &target);
        let node = graph.node(&accepting)?;
        (scene_graph::scene::icons::accepts_content(node) && accepts_children(graph, &accepting))
            .then_some(accepting)
    });
    let target = cycle_safe_target(graph, cycle_safe_target(graph, accepting, ids), ids);
    let parent_id = target.unwrap_or_else(|| page_id.clone());
    let offset = parent_offset_of(app, &parent_id);
    let round = |value: f64| {
        if !snapping.pixel_grid {
            return value;
        }
        let step = if snapping.half_pixel { 0.5 } else { 1.0 };
        js_round(value / step) * step
    };
    let width = component.width.value().copied().unwrap_or(0.0);
    let height = component.height.value().copied().unwrap_or(0.0);
    Some((
        parent_id,
        round(cx - offset.0 - width / 2.0),
        round(cy - offset.1 - height / 2.0),
    ))
}

pub(super) fn open_external_url(url: &str) {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return;
    }
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(trimmed).spawn();
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(trimmed).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", trimmed])
        .spawn();
}

fn change_kind_label(kind: &str) -> &'static str {
    match kind {
        "added" => tr("panels", "libraryChangeAdded", "Added"),
        "modified" => tr("panels", "libraryChangeModified", "Modified"),
        "renamed" => tr("panels", "libraryChangeRenamed", "Renamed"),
        "removed" => tr("panels", "libraryChangeRemoved", "Removed"),
        _ => tr("panels", "libraryChangeModified", "Modified"),
    }
}

fn build_local_and_remote_assets(app: &App, remote: &[EnabledLibraryAsset]) -> Vec<ResolvedAsset> {
    let graph = app.document.graph();
    let current_page_id = app.page_id.spelled();
    let current_page_name = graph
        .node(&app.page_id)
        .map(name_of)
        .unwrap_or_else(|| "Page".to_owned());

    let mut local: Vec<ResolvedAsset> = graph
        .nodes()
        .filter(|node| matches!(kind_of(node), "COMPONENT" | "COMPONENT_SET"))
        .filter(|node| core_library::util::library_source(node).is_none_or(|src| !src.read_only))
        .filter(|node| {
            if kind_of(node) == "COMPONENT_SET" {
                return true;
            }
            let parent_is_set = node
                .parent_id
                .value()
                .and_then(Option::as_ref)
                .and_then(|pid| graph.node(pid))
                .is_some_and(|p| kind_of(p) == "COMPONENT_SET");
            !parent_is_set
        })
        .map(|node| {
            let id_js = node.id.value().cloned().unwrap_or_default();
            let is_set = kind_of(node) == "COMPONENT_SET";
            let component_id = if is_set {
                default_variant_id(graph, &id_js)
            } else {
                Some(s_of(&id_js))
            };
            let (variants, has_conflicts) = if is_set {
                variant_info_for_set(graph, &id_js)
            } else {
                (Vec::new(), false)
            };
            let variant_count = if is_set {
                node.child_ids.value().map_or(0, Vec::len)
            } else {
                0
            };
            let source_library_key = node
                .source_library_key
                .value()
                .and_then(Option::as_ref)
                .map(s_of)
                .filter(|s| !s.is_empty());
            let description = node
                .symbol_description
                .value()
                .map(s_of)
                .unwrap_or_default();
            let docs_url = node
                .symbol_links
                .value()
                .and_then(|links| links.first())
                .map(|link| s_of(&link.uri))
                .filter(|s| !s.is_empty());
            let (page_id, page_name) = find_asset_page(node, graph)
                .unwrap_or_else(|| (current_page_id.clone(), current_page_name.clone()));
            ResolvedAsset {
                id: s_of(&id_js),
                name: name_of(node),
                is_set,
                component_id,
                variants,
                variant_count,
                has_conflicts,
                source_library_key,
                description,
                docs_url,
                library_id: None,
                revision_id: None,
                asset_key: None,
                page_id,
                page_name,
            }
        })
        .collect();
    local.sort_by_key(|a| a.name.to_lowercase());

    let remote_items = remote.iter().map(|entry| {
        let key = prop_str(&entry.asset, "key");
        let name = prop_str(&entry.asset, "name");
        let description = prop_str(&entry.asset, "description");
        let asset_type = prop_str(&entry.asset, "type");
        ResolvedAsset {
            id: format!("{}:{key}", entry.library_id),
            name,
            is_set: asset_type == "COMPONENT_SET",
            component_id: None,
            variants: Vec::new(),
            variant_count: 0,
            has_conflicts: false,
            source_library_key: Some(key.clone()),
            description,
            docs_url: None,
            library_id: Some(entry.library_id.clone()),
            revision_id: Some(entry.revision_id.clone()),
            asset_key: Some(key),
            page_id: format!("library:{}", entry.library_id),
            page_name: entry.library_name.clone(),
        }
    });

    local.extend(remote_items);
    local
}

fn asset_to_slint(
    asset: &ResolvedAsset,
    graph: &Graph,
    changes: u64,
    target_px: f64,
    cache: &mut HashMap<(String, u64, u32), slint::Image>,
) -> AssetItemData {
    let size_key = target_px.round() as u32;
    let thumb = asset.component_id.as_ref().and_then(|cid| {
        let key = (cid.clone(), changes, size_key);
        if let Some(existing) = cache.get(&key) {
            return Some(existing.clone());
        }
        let img = render_node_thumbnail(graph, &js_str(cid), target_px, None)?;
        if cache.len() > 256 {
            cache.clear();
        }
        cache.insert(key, img.clone());
        Some(img)
    });
    let variant_summary = if !asset.variants.is_empty() {
        let names = asset
            .variants
            .iter()
            .map(|(n, _)| n.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        fill_slots(
            tr(
                "panels",
                "assetVariantSummary",
                "{count} variants · {names}",
            ),
            &[
                ("count", &asset.variant_count.to_string()),
                ("names", &names),
            ],
        )
    } else {
        String::new()
    };
    AssetItemData {
        id: asset.id.as_str().into(),
        name: asset.name.as_str().into(),
        is_set: asset.is_set,
        is_remote: asset.library_id.is_some(),
        has_library_badge: asset.source_library_key.is_some(),
        has_thumb: thumb.is_some(),
        thumb: thumb.unwrap_or_default(),
        variant_summary: variant_summary.into(),
        description: asset.description.as_str().into(),
        has_conflicts: asset.has_conflicts,
        docs_url: asset.docs_url.as_deref().unwrap_or("").into(),
        library_id: asset.library_id.as_deref().unwrap_or("").into(),
        revision_id: asset.revision_id.as_deref().unwrap_or("").into(),
        asset_key: asset.asset_key.as_deref().unwrap_or("").into(),
        page_name: asset.page_name.as_str().into(),
    }
}

impl Shell {
    /// Refreshes the U9 catalog/service state from the active editor and document.
    pub fn refresh_u9_libraries(&mut self) -> Result<(), String> {
        let Some(app_rc) = self.app() else {
            return Ok(());
        };
        let mut app = app_rc.borrow_mut();
        let mut st = self.u9.borrow_mut();
        st.assets_loading = true;
        st.assets_error.clear();
        st.manager_error.clear();
        let App {
            document, editor, ..
        } = &mut *app;
        st.service.bind_editor(editor);
        let refresh_res = st.service.refresh(editor, document.graph_mut());
        let groups_res = if refresh_res.is_ok() {
            st.service.get_update_groups(editor, document.graph_mut())
        } else {
            Ok(Vec::new())
        };
        st.assets_loading = false;
        match refresh_res {
            Ok(()) => {
                st.mounted_unread = false;
                st.summaries = st.service.summaries();
                st.missing_libraries = st.service.missing();
                st.last_summary_sig = st
                    .summaries
                    .iter()
                    .map(|s| (s.library_id.clone(), s.latest_revision_id.clone()))
                    .collect();
                match groups_res {
                    Ok(groups) => {
                        st.visible_update_groups = st.service.scope_update_groups(
                            editor,
                            document.graph(),
                            &groups,
                            st.show_all_pages,
                        );
                        st.update_groups = groups;
                    }
                    Err(err) => {
                        let msg = err.to_wire();
                        st.manager_error = msg.clone();
                        drop(st);
                        drop(app);
                        self.push_u9_ui();
                        return Err(msg);
                    }
                }
                drop(st);
                drop(app);
                self.push_u9_ui();
                Ok(())
            }
            Err(err) => {
                let msg = err.to_wire();
                st.assets_error = msg.clone();
                st.manager_error = msg.clone();
                drop(st);
                drop(app);
                self.push_u9_ui();
                Err(msg)
            }
        }
    }

    /// `AssetsPanel.vue` refreshes the libraries when it mounts: each time the Assets view comes
    /// in front, and with each tab, whose workspace mounts its own panel. A tab opened while the
    /// Assets view shows mounts before its file is read, so that refresh finds an empty document:
    /// no library assets, and no updates until something refreshes again (the library manager
    /// does when it opens).
    fn mount_assets_panel(&self, active_assets: bool) {
        let Some(app_rc) = self.app() else { return };
        let tab = {
            let workspace = self.workspace.borrow();
            workspace.registry.active_tab_id().to_owned()
        };
        let front = (tab, Rc::as_ptr(&app_rc) as usize);
        let mut st = self.u9.borrow_mut();
        let new_document = st.seen.insert(front.clone());
        let before = std::mem::replace(&mut st.mounted, active_assets.then(|| front.clone()));
        if !active_assets || before.as_ref() == Some(&front) {
            return;
        }
        let unread = before.is_some() && new_document;
        let same_tab = before.is_some_and(|(tab, _)| tab == front.0);
        st.mounted_unread = unread;
        if unread && same_tab {
            // The panel stays mounted while its blank tab takes the file in.
            return;
        }
        let Ok(mut app) = app_rc.try_borrow_mut() else {
            st.mounted = None;
            return;
        };
        let App {
            document, editor, ..
        } = &mut *app;
        st.service.bind_editor(editor);
        let refreshed = if unread {
            let mut next = 0u32;
            let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
                next += 1;
                format!("unread:{next}")
            }));
            match Graph::new(ids) {
                Ok(mut empty) => st.service.refresh(editor, &mut empty),
                Err(error) => {
                    st.assets_error = error;
                    return;
                }
            }
        } else {
            st.service.refresh(editor, document.graph_mut())
        };
        match refreshed {
            Ok(()) => {
                st.assets_error.clear();
                st.summaries = st.service.summaries();
                st.missing_libraries = st.service.missing();
                let groups = if unread {
                    Ok(Vec::new())
                } else {
                    st.service.get_update_groups(editor, document.graph_mut())
                };
                if let Ok(groups) = groups {
                    st.visible_update_groups = st.service.scope_update_groups(
                        editor,
                        document.graph(),
                        &groups,
                        st.show_all_pages,
                    );
                    st.update_groups = groups;
                }
            }
            Err(err) => st.assets_error = err.to_wire(),
        }
    }

    /// The left panel's view, which every tab of a session shares (`leftPanelView`).
    pub fn left_panel_view(&self) -> String {
        self.panels_state().view.clone()
    }

    /// Opens on the view the session already showed. With Assets, its panel is mounted before
    /// the document is read.
    pub fn keep_left_panel_view(&self, view: &str) {
        view.clone_into(&mut self.panels_state().view);
        if view == "assets" {
            let mut st = self.u9.borrow_mut();
            st.seen.clear();
            st.mounted = Some((String::new(), 0));
        }
    }

    /// Lightweight refresh invoked from `refresh_panels`: updates `InstanceUpdateAction` in
    /// `PanelHeader` (O(1)) and refreshes full Assets lists only when the Assets tab or a U9
    /// dialog is visible.
    pub fn refresh_u9(&self) {
        let Some(window) = self.window() else { return };
        let u9 = window.global::<U9>();
        let view = window.global::<Panels>().get_view();
        let active_assets = view.as_str() == "assets";
        let any_dialog = {
            let st = self.u9.borrow();
            st.details_open || st.manager_open || st.publish_open || st.review.is_some()
        };
        self.mount_assets_panel(active_assets);

        // O(1) InstanceUpdateAction availability check for PanelHeader.
        let inst_available = self
            .app()
            .and_then(|app_rc| {
                app_rc.try_borrow().ok().map(|app| {
                    let st = self.u9.borrow();
                    if app.editor.state.selected_ids.len() != 1 {
                        return false;
                    }
                    let inst_id = &app.editor.state.selected_ids[0];
                    let graph = app.document.graph();
                    let Some(instance) = graph.node(inst_id) else {
                        return false;
                    };
                    if kind_of(instance) != "INSTANCE" {
                        return false;
                    }
                    let Some(comp_id) = instance.component_id.value().and_then(Option::as_ref)
                    else {
                        return false;
                    };
                    let Some(comp) = graph.node(comp_id) else {
                        return false;
                    };
                    let Some(src) = core_library::util::library_source(comp) else {
                        return false;
                    };
                    let lib_id = s_of(&src.identity.library_id);
                    let rev_id = s_of(&src.identity.revision_id);
                    let has_key = library_asset_key_for_component(graph, comp_id).is_some();
                    has_key
                        && st
                            .summaries
                            .iter()
                            .any(|s| s.library_id == lib_id && s.latest_revision_id != rev_id)
                })
            })
            .unwrap_or(false);
        u9.set_instance_update_available(inst_available);
        if !inst_available {
            self.u9.borrow_mut().instance_update_menu_open = false;
            u9.set_instance_update_menu_open(false);
        }

        if active_assets || any_dialog {
            self.push_u9_ui();
        }
    }

    /// Pushes current `U9UiState` into the Slint `U9` global.
    pub fn push_u9_ui(&self) {
        let Some(window) = self.window() else { return };
        let u9 = window.global::<U9>();
        let Some(app_rc) = self.app() else { return };
        let Ok(app) = app_rc.try_borrow() else { return };
        let mut st = self.u9.borrow_mut();

        let graph = app.document.graph();
        let changes = app.editor.undo.changes();
        let remote = st.service.enabled_assets();
        let all_assets = build_local_and_remote_assets(&app, &remote);
        let has_any = !all_assets.is_empty();
        st.assets = all_assets;

        // Update badge count (`useLibraryEntry.ts`).
        let outdated_bindings = st
            .summaries
            .iter()
            .filter(|s| {
                core_editor::libraries::enabled_library_binding(graph, &js_str(&s.library_id))
                    .is_some_and(|b| b.enabled && s_of(&b.revision_id) != s.latest_revision_id)
            })
            .count();
        let update_count = if st.mounted_unread {
            0
        } else {
            outdated_bindings.max(st.service.updates().len())
        };
        u9.set_update_count(i32::try_from(update_count).unwrap_or(0));

        // Filter and group assets by page/library.
        let needle = st.query.trim().to_lowercase();
        let filtered: Vec<ResolvedAsset> = st
            .assets
            .iter()
            .filter(|a| needle.is_empty() || a.name.to_lowercase().contains(&needle))
            .cloned()
            .collect();
        let mut groups_map: BTreeMap<String, (String, Vec<ResolvedAsset>)> = BTreeMap::new();
        for asset in filtered {
            groups_map
                .entry(asset.page_id.clone())
                .or_insert_with(|| (asset.page_name.clone(), Vec::new()))
                .1
                .push(asset);
        }
        let mut groups: Vec<(String, String, Vec<ResolvedAsset>)> = groups_map
            .into_iter()
            .map(|(pid, (pname, list))| (pid, pname, list))
            .collect();
        groups.sort_by_key(|a| a.1.to_lowercase());

        let is_grid = st.asset_view != "list";
        let thumb_size = if is_grid {
            ASSET_GRID_THUMBNAIL_SIZE * 2.0
        } else {
            ASSET_LIST_THUMBNAIL_SIZE * 2.0
        };
        let mut group_models = Vec::with_capacity(groups.len());
        for (page_id, page_name, list) in groups {
            let items: Vec<AssetItemData> = list
                .iter()
                .map(|a| asset_to_slint(a, graph, changes, thumb_size, &mut st.thumb_cache))
                .collect();
            let grid_rows: Vec<AssetGridRowData> = items
                .chunks(2)
                .map(|pair| AssetGridRowData {
                    left: pair[0].clone(),
                    has_right: pair.len() > 1,
                    right: pair.get(1).cloned().unwrap_or_else(|| pair[0].clone()),
                })
                .collect();
            group_models.push(AssetGroupData {
                page_id: page_id.into(),
                page_name: page_name.into(),
                grid_rows: ModelRc::new(VecModel::from(grid_rows)),
                items: ModelRc::new(VecModel::from(items)),
            });
        }
        u9.set_query(st.query.as_str().into());
        u9.set_asset_view(st.asset_view.as_str().into());
        u9.set_assets_loading(st.assets_loading);
        u9.set_assets_error(st.assets_error.as_str().into());
        u9.set_has_any_assets(has_any);
        u9.set_asset_groups(ModelRc::new(VecModel::from(group_models)));

        // Asset details dialog.
        if st.details_open {
            if let Some(target_id) = st.details_id.clone()
                && let Some(asset) = st.assets.iter().find(|a| a.id == target_id).cloned()
            {
                u9.set_details_open(true);
                u9.set_details_id(asset.id.as_str().into());
                u9.set_details_name(asset.name.as_str().into());
                let kind_label = if asset.is_set {
                    if asset.variant_count > 0 {
                        format!(
                            "{} · {}",
                            tr("panels", "componentSet", "Component set"),
                            tr_count(
                                "native",
                                "variantCount",
                                asset.variant_count,
                                "{count} variant",
                                "{count} variants"
                            )
                        )
                    } else {
                        tr("panels", "componentSet", "Component set").to_owned()
                    }
                } else {
                    tr("panels", "component", "Component").to_owned()
                };
                u9.set_details_kind_label(kind_label.into());
                u9.set_details_description(asset.description.as_str().into());
                u9.set_details_library_key(
                    asset.source_library_key.as_deref().unwrap_or("").into(),
                );
                u9.set_details_docs_url(asset.docs_url.as_deref().unwrap_or("").into());
                let variants: Vec<AssetVariantRowData> = asset
                    .variants
                    .iter()
                    .map(|(n, vals)| AssetVariantRowData {
                        name: n.as_str().into(),
                        values: vals.join(", ").into(),
                    })
                    .collect();
                u9.set_details_variants(ModelRc::new(VecModel::from(variants)));
                let preview = asset.component_id.as_ref().and_then(|cid| {
                    render_node_thumbnail(graph, &js_str(cid), DETAIL_PREVIEW_MAX_SIZE, Some(2.0))
                });
                u9.set_details_has_preview(preview.is_some());
                if let Some(img) = preview {
                    u9.set_details_preview(img);
                }
                u9.set_details_preview_loading(false);
            } else {
                st.details_open = false;
                st.details_id = None;
                u9.set_details_open(false);
            }
        } else {
            u9.set_details_open(false);
        }

        // Library manager dialog.
        u9.set_manager_open(st.manager_open);
        u9.set_manager_section(st.manager_section.as_str().into());
        u9.set_manager_loading(st.manager_loading);
        u9.set_manager_error(st.manager_error.as_str().into());
        u9.set_manager_applying(st.manager_applying.as_str().into());
        u9.set_show_all_pages(st.show_all_pages);
        let libs: Vec<LibrarySummaryRowData> = st
            .summaries
            .iter()
            .map(|s| {
                let enabled =
                    core_editor::libraries::enabled_library_binding(graph, &js_str(&s.library_id))
                        .is_some_and(|b| b.enabled);
                let priority = read_library_priority(&st.store, &s.library_id);
                LibrarySummaryRowData {
                    library_id: s.library_id.as_str().into(),
                    name: s.name.as_str().into(),
                    asset_count: s.asset_count.round() as i32,
                    asset_count_label: fill_slots(
                        tr("panels", "libraryAssetCount", "{count} assets"),
                        &[("count", &s.asset_count.to_string())],
                    )
                    .into(),
                    is_builtin: s.library_id == BUILTIN_LIBRARY_ID,
                    enabled,
                    priority: priority as i32,
                }
            })
            .collect();
        u9.set_libraries(ModelRc::new(VecModel::from(libs)));
        let missing: Vec<MissingLibraryRowData> = st
            .missing_libraries
            .iter()
            .map(|m| {
                let assets_lbl = tr_count(
                    "panels",
                    "missingLibraryAssets",
                    m.asset_count,
                    "{count} asset",
                    "{count} assets",
                );
                let inst_lbl = tr_count(
                    "panels",
                    "missingLibraryInstances",
                    m.instance_count,
                    "{count} instance",
                    "{count} instances",
                );
                MissingLibraryRowData {
                    library_id: m.library_id.as_str().into(),
                    usage_label: format!("{assets_lbl} · {inst_lbl}").into(),
                    relink_label: fill_slots(
                        tr("panels", "relinkLibraryLabel", "Relink {library} to"),
                        &[("library", &m.library_id)],
                    )
                    .into(),
                }
            })
            .collect();
        u9.set_missing_libraries(ModelRc::new(VecModel::from(missing)));
        let relink_names: Vec<slint::SharedString> = st
            .relink_targets
            .iter()
            .map(|(_, name)| name.as_str().into())
            .collect();
        u9.set_relink_target_names(ModelRc::new(VecModel::from(relink_names)));
        u9.set_relink_menu_open(st.relink_from_id.is_some());
        let upd_rows: Vec<LibraryUpdateGroupRowData> = st
            .visible_update_groups
            .iter()
            .map(|g| LibraryUpdateGroupRowData {
                library_id: g.library_id.as_str().into(),
                asset_key: g.asset_key.as_str().into(),
                name: g.name.as_str().into(),
                instance_count: i32::try_from(g.instance_ids.len()).unwrap_or(0),
                instance_count_label: fill_slots(
                    tr("panels", "libraryInstanceCount", "Instances: {count}"),
                    &[("count", &g.instance_ids.len().to_string())],
                )
                .into(),
            })
            .collect();
        u9.set_visible_update_count(i32::try_from(upd_rows.len()).unwrap_or(0));
        u9.set_update_groups(ModelRc::new(VecModel::from(upd_rows)));

        // Publish dialog.
        u9.set_publish_open(st.publish_open);
        u9.set_publish_existing(st.publish_existing);
        u9.set_publish_loading(st.publish_loading);
        u9.set_publish_busy(st.publish_busy);
        u9.set_publish_library_id(st.publish_library_id.as_str().into());
        u9.set_publish_library_name(st.publish_library_name.as_str().into());
        u9.set_publish_description(st.publish_description.as_str().into());
        u9.set_publish_query(st.publish_query.as_str().into());
        u9.set_publish_error(st.publish_error.as_str().into());
        let pub_needle = st.publish_query.trim().to_lowercase();
        let visible_changes: Vec<PublishChangeRowData> = st
            .publish_changes
            .iter()
            .filter(|c| pub_needle.is_empty() || c.name.to_lowercase().contains(&pub_needle))
            .map(|c| PublishChangeRowData {
                key: c.key.as_str().into(),
                name: c.name.as_str().into(),
                is_set: c.is_set,
                kind: c.kind.as_str().into(),
                kind_label: change_kind_label(&c.kind).into(),
                selected: st.publish_selected_keys.contains(&c.key),
            })
            .collect();
        let all_selected =
            !visible_changes.is_empty() && visible_changes.iter().all(|c| c.selected);
        u9.set_publish_total_count(i32::try_from(st.publish_changes.len()).unwrap_or(0));
        u9.set_publish_selected_count(i32::try_from(st.publish_selected_keys.len()).unwrap_or(0));
        u9.set_publish_all_selected(all_selected);
        u9.set_publish_changes(ModelRc::new(VecModel::from(visible_changes)));

        // Drag / menus.
        u9.set_asset_dragging(st.dragging_asset_id.is_some());
        u9.set_drag_asset_id(st.dragging_asset_id.as_deref().unwrap_or("").into());
        u9.set_drag_asset_name(st.dragging_asset_name.as_str().into());
        u9.set_instance_update_menu_open(st.instance_update_menu_open);
        u9.set_asset_menu_open(st.asset_menu_open);
        u9.set_asset_menu_id(st.asset_menu_id.as_str().into());
        u9.set_asset_menu_is_remote(st.asset_menu_is_remote);
        super::assets_panel::show(&window);
    }

    /// Inserts an asset instance centered in the viewport (or at an explicit canvas point).
    pub fn insert_asset_by_id(
        &mut self,
        asset_id: &str,
        drop_screen_pos: Option<(f64, f64)>,
    ) -> Result<Option<String>, String> {
        let Some(asset) = self
            .u9
            .borrow()
            .assets
            .iter()
            .find(|a| a.id == asset_id)
            .cloned()
        else {
            return Ok(None);
        };
        let Some(app_rc) = self.app() else {
            return Ok(None);
        };
        let inserted = {
            let mut app = app_rc.borrow_mut();
            let comp_id = if let Some(cid) = asset.component_id.clone() {
                js_str(&cid)
            } else {
                let (Some(lib_id), Some(rev_id), Some(key)) = (
                    asset.library_id.as_deref(),
                    asset.revision_id.as_deref(),
                    asset.asset_key.as_deref(),
                ) else {
                    return Ok(None);
                };
                let mut st = self.u9.borrow_mut();
                let App {
                    document, editor, ..
                } = &mut *app;
                let mat = st
                    .service
                    .materialize(editor, document.graph_mut(), lib_id, rev_id, key)
                    .map_err(|e| e.to_wire())?;
                mat.component_id
            };
            let Some(comp_node) = app.document.graph().node(&comp_id).cloned() else {
                return Ok(None);
            };
            let comp_w = comp_node.width.value().copied().unwrap_or(0.0);
            let comp_h = comp_node.height.value().copied().unwrap_or(0.0);
            let (parent_id, x, y) = if let Some((sx, sy)) = drop_screen_pos {
                // A drop (`useCanvasDrop`, `packages/vue/src/canvas/drop/use.ts:71`): only a
                // local component is draggable (`AssetsPanel.vue:395`).
                if asset.component_id.is_none() {
                    return Ok(None);
                }
                let zoom = app.viewport.zoom.max(0.001);
                let cx = (sx - app.viewport.pan_x) / zoom;
                let cy = (sy - app.viewport.pan_y) / zoom;
                match component_drop_placement(&mut app, &comp_id, cx, cy) {
                    Some(placement) => placement,
                    None => return Ok(None),
                }
            } else {
                let base_parent = app
                    .editor
                    .state
                    .entered_container_id
                    .clone()
                    .unwrap_or_else(|| app.page_id.clone());
                let parent_id = app
                    .document
                    .graph()
                    .cycle_safe_parent(&base_parent, std::slice::from_ref(&comp_id));
                let parent_offset = parent_offset_of(&app, &parent_id);
                // `insertionPoint` (`AssetsPanel.vue:270`): the middle of the canvas the
                // floating chrome leaves (`viewportCanvasCenter`).
                let center = self.viewport_canvas_center(&app);
                (
                    parent_id,
                    center.0 - parent_offset.0 - comp_w / 2.0,
                    center.1 - parent_offset.1 - comp_h / 2.0,
                )
            };
            let App {
                document, editor, ..
            } = &mut *app;
            let id = editor.create_instance_from_component(
                document.graph_mut(),
                &comp_id,
                Some(x),
                Some(y),
                Some(parent_id),
            )?;
            if id.is_some() {
                app.dirty = true;
            }
            id.map(|i| s_of(&i))
        };
        if inserted.is_some() {
            self.after_panel_edit();
            let _ = self.refresh_u9_libraries();
        }
        Ok(inserted)
    }

    pub fn open_library_manager(&mut self, section: Option<&str>) {
        // `openManager` picks the section from the count the button shows, then the dialog
        // refreshes as it opens.
        let initial = match section {
            Some(s) => s.to_owned(),
            None => {
                let updates = self
                    .window()
                    .is_some_and(|window| window.global::<U9>().get_update_count() > 0);
                if updates { "updates" } else { "browse" }.to_owned()
            }
        };
        let _ = self.refresh_u9_libraries();
        {
            let mut st = self.u9.borrow_mut();
            st.manager_section = initial;
            st.manager_open = true;
        }
        self.push_u9_ui();
    }

    pub fn open_publish_dialog(&mut self) {
        let Some(app_rc) = self.app() else { return };
        {
            let mut st = self.u9.borrow_mut();
            st.manager_open = false;
            st.publish_open = true;
            st.publish_loading = true;
            st.publish_error.clear();
            st.publish_query.clear();
        }
        let res: Result<(), String> = {
            let mut app = app_rc.borrow_mut();
            let mut st = self.u9.borrow_mut();
            let existing = read_source_library_publication(app.document.graph());
            let doc_name = {
                let g = app.document.graph();
                let rid = g.root_id().clone();
                g.node(&rid).map(name_of).unwrap_or_default()
            };
            if let Some(pub_val) = existing {
                st.publish_existing = true;
                st.publish_library_id = prop_str(&pub_val, "libraryId");
                st.publish_library_name = prop_str(&pub_val, "name");
                let App {
                    document, editor, ..
                } = &mut *app;
                match st
                    .service
                    .discover_publication_changes(editor, document.graph_mut())
                {
                    Ok(discovered) => {
                        let items: Vec<PublishChangeItem> = discovered
                            .changes
                            .iter()
                            .map(|c| {
                                let asset = prop_val(c, "asset").unwrap_or(JsValue::Undefined);
                                PublishChangeItem {
                                    key: prop_str(&asset, "key"),
                                    name: prop_str(&asset, "name"),
                                    is_set: prop_str(&asset, "type") == "COMPONENT_SET",
                                    kind: prop_str(c, "kind"),
                                }
                            })
                            .collect();
                        st.publish_selected_keys = items.iter().map(|i| i.key.clone()).collect();
                        st.publish_changes = items;
                        Ok(())
                    }
                    Err(e) => Err(e.to_wire()),
                }
            } else {
                st.publish_existing = false;
                // `libraryName.value = existing?.name ?? root name` (`PublishLibraryDialog.vue:60`).
                st.publish_library_name = doc_name;
                let root_ids = publishable_library_roots(app.document.graph());
                let root_strs: Vec<String> = root_ids.iter().map(s_of).collect();
                let _ = ensure_library_asset_keys(app.document.graph_mut(), Some(&root_strs));
                let items: Vec<PublishChangeItem> = root_ids
                    .iter()
                    .filter_map(|id| {
                        let node = app.document.graph().node(id)?;
                        let key = node
                            .component_key
                            .value()
                            .and_then(Option::as_ref)
                            .map(s_of)
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| s_of(id));
                        Some(PublishChangeItem {
                            key,
                            name: name_of(node),
                            is_set: kind_of(node) == "COMPONENT_SET",
                            kind: "added".to_owned(),
                        })
                    })
                    .collect();
                st.publish_selected_keys = items.iter().map(|i| i.key.clone()).collect();
                st.publish_changes = items;
                Ok(())
            }
        };
        {
            let mut st = self.u9.borrow_mut();
            st.publish_loading = false;
            if let Err(err) = res {
                st.publish_error = err;
            }
        }
        self.push_u9_ui();
    }

    pub fn submit_publish(&mut self) -> Result<Option<Revision>, String> {
        let (id, name, desc, selected) = {
            let mut st = self.u9.borrow_mut();
            let id = st.publish_library_id.trim().to_owned();
            let name = st.publish_library_name.trim().to_owned();
            if id.is_empty()
                || name.is_empty()
                || st.publish_selected_keys.is_empty()
                || st.publish_busy
            {
                return Ok(None);
            }
            st.publish_busy = true;
            st.publish_error.clear();
            let selected: Vec<String> = st.publish_selected_keys.iter().cloned().collect();
            (id, name, st.publish_description.clone(), selected)
        };
        let Some(app_rc) = self.app() else {
            self.u9.borrow_mut().publish_busy = false;
            return Ok(None);
        };
        let res = {
            let mut app = app_rc.borrow_mut();
            let mut st = self.u9.borrow_mut();
            let App {
                document, editor, ..
            } = &mut *app;
            st.service.publish_selected(
                editor,
                document.graph_mut(),
                &PublishSelectedInput {
                    library_id: id,
                    name,
                    description: if desc.trim().is_empty() {
                        None
                    } else {
                        Some(desc)
                    },
                    selected_asset_keys: selected,
                },
            )
        };
        match res {
            Ok(rev) => {
                {
                    let mut st = self.u9.borrow_mut();
                    st.publish_busy = false;
                    st.publish_open = false;
                    st.publish_description.clear();
                }
                let _ = self.refresh_u9_libraries();
                Ok(Some(rev))
            }
            Err(err) => {
                let msg = err.to_wire();
                {
                    let mut st = self.u9.borrow_mut();
                    st.publish_busy = false;
                    st.publish_error = msg.clone();
                }
                self.push_u9_ui();
                Err(msg)
            }
        }
    }

    pub fn open_review_dialog(
        &mut self,
        library_id: &str,
        asset_key: &str,
        instance_ids: Vec<String>,
        initial_instance_id: &str,
    ) {
        if instance_ids.is_empty() {
            return;
        }
        let Some(app_rc) = self.app() else { return };
        let (origin_page_id, origin_selected_ids, origin_pan_x, origin_pan_y, origin_zoom) = {
            let app = app_rc.borrow();
            (
                app.page_id.spelled(),
                app.editor.state.selected_ids.iter().map(s_of).collect(),
                app.viewport.pan_x,
                app.viewport.pan_y,
                app.viewport.zoom,
            )
        };
        let index = instance_ids
            .iter()
            .position(|id| id == initial_instance_id)
            .unwrap_or(0);
        {
            let mut st = self.u9.borrow_mut();
            st.manager_open = false;
            st.instance_update_menu_open = false;
            st.review = Some(ReviewSession {
                library_id: library_id.to_owned(),
                asset_key: asset_key.to_owned(),
                instance_ids,
                index,
                mode: "side-by-side".to_owned(),
                opacity: 50,
                origin_page_id,
                origin_selected_ids,
                origin_pan_x,
                origin_pan_y,
                origin_zoom,
                accepted: false,
            });
        }
        self.load_review_preview();
    }

    fn load_review_preview(&mut self) {
        let Some(window) = self.window() else { return };
        let u9 = window.global::<U9>();
        let Some(session) = self.u9.borrow().review.clone() else {
            u9.set_review_open(false);
            return;
        };
        u9.set_review_open(true);
        u9.set_review_loading(true);
        u9.set_review_error("".into());
        u9.set_review_mode(session.mode.as_str().into());
        u9.set_review_opacity(session.opacity);
        u9.set_review_index(i32::try_from(session.index).unwrap_or(0));
        u9.set_review_total(i32::try_from(session.instance_ids.len()).unwrap_or(0));
        u9.set_review_position_label(
            fill_slots(
                tr(
                    "panels",
                    "libraryInstancePosition",
                    "{current} of {total} instances",
                ),
                &[
                    ("current", &(session.index + 1).to_string()),
                    ("total", &session.instance_ids.len().to_string()),
                ],
            )
            .into(),
        );

        let Some(instance_id) = session.instance_ids.get(session.index).cloned() else {
            u9.set_review_loading(false);
            return;
        };
        let Some(app_rc) = self.app() else {
            u9.set_review_loading(false);
            return;
        };
        let rev_res = self
            .u9
            .borrow_mut()
            .service
            .get_revision(&session.library_id, None);
        let revision = match rev_res {
            Ok(r) => r,
            Err(e) => {
                u9.set_review_loading(false);
                u9.set_review_error(e.to_wire().into());
                return;
            }
        };
        let preview_res = {
            let app = app_rc.borrow();
            create_library_update_preview(app.document.graph(), &js_str(&instance_id), &revision)
        };
        match preview_res {
            Ok(preview) => {
                let name = preview
                    .graph
                    .node(&preview.updated_node_id)
                    .map(name_of)
                    .unwrap_or_else(|| session.asset_key.clone());
                let cur_img = render_node_thumbnail(
                    &preview.graph,
                    &preview.current_node_id,
                    REVIEW_PREVIEW_MAX_SIZE,
                    Some(2.0),
                );
                let upd_img = render_node_thumbnail(
                    &preview.graph,
                    &preview.updated_node_id,
                    REVIEW_PREVIEW_MAX_SIZE,
                    Some(2.0),
                );
                u9.set_review_name(name.into());
                u9.set_review_fallback(preview.fallback);
                u9.set_review_has_current(cur_img.is_some());
                if let Some(img) = cur_img {
                    u9.set_review_current_image(img);
                }
                u9.set_review_has_updated(upd_img.is_some());
                if let Some(img) = upd_img {
                    u9.set_review_updated_image(img);
                }
                u9.set_review_loading(false);
            }
            Err(err) => {
                u9.set_review_loading(false);
                u9.set_review_error(err.into());
            }
        }
    }

    pub fn close_review_dialog(&mut self, restore_origin: bool) {
        let session = self.u9.borrow_mut().review.take();
        if let Some(window) = self.window() {
            window.global::<U9>().set_review_open(false);
        }
        if restore_origin
            && let Some(s) = session
            && !s.accepted
            && let Some(app_rc) = self.app()
        {
            let mut app = app_rc.borrow_mut();
            let target_page = js_str(&s.origin_page_id);
            if app.page_id != target_page {
                let _ = app.switch_page(&target_page);
            }
            let sel: Vec<JsString> = s.origin_selected_ids.iter().map(|i| js_str(i)).collect();
            let App {
                document, editor, ..
            } = &mut *app;
            let _ = editor.select(document.graph(), &sel, false);
            app.viewport.pan_x = s.origin_pan_x;
            app.viewport.pan_y = s.origin_pan_y;
            app.viewport.zoom = s.origin_zoom;
            app.dirty = true;
            drop(app);
            (self.redraw)();
        }
    }

    /// The dialogs about the document in front, which is about to leave it.
    pub(super) fn close_library_dialogs(&mut self) {
        let publishing = std::mem::take(&mut self.u9.borrow_mut().publish_open);
        if publishing {
            self.push_u9_ui();
        }
        let reviewing = self.u9.borrow().review.is_some();
        if reviewing {
            self.close_review_dialog(true);
        }
    }

    pub fn escape_u9_overlay(&mut self) -> bool {
        let mut st = self.u9.borrow_mut();
        if st.asset_menu_open {
            st.asset_menu_open = false;
            drop(st);
            self.push_u9_ui();
            return true;
        }
        if st.instance_update_menu_open {
            st.instance_update_menu_open = false;
            drop(st);
            self.push_u9_ui();
            return true;
        }
        if st.relink_from_id.is_some() {
            st.relink_from_id = None;
            drop(st);
            self.push_u9_ui();
            return true;
        }
        if st.review.is_some() {
            drop(st);
            self.close_review_dialog(true);
            return true;
        }
        if st.publish_open {
            st.publish_open = false;
            drop(st);
            self.push_u9_ui();
            return true;
        }
        if st.manager_open {
            st.manager_open = false;
            drop(st);
            self.push_u9_ui();
            return true;
        }
        if st.details_open {
            st.details_open = false;
            st.details_id = None;
            drop(st);
            self.push_u9_ui();
            return true;
        }
        false
    }

    fn toggle_library_by_id(&mut self, library_id: &str) {
        let Some(app_rc) = self.app() else { return };
        let res = {
            let mut app = app_rc.borrow_mut();
            let mut st = self.u9.borrow_mut();
            st.manager_loading = true;
            let enabled = core_editor::libraries::enabled_library_binding(
                app.document.graph(),
                &js_str(library_id),
            )
            .is_some_and(|b| b.enabled);
            let App {
                document, editor, ..
            } = &mut *app;
            let r = if enabled {
                st.service.disable(editor, document.graph_mut(), library_id)
            } else {
                st.service
                    .enable(editor, document.graph_mut(), library_id, None)
            };
            st.manager_loading = false;
            r
        };
        if let Err(err) = res {
            self.toast(&err.to_wire(), ToastTone::Error);
        }
        let _ = self.refresh_u9_libraries();
    }

    fn prefer_library_by_id(&mut self, library_id: &str) {
        let res = {
            let mut st = self.u9.borrow_mut();
            let max_priority = st
                .summaries
                .iter()
                .map(|s| read_library_priority(&st.store, &s.library_id))
                .fold(0.0_f64, f64::max);
            st.service.set_priority(library_id, max_priority + 1.0)
        };
        if let Err(err) = res {
            self.toast(&err.to_wire(), ToastTone::Error);
        }
        self.push_u9_ui();
    }

    fn update_asset_group_by_key(&mut self, library_id: &str, asset_key: &str) {
        let group = self
            .u9
            .borrow()
            .visible_update_groups
            .iter()
            .find(|g| g.library_id == library_id && g.asset_key == asset_key)
            .cloned();
        let Some(group) = group else { return };
        let Some(app_rc) = self.app() else { return };
        self.u9.borrow_mut().manager_applying = format!("{library_id}:{asset_key}");
        let label = format!("Update {}", group.name);
        let res = {
            let mut app = app_rc.borrow_mut();
            let mut st = self.u9.borrow_mut();
            let App {
                document, editor, ..
            } = &mut *app;
            let r = st.service.apply_update_groups(
                editor,
                document.graph_mut(),
                &[group],
                Some(&label),
            );
            if r.is_ok() {
                app.dirty = true;
            }
            r
        };
        self.u9.borrow_mut().manager_applying.clear();
        if let Err(err) = res {
            self.toast(&err.to_wire(), ToastTone::Error);
        }
        self.after_panel_edit();
        let _ = self.refresh_u9_libraries();
    }

    fn update_all_visible_groups(&mut self) {
        let groups = self.u9.borrow().visible_update_groups.clone();
        self.apply_library_updates(&groups, "all");
    }

    /// The changed components of one library, as one step.
    pub(super) fn update_library_groups(&mut self, library_id: &str) {
        let groups: Vec<_> = (self.u9.borrow().visible_update_groups.iter())
            .filter(|group| group.library_id == library_id)
            .cloned()
            .collect();
        self.apply_library_updates(&groups, library_id);
    }

    fn apply_library_updates(&mut self, groups: &[LibraryAssetUpdateGroup], what: &str) {
        if groups.is_empty() {
            return;
        }
        let Some(app_rc) = self.app() else { return };
        self.u9.borrow_mut().manager_applying = what.to_owned();
        let res = {
            let mut app = app_rc.borrow_mut();
            let mut st = self.u9.borrow_mut();
            let App {
                document, editor, ..
            } = &mut *app;
            let r = st.service.apply_update_groups(
                editor,
                document.graph_mut(),
                groups,
                Some("Update all library assets"),
            );
            if r.is_ok() {
                app.dirty = true;
            }
            r
        };
        self.u9.borrow_mut().manager_applying.clear();
        if let Err(err) = res {
            self.toast(&err.to_wire(), ToastTone::Error);
        }
        self.after_panel_edit();
        let _ = self.refresh_u9_libraries();
    }

    fn relink_library_pair(&mut self, from_id: &str, to_id: &str) {
        let Some(app_rc) = self.app() else { return };
        self.u9.borrow_mut().manager_applying = format!("relink:{from_id}");
        let res = {
            let mut app = app_rc.borrow_mut();
            let mut st = self.u9.borrow_mut();
            let App {
                document, editor, ..
            } = &mut *app;
            let r = st
                .service
                .relink(editor, document.graph_mut(), from_id, to_id);
            if r.is_ok() {
                app.dirty = true;
            }
            r
        };
        self.u9.borrow_mut().manager_applying.clear();
        match res {
            Ok(result) => {
                let relinked = tr_count(
                    "panels",
                    "libraryRelinked",
                    result.relinked_instance_count,
                    "Relinked {count} instance.",
                    "Relinked {count} instances.",
                );
                let msg = if result.unmatched.is_empty() {
                    relinked
                } else {
                    fill_slots(
                        tr(
                            "panels",
                            "libraryRelinkedUnmatched",
                            "{relinked} No match for {names}, which keep their current version.",
                        ),
                        &[
                            ("relinked", &relinked),
                            ("names", &result.unmatched.join(", ")),
                        ],
                    )
                };
                self.toast(&msg, ToastTone::Default);
            }
            Err(err) => self.toast(&err.to_wire(), ToastTone::Error),
        }
        self.after_panel_edit();
        let _ = self.refresh_u9_libraries();
    }

    fn update_selected_instance(&mut self) {
        let Some(app_rc) = self.app() else { return };
        let inst_id = {
            let app = app_rc.borrow();
            if app.editor.state.selected_ids.len() != 1 {
                return;
            }
            s_of(&app.editor.state.selected_ids[0])
        };
        self.u9.borrow_mut().instance_update_menu_open = false;
        if let Some(window) = self.window() {
            window.global::<U9>().set_instance_update_busy(true);
        }
        let res = {
            let mut app = app_rc.borrow_mut();
            let mut st = self.u9.borrow_mut();
            let App {
                document, editor, ..
            } = &mut *app;
            let r = st
                .service
                .apply_instance_update(editor, document.graph_mut(), &inst_id);
            if r.is_ok() {
                app.dirty = true;
            }
            r
        };
        if let Some(window) = self.window() {
            window.global::<U9>().set_instance_update_busy(false);
        }
        if let Err(err) = res {
            self.toast(&err.to_wire(), ToastTone::Error);
        }
        self.after_panel_edit();
        let _ = self.refresh_u9_libraries();
    }

    fn review_selected_instance(&mut self) {
        let Some(app_rc) = self.app() else { return };
        let target = {
            let app = app_rc.borrow();
            if app.editor.state.selected_ids.len() != 1 {
                return;
            }
            let inst_id = &app.editor.state.selected_ids[0];
            let graph = app.document.graph();
            let comp_id = graph
                .node(inst_id)
                .and_then(|n| n.component_id.value().and_then(Option::as_ref));
            comp_id.and_then(|cid| {
                let comp = graph.node(cid)?;
                let src = core_library::util::library_source(comp)?;
                let key = library_asset_key_for_component(graph, cid)?;
                Some((s_of(&src.identity.library_id), s_of(&key), s_of(inst_id)))
            })
        };
        if let Some((lib_id, key, inst_id)) = target {
            self.open_review_dialog(&lib_id, &key, vec![inst_id.clone()], &inst_id);
        }
    }
}

pub fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let u9 = window.global::<U9>();

    {
        let with = with.clone();
        u9.on_query_edited(move |q| {
            with(&|s| {
                s.u9.borrow_mut().query = q.to_string();
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_clear_query(move || {
            with(&|s| {
                s.u9.borrow_mut().query.clear();
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_set_view(move |view| {
            with(&|s| {
                s.u9.borrow_mut().asset_view = if view.as_str() == "list" {
                    "list".to_owned()
                } else {
                    "grid".to_owned()
                };
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_retry_refresh(move || {
            with(&|s| {
                let _ = s.refresh_u9_libraries();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_open_libraries(move || with(&|s| s.open_library_manager(None)));
    }
    {
        let with = with.clone();
        u9.on_open_details(move |id| {
            with(&|s| {
                let mut st = s.u9.borrow_mut();
                st.details_id = Some(id.to_string());
                st.details_open = true;
                drop(st);
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_close_details(move || {
            with(&|s| {
                let mut st = s.u9.borrow_mut();
                st.details_open = false;
                st.details_id = None;
                drop(st);
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_insert_asset(move |id| {
            with(&|s| {
                if let Err(err) = s.insert_asset_by_id(&id, None) {
                    s.toast(&err, ToastTone::Error);
                }
            });
        });
    }
    {
        let with = with.clone();
        u9.on_focus_asset(move |id| {
            with(&|s| {
                // `focusComponent` (`packages/core/src/editor/components/focus.ts:6`): only a
                // component or a component set, on its own page, selected and centred at the
                // current zoom.
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let target = js_str(&id);
                    let Some(component) = app.document.graph().node(&target).cloned() else {
                        return;
                    };
                    if !matches!(kind_of(&component), "COMPONENT" | "COMPONENT_SET") {
                        return;
                    }
                    if let Some(page) = find_asset_page(&component, app.document.graph()) {
                        let page_js = js_str(&page.0);
                        if app.page_id != page_js {
                            let _ = app.switch_page(&page_js);
                        }
                    }
                    let (abs_x, abs_y) = app.document.graph().absolute_position_of(&component);
                    let width = component.width.value().copied().unwrap_or(0.0);
                    let height = component.height.value().copied().unwrap_or(0.0);
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = editor.select(document.graph(), std::slice::from_ref(&target), false);
                    let zoom = app.viewport.zoom;
                    let (middle_x, middle_y) = super::commands::landing_place(s, &app);
                    app.viewport.pan_x = middle_x - (abs_x + width / 2.0) * zoom;
                    app.viewport.pan_y = middle_y - (abs_y + height / 2.0) * zoom;
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }
    {
        u9.on_open_docs(move |url| open_external_url(&url));
    }
    // Drag-to-canvas insertion.
    {
        let with = with.clone();
        u9.on_drag_start(move |id, name, x, y| {
            with(&|s| {
                {
                    let mut st = s.u9.borrow_mut();
                    st.dragging_asset_id = Some(id.to_string());
                    st.dragging_asset_name = name.to_string();
                }
                if let Some(w) = s.window() {
                    let g = w.global::<U9>();
                    g.set_drag_x(x);
                    g.set_drag_y(y);
                    g.set_drag_asset_id(id.clone());
                    g.set_drag_asset_name(name.clone());
                    g.set_asset_dragging(true);
                }
            });
        });
    }
    {
        let with = with.clone();
        u9.on_drag_move(move |x, y| {
            with(&|s| {
                if let Some(w) = s.window() {
                    let g = w.global::<U9>();
                    g.set_drag_x(x);
                    g.set_drag_y(y);
                }
            });
        });
    }
    {
        let with = with.clone();
        u9.on_drag_end(move |x, y| {
            with(&|s| {
                let asset_id = s.u9.borrow_mut().dragging_asset_id.take();
                if let Some(w) = s.window() {
                    w.global::<U9>().set_asset_dragging(false);
                }
                // A drop counts only inside the canvas element (`useCanvasDrop` listens on it);
                // the point is canvas-local, as `dropPoint` subtracts the canvas rect.
                let Some(id) = asset_id else { return };
                let Some(w) = s.window() else { return };
                let local_x = f64::from(x) - f64::from(w.get_canvas_x());
                let local_y = f64::from(y) - f64::from(w.get_canvas_y());
                let inside = local_x >= 0.0
                    && local_y >= 0.0
                    && local_x <= f64::from(w.get_canvas_width())
                    && local_y <= f64::from(w.get_canvas_height());
                if inside {
                    let (canvas_x, canvas_y) = s.activate_pane_at(local_x, local_y);
                    if let Err(err) = s.insert_asset_by_id(&id, Some((canvas_x, canvas_y))) {
                        s.toast(&err, ToastTone::Error);
                    }
                    s.follow_play();
                }
            });
        });
    }
    // Asset context menu.
    {
        let with = with.clone();
        u9.on_open_asset_menu(move |id, is_remote, x, y| {
            with(&|s| {
                {
                    let mut st = s.u9.borrow_mut();
                    st.asset_menu_open = true;
                    st.asset_menu_id = id.to_string();
                    st.asset_menu_is_remote = is_remote;
                }
                if let Some(w) = s.window() {
                    let g = w.global::<U9>();
                    g.set_asset_menu_x(x);
                    g.set_asset_menu_y(y);
                }
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_close_asset_menu(move || {
            with(&|s| {
                s.u9.borrow_mut().asset_menu_open = false;
                s.push_u9_ui();
            });
        });
    }
    // Library manager callbacks.
    {
        let with = with.clone();
        u9.on_close_manager(move || {
            with(&|s| {
                let mut st = s.u9.borrow_mut();
                st.manager_open = false;
                st.relink_from_id = None;
                drop(st);
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_set_manager_section(move |sec| {
            with(&|s| {
                s.u9.borrow_mut().manager_section = if sec.as_str() == "updates" {
                    "updates".to_owned()
                } else {
                    "browse".to_owned()
                };
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_toggle_library(move |id| with(&|s| s.toggle_library_by_id(&id)));
    }
    {
        let with = with.clone();
        u9.on_prefer_library(move |id| with(&|s| s.prefer_library_by_id(&id)));
    }
    {
        let with = with.clone();
        u9.on_toggle_show_all_pages(move || {
            with(&|s| {
                if let Some(app_rc) = s.app() {
                    let app = app_rc.borrow();
                    let mut st = s.u9.borrow_mut();
                    st.show_all_pages = !st.show_all_pages;
                    let groups = st.update_groups.clone();
                    let all_pages = st.show_all_pages;
                    st.visible_update_groups = st.service.scope_update_groups(
                        &app.editor,
                        app.document.graph(),
                        &groups,
                        all_pages,
                    );
                }
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_update_asset_group(move |lib_id, key| {
            with(&|s| s.update_asset_group_by_key(&lib_id, &key));
        });
    }
    {
        let with = with.clone();
        u9.on_update_all_assets(move || with(&|s| s.update_all_visible_groups()));
    }
    {
        let with = with.clone();
        u9.on_open_relink_menu(move |from_id, x, y| {
            with(&|s| {
                {
                    let mut st = s.u9.borrow_mut();
                    st.relink_from_id = Some(from_id.to_string());
                    st.relink_targets = st
                        .summaries
                        .iter()
                        .map(|sum| (sum.library_id.clone(), sum.name.clone()))
                        .collect();
                }
                if let Some(w) = s.window() {
                    let g = w.global::<U9>();
                    g.set_relink_menu_x(x);
                    g.set_relink_menu_y(y);
                }
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_close_relink_menu(move || {
            with(&|s| {
                s.u9.borrow_mut().relink_from_id = None;
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_relink_pick(move |idx| {
            with(&|s| {
                let pair = {
                    let mut st = s.u9.borrow_mut();
                    let from = st.relink_from_id.take();
                    let to = st
                        .relink_targets
                        .get(idx as usize)
                        .map(|(id, _)| id.clone());
                    from.zip(to)
                };
                if let Some((from, to)) = pair {
                    s.relink_library_pair(&from, &to);
                } else {
                    s.push_u9_ui();
                }
            });
        });
    }
    {
        let with = with.clone();
        u9.on_open_review_for_group(move |lib_id, key| {
            with(&|s| {
                let ids =
                    s.u9.borrow()
                        .visible_update_groups
                        .iter()
                        .find(|g| g.library_id == lib_id.as_str() && g.asset_key == key.as_str())
                        .map(|g| g.instance_ids.clone())
                        .unwrap_or_default();
                if let Some(first) = ids.first().cloned() {
                    s.open_review_dialog(&lib_id, &key, ids, &first);
                }
            });
        });
    }
    // Publish dialog callbacks.
    {
        let with = with.clone();
        u9.on_open_publish(move || with(&|s| s.open_publish_dialog()));
    }
    {
        let with = with.clone();
        u9.on_close_publish(move || {
            with(&|s| {
                s.u9.borrow_mut().publish_open = false;
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_publish_id_edited(move |v| {
            with(&|s| {
                s.u9.borrow_mut().publish_library_id = v.to_string();
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_publish_name_edited(move |v| {
            with(&|s| {
                s.u9.borrow_mut().publish_library_name = v.to_string();
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_publish_description_edited(move |v| {
            with(&|s| {
                s.u9.borrow_mut().publish_description = v.to_string();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_publish_query_edited(move |v| {
            with(&|s| {
                s.u9.borrow_mut().publish_query = v.to_string();
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_publish_toggle_all(move || {
            with(&|s| {
                {
                    let mut st = s.u9.borrow_mut();
                    let needle = st.publish_query.trim().to_lowercase();
                    let visible_keys: Vec<String> = st
                        .publish_changes
                        .iter()
                        .filter(|c| needle.is_empty() || c.name.to_lowercase().contains(&needle))
                        .map(|c| c.key.clone())
                        .collect();
                    let all_on = !visible_keys.is_empty()
                        && visible_keys
                            .iter()
                            .all(|k| st.publish_selected_keys.contains(k));
                    for k in visible_keys {
                        if all_on {
                            st.publish_selected_keys.remove(&k);
                        } else {
                            st.publish_selected_keys.insert(k);
                        }
                    }
                }
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_publish_toggle_asset(move |key| {
            with(&|s| {
                {
                    let mut st = s.u9.borrow_mut();
                    let k = key.to_string();
                    if !st.publish_selected_keys.remove(&k) {
                        st.publish_selected_keys.insert(k);
                    }
                }
                s.push_u9_ui();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_publish_submit(move || {
            with(&|s| {
                if let Err(err) = s.submit_publish() {
                    s.toast(&err, ToastTone::Error);
                }
            });
        });
    }
    // Review dialog callbacks.
    {
        let with = with.clone();
        u9.on_close_review(move || with(&|s| s.close_review_dialog(true)));
    }
    {
        let with = with.clone();
        u9.on_review_set_mode(move |mode| {
            with(&|s| {
                if let Some(rev) = s.u9.borrow_mut().review.as_mut() {
                    rev.mode = if mode.as_str() == "overlay" {
                        "overlay".to_owned()
                    } else {
                        "side-by-side".to_owned()
                    };
                }
                if let Some(w) = s.window() {
                    let m = if mode.as_str() == "overlay" {
                        "overlay"
                    } else {
                        "side-by-side"
                    };
                    w.global::<U9>().set_review_mode(m.into());
                }
            });
        });
    }
    {
        let with = with.clone();
        u9.on_review_set_opacity(move |val| {
            with(&|s| {
                let clamped = val.clamp(0, 100);
                if let Some(rev) = s.u9.borrow_mut().review.as_mut() {
                    rev.opacity = clamped;
                }
                if let Some(w) = s.window() {
                    w.global::<U9>().set_review_opacity(clamped);
                }
            });
        });
    }
    {
        let with = with.clone();
        u9.on_review_prev(move || {
            with(&|s| {
                if let Some(rev) = s.u9.borrow_mut().review.as_mut()
                    && rev.index > 0
                {
                    rev.index -= 1;
                }
                s.load_review_preview();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_review_next(move || {
            with(&|s| {
                if let Some(rev) = s.u9.borrow_mut().review.as_mut()
                    && rev.index + 1 < rev.instance_ids.len()
                {
                    rev.index += 1;
                }
                s.load_review_preview();
            });
        });
    }
    {
        let with = with.clone();
        u9.on_review_update_instance(move || {
            with(&|s| {
                let id =
                    s.u9.borrow()
                        .review
                        .as_ref()
                        .and_then(|r| r.instance_ids.get(r.index).cloned());
                let Some(id) = id else { return };
                let Some(app_rc) = s.app() else { return };
                let res = {
                    let mut app = app_rc.borrow_mut();
                    let mut st = s.u9.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let r = st
                        .service
                        .apply_instance_update(editor, document.graph_mut(), &id);
                    if r.is_ok() {
                        app.dirty = true;
                    }
                    r
                };
                match res {
                    Ok(()) => {
                        if let Some(rev) = s.u9.borrow_mut().review.as_mut() {
                            rev.accepted = true;
                        }
                        s.close_review_dialog(false);
                        s.after_panel_edit();
                        let _ = s.refresh_u9_libraries();
                    }
                    Err(e) => s.toast(&e.to_wire(), ToastTone::Error),
                }
            });
        });
    }
    {
        let with = with.clone();
        u9.on_review_update_all(move || {
            with(&|s| {
                let Some(rev) = s.u9.borrow().review.clone() else {
                    return;
                };
                let Some(app_rc) = s.app() else { return };
                let label = format!("Update all {} instances", rev.asset_key);
                let res = {
                    let mut app = app_rc.borrow_mut();
                    let mut st = s.u9.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let r = st.service.apply_instance_ids_update(
                        editor,
                        document.graph_mut(),
                        &rev.library_id,
                        &rev.asset_key,
                        &rev.instance_ids,
                        Some(&label),
                    );
                    if r.is_ok() {
                        app.dirty = true;
                    }
                    r
                };
                match res {
                    Ok(()) => {
                        if let Some(r) = s.u9.borrow_mut().review.as_mut() {
                            r.accepted = true;
                        }
                        s.close_review_dialog(false);
                        s.after_panel_edit();
                        let _ = s.refresh_u9_libraries();
                    }
                    Err(e) => s.toast(&e.to_wire(), ToastTone::Error),
                }
            });
        });
    }
    // InstanceUpdateAction callbacks.
    {
        let with = with.clone();
        u9.on_instance_update_toggle_menu(move |x, y| {
            with(&|s| {
                let open = {
                    let mut st = s.u9.borrow_mut();
                    st.instance_update_menu_open = !st.instance_update_menu_open;
                    st.instance_update_menu_open
                };
                if let Some(w) = s.window() {
                    let g = w.global::<U9>();
                    g.set_instance_update_menu_x(x);
                    g.set_instance_update_menu_y(y);
                    g.set_instance_update_menu_open(open);
                }
            });
        });
    }
    {
        let with = with.clone();
        u9.on_instance_update_close_menu(move || {
            with(&|s| {
                s.u9.borrow_mut().instance_update_menu_open = false;
                if let Some(w) = s.window() {
                    w.global::<U9>().set_instance_update_menu_open(false);
                }
            });
        });
    }
    {
        let with = with.clone();
        u9.on_instance_update_selected(move || with(&|s| s.update_selected_instance()));
    }
    {
        let with = with.clone();
        u9.on_instance_review_selected(move || with(&|s| s.review_selected_instance()));
    }
}
