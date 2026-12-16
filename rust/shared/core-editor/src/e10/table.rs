//! The tool table (`tools/registry/`): each tool's metadata, input schema and body.

use js_value::JsValue;

use super::analyze;
use super::boolean;
use super::calc;
use super::components;
use super::create;
use super::css;
use super::describe;
use super::host::Host;
use super::lint;
use super::modify;
use super::reactions;
use super::read;
use super::render;
use super::rescale;
use super::shape::{
    Act, S, act, arr, desc, described, empty, length_shorthand, nullable, opt, opt_default,
    opt_default_text, opt_default_value, pipe, string_list, tool_number,
};
use super::structure;
use super::text_edit;
use super::token_sync;
use super::update;
use super::variations;
use super::viewport;
use crate::R;
use crate::e8::value::{V, obj, s};

type Run = fn(&mut Host<'_>, &JsValue) -> R<V>;

/// One `ToolDef`.
pub struct Tool {
    pub name: &'static str,
    pub description: String,
    /// `execution`: kind, mutation and `long`.
    pub execution: (&'static str, &'static str, bool),
    /// `exposure`: the interfaces turned off.
    pub exposure: Vec<(&'static str, bool)>,
    pub availability: &'static str,
    pub content: Option<&'static str>,
    /// `capabilities` when the definition lists its own.
    pub declared_capabilities: Option<Vec<&'static str>>,
    pub input: S,
    pub run: Run,
}

impl Tool {
    fn content(mut self, content: &'static str) -> Self {
        self.content = Some(content);
        self
    }

    pub fn mutates(&self) -> bool {
        self.execution.1 != "none"
    }

    pub fn capabilities(&self) -> Vec<&'static str> {
        if let Some(declared) = &self.declared_capabilities {
            return declared.clone();
        }
        vec![if matches!(self.execution.1, "properties" | "document") {
            "document:write"
        } else {
            "document:read"
        }]
    }

    pub fn metadata(&self) -> V {
        let mut execution = vec![
            ("kind", s(self.execution.0)),
            ("mutation", s(self.execution.1)),
        ];
        if self.execution.2 {
            execution.push(("long", V::Bool(true)));
        }
        let mut fields = vec![
            ("name", s(self.name)),
            ("description", s(&self.description)),
            ("execution", obj(execution)),
            (
                "exposure",
                obj(self
                    .exposure
                    .iter()
                    .map(|(k, v)| (*k, V::Bool(*v)))
                    .collect()),
            ),
            (
                "capabilities",
                V::Arr(self.capabilities().into_iter().map(s).collect()),
            ),
            ("availability", s(self.availability)),
            ("mutates", V::Bool(self.mutates())),
        ];
        fields.push(("content", self.content.map_or(V::Undef, s)));
        obj(fields)
    }
}

pub(super) fn tool(
    name: &'static str,
    description: &str,
    execution: (&'static str, &'static str),
    exposure: &[(&'static str, bool)],
    input: S,
    run: Run,
) -> Tool {
    Tool {
        name,
        description: description.to_owned(),
        execution: (execution.0, execution.1, false),
        exposure: exposure.to_vec(),
        availability: "default",
        content: None,
        declared_capabilities: None,
        input,
        run,
    }
}

/// `nodeIdInputSchema`.
pub(super) fn node_id() -> S {
    described(S::Str, "Node ID")
}

/// `nodeInputSchema`.
pub(super) fn node_input() -> S {
    S::Strict(vec![("id", node_id())])
}

/// `nodeTraversalInput(depthDescription)`.
fn traversal(depth: &str) -> S {
    S::Strict(vec![
        ("id", node_id()),
        ("depth", opt(tool_number(vec![desc(depth)]))),
    ])
}

/// `toolNumber(v.pipe(v.number(), v.minValue(0), v.description(text)))`.
fn radius_corner(text: &str) -> S {
    tool_number(vec![act(Act::MinVal(0.0)), desc(text)])
}

/// The ported tools, in the order `ALL_TOOLS` lists them.
pub fn tools() -> Vec<Tool> {
    let node_types = [
        "FRAME",
        "RECTANGLE",
        "ROUNDED_RECTANGLE",
        "ELLIPSE",
        "TEXT",
        "LINE",
        "STAR",
        "POLYGON",
        "SECTION",
        "GROUP",
        "COMPONENT",
        "INSTANCE",
        "VECTOR",
    ];
    let mut all = vec![
        tool(
            "get_selection",
            "Get the selected nodes: the place to start when the user points at layers. Returns each selected node with its direct children by default; children past the depth are counted as childCount. Use get_node or describe for deeper branches.",
            ("sync", "none"),
            &[("webmcp", false)],
            S::Strict(vec![(
                "depth",
                opt(tool_number(vec![
                    act(Act::Integer),
                    act(Act::MinVal(0.0)),
                    desc("Levels of children to include (0 = selected nodes only). Default: 1"),
                ])),
            )]),
            read::get_selection,
        ),
        tool(
            "get_node",
            "Get detailed properties of a node by ID. Use depth to limit child recursion (0 = node only, 1 = direct children, etc). Default: unlimited.",
            ("async", "none"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                (
                    "depth",
                    opt(tool_number(vec![desc(
                        "Max depth of children to include (0 = no children). Default: unlimited",
                    )])),
                ),
                (
                    "include_text_runs",
                    opt(described(
                        S::Bool,
                        "Include character style runs and paragraph styles, so mixed text can be read",
                    )),
                ),
            ]),
            read::get_node,
        ),
        tool(
            "find_nodes",
            "Find nodes by name pattern and/or type.",
            ("sync", "none"),
            &[],
            S::Strict(vec![
                (
                    "name",
                    opt(described(
                        S::Str,
                        "Name substring to match (case-insensitive)",
                    )),
                ),
                (
                    "type",
                    opt(described(
                        S::Pick(node_types.to_vec()),
                        "Node type filter; RECTANGLE also finds rectangles read from .fig files",
                    )),
                ),
            ]),
            read::find_nodes,
        ),
        tool(
            "get_page_tree",
            "Get the node tree of the current page. Returns lightweight hierarchy: id, type, name, size, and text for TEXT nodes. Use depth, root_id, or node_types to keep large pages small. Use get_node for full properties of a specific node.",
            ("async", "none"),
            &[],
            S::Strict(vec![
                (
                    "depth",
                    opt(tool_number(vec![
                        act(Act::MinVal(1.0)),
                        desc(
                            "Max nesting depth to return (1 = returned root nodes only). Default: unlimited",
                        ),
                    ])),
                ),
                (
                    "root_id",
                    opt(described(
                        S::Str,
                        "Return only this node subtree instead of the whole current page",
                    )),
                ),
                (
                    "node_types",
                    opt(pipe(
                        arr(S::Str),
                        vec![
                            act(Act::MinLen(1.0)),
                            desc(
                                "Keep only these node types and their ancestors, for example FRAME or TEXT",
                            ),
                        ],
                    )),
                ),
            ]),
            read::get_page_tree,
        ),
        tool(
            "select_nodes",
            "Select one or more nodes by ID.",
            ("sync", "view"),
            &[],
            S::Strict(vec![("ids", string_list("Node IDs to select"))]),
            read::select_nodes,
        ),
        tool(
            "list_pages",
            "List all pages in the document.",
            ("sync", "none"),
            &[],
            empty(),
            read::list_pages,
        ),
        tool(
            "switch_page",
            "Switch to a different page by name or ID.",
            ("async", "view"),
            &[],
            S::Strict(vec![("page", described(S::Str, "Page name or ID"))]),
            read::switch_page,
        ),
        tool(
            "get_current_page",
            "Get the current page name and ID.",
            ("sync", "none"),
            &[],
            empty(),
            read::get_current_page,
        ),
        tool(
            "page_bounds",
            "Get bounding box of all objects on the current page.",
            ("sync", "none"),
            &[("webmcp", false)],
            empty(),
            read::page_bounds,
        ),
        tool(
            "get_reactions",
            "Get the prototype connections on a layer, in Figma's plugin shape: each trigger and its actions, with a NODE action naming the destination frame or variant. A Change to authored by variant properties reads back as the destination variant id. Empty when the layer connects to nothing.",
            ("sync", "none"),
            &[],
            S::Strict(vec![("id", node_id())]),
            read::get_reactions,
        ),
        tool(
            "delete_node",
            "Delete a node by ID.",
            ("sync", "document"),
            &[],
            S::Strict(vec![("id", described(S::Str, "Node ID to delete"))]),
            structure::delete_node,
        ),
        tool(
            "clone_node",
            "Clone (duplicate) a node.",
            ("sync", "document"),
            &[],
            S::Strict(vec![("id", described(S::Str, "Node ID to clone"))]),
            structure::clone_node,
        )
        .content("copied"),
        tool(
            "rename_node",
            "Rename a node in the layers panel.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                ("name", described(S::Str, "New name")),
            ]),
            structure::rename_node,
        ),
        tool(
            "node_bounds",
            "Get absolute bounding box of a node.",
            ("sync", "none"),
            &[("webmcp", false)],
            node_input(),
            structure::node_bounds,
        ),
        tool(
            "node_move",
            "Move a node to new coordinates.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                ("x", tool_number(vec![desc("X position")])),
                ("y", tool_number(vec![desc("Y position")])),
            ]),
            structure::node_move,
        ),
        tool(
            "node_resize",
            "Resize a node.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                (
                    "width",
                    tool_number(vec![act(Act::MinVal(1.0)), desc("Width")]),
                ),
                (
                    "height",
                    tool_number(vec![act(Act::MinVal(1.0)), desc("Height")]),
                ),
            ]),
            structure::node_resize,
        ),
        tool(
            "reparent_node",
            "Move a node into a different parent.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                ("id", described(S::Str, "Node ID to move")),
                ("parent_id", described(S::Str, "New parent node ID")),
            ]),
            structure::reparent_node,
        ),
        tool(
            "group_nodes",
            "Group selected nodes.",
            ("sync", "document"),
            &[],
            S::Strict(vec![(
                "ids",
                pipe(
                    arr(S::Str),
                    vec![act(Act::MinLen(2.0)), desc("Node IDs to group")],
                ),
            )]),
            structure::group_nodes,
        )
        .content("copied"),
        tool(
            "ungroup_node",
            "Ungroup a group node.",
            ("sync", "document"),
            &[],
            S::Strict(vec![("id", described(S::Str, "Group node ID"))]),
            structure::ungroup_node,
        )
        .content("copied"),
        tool(
            "flatten_nodes",
            "Flatten nodes into a single vector.",
            ("sync", "document"),
            &[],
            S::Strict(vec![("ids", string_list("Node IDs to flatten"))]),
            structure::flatten_nodes,
        )
        .content("merged"),
        tool(
            "node_to_component",
            "Convert one or more frames/groups into components.",
            ("sync", "document"),
            &[],
            S::Strict(vec![("ids", string_list("Node IDs to convert"))]),
            structure::node_to_component,
        )
        .content("copied"),
        tool(
            "node_ancestors",
            "Get the ancestor chain from a node to the page root.",
            ("sync", "none"),
            &[("webmcp", false)],
            traversal("Max depth to traverse"),
            structure::node_ancestors,
        ),
        tool(
            "node_children",
            "Get direct children of a node.",
            ("sync", "none"),
            &[("webmcp", false)],
            node_input(),
            structure::node_children,
        ),
        tool(
            "node_tree",
            "Get a node tree with types and hierarchy.",
            ("sync", "none"),
            &[("webmcp", false)],
            traversal("Max depth (default: unlimited)"),
            structure::node_tree,
        ),
        tool(
            "node_bindings",
            "Get variable bindings for a node.",
            ("sync", "none"),
            &[("webmcp", false)],
            node_input(),
            structure::node_bindings,
        ),
        tool(
            "describe",
            "Semantic description of one or more nodes. Pass `id` for a single node, or `ids` for multiple nodes in one call. Omit depth for auto \u{2014} adapts to subtree size (small block \u{2192} deeper, large page \u{2192} shallower).",
            ("sync", "none"),
            &[("webmcp", false)],
            S::Strict(vec![
                ("id", opt(described(S::Str, "Node ID (single node)"))),
                (
                    "ids",
                    opt(string_list("Node IDs (multiple nodes in one call)")),
                ),
                (
                    "depth",
                    opt(tool_number(vec![desc(
                        "Override depth (auto if omitted, max: 5)",
                    )])),
                ),
                (
                    "grid",
                    opt(tool_number(vec![desc(
                        "Grid size for alignment checks (default: 8)",
                    )])),
                ),
            ]),
            describe::describe,
        ),
        tool(
            "get_css",
            "Read a node subtree as compact CSS-like lines: `Name#id W\u{d7}H {flex:row;gap:12px;padding:16px 24px;bg:var(--color/brand, #4F46E5);radius:8px}`. Lengths are px; short names: flex (implies display:flex), gap, padding, justify, items, wrap, hug, stretch, grow, bg, border, radius, min/max-w/h, shadow, blur, opacity, clip; text: `font:600 14px/20px Inter`, color, text-align, max-lines. Colours follow the document's profile, as get_jsx writes them: `#RRGGBB` in an sRGB document, `color(display-p3 r g b)` in a Display P3 one, and either inside the `var()` fallback. Use it for geometry and style; describe gives roles and design issues. The setters accept the same shorthand (padding/gap/radius strings, `var(--token)` colours).",
            ("sync", "none"),
            &[("webmcp", false)],
            S::Strict(vec![
                ("id", opt(described(S::Str, "Node ID (single node)"))),
                (
                    "ids",
                    opt(string_list("Node IDs (several nodes in one call)")),
                ),
                (
                    "depth",
                    opt(tool_number(vec![desc(
                        "Child levels to include (default: as many as the budget holds)",
                    )])),
                ),
                (
                    "max_bytes",
                    opt(tool_number(vec![desc(
                        "Byte budget for the reply (default 6000, max 20000)",
                    )])),
                ),
            ]),
            css::get_css,
        ),
        tool(
            "set_reactions",
            "Replace the prototype connections on a layer. Use get_reactions to read them back. Refuses a trigger, action, transition, navigation or destination the prototype play cannot run. Set overflow scrolling with update_node overflow_direction.",
            ("sync", "properties"),
            &[],
            reactions::input(),
            reactions::set_reactions,
        ),
        tool(
            "update_node",
            "Update properties of an existing node: position, size, opacity, corner radius, visibility, text, font, overflow scrolling.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                ("x", opt(tool_number(vec![desc("X position")]))),
                ("y", opt(tool_number(vec![desc("Y position")]))),
                (
                    "width",
                    opt(tool_number(vec![act(Act::MinVal(1.0)), desc("Width")])),
                ),
                (
                    "height",
                    opt(tool_number(vec![act(Act::MinVal(1.0)), desc("Height")])),
                ),
                (
                    "opacity",
                    opt(tool_number(vec![
                        act(Act::MinVal(0.0)),
                        act(Act::MaxVal(1.0)),
                        desc("Opacity (0-1)"),
                    ])),
                ),
                (
                    "corner_radius",
                    opt(tool_number(vec![act(Act::MinVal(0.0)), desc("Corner radius")])),
                ),
                ("visible", opt(described(S::Bool, "Visibility"))),
                ("text", opt(described(S::Str, "Text content (TEXT nodes)"))),
                (
                    "text_direction",
                    opt(described(
                        S::Pick(vec!["AUTO", "LTR", "RTL"]),
                        "Text direction for TEXT nodes",
                    )),
                ),
                (
                    "flow_direction",
                    opt(described(
                        S::Pick(vec!["AUTO", "LTR", "RTL"]),
                        "Auto-layout flow direction for FRAME nodes",
                    )),
                ),
                (
                    "font_size",
                    opt(tool_number(vec![act(Act::MinVal(1.0)), desc("Font size")])),
                ),
                (
                    "font_weight",
                    opt(tool_number(vec![
                        act(Act::MinVal(100.0)),
                        act(Act::MaxVal(900.0)),
                        desc("Font weight (100-900)"),
                    ])),
                ),
                ("name", opt(described(S::Str, "Layer name"))),
                ("overflow_direction", opt(modify::overflow_direction())),
                ("scroll_behavior", opt(modify::scroll_behavior())),
                (
                    "boolean_operation",
                    opt(described(
                        S::Pick(vec!["UNION", "SUBTRACT", "INTERSECT", "EXCLUDE"]),
                        "How a BOOLEAN_OPERATION combines its children",
                    )),
                ),
            ]),
            update::update_node,
        ),
        tool(
            "create_shape",
            "Create a shape on the canvas. Use FRAME for containers/cards, RECTANGLE for solid blocks, ELLIPSE for circles, TEXT for labels, LINE for rules and dividers, STAR for starbursts and badges, POLYGON for triangles and regular polygons, and SECTION for page sections. Use create_vector with an SVG path for arbitrary shapes.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                (
                    "type",
                    described(
                        S::Pick(vec![
                            "FRAME",
                            "RECTANGLE",
                            "ELLIPSE",
                            "TEXT",
                            "LINE",
                            "STAR",
                            "POLYGON",
                            "SECTION",
                        ]),
                        "Node type",
                    ),
                ),
                (
                    "x",
                    tool_number(vec![desc("X position in the parent, or on the page")]),
                ),
                (
                    "y",
                    tool_number(vec![desc("Y position in the parent, or on the page")]),
                ),
                (
                    "width",
                    tool_number(vec![act(Act::MinVal(1.0)), desc("Width in pixels")]),
                ),
                (
                    "height",
                    tool_number(vec![act(Act::MinVal(1.0)), desc("Height in pixels")]),
                ),
                (
                    "name",
                    opt(described(S::Str, "Node name shown in layers panel")),
                ),
                (
                    "parent_id",
                    opt(described(S::Str, "Parent node ID to nest inside")),
                ),
            ]),
            create::create_shape,
        ),
        tool(
            "create_page",
            "Create a new page.",
            ("sync", "document"),
            &[],
            S::Strict(vec![("name", described(S::Str, "Page name"))]),
            create::create_page,
        ),
        tool(
            "create_slice",
            "Create a slice layer (export region) on the canvas.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                (
                    "x",
                    tool_number(vec![desc("X position in the parent, or on the page")]),
                ),
                (
                    "y",
                    tool_number(vec![desc("Y position in the parent, or on the page")]),
                ),
                (
                    "width",
                    tool_number(vec![act(Act::MinVal(1.0)), desc("Width")]),
                ),
                (
                    "height",
                    tool_number(vec![act(Act::MinVal(1.0)), desc("Height")]),
                ),
                ("name", opt(described(S::Str, "Slice name"))),
                ("parent_id", opt(described(S::Str, "Parent node ID"))),
            ]),
            create::create_slice,
        ),
        tool(
            "create_component",
            "Convert a frame/group into a component.",
            ("sync", "document"),
            &[],
            S::Strict(vec![("id", described(S::Str, "Node ID to convert"))]),
            components::create_component,
        )
        .content("copied"),
        tool(
            "create_instance",
            "Create an instance of a component.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                ("component_id", described(S::Str, "Component node ID")),
                ("x", opt(tool_number(vec![desc("X position")]))),
                ("y", opt(tool_number(vec![desc("Y position")]))),
            ]),
            components::create_instance,
        )
        .content("copied"),
        tool(
            "combine_as_variants",
            "Combine components sharing a parent into a component set (variant set). Components named as Figma names variants, \"State=On, Size=Large\", get those variant properties; names like \"Button/Primary\" derive a Variant property from the segments after the first slash.",
            ("sync", "document"),
            &[],
            S::Strict(vec![("ids", string_list("Component node IDs to combine"))]),
            components::combine_as_variants,
        )
        .content("copied"),
        tool(
            "detach_instance",
            "Detach instances into plain frames, keeping their children, overrides, and position.",
            ("sync", "document"),
            &[],
            S::Strict(vec![("ids", string_list("Instance node IDs to detach"))]),
            components::detach_instance,
        )
        .content("copied"),
        tool(
            "boolean_union",
            "Union (combine) multiple nodes.",
            ("sync", "document"),
            &[],
            S::Strict(vec![(
                "ids",
                pipe(
                    arr(S::Str),
                    vec![act(Act::MinLen(2.0)), desc("Node IDs to union")],
                ),
            )]),
            boolean::boolean_union,
        )
        .content("merged"),
        tool(
            "boolean_subtract",
            "Subtract the second node from the first.",
            ("sync", "document"),
            &[],
            S::Strict(vec![(
                "ids",
                pipe(
                    arr(S::Str),
                    vec![act(Act::MinLen(2.0)), desc("Node IDs (first minus rest)")],
                ),
            )]),
            boolean::boolean_subtract,
        )
        .content("merged"),
        tool(
            "boolean_intersect",
            "Intersect multiple nodes.",
            ("sync", "document"),
            &[],
            S::Strict(vec![(
                "ids",
                pipe(
                    arr(S::Str),
                    vec![act(Act::MinLen(2.0)), desc("Node IDs to intersect")],
                ),
            )]),
            boolean::boolean_intersect,
        )
        .content("merged"),
        tool(
            "boolean_exclude",
            "Exclude (XOR) multiple nodes.",
            ("sync", "document"),
            &[],
            S::Strict(vec![(
                "ids",
                pipe(
                    arr(S::Str),
                    vec![act(Act::MinLen(2.0)), desc("Node IDs to exclude")],
                ),
            )]),
            boolean::boolean_exclude,
        )
        .content("merged"),
        tool(
            "rescale",
            "Scale layers as Figma\u{2019}s Scale tool (K) does: their size together with text sizes, stroke weights, corner radii, effects, padding, and gaps, and their children with them, unlike node_resize, which changes only the box. Several layers scale together around one anchor of their joint bounds. Locked layers, layers inside instances, and connectors, sections, and sticky shapes are left as they are and listed in skipped.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                (
                    "ids",
                    pipe(
                        arr(node_id()),
                        vec![act(Act::MinLen(1.0)), desc("Layers to scale")],
                    ),
                ),
                (
                    "factor",
                    tool_number(vec![
                        act(Act::MinVal(0.01)),
                        desc("Scale factor: 2 doubles, 0.5 halves"),
                    ]),
                ),
                (
                    "anchor",
                    opt_default_text(
                        described(
                            S::Pick(vec![
                                "top-left",
                                "top",
                                "top-right",
                                "left",
                                "center",
                                "right",
                                "bottom-left",
                                "bottom",
                                "bottom-right",
                            ]),
                            "Point of the layers\u{2019} joint bounds that stays put (default: top-left)",
                        ),
                        "top-left",
                    ),
                ),
            ]),
            rescale::rescale,
        ),
        tool(
            "create_variations",
            "Copy a layer 1 to 8 times as versions side by side in a section beside it, so the person can compare them and keep one. Label each version with the one idea it tries (\"Calmer palette\", \"Denser list\"). Then change the layers inside each version with batch_update, set_* or render (parent_id = the version, or replace_id = a layer inside it); keep each version's own root layer, since a version whose root becomes another kind of layer (a frame for an instance) cannot replace the original. Check them all at once with export_image of the set id. The original does not change. On a version, it copies that version into the same set. Leave picking to the person (pick_variation).",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                (
                    "id",
                    pipe(node_id(), vec![desc("Layer to vary, or a version to copy")]),
                ),
                (
                    "count",
                    tool_number(vec![
                        act(Act::Integer),
                        act(Act::MinVal(1.0)),
                        act(Act::MaxVal(8.0)),
                        desc("How many versions to make"),
                    ]),
                ),
                (
                    "labels",
                    opt(pipe(
                        arr(pipe(S::Str, vec![act(Act::MaxLen(40.0))])),
                        vec![
                            act(Act::MaxLen(8.0)),
                            desc("What each version tries, in order; one per version at most"),
                        ],
                    )),
                ),
            ]),
            variations::create_variations_tool,
        ),
        tool(
            "list_variations",
            "List sets of variations: the set holding a layer (its section, a version, or a layer inside one), or every set on the current page, each with its original and versions.",
            ("sync", "none"),
            &[],
            S::Strict(vec![(
                "id",
                opt(pipe(node_id(), vec![desc("A layer in the set to read")])),
            )]),
            variations::list_variations,
        ),
        tool(
            "pick_variation",
            "Only when the person asked to pick or discard: keep one version of a set of variations in place of its original, which keeps its id, name, and place, and remove the rest; or discard them all with keep: null.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                (
                    "set_id",
                    pipe(node_id(), vec![desc("The set, or any layer in it")]),
                ),
                (
                    "keep",
                    pipe(
                        nullable(node_id()),
                        vec![desc("The version to keep, or null to discard every version")],
                    ),
                ),
            ]),
            variations::pick_variation,
        ),
        tool(
            "calc",
            &format!(
                "Arithmetic calculator. ALWAYS use instead of mental math. Pass one expression or a JSON array of expressions \u{2014} all evaluated in one call. Supports: + - * / % ** ( ) {}. Examples: \"844 - 56 - 96 - 82\", '[\"1440 * 8 / 12\", \"(952 - 16) / 2\", \"floor(390 * 0.6)\"]'",
                calc::CALC_FUNCTIONS.join(" ")
            ),
            ("sync", "none"),
            &[("webmcp", false)],
            S::Strict(vec![(
                "expr",
                described(S::Str, "Single expression or JSON array of expressions"),
            )]),
            calc::calc,
        ),
        tool(
            "set_visible",
            "Set visibility of a node.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                ("value", described(S::Bool, "Visible (true/false)")),
            ]),
            modify::set_visible,
        ),
        tool(
            "set_blend",
            "Set blend mode of a node.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                (
                    "mode",
                    described(
                        S::Pick(vec![
                            "NORMAL",
                            "DARKEN",
                            "MULTIPLY",
                            "LINEAR_BURN",
                            "COLOR_BURN",
                            "LIGHTEN",
                            "SCREEN",
                            "LINEAR_DODGE",
                            "COLOR_DODGE",
                            "OVERLAY",
                            "SOFT_LIGHT",
                            "HARD_LIGHT",
                            "DIFFERENCE",
                            "EXCLUSION",
                            "HUE",
                            "SATURATION",
                            "COLOR",
                            "LUMINOSITY",
                        ]),
                        "Blend mode",
                    ),
                ),
            ]),
            modify::set_blend,
        ),
        tool(
            "set_locked",
            "Set locked state of a node.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                ("value", described(S::Bool, "Locked (true/false)")),
            ]),
            modify::set_locked,
        ),
        tool(
            "set_stroke_align",
            "Set stroke alignment of a node.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                (
                    "align",
                    described(
                        S::Pick(vec!["INSIDE", "CENTER", "OUTSIDE"]),
                        "Stroke alignment",
                    ),
                ),
            ]),
            modify::set_stroke_align,
        ),
        tool(
            "set_rotation",
            "Set rotation angle of a node in degrees.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                (
                    "angle",
                    tool_number(vec![desc("Rotation angle in degrees")]),
                ),
            ]),
            modify::set_rotation,
        ),
        tool(
            "set_opacity",
            "Set opacity of a node (0-1).",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                (
                    "value",
                    tool_number(vec![
                        act(Act::MinVal(0.0)),
                        act(Act::MaxVal(1.0)),
                        desc("Opacity (0-1)"),
                    ]),
                ),
            ]),
            modify::set_opacity,
        ),
        tool(
            "set_radius",
            "Set corner radius. Use individual corners for independent values, or radius as CSS shorthand: \"12px\", \"12px 0 12px 0\".",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                (
                    "radius",
                    opt(length_shorthand(
                        "Corner radius: one length for every corner, or CSS shorthand \"12px 12px 4px 4px\" (top-left, top-right, bottom-right, bottom-left)",
                    )),
                ),
                ("top_left", opt(radius_corner("Top-left radius"))),
                ("top_right", opt(radius_corner("Top-right radius"))),
                ("bottom_right", opt(radius_corner("Bottom-right radius"))),
                ("bottom_left", opt(radius_corner("Bottom-left radius"))),
            ]),
            modify::set_radius,
        ),
        tool(
            "set_minmax",
            "Set min/max width and height constraints on a node. Pass null to remove one.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                ("min_width", opt(nullable(radius_corner("Minimum width")))),
                ("max_width", opt(nullable(radius_corner("Maximum width")))),
                ("min_height", opt(nullable(radius_corner("Minimum height")))),
                ("max_height", opt(nullable(radius_corner("Maximum height")))),
            ]),
            modify::set_minmax,
        ),
        tool(
            "set_effects",
            "Set effects on a node (drop shadow, inner shadow, blur). Pass an array or a single effect.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                (
                    "type",
                    described(
                        S::Pick(vec![
                            "DROP_SHADOW",
                            "INNER_SHADOW",
                            "FOREGROUND_BLUR",
                            "BACKGROUND_BLUR",
                        ]),
                        "Effect type",
                    ),
                ),
                (
                    "color",
                    opt(described(S::Str, "Shadow color (hex). Ignored for blur.")),
                ),
                (
                    "offset_x",
                    opt_default(tool_number(vec![desc("Shadow X offset")]), 0.0),
                ),
                (
                    "offset_y",
                    opt_default(tool_number(vec![desc("Shadow Y offset")]), 4.0),
                ),
                (
                    "radius",
                    opt_default(
                        tool_number(vec![act(Act::MinVal(0.0)), desc("Blur radius")]),
                        4.0,
                    ),
                ),
                (
                    "spread",
                    opt_default(tool_number(vec![desc("Shadow spread")]), 0.0),
                ),
            ]),
            modify::set_effects,
        ),
        tool(
            "set_constraints",
            "Set resize constraints for a node within its parent.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                (
                    "horizontal",
                    opt(described(
                        S::Pick(vec!["MIN", "CENTER", "MAX", "STRETCH", "SCALE"]),
                        "Horizontal constraint",
                    )),
                ),
                (
                    "vertical",
                    opt(described(
                        S::Pick(vec!["MIN", "CENTER", "MAX", "STRETCH", "SCALE"]),
                        "Vertical constraint",
                    )),
                ),
            ]),
            modify::set_constraints,
        ),
        tool(
            "set_layout_child",
            "Configure auto-layout child: sizing (FIXED/HUG/FILL), grow, alignment, absolute positioning.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", described(S::Str, "Child node ID")),
                (
                    "sizing_horizontal",
                    opt(described(
                        S::Pick(vec!["FIXED", "HUG", "FILL"]),
                        "Horizontal sizing mode",
                    )),
                ),
                (
                    "sizing_vertical",
                    opt(described(
                        S::Pick(vec!["FIXED", "HUG", "FILL"]),
                        "Vertical sizing mode",
                    )),
                ),
                (
                    "grow",
                    opt(tool_number(vec![
                        act(Act::MinVal(0.0)),
                        desc("Flex grow factor (0 = fixed, 1 = grow)"),
                    ])),
                ),
                (
                    "align_self",
                    opt(described(
                        S::Pick(vec![
                            "INHERIT", "MIN", "CENTER", "MAX", "STRETCH", "BASELINE",
                        ]),
                        "Self alignment override (cross-axis)",
                    )),
                ),
                (
                    "positioning",
                    opt(described(
                        S::Pick(vec!["AUTO", "ABSOLUTE"]),
                        "ABSOLUTE to take node out of auto-layout flow",
                    )),
                ),
            ]),
            modify::set_layout_child,
        ),
        tool(
            "set_layout",
            "Set auto-layout (flexbox) on a frame. Direction, alignment, spacing, padding, which also take CSS shorthand: padding=\"16px 24px\", gap=\"12px 4px\".",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", described(S::Str, "Frame node ID")),
                (
                    "direction",
                    opt(described(
                        S::Pick(vec!["HORIZONTAL", "VERTICAL"]),
                        "Layout direction (keeps current if omitted)",
                    )),
                ),
                (
                    "spacing",
                    opt(tool_number(vec![
                        act(Act::MinVal(0.0)),
                        desc("Gap between items (only changes if provided)"),
                    ])),
                ),
                (
                    "padding",
                    opt(length_shorthand(
                        "Padding: one length for every side, or CSS shorthand \"16px 24px\" / \"8px 16px 4px 24px\"",
                    )),
                ),
                (
                    "gap",
                    opt(length_shorthand(
                        "Gap: one length, or \"12px 4px\" for main-axis and cross-axis spacing",
                    )),
                ),
                (
                    "padding_horizontal",
                    opt(tool_number(vec![
                        act(Act::MinVal(0.0)),
                        desc("Horizontal padding"),
                    ])),
                ),
                (
                    "padding_vertical",
                    opt(tool_number(vec![
                        act(Act::MinVal(0.0)),
                        desc("Vertical padding"),
                    ])),
                ),
                (
                    "align",
                    opt(described(
                        S::Pick(vec![
                            "MIN",
                            "CENTER",
                            "MAX",
                            "SPACE_BETWEEN",
                            "SPACE_AROUND",
                        ]),
                        "Primary axis alignment (only changes if provided). SPACE_AROUND gives each child an equal share of the free space, half on each side, on top of the gap",
                    )),
                ),
                (
                    "counter_align",
                    opt(described(
                        S::Pick(vec!["MIN", "CENTER", "MAX", "STRETCH"]),
                        "Cross axis alignment (only changes if provided)",
                    )),
                ),
                (
                    "flow_direction",
                    opt(described(
                        S::Pick(vec!["AUTO", "LTR", "RTL"]),
                        "Child flow direction for auto-layout. AUTO inherits from parent.",
                    )),
                ),
                (
                    "wrap",
                    opt(described(
                        S::Pick(vec!["NO_WRAP", "WRAP"]),
                        "Wrap children onto more than one line",
                    )),
                ),
                (
                    "counter_align_content",
                    opt(described(
                        S::Pick(vec!["AUTO", "SPACE_BETWEEN"]),
                        "Cross-axis spacing of wrapped lines",
                    )),
                ),
                (
                    "first_on_top",
                    opt(described(
                        S::Bool,
                        "Draw the first child on top of the later ones",
                    )),
                ),
            ]),
            modify::set_layout,
        ),
        tool(
            "batch_update",
            &format!(
                "Execute multiple modifications in one call, all or nothing: if any operation names a missing node or an invalid prop, nothing changes. Each operation is {{id, props}} where props can include: {}. Runs all updates with one layout recompute.",
                modify::batch_prop_names().join(", ")
            ),
            ("sync", "document"),
            &[],
            S::Strict(vec![("operations", modify::batch_operations_input())]),
            modify::batch_update,
        ),
        tool(
            "viewport_get",
            "Get current viewport position and zoom level.",
            ("sync", "none"),
            &[("webmcp", false)],
            empty(),
            viewport::viewport_get,
        ),
        tool(
            "viewport_set",
            "Set viewport position and zoom.",
            ("sync", "view"),
            &[],
            S::Strict(vec![
                ("x", tool_number(vec![desc("Center X")])),
                ("y", tool_number(vec![desc("Center Y")])),
                (
                    "zoom",
                    tool_number(vec![act(Act::MinVal(0.01)), desc("Zoom level")]),
                ),
            ]),
            viewport::viewport_set,
        ),
        tool(
            "viewport_zoom_to_fit",
            "Zoom viewport to fit specified nodes.",
            ("sync", "view"),
            &[],
            S::Strict(vec![(
                "ids",
                pipe(
                    arr(S::Str),
                    vec![act(Act::MinLen(1.0)), desc("Node IDs to fit in view")],
                ),
            )]),
            viewport::viewport_zoom_to_fit,
        ),
        tool(
            "lint",
            "Check the design for accessibility and consistency issues: low text contrast, small touch targets and text, off-scale spacing and radius, colors that match a variable but are not bound, and structure hygiene. Findings are sorted by severity. A `fix` is safe to apply with lint_fix; `suggestions` change values and need judgment.",
            ("sync", "none"),
            &[],
            S::Strict(vec![
                (
                    "ids",
                    opt(described(
                        arr(S::Str),
                        "Layers to check, with their descendants (default: the current page)",
                    )),
                ),
                (
                    "preset",
                    opt_default_text(
                        described(
                            S::Pick(lint::PRESETS.to_vec()),
                            "Rule preset: recommended (default), strict, or accessibility (contrast, touch targets, text size)",
                        ),
                        "recommended",
                    ),
                ),
                (
                    "rules",
                    opt(described(
                        arr(S::Pick(lint::ALL_RULES.to_vec())),
                        "Check only these rules of the preset",
                    )),
                ),
                (
                    "limit",
                    opt_default(
                        tool_number(vec![desc("Maximum results to return (default: 30)")]),
                        30.0,
                    ),
                ),
            ]),
            lint::lint,
        ),
        tool(
            "lint_fix",
            "Apply lint fixes: bind colors to the variable they match and round geometry to whole pixels. With suggestions: true, also apply each finding’s first suggestion (snap radius and spacing to the scale, raise text to the minimum size, convert groups to frames, delete hidden layers). Returns what was applied and what remains.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                (
                    "ids",
                    opt(described(
                        arr(S::Str),
                        "Layers to check, with their descendants (default: the current page)",
                    )),
                ),
                (
                    "preset",
                    opt_default_text(
                        described(
                            S::Pick(lint::PRESETS.to_vec()),
                            "Rule preset: recommended (default), strict, or accessibility (contrast, touch targets, text size)",
                        ),
                        "recommended",
                    ),
                ),
                (
                    "rules",
                    opt(described(
                        arr(S::Pick(lint::ALL_RULES.to_vec())),
                        "Check only these rules of the preset",
                    )),
                ),
                (
                    "suggestions",
                    S::OptDefault(
                        Box::new(described(
                            S::Bool,
                            "Also apply the first suggestion of each finding",
                        )),
                        JsValue::Bool(false),
                    ),
                ),
            ]),
            lint::lint_fix,
        ),
        tool(
            "analyze_colors",
            "Analyze color palette usage across the current page. Shows frequency, variable bindings, and optionally clusters similar colors.",
            ("sync", "none"),
            &[],
            S::Strict(vec![
                (
                    "limit",
                    opt_default(
                        tool_number(vec![desc("Maximum results to return (default: 30)")]),
                        30.0,
                    ),
                ),
                (
                    "show_similar",
                    opt(described(
                        S::Bool,
                        "Include similar-color clusters for potential merging",
                    )),
                ),
                (
                    "threshold",
                    opt(tool_number(vec![desc(
                        "Distance threshold for clustering (0-50, default: 15)",
                    )])),
                ),
            ]),
            analyze::analyze_colors,
        ),
        tool(
            "analyze_typography",
            "Analyze typography usage across the current page. Shows font families, sizes, weights, and their frequencies.",
            ("sync", "none"),
            &[],
            S::Strict(vec![
                (
                    "limit",
                    opt_default(
                        tool_number(vec![desc("Maximum results to return (default: 30)")]),
                        30.0,
                    ),
                ),
                (
                    "group_by",
                    opt(described(
                        S::Pick(vec!["family", "size", "weight"]),
                        "Group results by a property",
                    )),
                ),
            ]),
            analyze::analyze_typography,
        ),
        tool(
            "token_drift",
            "Compare design tokens in code with the document variables, without changing anything. Pass the stylesheets (CSS custom properties, Tailwind v4 @theme, shadcn/ui :root/.dark) or W3C design token files. Each finding names the collection, variable, and mode, the value in code and on the canvas, and its kind: code (changed in code since the last sync), canvas (changed on the canvas), conflict (changed on both, or never synced), added (new in code), missing (gone from code), or deleted (deleted on the canvas while the code still has it). With include_layers it also lists layers on the current page that use a raw color, radius, spacing, or font size a token holds without being bound to it.",
            ("async", "none"),
            &[],
            S::Strict(vec![
                (
                    "files",
                    pipe(
                        arr(S::Strict(vec![
                            ("path", described(S::Str, "File path")),
                            ("text", described(S::Str, "File text")),
                        ])),
                        vec![
                            act(Act::MinLen(1.0)),
                            desc("The linked code, each file with its path and text: stylesheets with CSS custom properties or a Tailwind v4 @theme (and components.json), or W3C design token JSON files"),
                        ],
                    ),
                ),
                (
                    "include_layers",
                    opt_default_value(
                        described(S::Bool, "Also list layers on the current page with raw values a token holds"),
                        JsValue::Bool(false),
                    ),
                ),
                (
                    "limit",
                    opt_default(
                        tool_number(vec![desc("Maximum results to return (default: 30)")]),
                        30.0,
                    ),
                ),
            ]),
            token_sync::token_drift,
        ),
        tool(
            "sync_tokens",
            "Bring design tokens from code into the document variables and remember the link, so later syncs and token_drift know which side changed. Pass the same files as token_drift. Values changed only in code and tokens new in code always come in. A token changed on the canvas or on both sides follows conflicts: skip (default) leaves it as it is for a person to review, code takes the value in code, canvas keeps the canvas value. Tokens gone from code keep their variables. Returns how many tokens came in and what was left.",
            ("async", "document"),
            &[],
            S::Strict(vec![
                (
                    "files",
                    pipe(
                        arr(S::Strict(vec![
                            ("path", described(S::Str, "File path")),
                            ("text", described(S::Str, "File text")),
                        ])),
                        vec![
                            act(Act::MinLen(1.0)),
                            desc("The linked code, each file with its path and text: stylesheets with CSS custom properties or a Tailwind v4 @theme (and components.json), or W3C design token JSON files"),
                        ],
                    ),
                ),
                (
                    "conflicts",
                    opt_default_text(
                        described(
                            S::Pick(vec!["skip", "code", "canvas"]),
                            "What a token changed on the canvas or on both sides takes (default skip)",
                        ),
                        "skip",
                    ),
                ),
                (
                    "limit",
                    opt_default(
                        tool_number(vec![desc("Maximum results to return (default: 30)")]),
                        30.0,
                    ),
                ),
            ]),
            token_sync::sync_tokens,
        ),
        tool(
            "render",
            "Render JSX to design nodes. Draw a shape of your own as one layer with <Vector d=\"M2 12 L22 12\" stroke=\"#000\" />, styled like any layer; inline <svg> is for artwork copied from elsewhere and draws its shapes, without its text. Use replace_id to replace a placeholder while preserving its position.",
            ("async", "document"),
            &[],
            S::Strict(vec![
                (
                    "replace_id",
                    opt(described(
                        S::Str,
                        "Node ID to replace \u{2014} new node takes its position in parent, old node is deleted",
                    )),
                ),
                (
                    "parent_id",
                    opt(described(S::Str, "Parent node ID to render into")),
                ),
                (
                    "insert_index",
                    opt(tool_number(vec![desc(
                        "Position among siblings (0 = first child). Omit to append at end.",
                    )])),
                ),
                (
                    "x",
                    opt(tool_number(vec![desc("X position of the root node")])),
                ),
                (
                    "y",
                    opt(tool_number(vec![desc("Y position of the root node")])),
                ),
                ("jsx", described(S::Str, "JSX string to render")),
            ]),
            render::render,
        ),
        tool(
            "set_text",
            "Set text content of a text node.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                ("text", described(S::Str, "Text content")),
            ]),
            text_edit::set_text,
        ),
    ];
    all.extend(super::table_c::tools());
    all
}
