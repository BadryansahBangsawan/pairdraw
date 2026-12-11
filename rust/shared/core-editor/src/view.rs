//! The editor state slice E1b adds (`editor/types.ts`, `editor/state/*`), with the actions that
//! only change it: render requests (`render-requests.ts`), tools and profiles
//! (`tool-registry.ts`, `views/profile.ts`), read-only (`read-only/*`), document settings
//! (`document-settings.ts`, `color-space.ts`'s assign mode) and the overlays
//! (`selection/overlays.ts`). The graph's `documentKind` and `documentColorSpace` live here until
//! the Rust graph holds them.

use js_value::{JsObject, JsValue};
use scene_graph::scene::{Flags, Graph};
use scene_graph::types::JsString;
use sg_script::encode::{enc_js, enc_num, enc_str, enc_units};

use crate::{Editor, R};

/// The tools (`Tool`).
pub const TOOLS: [&str; 20] = [
    "SELECT",
    "FRAME",
    "SECTION",
    "SLICE",
    "RECTANGLE",
    "ELLIPSE",
    "LINE",
    "POLYGON",
    "STAR",
    "TEXT",
    "STICKY",
    "SHAPE_WITH_TEXT",
    "CONNECTOR",
    "PEN",
    "PENCIL",
    "HAND",
    "COMMENT",
    "ZOOM",
    "SCALE",
    "EYEDROPPER",
];

/// `BOARD_TOOLS` (tool-registry.ts:69), in its order.
const BOARD_TOOLS: [&str; 9] = [
    "SELECT",
    "HAND",
    "STICKY",
    "SHAPE_WITH_TEXT",
    "CONNECTOR",
    "SECTION",
    "TEXT",
    "COMMENT",
    "ZOOM",
];

/// `READ_ONLY_TOOLS` (profile.ts:12).
const READ_ONLY_TOOLS: [&str; 3] = ["SELECT", "HAND", "ZOOM"];

/// `encode(TOOL_SHORTCUTS)` (tool-registry.ts:37).
const TOOL_SHORTCUTS: &str = r#"{"KeyV":"SELECT","KeyF":"FRAME","KeyA":"FRAME","Shift+KeyS":"SECTION","KeyR":"RECTANGLE","KeyS":"SLICE","KeyO":"ELLIPSE","KeyL":"LINE","KeyT":"TEXT","KeyP":"PEN","Shift+KeyP":"PENCIL","KeyH":"HAND","KeyC":"COMMENT","KeyK":"SCALE","KeyZ":"ZOOM","KeyI":"EYEDROPPER"}"#;

/// `encode(BOARD_TOOL_SHORTCUTS)` (tool-registry.ts:82).
const BOARD_TOOL_SHORTCUTS: &str = r#"{"KeyV":"SELECT","KeyH":"HAND","KeyS":"STICKY","Shift+KeyS":"SECTION","KeyR":"SHAPE_WITH_TEXT","KeyX":"CONNECTOR","KeyT":"TEXT","KeyC":"COMMENT","KeyZ":"ZOOM"}"#;

/// `BOARD_GRID` (constants.ts:40).
const BOARD_GRID: f64 = 16.0;

/// The canvas size a headless editor reports (`getViewportSize` outside a browser).
pub(crate) const VIEWPORT: (f64, f64) = (800.0, 600.0);

/// The editor actions a read-only document still offers (`READ_ONLY_ACTIONS`, read-only/actions.ts).
const READ_ONLY_ACTIONS: &[&str] = &[
    "isSyncingComponents",
    "acceptingParent",
    "acceptsChildren",
    "canArrangeNodes",
    "canAutoArrangeNodes",
    "canCombineComponentsAsVariants",
    "canConvertToFrame",
    "canPushInstanceOverrides",
    "canCreateVariations",
    "canDistributeNodes",
    "canEditImage",
    "collectVariantOptions",
    "designMemory",
    "componentInstanceCount",
    "figCompression",
    "findVariantByValues",
    "flushComponentSync",
    "getChildren",
    "getCollection",
    "getCollectionCount",
    "getCollections",
    "getComponentPropertyAuthoring",
    "getComponentPropertyBindings",
    "getComponentSetPropertyDefs",
    "getComponentSetVariantConflicts",
    "getDefaultVariantForComponentSet",
    "getExposableInstances",
    "getImage",
    "getInstanceComponentPropertyDefinitions",
    "getInstanceComponentPropertyValue",
    "instanceHasOverrides",
    "layerHasOverrides",
    "getLayerTree",
    "getNode",
    "getPages",
    "getSelectedNode",
    "getSelectedNodes",
    "getShownStatus",
    "getTextHyperlink",
    "getTextSelectionStyle",
    "isTextStyleMixed",
    "getVariable",
    "getVariableCount",
    "getVariablesByType",
    "getVariablesForCollection",
    "getVariationSet",
    "isVariationOriginalChanged",
    "getVariantOptionAvailability",
    "getVariantOptions",
    "hitTestAtPoint",
    "hyperlinkAtPoint",
    "isInteractiveEditing",
    "isTopLevel",
    "pageSwitchCount",
    "previewRenameSelected",
    "scaleSelectionBounds",
    "recordEdit",
    "recordEditAsync",
    "resolveColorVariable",
    "resolveNumberVariable",
    "replaceableInstanceLayers",
    "screenToCanvas",
    "selectionSpacing",
    "snapshotPage",
    "statusWorkflow",
    "validateComponentSet",
    "clearSelection",
    "enterContainer",
    "enterContainerOf",
    "exitContainer",
    "exitContainers",
    "select",
    "selectAll",
    "selectAtPoint",
    "selectChildren",
    "selectInverse",
    "selectNextSibling",
    "selectParent",
    "selectPreviousSibling",
    "setCodeFocusNode",
    "setHoveredNode",
    "setMarquee",
    "setMeasurementMode",
    "setLayoutSpacingPreview",
    "setTool",
    "validateEnteredContainer",
    "endImageEdit",
    "setAutoLayoutHover",
    "setDesignIssueHighlight",
    "setDropTarget",
    "setGuidePreview",
    "setGuideRedline",
    "setHoveredGuide",
    "setLayoutInsertIndicator",
    "setRenamingLabel",
    "setRotationPreview",
    "setSelectedGuide",
    "setShapeHandleHover",
    "setSnapGuides",
    "setTransforming",
    "applyZoom",
    "centerOn",
    "clearPageViewports",
    "commitPageSwitch",
    "focusComponent",
    "followHyperlink",
    "goToMainComponent",
    "pan",
    "preparePage",
    "preparePageNodes",
    "loadPageNodes",
    "pageHoldingNode",
    "revealNodes",
    "setZoomAroundPoint",
    "switchPage",
    "switchToNextPage",
    "switchToPreviousPage",
    "zoomTo100",
    "zoomToArea",
    "zoomToBounds",
    "zoomToFit",
    "zoomToLevel",
    "zoomToNextFrame",
    "zoomToPreviousFrame",
    "zoomToSelection",
    "leaveCanvasView",
    "resetPlay",
    "startPlay",
    "stopPlay",
    "togglePlay",
    "fitPresentation",
    "getPresentation",
    "getSlides",
    "presentNextSlide",
    "presentPreviousSlide",
    "presentSlide",
    "scrollPresentation",
    "setPresentationScale",
    "startPresentation",
    "stopPresentation",
    "togglePresentation",
    "canStartShaderMode",
    "getShaderMode",
    "startShaderMode",
    "stopShaderMode",
    "toggleShaderMode",
    "copySelectionAsHTML",
    "copySelectionAsJSX",
    "copySelectionAsSVG",
    "copySelectionAsText",
    "prepareCopy",
    "cancelNodePreviews",
    "flushNudge",
    "penCancel",
    "pencilCancel",
    "beginInteractiveEdit",
    "dispose",
    "drawPageShaderFrames",
    "hasShaderRasterizer",
    "loadFontsForNodes",
    "onEditorEvent",
    "refreshDocumentSettings",
    "refreshVariables",
    "releaseGraphResources",
    "removeCanvasRenderer",
    "replaceGraph",
    "requestRefresh",
    "requestRender",
    "requestRepaint",
    "runLayoutForNode",
    "setCanvasKit",
    "setNavigationPhase",
    "setReadOnly",
    "setShaderRasterizer",
    "settleShaderFrames",
    "subscribeToGraph",
    "textSelectionChanged",
];

/// A canvas pan and zoom (`ViewportPlace`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub pan_x: f64,
    pub pan_y: f64,
    pub zoom: f64,
}

impl Place {
    pub(crate) fn encode(&self) -> String {
        format!(
            r#"{{"panX":{},"panY":{},"zoom":{}}}"#,
            enc_num(self.pan_x),
            enc_num(self.pan_y),
            enc_num(self.zoom)
        )
    }
}

/// What a canvas shows (`CanvasView`).
#[derive(Clone, Debug, PartialEq)]
pub enum CanvasView {
    Edit,
    Play {
        revision: f64,
        return_to: Place,
    },
    Present {
        revision: f64,
        slide_id: JsString,
        /// `"fit"` or `"actual"`.
        scale: &'static str,
        return_to: Place,
    },
    Shader {
        node_id: JsString,
        image: JsString,
    },
}

impl CanvasView {
    pub(crate) fn id(&self) -> &'static str {
        match self {
            CanvasView::Edit => "edit",
            CanvasView::Play { .. } => "play",
            CanvasView::Present { .. } => "present",
            CanvasView::Shader { .. } => "shader",
        }
    }

    fn encode(&self) -> String {
        match self {
            CanvasView::Edit => r#"{"id":"edit"}"#.to_owned(),
            CanvasView::Play {
                revision,
                return_to,
            } => format!(
                r#"{{"id":"play","revision":{},"returnTo":{}}}"#,
                enc_num(*revision),
                return_to.encode()
            ),
            CanvasView::Present {
                revision,
                slide_id,
                scale,
                return_to,
            } => format!(
                r#"{{"id":"present","revision":{},"slideId":{},"scale":{},"returnTo":{}}}"#,
                enc_num(*revision),
                enc_js(slide_id),
                enc_str(scale),
                return_to.encode()
            ),
            CanvasView::Shader { node_id, image } => format!(
                r#"{{"id":"shader","nodeId":{},"image":{}}}"#,
                enc_js(node_id),
                enc_js(image)
            ),
        }
    }
}

/// `NavigationState`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Navigation {
    pub phase: &'static str,
    pub generation: f64,
    pub last_input_at: f64,
}

impl Navigation {
    fn encode(&self) -> String {
        format!(
            r#"{{"phase":{},"generation":{},"lastInputAt":{}}}"#,
            enc_str(self.phase),
            enc_num(self.generation),
            enc_num(self.last_input_at)
        )
    }
}

/// `layoutInsertIndicator`.
#[derive(Clone, Debug, PartialEq)]
pub struct InsertIndicator {
    pub parent_id: JsString,
    pub index: f64,
    pub x: f64,
    pub y: f64,
    pub length: f64,
    pub direction: &'static str,
}

/// `autoLayoutHover`; the optional members are absent when `None`.
#[derive(Clone, Debug, PartialEq)]
pub struct AutoLayoutHover {
    pub node_id: JsString,
    pub kind: &'static str,
    pub axis: Option<&'static str>,
    pub index: Option<f64>,
    pub side: Option<&'static str>,
}

/// `hostRestrictions`: `comments` is absent until `setReadOnly` writes it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Host {
    pub read_only: bool,
    pub comments: Option<bool>,
}

/// The editor state this slice adds to [`crate::EditorState`].
#[derive(Clone, Debug)]
pub struct View {
    pub active_tool: &'static str,
    /// `state.documentKind`, taken from the graph's `documentKind` when the editor is made.
    pub document_kind: &'static str,
    /// The graph's `enabledLibraries`: `{libraryId, revisionId, enabled}` by library id.
    pub host: Host,
    pub canvas_view: CanvasView,
    pub render_version: f64,
    pub scene_version: f64,
    pub canvas_version: f64,
    pub text_selection_version: f64,
    pub navigation: Navigation,
    pub measurement_mode: &'static str,
    pub hovered_node_id: Option<JsString>,
    pub code_focus_node_id: Option<JsString>,
    pub renaming_label_id: Option<JsString>,
    pub drop_target_id: Option<JsString>,
    pub layout_spacing_node_id: Option<JsString>,
    pub transforming: bool,
    pub marquee: Option<[f64; 4]>,
    pub layout_insert_indicator: Option<InsertIndicator>,
    pub auto_layout_hover: Option<AutoLayoutHover>,
    pub place: Place,
    /// `batchRenderPending` (graph-events.ts:90): set by a graph event inside layout or an
    /// imported-state scope; its render waits for a microtask the script never reaches.
    pub batch_render_pending: bool,
    /// The flags of the graph when the current script operation began.
    pub op_flags: Flags,
    /// Editor events for `editorEventLog`, encoded.
    pub log: Vec<String>,
}

impl View {
    /// The view of a new editor: `state.documentKind = graph.documentKind` (create.ts:149).
    pub fn for_graph(g: &Graph) -> Self {
        View {
            document_kind: if g.document_kind == *"board" {
                "board"
            } else {
                "design"
            },
            ..View::default()
        }
    }
}

impl Default for View {
    fn default() -> Self {
        View {
            active_tool: "SELECT",
            document_kind: "design",
            host: Host::default(),
            canvas_view: CanvasView::Edit,
            render_version: 0.0,
            scene_version: 0.0,
            canvas_version: 0.0,
            text_selection_version: 0.0,
            navigation: Navigation {
                phase: "idle",
                generation: 0.0,
                last_input_at: 0.0,
            },
            measurement_mode: "off",
            hovered_node_id: None,
            code_focus_node_id: None,
            renaming_label_id: None,
            drop_target_id: None,
            layout_spacing_node_id: None,
            transforming: false,
            marquee: None,
            layout_insert_indicator: None,
            auto_layout_hover: None,
            place: Place {
                pan_x: 0.0,
                pan_y: 0.0,
                zoom: 1.0,
            },
            batch_render_pending: false,
            op_flags: Flags::default(),
            log: Vec::new(),
        }
    }
}

/// The tools a profile offers, or `None` for every tool.
type Tools = Option<Vec<&'static str>>;

/// `resolveEditorProfile(state)` (profile.ts:107), as its fields.
pub struct Profile {
    pub edits: bool,
    pub tools: Tools,
    board: bool,
    pub leave_to: Option<CanvasView>,
    live: Option<f64>,
    shows: bool,
}

/// JS `!==` on numbers.
fn differs(a: f64, b: f64) -> bool {
    a.is_nan() || b.is_nan() || a != b
}

/// A number's JS truthiness.
fn truthy(n: f64) -> bool {
    n != 0.0 && !n.is_nan()
}

fn enc_opt(id: Option<&JsString>) -> String {
    id.map_or_else(|| "null".to_owned(), enc_js)
}

/// `encode(value)` of a plain value.
pub(crate) fn enc_value(value: &JsValue) -> String {
    match value {
        JsValue::Undefined => sg_script::encode::UNDEFINED.to_owned(),
        JsValue::Null => "null".to_owned(),
        JsValue::Bool(b) => b.to_string(),
        JsValue::Number(n) => enc_num(*n),
        JsValue::String(units) => enc_units(units),
        JsValue::Array(items) => {
            let items: Vec<String> = items.iter().map(enc_value).collect();
            format!("[{}]", items.join(","))
        }
        JsValue::Object(object) => enc_object(object),
        other => js_value::to_marker_json(other),
    }
}

fn enc_object(object: &JsObject) -> String {
    let fields: Vec<String> = object
        .iter()
        .map(|(key, value)| format!("{}:{}", enc_units(key), enc_value(value)))
        .collect();
    format!("{{{}}}", fields.join(","))
}

impl Editor {
    /// Whether the editor refuses edits: its profile offers none.
    pub fn reads_only(&self) -> bool {
        !self.profile().edits
    }

    /// The guard `guardReadOnly` puts on the editor's action `method`.
    pub fn guard(&self, method: &str) -> crate::R<()> {
        if self.reads_only() && !READ_ONLY_ACTIONS.contains(&method) {
            return Err(
                "ReadOnlyDocumentError: Can't edit the document in read-only mode".to_owned(),
            );
        }
        Ok(())
    }

    /// `resolveEditorProfile(state)`.
    pub fn profile(&self) -> Profile {
        let v = &self.view;
        let board = v.document_kind == "board";
        let tools: Tools = board.then(|| BOARD_TOOLS.to_vec());
        let (shows, live, leave_to) = match &v.canvas_view {
            CanvasView::Edit => (true, None, None),
            CanvasView::Play { revision, .. } | CanvasView::Present { revision, .. } => {
                (false, Some(*revision), Some(CanvasView::Edit))
            }
            CanvasView::Shader { .. } => (false, None, Some(CanvasView::Edit)),
        };
        let mut profile = Profile {
            edits: true,
            tools,
            board,
            leave_to,
            live,
            shows,
        };
        if v.host.read_only {
            let comments = v.host.comments == Some(true);
            let offered = profile
                .tools
                .take()
                .unwrap_or_else(|| vec!["SELECT", "HAND", "ZOOM", "COMMENT"]);
            let kept = offered
                .into_iter()
                .filter(|t| READ_ONLY_TOOLS.contains(t) || (comments && *t == "COMMENT"))
                .collect();
            profile.edits = false;
            profile.tools = Some(kept);
        }
        profile
    }

    /// `offeredTool(state, tool)`.
    pub fn offered_tool(&self, tool: &'static str) -> &'static str {
        match self.profile().tools {
            Some(tools) if !tools.contains(&tool) => "SELECT",
            _ => tool,
        }
    }

    pub(crate) fn emit(&mut self, event: &str, args: &[String]) {
        let mut line = format!("[{}", enc_str(event));
        for arg in args {
            line.push(',');
            line.push_str(arg);
        }
        line.push(']');
        self.view.log.push(line);
    }

    // --- render requests (render-requests.ts) ------------------------------------------------

    pub fn request_render(&mut self) {
        let v = &mut self.view;
        v.render_version += 1.0;
        v.scene_version += 1.0;
        v.canvas_version += 1.0;
    }

    pub fn request_refresh(&mut self) {
        self.view.scene_version += 1.0;
    }

    pub fn request_repaint(&mut self) {
        self.view.render_version += 1.0;
    }

    pub fn text_selection_changed(&mut self) {
        self.view.text_selection_version += 1.0;
        self.request_repaint();
    }

    /// `setNavigationPhase(phase, inputAt = 0)`.
    pub fn set_navigation_phase(&mut self, phase: &'static str, input_at: f64) {
        let previous = self.view.navigation;
        let moving = |p: &str| matches!(p, "pan" | "zoom" | "momentum");
        let next = Navigation {
            phase,
            generation: if moving(phase) && !moving(previous.phase) {
                previous.generation + 1.0
            } else {
                previous.generation
            },
            last_input_at: if truthy(input_at) {
                input_at
            } else {
                previous.last_input_at
            },
        };
        self.view.navigation = next;
        if next.phase != previous.phase
            || differs(next.generation, previous.generation)
            || differs(next.last_input_at, previous.last_input_at)
        {
            self.emit("navigation:changed", &[next.encode(), previous.encode()]);
        }
    }

    /// `requestRenderFor(graph)` (graph-events.ts:99) for one node event the graph delivered
    /// while `flags` held.
    pub(crate) fn request_render_for(&mut self, flags: Flags) {
        if !flags.layout && !flags.imported_state {
            self.request_render();
        } else {
            self.view.batch_render_pending = true;
        }
    }

    // --- tools, read-only, document settings ---------------------------------------------

    /// `setActiveTool(tool)` (create.ts:198).
    pub fn set_active_tool(&mut self, tool: &'static str) {
        if self.offered_tool(tool) != tool {
            return;
        }
        let previous = self.view.active_tool;
        self.view.active_tool = tool;
        if tool != "SELECT" {
            self.view.measurement_mode = "off";
            self.view.layout_spacing_node_id = None;
        }
        if previous == tool {
            return;
        }
        self.emit("tool:changed", &[enc_str(tool), enc_str(previous)]);
        self.image_edit_tool_changed(tool);
    }

    /// `setReadOnly(readOnly, {comments})` (read-only/index.ts:56).
    pub fn set_read_only(
        &mut self,
        g: &mut Graph,
        read_only: bool,
        comments: Option<bool>,
    ) -> R<()> {
        let comments = read_only && comments == Some(true);
        let current = self.view.host;
        if current.read_only == read_only && current.comments.unwrap_or(false) == comments {
            return Ok(());
        }
        if read_only && !current.read_only {
            // `endEdits` (create.ts:344): a nudge run is recorded, previews are cancelled, the
            // text being edited is committed, and the pen and pencil give way.
            self.flush_nudge(g)?;
            self.cancel_node_previews(g)?;
            if self.e6.editing_text_id.is_some() {
                self.commit_text_edit();
            }
            self.drop_pen_and_pencil();
            self.set_active_tool("SELECT");
            self.request_render();
            self.request_repaint();
        }
        self.view.host = Host {
            read_only,
            comments: Some(comments),
        };
        let tool = self.offered_tool(self.view.active_tool);
        self.set_active_tool(tool);
        self.emit("document:read-only-changed", &[read_only.to_string()]);
        self.request_repaint();
        Ok(())
    }

    /// `setDocumentKind(kind)` (document-settings.ts:65).
    pub fn set_document_kind(&mut self, g: &mut Graph, kind: &'static str) {
        if g.document_kind == *kind {
            return;
        }
        g.document_kind = JsString::from(kind);
        self.view.document_kind = kind;
        let tool = self.offered_tool(self.view.active_tool);
        self.set_active_tool(tool);
        self.emit("document:kind-changed", &[enc_str(kind)]);
        self.request_repaint();
    }

    /// `refreshDocumentSettings()` (document-settings.ts:55).
    pub fn refresh_document_settings(&mut self, g: &Graph) {
        self.emit("document:libraries-changed", &[]);
        let space = enc_units(&g.document_color_space.0);
        self.emit("document:color-space-changed", &[space]);
        self.request_render();
    }

    /// `setDocumentColorSpace(colorSpace, mode)` (color-space.ts:76).
    pub fn set_document_color_space(
        &mut self,
        g: &mut Graph,
        space: &'static str,
        mode: &str,
    ) -> R<()> {
        if g.document_color_space == *space {
            return Ok(());
        }
        if mode == "convert" {
            crate::color_space::convert_all(g, space)?;
        }
        g.document_color_space = JsString::from(space);
        self.emit("document:color-space-changed", &[enc_str(space)]);
        self.request_render();
        Ok(())
    }

    /// `updateEnabledLibraries(change)` with a change that removes `delete` and then sets each
    /// binding of `set` by its library id.
    pub fn update_enabled_libraries(
        &mut self,
        g: &mut scene_graph::scene::Graph,
        delete: &[JsString],
        set: &[(JsString, JsString, bool)],
    ) {
        let before = g.enabled_libraries.clone();
        for id in delete {
            g.enabled_libraries.shift_remove(id);
        }
        for (library, revision, enabled) in set {
            let mut binding = JsObject::new();
            binding.insert("libraryId", JsValue::String(library.0.clone()));
            binding.insert("revisionId", JsValue::String(revision.0.clone()));
            binding.insert("enabled", JsValue::Bool(*enabled));
            g.enabled_libraries
                .insert(library.clone(), JsValue::Object(binding));
        }
        let after = &g.enabled_libraries;
        let same = before.len() == after.len()
            && before
                .iter()
                .all(|(key, value)| after.get(key).is_some_and(|other| other == value));
        if !same {
            self.emit("document:libraries-changed", &[]);
        }
    }

    // --- overlays (selection/overlays.ts) ---------------------------------------------------

    pub fn set_marquee(&mut self, rect: Option<[f64; 4]>) {
        self.view.marquee = rect;
        self.request_repaint();
    }

    /// The setters of one optional layer id that repaint only on a change.
    pub fn set_overlay_id(&mut self, which: &str, id: Option<JsString>) {
        let v = &mut self.view;
        let slot = match which {
            "setHoveredNode" => &mut v.hovered_node_id,
            "setCodeFocusNode" => &mut v.code_focus_node_id,
            "setRenamingLabel" => &mut v.renaming_label_id,
            "setDropTarget" => &mut v.drop_target_id,
            _ => &mut v.layout_spacing_node_id,
        };
        if *slot == id {
            return;
        }
        *slot = id;
        self.request_repaint();
    }

    pub fn set_transforming(&mut self, transforming: bool) {
        if self.view.transforming == transforming {
            return;
        }
        self.view.transforming = transforming;
        self.request_repaint();
    }

    pub fn set_measurement_mode(&mut self, mode: &'static str) {
        if self.view.measurement_mode == mode {
            return;
        }
        self.view.measurement_mode = mode;
        self.request_repaint();
    }

    /// `setLayoutInsertIndicator`: compared by identity, so only null to null keeps it.
    pub fn set_layout_insert_indicator(&mut self, indicator: Option<InsertIndicator>) {
        if indicator.is_none() && self.view.layout_insert_indicator.is_none() {
            return;
        }
        self.view.layout_insert_indicator = indicator;
        self.request_repaint();
    }

    pub fn set_auto_layout_hover(&mut self, hover: Option<AutoLayoutHover>) {
        let current = &self.view.auto_layout_hover;
        let same = match (current, &hover) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                a.node_id == b.node_id
                    && a.kind == b.kind
                    && a.axis == b.axis
                    && a.side == b.side
                    && match (a.index, b.index) {
                        (None, None) => true,
                        (Some(x), Some(y)) => !differs(x, y),
                        _ => false,
                    }
            }
            _ => false,
        };
        if same {
            return;
        }
        self.view.auto_layout_hover = hover;
        self.request_repaint();
    }

    // --- readout -----------------------------------------------------------------------------

    /// The `editorView` readout of the driver.
    pub fn view_readout(&self, g: &scene_graph::scene::Graph) -> String {
        let v = &self.view;
        let hover = v.auto_layout_hover.as_ref().map_or_else(
            || "null".to_owned(),
            |h| {
                let mut out = format!(
                    r#"{{"nodeId":{},"kind":{}"#,
                    enc_js(&h.node_id),
                    enc_str(h.kind)
                );
                if let Some(axis) = h.axis {
                    out.push_str(&format!(r#","axis":{}"#, enc_str(axis)));
                }
                if let Some(index) = h.index {
                    out.push_str(&format!(r#","index":{}"#, enc_num(index)));
                }
                if let Some(side) = h.side {
                    out.push_str(&format!(r#","side":{}"#, enc_str(side)));
                }
                out.push('}');
                out
            },
        );
        let indicator = v.layout_insert_indicator.as_ref().map_or_else(
            || "null".to_owned(),
            |i| {
                format!(
                    r#"{{"parentId":{},"index":{},"x":{},"y":{},"length":{},"direction":{}}}"#,
                    enc_js(&i.parent_id),
                    enc_num(i.index),
                    enc_num(i.x),
                    enc_num(i.y),
                    enc_num(i.length),
                    enc_str(i.direction)
                )
            },
        );
        let marquee = v.marquee.map_or_else(
            || "null".to_owned(),
            |[x, y, w, h]| {
                format!(
                    r#"{{"x":{},"y":{},"width":{},"height":{}}}"#,
                    enc_num(x),
                    enc_num(y),
                    enc_num(w),
                    enc_num(h)
                )
            },
        );
        let libraries: Vec<String> = g.enabled_libraries.values().map(enc_value).collect();
        let host = match v.host.comments {
            Some(c) => format!(r#"{{"readOnly":{},"comments":{c}}}"#, v.host.read_only),
            None => format!(r#"{{"readOnly":{}}}"#, v.host.read_only),
        };
        format!(
            r#"{{"activeTool":{},"autoLayoutHover":{hover},"canvasVersion":{},"canvasView":{},"codeFocusNodeId":{},"documentColorSpace":{},"documentKind":{},"dropTargetId":{},"enabledLibraries":[{}],"hostRestrictions":{host},"hoveredNodeId":{},"layoutInsertIndicator":{indicator},"layoutSpacingNodeId":{},"marquee":{marquee},"measurementMode":{},"navigation":{},"panX":{},"panY":{},"profile":{},"renamingLabelId":{},"renderVersion":{},"sceneVersion":{},"textSelectionVersion":{},"transforming":{},"zoom":{}}}"#,
            enc_str(v.active_tool),
            enc_num(v.canvas_version),
            v.canvas_view.encode(),
            enc_opt(v.code_focus_node_id.as_ref()),
            enc_units(&g.document_color_space.0),
            enc_str(v.document_kind),
            enc_opt(v.drop_target_id.as_ref()),
            libraries.join(","),
            enc_opt(v.hovered_node_id.as_ref()),
            enc_opt(v.layout_spacing_node_id.as_ref()),
            enc_str(v.measurement_mode),
            v.navigation.encode(),
            enc_num(v.place.pan_x),
            enc_num(v.place.pan_y),
            self.profile().encode(),
            enc_opt(v.renaming_label_id.as_ref()),
            enc_num(v.render_version),
            enc_num(v.scene_version),
            enc_num(v.text_selection_version),
            v.transforming,
            enc_num(v.place.zoom),
        )
    }
}

impl Profile {
    fn encode(&self) -> String {
        let tools = self.tools.as_ref().map_or_else(
            || "null".to_owned(),
            |tools| {
                let items: Vec<String> = tools.iter().map(|t| enc_str(t)).collect();
                format!(r#"{{"$set":[{}]}}"#, items.join(","))
            },
        );
        let (keys, grid) = if self.board {
            (BOARD_TOOL_SHORTCUTS, BOARD_GRID)
        } else {
            (TOOL_SHORTCUTS, 1.0)
        };
        let (pointer, shortcuts) = if self.shows {
            ("tools", "all")
        } else {
            ("pan", "view")
        };
        let live = self.live.map_or_else(
            || "null".to_owned(),
            |r| format!(r#"{{"revision":{}}}"#, enc_num(r)),
        );
        let leave = self
            .leave_to
            .as_ref()
            .map_or_else(|| "null".to_owned(), CanvasView::encode);
        format!(
            r#"{{"edits":{},"tools":{tools},"toolKeys":{keys},"snapGrid":{},"pointer":"{pointer}","shortcuts":"{shortcuts}","editChrome":{},"live":{live},"panels":{},"leaveTo":{leave}}}"#,
            self.edits,
            enc_num(grid),
            self.shows,
            self.shows,
        )
    }
}
