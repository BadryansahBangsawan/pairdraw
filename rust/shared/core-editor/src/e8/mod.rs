//! Slice E8 of the Core engine: Figma's plugin API (`packages/core/src/figma-api/`) over the
//! script's graph, as the driver `rust/parity/core-engine/e8.ts` drives it: `figmaCreate`,
//! `figmaGet`, `figmaSet`, `figmaCall` and `figmaEvents`.
//!
//! The API's state (current page, selection, the proxy cache, the viewport, the host log and the
//! edits recorded for pending layout and instance sync) lives on the [`Editor`] as `e8`. Members
//! the driver lists but this slice has not ported fail with a transport TypeError.

mod api;
mod components;
mod connector;
pub(crate) mod figma_variables;
mod layout;
mod methods;
mod node;
mod overrides;
mod paints;
pub(crate) mod range;
mod text;
thread_local! {
    /// Whether the graph is the MCP host's own graph, which has no script sink to deliver the
    /// pending-layout events a fresh read would flush. The E8 driver's script graph flushes on its
    /// own, so component creation must not lay anything out there.
    static HOST_LAYOUT_FLUSH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Turns the host's own fresh-read layout emulation on or off (`rust/mcp/host`).
pub fn set_host_layout_flush(enabled: bool) {
    HOST_LAYOUT_FLUSH.with(|flag| flag.set(enabled));
}

/// Whether a fresh read here should lay the component out itself.
pub(crate) fn host_layout_flush() -> bool {
    HOST_LAYOUT_FLUSH.with(std::cell::Cell::get)
}

pub mod value;
mod variables;
mod variants;
pub(crate) mod visual;

use std::collections::HashSet;
use std::sync::Mutex;

use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::scene::mutation_impact::SceneMutationImpact;
use scene_graph::types::JsString;
use sg_script::read::{field, invalid, optional_text, text, text_list};
use sg_script::{Op, Script};

use crate::driver::with_editor;
use crate::{Editor, R};
use value::V;

/// `figma` members the driver lists (`API_PROPS`, `API_METHODS` in `e8.ts`).
const API_PROPS: &[&str] = &[
    "root",
    "currentPage",
    "currentPageId",
    "mixed",
    "viewport",
    "theme",
];
const API_METHODS: &[&str] = &[
    "getNodeById",
    "createFrame",
    "createSlice",
    "createRectangle",
    "createEllipse",
    "createText",
    "createLine",
    "createPolygon",
    "createStar",
    "createShapeWithText",
    "createVector",
    "createNodeFromSvg",
    "createConnector",
    "createComponent",
    "createSection",
    "createPage",
    "group",
    "ungroup",
    "createComponentFromNode",
    "combineAsVariants",
    "union",
    "subtract",
    "intersect",
    "exclude",
    "flatten",
    "base64Encode",
    "base64Decode",
    "showUI",
    "closePlugin",
    "commitUndo",
    "triggerUndo",
    "loadFontAsync",
];

/// Layer proxy members the driver lists (`NODE_PROPS`, `NODE_METHODS` in `e8.ts`).
const NODE_PROPS: &[&str] = &[
    "id",
    "type",
    "name",
    "removed",
    "x",
    "y",
    "width",
    "height",
    "rotation",
    "relativeTransform",
    "absoluteTransform",
    "absoluteBoundingBox",
    "absoluteRenderBounds",
    "annotations",
    "fills",
    "strokes",
    "effects",
    "opacity",
    "visible",
    "locked",
    "devStatus",
    "blendMode",
    "clipsContent",
    "overflowDirection",
    "scrollBehavior",
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomLeftRadius",
    "bottomRightRadius",
    "cornerSmoothing",
    "layoutMode",
    "layoutGrids",
    "primaryAxisAlignItems",
    "counterAxisAlignItems",
    "itemSpacing",
    "counterAxisSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "layoutWrap",
    "primaryAxisSizingMode",
    "counterAxisSizingMode",
    "counterAxisAlignContent",
    "itemReverseZIndex",
    "strokesIncludedInLayout",
    "layoutPositioning",
    "layoutGrow",
    "layoutAlign",
    "layoutSizingHorizontal",
    "layoutSizingVertical",
    "constraints",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "targetAspectRatio",
    "constrainProportions",
    "pointCount",
    "innerRadius",
    "arcData",
    "vectorPaths",
    "vectorNetwork",
    "handleMirroring",
    "explicitVariableModes",
    "resolvedVariableModes",
    "boundVariables",
    "overrides",
    "reactions",
    "text",
    "authorName",
    "authorVisible",
    "isWideWidth",
    "shapeType",
    "strokeWeight",
    "strokeAlign",
    "dashPattern",
    "strokeCap",
    "strokeJoin",
    "strokeMiterLimit",
    "strokeTopWeight",
    "strokeBottomWeight",
    "strokeLeftWeight",
    "strokeRightWeight",
    "characters",
    "fontSize",
    "fontName",
    "fontWeight",
    "textAlignHorizontal",
    "textAlignVertical",
    "textAutoResize",
    "letterSpacing",
    "lineHeight",
    "textCase",
    "hyperlink",
    "textStyleId",
    "fillStyleId",
    "textDecoration",
    "openTypeFeatures",
    "maxLines",
    "listSpacing",
    "paragraphSpacing",
    "paragraphIndent",
    "hangingList",
    "textTruncation",
    "autoRename",
    "hasMissingFont",
    "isMask",
    "maskType",
    "booleanOperation",
    "expanded",
    "backgrounds",
    "mainComponent",
    "parent",
    "children",
    "selection",
];
const NODE_METHODS: &[&str] = &[
    "resize",
    "resizeWithoutConstraints",
    "rescale",
    "lockAspectRatio",
    "unlockAspectRatio",
    "getPluginData",
    "setPluginData",
    "getPluginDataKeys",
    "getSharedPluginData",
    "setSharedPluginData",
    "getSharedPluginDataKeys",
    "setExplicitVariableModeForCollection",
    "clearExplicitVariableModeForCollection",
    "setBoundVariable",
    "resetOverrides",
    "insertCharacters",
    "deleteCharacters",
    "getStyledTextSegments",
    "getRangeAllFontNames",
    "getRangeFontSize",
    "setRangeFontSize",
    "getRangeFontName",
    "setRangeFontName",
    "getRangeFontWeight",
    "getRangeFills",
    "setRangeFills",
    "getRangeLetterSpacing",
    "setRangeLetterSpacing",
    "getRangeLineHeight",
    "setRangeLineHeight",
    "getRangeTextDecoration",
    "setRangeTextDecoration",
    "getRangeTextDecorationStyle",
    "setRangeTextDecorationStyle",
    "getRangeTextDecorationOffset",
    "setRangeTextDecorationOffset",
    "getRangeTextDecorationThickness",
    "setRangeTextDecorationThickness",
    "getRangeTextDecorationColor",
    "setRangeTextDecorationColor",
    "getRangeTextDecorationSkipInk",
    "setRangeTextDecorationSkipInk",
    "getRangeOpenTypeFeatures",
    "getRangeTextCase",
    "setRangeTextCase",
    "getRangeHyperlink",
    "setRangeHyperlink",
    "getRangeTextStyleId",
    "setRangeTextStyleId",
    "setRangeTextStyleIdAsync",
    "getRangeFillStyleId",
    "setRangeFillStyleId",
    "setRangeFillStyleIdAsync",
    "getRangeBoundVariable",
    "setRangeBoundVariable",
    "getRangeListOptions",
    "setRangeListOptions",
    "getRangeIndentation",
    "setRangeIndentation",
    "getRangeListSpacing",
    "setRangeListSpacing",
    "getRangeParagraphSpacing",
    "setRangeParagraphSpacing",
    "getRangeParagraphIndent",
    "setRangeParagraphIndent",
    "createInstance",
    "detachInstance",
    "swapComponent",
    "appendChild",
    "insertChild",
    "clone",
    "remove",
    "findAll",
    "findChildren",
    "findAllWithCriteria",
    "toJSON",
    "toString",
];

/// What `CALL_KINDS` and `SET_KINDS` of `e8.ts` check before a member runs.
#[derive(Clone, Copy)]
enum Kind {
    Str,
    Num,
    Node,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Str => "string",
            Kind::Num => "number",
            Kind::Node => "node",
        }
    }
    fn holds(self, value: &V) -> bool {
        matches!(
            (self, value),
            (Kind::Str, V::Str(_)) | (Kind::Num, V::Num(_)) | (Kind::Node, V::Node(_))
        )
    }
}

fn set_kind(prop: &str) -> Option<Kind> {
    Some(match prop {
        "currentPage" => Kind::Node,
        _ => return None,
    })
}

/// `FIELD_SETTERS` of `e8.ts`: the node field whose TS type a setter's value is checked against.
fn field_setter(prop: &str) -> Option<&'static str> {
    Some(match prop {
        "name" => "name",
        "visible" => "visible",
        "locked" => "locked",
        "expanded" => "expanded",
        "blendMode" => "blendMode",
        "clipsContent" => "clipsContent",
        "isMask" => "isMask",
        "maskType" => "maskType",
        "booleanOperation" => "booleanOperation",
        "layoutMode" => "layoutMode",
        "layoutWrap" => "layoutWrap",
        "itemReverseZIndex" => "itemReverseZIndex",
        "strokesIncludedInLayout" => "strokesIncludedInLayout",
        "layoutPositioning" => "layoutPositioning",
        "strokeCap" => "strokeCap",
        "strokeJoin" => "strokeJoin",
        "hangingList" => "hangingList",
        "autoRename" => "autoRename",
        "strokeAlign" => "strokeAlign",
        "primaryAxisAlignItems" => "primaryAxisAlign",
        "counterAxisAlignItems" => "counterAxisAlign",
        "counterAxisAlignContent" => "counterAxisAlignContent",
        "paddingTop" => "paddingTop",
        "paddingRight" => "paddingRight",
        "paddingBottom" => "paddingBottom",
        "paddingLeft" => "paddingLeft",
        _ => return None,
    })
}

fn call_kinds(method: &str) -> &'static [Kind] {
    match method {
        "getNodeById" | "getPluginData" | "getSharedPluginDataKeys" => &[Kind::Str],
        "appendChild" => &[Kind::Node],
        "insertChild" => &[Kind::Num, Kind::Node],
        "setPluginData" | "getSharedPluginData" => &[Kind::Str, Kind::Str],
        "setSharedPluginData" => &[Kind::Str, Kind::Str, Kind::Str],
        _ => &[],
    }
}

/// `new FigmaAPI(graph, options)`'s state.
#[derive(Debug)]
pub struct Api {
    pub current_page: JsString,
    /// `_selection`: what the script last assigned, layers or not.
    pub selection: Vec<V>,
    /// `_nodeCache`: each proxy made, with the layer type it was made for.
    pub cache: IndexMap<JsString, Option<String>>,
    /// `_pageProxies`: proxies given the page members.
    pub page_proxies: HashSet<JsString>,
    /// Plain own properties a script assigned to a proxy without that accessor (`selection` off
    /// the current page, `pointCount` on a rectangle), by proxy and name.
    pub plain: IndexMap<(JsString, String), V>,
    pub viewport: (V, V, V),
    pub mixed: V,
    pub theme: V,
    pub page_switch: u64,
    /// The host callbacks' calls since the last `figmaEvents`.
    pub log: Vec<V>,
    /// The recorder handle the edits arrive through.
    pub recorder: usize,
    /// That recorder's log, read as each edit lands (`recordSceneMutations` runs per event).
    pub edits: sg_script::RecorderLog,
    /// `startPendingLayout`'s impact.
    pub layout: SceneMutationImpact,
    /// `startPendingComponentSync`'s impact.
    pub sync: SceneMutationImpact,
    /// The rest of an API call whose graph edits must reach the impacts as they land.
    pub staged: Option<methods::Staged>,
    /// Layers an edit moved (`x`/`y` outside layout), which the editor's connector routing carries
    /// the free ends of when they are connectors (`carryFreeEnds`, routing.ts).
    pub moved: Vec<(JsString, scene_graph::types::NodePatch)>,
}

/// The slice's editor state: the script's API, once made.
#[derive(Debug, Default)]
pub struct State {
    pub api: Option<Api>,
}

/// `syncComponentsHolding(graph, ids)` (component-sync.ts).
fn sync_components_holding(g: &mut Graph, ids: &[JsString]) -> R<()> {
    crate::e4::sync::sync_components_holding(g, ids)
}

/// When an edit landed, for the recorders' filters: `syncing` (pending-sync.ts) and
/// `pending.flushing` (pending-layout.ts).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    Edit,
    Syncing,
    Flushing,
}

/// A value only a host object can hold (a JS function, a proxy, a bigint, a map, a set), which
/// the JSON script transport cannot construct; the E8 driver cannot make one either, so the
/// original throws on every such input.
pub(crate) fn unported(what: &str) -> String {
    type_error(format!("{what} is not supported by the script transport"))
}

/// An `Error` as `errorText` writes it.
pub(crate) fn error(message: impl std::fmt::Display) -> String {
    format!("Error: {message}")
}

pub(crate) fn type_error(message: impl std::fmt::Display) -> String {
    format!("TypeError: {message}")
}

fn no_check(_: &scene_graph::scene::NodeEvent) -> R<()> {
    Ok(())
}

/// The faces the script's `loadFontAsync` has loaded, for the process face source the text
/// estimate reads as TS's module `fontManager` does (`e10::estimate_measured`).
static E8_FONTS: Mutex<Option<crate::e10::font_state::SharedFontData>> = Mutex::new(None);

/// Registers the E8 driver's process face source once: the faces its `loadFontAsync` loaded.
pub fn share_e8_font_state() {
    crate::e10::set_process_face_source(|family, style| {
        let guard = E8_FONTS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard
            .as_ref()
            .and_then(|snapshot| snapshot.loaded_data(family, style))
    });
}

/// Clears the process face source's loaded faces, so each script starts with none loaded.
pub fn reset_e8_font_state() {
    let mut guard = E8_FONTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *guard = None;
}

/// Publishes the editor font manager's loaded faces to the process face source.
pub(crate) fn sync_e8_font_state(fonts: &crate::e10::font_state::FontManager) {
    let mut guard = E8_FONTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *guard = Some(fonts.shared_snapshot());
}

/// The E8 driver operations (`rust/parity/core-engine/e8.ts`).
pub fn ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    match name {
        "figmaCreate" => Some(create(script, g, op)),
        "figmaGet" | "figmaSet" | "figmaCall" | "figmaEvents" => Some(run(script, g, name, op)),
        _ => None,
    }
}

fn create(script: &mut Script, g: &mut Graph, op: Op<'_>) -> R<String> {
    let made = with_editor(script, |e| {
        if e.e8.api.is_some() {
            return Err(invalid("figma api already exists"));
        }
        let page_id = optional_text(op, "pageId")?;
        let selection = match field(op, "selection") {
            None => None,
            Some(_) => Some(text_list(op, "selection")?),
        };
        let viewport = match field(op, "viewport") {
            None => None,
            Some(json) => {
                let v = value::decode(json, false);
                let center = v.get("center");
                match (v.get("zoom"), center.get("x"), center.get("y")) {
                    (V::Num(z), V::Num(x), V::Num(y)) if matches!(center, V::Obj(_)) => {
                        Some((V::Num(x), V::Num(y), V::Num(z)))
                    }
                    _ => return Err(invalid("\"viewport\" must be {center: {x, y}, zoom}")),
                }
            }
        };
        Ok((page_id, selection, viewport))
    })?;
    let (page_id, selection, viewport) = made;
    let recorder = script.record_node_events(
        &["created", "updated", "deleted", "reparented", "reordered"],
        no_check,
    );
    let edits = script.recorder_log(recorder);
    with_editor(script, |e| {
        let current_page = page_id.unwrap_or_else(|| {
            g.get_pages(false)
                .first()
                .cloned()
                .unwrap_or_else(|| g.root_id().clone())
        });
        e.e8.api = Some(Api {
            current_page,
            selection: Vec::new(),
            cache: IndexMap::new(),
            page_proxies: HashSet::new(),
            plain: IndexMap::new(),
            viewport: viewport.unwrap_or((V::Num(0.0), V::Num(0.0), V::Num(1.0))),
            mixed: V::Mixed,
            theme: value::s("light"),
            page_switch: 0,
            log: Vec::new(),
            recorder,
            edits,
            layout: SceneMutationImpact::new(),
            sync: SceneMutationImpact::new(),
            staged: None,
            moved: Vec::new(),
        });
        let selection = selection.unwrap_or_default();
        let selection: Vec<JsString> = selection.iter().map(|id| id.as_str().into()).collect();
        e.seed_figma_selection(g, &selection)?;
        Ok(sg_script::encode::UNDEFINED.to_owned())
    })
}

fn run(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> R<String> {
    let recorder = match with_editor(script, |e| Ok(e.e8.api.as_ref().map(|a| a.recorder))) {
        Ok(Some(recorder)) => recorder,
        _ => return Err(invalid("no figma api")),
    };
    let recorded = script.take_recorded(recorder);
    let mut result = with_editor(script, |e| {
        e.note_figma_edits(&recorded, Phase::Edit);
        e.carry_moved_connectors(g)?;
        e.figma_op(g, name, op)
    })?;
    // TS records each edit as it lands; a staged call hands back here between edits so the
    // recorder's events reach the impacts before the next fresh read.
    while let Some(staged) = with_editor(script, |e| Ok(e.api()?.staged.take()))? {
        let recorded = script.take_recorded(recorder);
        result = with_editor(script, |e| {
            e.note_figma_edits(&recorded, Phase::Edit);
            e.continue_staged(g, staged)
        })?;
    }
    let recorded = script.take_recorded(recorder);
    with_editor(script, |e| {
        e.note_figma_edits(&recorded, Phase::Edit);
        e.carry_moved_connectors(g)
    })?;
    Ok(value::encode(&result))
}

impl Editor {
    /// The `selection` a new `FigmaAPI` is made with: the layers of `ids` that exist.
    pub fn seed_figma_selection(&mut self, g: &mut Graph, ids: &[JsString]) -> R<()> {
        let mut seeded = Vec::new();
        for id in ids {
            self.flush_pending_layout(g)?;
            if g.node(id).is_some() {
                self.wrap_node(g, id)?;
                seeded.push(V::Node(id.clone()));
            }
        }
        self.api()?.selection = seeded;
        Ok(())
    }

    /// The page the API is on (`figma.currentPageId`).
    pub fn figma_current_page(&self) -> Option<JsString> {
        self.e8.api.as_ref().map(|api| api.current_page.clone())
    }

    /// The layers the API holds as selected.
    pub fn figma_selection(&mut self) -> R<Vec<JsString>> {
        let selection = &self.api()?.selection;
        Ok(selection
            .iter()
            .filter_map(|item| match item {
                V::Node(id) => Some(id.clone()),
                _ => None,
            })
            .collect())
    }

    /// The API, which `run` checked is there.
    pub(crate) fn api(&mut self) -> R<&mut Api> {
        self.e8.api.as_mut().ok_or_else(|| invalid("no figma api"))
    }

    /// The recorders of `startPendingLayout` and `startPendingComponentSync`, which TS runs as
    /// each edit lands: layout's own writes are results, and so are imported state and syncs.
    fn note_figma_edits(&mut self, recorded: &[sg_script::RecordedEvent], phase: Phase) {
        let Some(api) = self.e8.api.as_mut() else {
            return;
        };
        for event in recorded {
            if let scene_graph::scene::NodeEvent::Updated(id, patch) = &event.event
                && !event.flags.layout
                && !event.flags.imported_state
            {
                let changes = value::from_patch(patch);
                let moved = ["x", "y"].iter().any(|k| {
                    !matches!(changes.get(k), V::Undef)
                        && !matches!(changes.get(k), V::Num(n) if !n.is_finite())
                });
                let rerouted = [
                    "connectorStart",
                    "connectorEnd",
                    "connectorLineType",
                    "connectorStartCap",
                    "connectorEndCap",
                    "connectorControlPoints",
                    "connectorCurveHandles",
                    "connectorLabelPosition",
                ]
                .iter()
                .any(|k| !matches!(changes.get(k), V::Undef));
                if moved && !rerouted {
                    api.moved.push((id.clone(), patch.clone()));
                }
            }
            if !event.flags.layout {
                if phase != Phase::Flushing {
                    api.layout.record(&event.event);
                }
                if !event.flags.imported_state && phase != Phase::Syncing {
                    api.sync.record(&event.event);
                }
            }
        }
    }

    /// TS's editor carries a moved connector's free ends with its line (`carryFreeEnds`,
    /// routing.ts:131) as the edit lands; here they are carried (E5's `carry_moved_connector`)
    /// once the edits that moved it are noted.
    fn carry_moved_connectors(&mut self, g: &mut Graph) -> R<()> {
        let moved = std::mem::take(&mut self.api()?.moved);
        for (id, changes) in moved {
            self.carry_moved_connector(g, &id, &changes)?;
        }
        Ok(())
    }

    /// Notes the edits delivered since the last look, made during `phase`.
    pub(crate) fn drain_figma_edits(&mut self, phase: Phase) -> R<()> {
        let recorded = self.api()?.edits.take();
        self.note_figma_edits(&recorded, phase);
        Ok(())
    }

    fn figma_op(&mut self, g: &mut Graph, name: &str, op: Op<'_>) -> R<V> {
        if name == "figmaEvents" {
            let api = self.api()?;
            return Ok(V::Arr(std::mem::take(&mut api.log)));
        }
        let node = optional_text(op, "node")?;
        // The tool layer (slice E10) reaches members the E8 driver does not list: `any` lifts
        // the driver's member lists for its calls.
        let any = field(op, "any").is_some();
        // `targetOf` makes the proxy before the member is read.
        if let Some(id) = &node {
            self.wrap_node(g, id)?;
        }
        match name {
            "figmaGet" | "figmaSet" => {
                let prop = text(op, "prop")?;
                let prop_name = String::from_utf16_lossy(&prop.0);
                let known = if any {
                    true
                } else if node.is_some() {
                    NODE_PROPS.contains(&prop_name.as_str())
                } else {
                    API_PROPS.contains(&prop_name.as_str())
                };
                if !known {
                    return Err(invalid(format!("unknown property \"{prop_name}\"")));
                }
                if name == "figmaGet" {
                    return match node {
                        None => self.api_get(g, &prop_name),
                        Some(id) => self.node_get(g, &id, &prop_name),
                    };
                }
                let value = field(op, "value").map_or(V::Undef, |json| value::decode(json, true));
                self.wrap_revived(g, &value)?;
                if let Some(kind) = set_kind(&prop_name)
                    && !kind.holds(&value)
                {
                    return Err(invalid(format!("\"value\" must be a {}", kind.name())));
                }
                if let Some(field) = field_setter(&prop_name) {
                    value::to_patch(&value::obj(vec![(field, value.clone())]))?;
                }
                if let Some(stored) = self.stored_fields(&prop_name, &value)? {
                    value::to_patch(&stored)?;
                }
                match node {
                    None => self.api_set(g, &prop_name, value)?,
                    Some(id) => self.node_set(g, &id, &prop_name, value)?,
                }
                Ok(V::Undef)
            }
            _ => {
                let method = text(op, "method")?;
                let method_name = String::from_utf16_lossy(&method.0);
                let known = if any {
                    true
                } else if node.is_some() {
                    NODE_METHODS.contains(&method_name.as_str())
                } else {
                    API_METHODS.contains(&method_name.as_str())
                };
                if !known {
                    return Err(invalid(format!("unknown method \"{method_name}\"")));
                }
                let args = match field(op, "args") {
                    None => Vec::new(),
                    Some(json) => match value::decode(json, true) {
                        V::Arr(items) => items,
                        _ => return Err(invalid("\"args\" must be a list")),
                    },
                };
                for arg in &args {
                    self.wrap_revived(g, arg)?;
                }
                for (index, kind) in call_kinds(&method_name).iter().enumerate() {
                    if !kind.holds(args.get(index).unwrap_or(&V::Undef)) {
                        return Err(invalid(format!(
                            "argument {index} of {method_name} must be a {}",
                            kind.name()
                        )));
                    }
                }
                match node {
                    None => self.api_call(g, &method_name, &args),
                    Some(id) => self.node_call(g, &id, &method_name, &args),
                }
            }
        }
    }

    /// `storedFields(prop, value)` of `e8.ts`: what a mapping setter stores, checked like
    /// `FIELD_SETTERS`; `None` where the mapping would throw, or for other setters.
    fn stored_fields(&mut self, prop: &str, value: &V) -> R<Option<V>> {
        let plain = &self.api()?.plain;
        // `item[key]`, or `None` where reading it throws (a member of null or undefined).
        let member = |item: &V, key: &str| -> Option<V> {
            match item {
                V::Undef | V::Null => None,
                V::Node(id) => Some(
                    plain
                        .get(&(id.clone(), key.to_owned()))
                        .cloned()
                        .unwrap_or(V::Undef),
                ),
                other => Some(other.get(key)),
            }
        };
        let nullish = |v: &V| matches!(v, V::Undef | V::Null);
        let or = |v: V, fallback: V| if nullish(&v) { fallback } else { v };
        let defined = |fields: Vec<(&str, V)>| {
            value::obj(
                fields
                    .into_iter()
                    .filter(|(_, v)| !matches!(v, V::Undef))
                    .collect(),
            )
        };
        Ok(match prop {
            "constraints" => (|| {
                Some(defined(vec![
                    ("horizontalConstraint", member(value, "horizontal")?),
                    ("verticalConstraint", member(value, "vertical")?),
                ]))
            })(),
            "layoutAlign" => {
                let mapped = if value.same(&value::s("INHERIT")) {
                    value::s("AUTO")
                } else {
                    value.clone()
                };
                Some(defined(vec![("layoutAlignSelf", mapped)]))
            }
            "annotations" => match value {
                V::Arr(items) => (|| {
                    let mut out = Vec::new();
                    for annotation in items {
                        let label = member(annotation, "label")?;
                        let markdown = or(
                            member(annotation, "labelMarkdown")?,
                            or(label.clone(), value::s("")),
                        );
                        let properties =
                            match or(member(annotation, "properties")?, V::Arr(Vec::new())) {
                                V::Arr(list) => list
                                    .iter()
                                    .map(|property| member(property, "type"))
                                    .collect::<Option<Vec<V>>>()?,
                                _ => return None,
                            };
                        out.push(value::obj(vec![
                            ("label", or(label, value::s(""))),
                            ("labelMarkdown", markdown),
                            ("properties", V::Arr(properties)),
                            ("categoryId", or(member(annotation, "categoryId")?, V::Null)),
                        ]));
                    }
                    Some(value::obj(vec![("annotations", V::Arr(out))]))
                })(),
                _ => None,
            },
            _ => None,
        })
    }

    /// `revive` makes each `{"$node": id}` the API's proxy, in document order.
    fn wrap_revived(&mut self, g: &mut Graph, value: &V) -> R<()> {
        match value {
            V::Node(id) => {
                self.wrap_node(g, id)?;
            }
            V::Arr(items) => {
                for item in items {
                    self.wrap_revived(g, item)?;
                }
            }
            V::Obj(fields) => {
                for (_, item) in fields {
                    self.wrap_revived(g, item)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// `figma.wrapNode(id)`: the cached proxy, or a new one, made from the read-freshening graph.
    pub(crate) fn wrap_node(&mut self, g: &mut Graph, id: &JsString) -> R<V> {
        if !self.api()?.cache.contains_key(id) {
            self.flush_pending_layout(g)?;
            let kind = g.node(id).map(|n| crate::kind(n).to_owned());
            self.api()?.cache.insert(id.clone(), kind);
        }
        Ok(V::Node(id.clone()))
    }

    /// `flushPendingComponentSync(graph, layerId)`: syncs instances first when the layer is in one
    /// (or always, without a layer).
    pub(crate) fn flush_pending_sync(&mut self, g: &mut Graph, layer: Option<&JsString>) -> R<()> {
        self.flush_pending_sync_mode(g, layer, false)
    }

    /// The editor microtask's `flushComponentSync`: syncs the edited components' instances and
    /// lays out the pages that changed (`syncEditedComponents`), as the scheduler does between
    /// awaited operations.
    fn flush_pending_sync_edited(&mut self, g: &mut Graph) -> R<()> {
        self.flush_pending_sync_mode(g, None, true)
    }

    fn flush_pending_sync_mode(
        &mut self,
        g: &mut Graph,
        layer: Option<&JsString>,
        edited: bool,
    ) -> R<()> {
        self.drain_figma_edits(Phase::Edit)?;
        if let Some(id) = layer {
            let in_instance = g
                .closest(id, &mut |_, n| Ok(crate::kind(n) == "INSTANCE"))?
                .is_some();
            if !in_instance {
                return Ok(());
            }
        }
        let api = self.api()?;
        if api.sync.changed_node_ids.is_empty() {
            return Ok(());
        }
        let changed: Vec<JsString> = api.sync.changed_node_ids.iter().cloned().collect();
        let left: Vec<JsString> = api.sync.previous_parent_ids.iter().cloned().collect();
        api.sync = SceneMutationImpact::new();
        let ids: Vec<JsString> = changed.iter().chain(&left).cloned().collect();
        let synced = if edited {
            crate::e4::sync::sync_edited_components(g, &mut self.layout, &ids).map(|_| ())
        } else {
            sync_components_holding(g, &ids)
        };
        // The sync's own writes are results: the sync recorder skips them, layout's takes them.
        self.drain_figma_edits(Phase::Syncing)?;
        if let Err(error) = synced {
            // The edits are still unsynced, so the next read tries again.
            let api = self.api()?;
            api.sync.changed_node_ids.extend(changed);
            api.sync.previous_parent_ids.extend(left);
            return Err(error);
        }
        Ok(())
    }

    /// `flushPendingLayout(graph)`.
    pub(crate) fn flush_pending_layout(&mut self, g: &mut Graph) -> R<()> {
        self.flush_pending_sync(g, None)?;
        self.drain_figma_edits(Phase::Edit)?;
        // The host and CLI tool paths record the same pending layout in the shared edit scope.
        crate::edit_scope::fresh_read(self, g)?;
        let api = self.api()?;
        if api.layout.changed_node_ids.is_empty() {
            return Ok(());
        }
        let impact = std::mem::take(&mut api.layout);
        let laid = self.run_layout_for_impact(g, &impact);
        self.drain_figma_edits(Phase::Flushing)?;
        if laid.is_err() {
            // The edits are still unlaid out, so the next read tries again (`mergeImpact`).
            let pending = &mut self.api()?.layout;
            pending.changed_node_ids.extend(impact.changed_node_ids);
            pending
                .previous_parent_ids
                .extend(impact.previous_parent_ids);
            pending.current_parent_ids.extend(impact.current_parent_ids);
            pending.created_node_ids.extend(impact.created_node_ids);
            pending.deleted_node_ids.extend(impact.deleted_node_ids);
        }
        laid?;
        Ok(())
    }

    /// `runLayoutForImpact(impact)` (layout/mutations.ts).
    pub(crate) fn run_layout_for_impact(
        &mut self,
        g: &mut Graph,
        impact: &SceneMutationImpact,
    ) -> R<()> {
        let mut candidates: indexmap::IndexSet<JsString> = indexmap::IndexSet::new();
        let layout_mode = |g: &Graph, id: &JsString| -> Option<String> {
            g.node(id)
                .map(|n| value::node_field(n, "layoutMode"))
                .map(|v| v.as_str().map(|s| s.spelled()).unwrap_or_default())
        };
        for id in &impact.changed_node_ids {
            let Some(node) = g.node(id) else { continue };
            let page_like = crate::kind(node) == "CANVAS" || id == g.root_id();
            if page_like && layout_mode(g, id).as_deref() == Some("NONE") {
                continue;
            }
            candidates.insert(id.clone());
        }
        for id in impact
            .previous_parent_ids
            .iter()
            .chain(&impact.current_parent_ids)
        {
            if let Some(mode) = layout_mode(g, id)
                && mode != "NONE"
            {
                candidates.insert(id.clone());
            }
        }
        let scope: Vec<JsString> = candidates
            .iter()
            .filter(|id| {
                let mut parent = g.node(id).and_then(crate::truthy_parent).cloned();
                while let Some(p) = parent {
                    if candidates.contains(&p) {
                        return false;
                    }
                    parent = g.node(&p).and_then(crate::truthy_parent).cloned();
                }
                true
            })
            .cloned()
            .collect();
        for id in &scope {
            self.run_layout_for_node(g, id)?;
        }
        self.route_connectors_for_impact(g, impact)
    }

    /// `routeConnectors(impact)` (layout/mutations.ts): the connectors the edit moved, and new
    /// ones that join layers already there; one created with the layers it joins keeps its route.
    fn route_connectors_for_impact(
        &mut self,
        g: &mut Graph,
        impact: &SceneMutationImpact,
    ) -> R<()> {
        // `routeConnectors(impact)`: the connectors the edit moved, and new ones that join layers
        // already there; one created with the layers it joins keeps its route.
        let changed: Vec<JsString> = impact.changed_node_ids.iter().cloned().collect();
        let mut connectors = g.connectors_affected_by(&changed);
        let created = &impact.created_node_ids;
        for id in created {
            let Some(node) = g.node(id) else { continue };
            if crate::kind(node) != "CONNECTOR" {
                continue;
            }
            let joins_existing = [&node.connector_start, &node.connector_end]
                .into_iter()
                .filter_map(|end| end.value().and_then(Option::as_ref))
                .filter_map(|end| end.node_id.as_ref())
                .any(|joined| {
                    !joined.0.is_empty() && !created.contains(joined) && g.node(joined).is_some()
                });
            if joins_existing {
                connectors.push(id.clone());
            }
        }
        let mut unique: Vec<JsString> = Vec::new();
        for id in connectors {
            if !unique.contains(&id) {
                unique.push(id);
            }
        }
        g.with_layout_mutations(|g| {
            for id in &unique {
                g.layout_connector(id, false, false)?;
            }
            Ok(())
        })?;
        Ok(())
    }

    /// The microtask after a tool call: the instance sync it scheduled and the connector routes its
    /// edits moved, without laying out what the next read lays out (`flushPendingComponentSync`,
    /// `createConnectorRouting`'s flush). The layout impact stays pending, as in TS.
    pub(crate) fn flush_routing(&mut self, g: &mut Graph) -> R<()> {
        self.flush_pending_sync_edited(g)?;
        self.drain_figma_edits(Phase::Edit)?;
        let impact = std::mem::take(&mut self.api()?.layout);
        let routed = self.route_connectors_for_impact(g, &impact);
        let pending = &mut self.api()?.layout;
        pending.changed_node_ids.extend(impact.changed_node_ids);
        pending
            .previous_parent_ids
            .extend(impact.previous_parent_ids);
        pending.current_parent_ids.extend(impact.current_parent_ids);
        pending.created_node_ids.extend(impact.created_node_ids);
        pending.deleted_node_ids.extend(impact.deleted_node_ids);
        routed
    }
}
