//! The tool table (`tools/registry/`): each tool's metadata, input schema and body.

use js_value::JsValue;

use super::host::Host;
use super::read;
use super::shape::{Act, S, act, arr, desc, described, empty, opt, pipe, string_list, tool_number};
use super::structure;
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
        if let Some(content) = self.content {
            fields.push(("content", s(content)));
        }
        obj(fields)
    }
}

fn tool(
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
        input,
        run,
    }
}

/// `nodeIdInputSchema`.
fn node_id() -> S {
    described(S::Str, "Node ID")
}

/// `nodeInputSchema`.
fn node_input() -> S {
    S::Strict(vec![("id", node_id())])
}

/// `nodeTraversalInput(depthDescription)`.
fn traversal(depth: &str) -> S {
    S::Strict(vec![
        ("id", node_id()),
        ("depth", opt(tool_number(vec![desc(depth)]))),
    ])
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
    vec![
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
    ]
}
