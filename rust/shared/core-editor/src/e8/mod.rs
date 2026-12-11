//! Slice E8 of the Core engine: Figma's plugin API (`packages/core/src/figma-api/`) over the
//! script's graph, as the driver `rust/parity/core-engine/e8.ts` drives it: `figmaCreate`,
//! `figmaGet`, `figmaSet`, `figmaCall` and `figmaEvents`.
//!
//! The API's state (current page, selection, the proxy cache, the viewport, the host log and the
//! edits recorded for pending layout and instance sync) lives on the [`Editor`] as `e8`. Members
//! the driver lists but this slice has not ported fail with `Unported: figma <member> (slice E8)`.

mod api;
mod layout;
mod methods;
mod node;
mod paints;
pub mod value;
mod visual;

use std::collections::HashSet;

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
    /// `startPendingLayout`'s impact.
    pub layout: SceneMutationImpact,
    /// `startPendingComponentSync`'s impact.
    pub sync: SceneMutationImpact,
    /// The rest of an API call whose graph edits must reach the impacts as they land.
    pub staged: Option<methods::Staged>,
}

/// The slice's editor state: the script's API, once made.
#[derive(Debug, Default)]
pub struct State {
    pub api: Option<Api>,
}

pub(crate) fn unported(what: &str) -> String {
    format!("Unported: figma {what} (slice E8)")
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
            layout: SceneMutationImpact::new(),
            sync: SceneMutationImpact::new(),
            staged: None,
        });
        let mut seeded = Vec::new();
        for id in selection.unwrap_or_default() {
            let id = JsString::from(id.as_str());
            e.flush_pending_layout(g)?;
            if g.node(&id).is_some() {
                e.wrap_node(g, &id)?;
                seeded.push(id);
            }
        }
        if let Some(api) = e.e8.api.as_mut() {
            api.selection = seeded.into_iter().map(V::Node).collect();
        }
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
        e.note_figma_edits(&recorded);
        e.figma_op(g, name, op)
    })?;
    // TS records each edit as it lands; a staged call hands back here between edits so the
    // recorder's events reach the impacts before the next fresh read.
    while let Some(staged) = with_editor(script, |e| Ok(e.api()?.staged.take()))? {
        let recorded = script.take_recorded(recorder);
        result = with_editor(script, |e| {
            e.note_figma_edits(&recorded);
            e.continue_staged(g, staged)
        })?;
    }
    Ok(value::encode(&result))
}

impl Editor {
    /// The API, which `run` checked is there.
    pub(crate) fn api(&mut self) -> R<&mut Api> {
        self.e8.api.as_mut().ok_or_else(|| invalid("no figma api"))
    }

    /// The recorders of `startPendingLayout` and `startPendingComponentSync`, which TS runs as
    /// each edit lands: layout's own writes are results, and so are imported state and syncs.
    fn note_figma_edits(&mut self, recorded: &[sg_script::RecordedEvent]) {
        let Some(api) = self.e8.api.as_mut() else {
            return;
        };
        for event in recorded {
            if !event.flags.layout {
                api.layout.record(&event.event);
                if !event.flags.imported_state {
                    api.sync.record(&event.event);
                }
            }
        }
    }

    fn figma_op(&mut self, g: &mut Graph, name: &str, op: Op<'_>) -> R<V> {
        if name == "figmaEvents" {
            let api = self.api()?;
            return Ok(V::Arr(std::mem::take(&mut api.log)));
        }
        let node = optional_text(op, "node")?;
        // `targetOf` makes the proxy before the member is read.
        if let Some(id) = &node {
            self.wrap_node(g, id)?;
        }
        match name {
            "figmaGet" | "figmaSet" => {
                let prop = text(op, "prop")?;
                let prop_name = String::from_utf16_lossy(&prop.0);
                let known = if node.is_some() {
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
                match node {
                    None => self.api_set(g, &prop_name, value)?,
                    Some(id) => self.node_set(g, &id, &prop_name, value)?,
                }
                Ok(V::Undef)
            }
            _ => {
                let method = text(op, "method")?;
                let method_name = String::from_utf16_lossy(&method.0);
                let known = if node.is_some() {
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
        let ids: Vec<JsString> = api
            .sync
            .changed_node_ids
            .iter()
            .chain(&api.sync.previous_parent_ids)
            .cloned()
            .collect();
        // `syncComponentsHolding`: a component without instances has nothing to bring in line.
        for id in &ids {
            if let Some(component) = g.closest(id, &mut |_, n| Ok(crate::kind(n) == "COMPONENT"))?
                && !g.get_instances(&component).is_empty()
            {
                return Err(unported("instance sync of edited components"));
            }
        }
        self.api()?.sync = SceneMutationImpact::new();
        Ok(())
    }

    /// `flushPendingLayout(graph)`.
    pub(crate) fn flush_pending_layout(&mut self, g: &mut Graph) -> R<()> {
        self.flush_pending_sync(g, None)?;
        let api = self.api()?;
        if api.layout.changed_node_ids.is_empty() {
            return Ok(());
        }
        let impact = std::mem::take(&mut api.layout);
        self.run_layout_for_impact(g, &impact)
    }

    /// `runLayoutForImpact(impact)` (layout/mutations.ts).
    fn run_layout_for_impact(&mut self, g: &mut Graph, impact: &SceneMutationImpact) -> R<()> {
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
        let changed: Vec<JsString> = impact.changed_node_ids.iter().cloned().collect();
        if !g.connectors_affected_by(&changed).is_empty() {
            return Err(unported("connector routing (slice E5)"));
        }
        for id in &impact.created_node_ids {
            if g.node(id).is_some_and(|n| crate::kind(n) == "CONNECTOR") {
                return Err(unported("connector routing (slice E5)"));
            }
        }
        Ok(())
    }
}
