//! The tools lane E10c added to the registry (`tools/registry/`): slots, connectors, vectors,
//! styles, then the variables and the JSX tools.

use js_value::{JsObject, JsValue};

use super::create;
use super::fill;
use super::font_tools;
use super::fonts;
use super::jsx;
use super::shape::{
    Act, S, act, arr, desc, described, empty, nullable, opt, opt_default, opt_default_text, pipe,
    tool_number,
};
use super::slots;
use super::style;
use super::table::{Tool, node_id, node_input, tool};
use super::text;
use super::text_edit;
use super::variables;
use super::vector;
use super::xpath;

/// `positionInputs`.
fn position_inputs() -> Vec<(&'static str, S)> {
    vec![
        (
            "x",
            tool_number(vec![desc("X position in the parent, or on the page")]),
        ),
        (
            "y",
            tool_number(vec![desc("Y position in the parent, or on the page")]),
        ),
    ]
}

/// `childLimit(minimum, description)`.
fn child_limit(minimum: f64, text: &str) -> S {
    opt(nullable(tool_number(vec![
        act(Act::Integer),
        act(Act::MinVal(minimum)),
        desc(text),
    ])))
}

/// `endInput(label)` of `create_connector`.
fn connector_end(label: &str) -> S {
    S::OptDefault(
        Box::new(S::Strict(vec![
            (
                "id",
                opt(described(
                    S::Str,
                    &format!("Node ID the {label} attaches to"),
                )),
            ),
            (
                "magnet",
                opt(described(
                    S::Pick(vec!["AUTO", "TOP", "RIGHT", "BOTTOM", "LEFT", "CENTER"]),
                    "Side it attaches by; AUTO picks the nearest. Straight lines use CENTER",
                )),
            ),
            ("x", opt(tool_number(vec![desc("Page X of a free end")]))),
            ("y", opt(tool_number(vec![desc("Page Y of a free end")]))),
        ])),
        JsValue::Object(JsObject::new()),
    )
}

/// `v.picklist(['COLOR', 'FLOAT', 'STRING', 'BOOLEAN'])`.
fn variable_types() -> S {
    S::Pick(vec!["COLOR", "FLOAT", "STRING", "BOOLEAN"])
}

const CAPS: [&str; 6] = [
    "NONE",
    "ARROW_LINES",
    "ARROW_EQUILATERAL",
    "TRIANGLE_FILLED",
    "DIAMOND_FILLED",
    "CIRCLE_FILLED",
];

pub fn tools() -> Vec<Tool> {
    vec![
        tool(
            "expose_instance_swap",
            "Expose nested instances as an instance-swap slot on their component.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                (
                    "instance_ids",
                    pipe(
                        arr(S::Str),
                        vec![act(Act::MinLen(1.0)), desc("Instance node IDs")],
                    ),
                ),
                (
                    "candidate_ids",
                    pipe(
                        arr(S::Str),
                        vec![act(Act::MinLen(1.0)), desc("Candidate component node IDs")],
                    ),
                ),
                ("property_name", opt(described(S::Str, "Property name"))),
            ]),
            slots::expose_instance_swap,
        ),
        tool(
            "create_slot",
            "Make a frame inside a main component a slot, as Create slot does: instances can then hold their own content in it, and a behaviour can bind it as a part. preferred_ids suggests the components that belong in it (a table slot takes table rows), which get_components lists and the Add instances menu offers first; preferred_only allows nothing else. Returns the slot name. On a frame that is already a slot, sets its preferred components and limits; null clears a limit.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                ("id", described(S::Str, "Frame ID inside a main component")),
                (
                    "preferred_ids",
                    opt(described(
                        arr(S::Str),
                        "Component or component set IDs suggested for the slot, replacing any set",
                    )),
                ),
                (
                    "preferred_only",
                    opt(described(
                        S::Bool,
                        "Allow only instances of the preferred components",
                    )),
                ),
                (
                    "min_children",
                    child_limit(0.0, "Fewest layers the slot takes, or null for no limit"),
                ),
                (
                    "max_children",
                    child_limit(1.0, "Most layers the slot takes, or null for no limit"),
                ),
            ]),
            slots::create_slot,
        ),
        tool(
            "create_vector",
            "Create a vector node from SVG path data or a VectorNetwork.",
            ("sync", "document"),
            &[],
            S::Strict({
                let mut entries = position_inputs();
                entries.extend([
                    ("name", opt(described(S::Str, "Node name"))),
                    (
                        "path",
                        opt(described(
                            S::Str,
                            "SVG path data (preferred, e.g. \"M0 0 L100 0 L50 80 Z\") or VectorNetwork JSON, e.g. {\"vertices\":[{\"x\":0,\"y\":0},{\"x\":10,\"y\":0}],\"segments\":[{\"start\":0,\"end\":1}],\"regions\":[]}",
                        )),
                    ),
                    ("fill", opt(described(S::Str, "Fill color (hex)"))),
                    ("stroke", opt(described(S::Str, "Stroke color (hex)"))),
                    (
                        "stroke_weight",
                        opt(tool_number(vec![desc("Stroke weight")])),
                    ),
                    ("parent_id", opt(described(S::Str, "Parent node ID"))),
                ]);
                entries
            }),
            vector::create_vector,
        ),
        tool(
            "create_connector",
            "Create a FigJam-style connector between two layers, or from or to a point on the page. A connector follows the layers it joins as they move and is deleted with them. Give each end a node id (and optionally a magnet side), or x/y for a free end.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                ("start", connector_end("start")),
                ("end", connector_end("end")),
                (
                    "line_type",
                    opt(described(
                        S::Pick(vec!["ELBOWED", "STRAIGHT", "CURVED"]),
                        "Path shape",
                    )),
                ),
                (
                    "start_cap",
                    opt(described(S::Pick(CAPS.to_vec()), "Cap at the start")),
                ),
                (
                    "end_cap",
                    opt(described(
                        S::Pick(CAPS.to_vec()),
                        "Cap at the end; an arrow by default",
                    )),
                ),
                ("label", opt(described(S::Str, "Text on the line"))),
                ("name", opt(described(S::Str, "Layer name"))),
            ]),
            create::create_connector,
        ),
        tool(
            "path_get",
            "Get vector path data of a node.",
            ("sync", "none"),
            &[("webmcp", false)],
            node_input(),
            vector::path_get,
        ),
        tool(
            "path_set",
            "Set vector path data on a node. Provide a VectorNetwork JSON.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                ("path", described(S::Str, "VectorNetwork JSON")),
            ]),
            vector::path_set,
        ),
        tool(
            "path_scale",
            "Scale vector path from center.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                (
                    "factor",
                    tool_number(vec![desc("Scale factor (e.g. 2 for double)")]),
                ),
            ]),
            vector::path_scale,
        ),
        tool(
            "path_flip",
            "Flip vector path horizontally or vertically.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                (
                    "axis",
                    described(S::Pick(vec!["horizontal", "vertical"]), "Flip axis"),
                ),
            ]),
            vector::path_flip,
        ),
        tool(
            "path_move",
            "Move all path points by an offset.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                ("dx", tool_number(vec![desc("X offset")])),
                ("dy", tool_number(vec![desc("Y offset")])),
            ]),
            vector::path_move,
        ),
        tool(
            "get_style",
            "Curated visual directions (style archetypes) to design in: palette by role, font pairing, type scale, radii, spacing, borders, elevation, and written guidance on layout, imagery, components, and what to avoid. Call it before designing something new without an existing look, or when the user asks for a style, mood, or restyle. Without an id it lists the directions, best match first when a query describes the request (e.g. \"calm health app\", \"dark crypto dashboard\"); with an id it returns that direction in full with how to apply it.",
            ("sync", "none"),
            &[],
            S::Strict(vec![
                (
                    "id",
                    opt(described(
                        S::Pick(style::STYLE_IDS.to_vec()),
                        "Direction to return in full",
                    )),
                ),
                (
                    "query",
                    opt(described(
                        S::Str,
                        "Words describing the product, audience, or mood, to rank the list by",
                    )),
                ),
                (
                    "appearance",
                    opt(described(
                        S::Pick(vec!["light", "dark"]),
                        "List only light or only dark directions",
                    )),
                ),
            ]),
            style::get_style,
        ),
        tool(
            "list_variables",
            "List all design variables (colors, numbers, strings, booleans).",
            ("sync", "none"),
            &[],
            S::Strict(vec![(
                "type",
                opt(described(variable_types(), "Filter by variable type")),
            )]),
            variables::list_variables,
        ),
        tool(
            "get_variable",
            "Get a variable by ID.",
            ("sync", "none"),
            &[],
            S::Strict(vec![("id", described(S::Str, "Variable ID"))]),
            variables::get_variable,
        ),
        tool(
            "find_variables",
            "Find variables by name pattern.",
            ("sync", "none"),
            &[],
            S::Strict(vec![
                (
                    "query",
                    described(S::Str, "Name substring (case-insensitive)"),
                ),
                ("type", opt(described(variable_types(), "Filter by type"))),
            ]),
            variables::find_variables,
        ),
        tool(
            "list_collections",
            "List all variable collections.",
            ("sync", "none"),
            &[],
            empty(),
            variables::list_collections,
        ),
        tool(
            "get_collection",
            "Get a variable collection by ID.",
            ("sync", "none"),
            &[("webmcp", false)],
            S::Strict(vec![("id", described(S::Str, "Collection ID"))]),
            variables::get_collection,
        ),
        tool(
            "create_collection",
            "Create a new variable collection.",
            ("sync", "document"),
            &[],
            S::Strict(vec![("name", described(S::Str, "Collection name"))]),
            variables::create_collection,
        ),
        tool(
            "delete_collection",
            "Delete a variable collection and all its variables.",
            ("sync", "document"),
            &[],
            S::Strict(vec![("id", described(S::Str, "Collection ID"))]),
            variables::delete_collection,
        ),
        tool(
            "create_variable",
            "Create a new variable in a collection.",
            ("sync", "document"),
            &[],
            S::Strict(vec![
                ("name", described(S::Str, "Variable name")),
                ("type", described(variable_types(), "Variable type")),
                ("collection_id", described(S::Str, "Collection ID")),
                (
                    "value",
                    opt(described(
                        S::Str,
                        "Initial value (hex for COLOR, number for FLOAT, etc.)",
                    )),
                ),
            ]),
            variables::create_variable,
        ),
        tool(
            "set_variable",
            "Set the value of a variable for a specific mode.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", described(S::Str, "Variable ID")),
                ("mode", described(S::Str, "Mode ID")),
                (
                    "value",
                    described(S::Str, "Value (hex for COLOR, number for FLOAT, etc.)"),
                ),
            ]),
            variables::set_variable,
        ),
        tool(
            "delete_variable",
            "Delete a variable.",
            ("sync", "document"),
            &[],
            S::Strict(vec![("id", described(S::Str, "Variable ID"))]),
            variables::delete_variable,
        ),
        tool(
            "bind_variable",
            "Bind a variable to a node property. For fills/strokes color bindings use indexed format like \"fills/0/color\". Effects: \"effects/<i>/radius\", \"effects/<i>/spread\", \"effects/<i>/x\", \"effects/<i>/y\", \"effects/<i>/color\". Layout grids: \"layoutGrids/<i>/numSections\", \"layoutGrids/<i>/offset\", \"layoutGrids/<i>/sectionSize\", \"layoutGrids/<i>/gutterSize\".",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("node_id", node_id()),
                (
                    "field",
                    described(
                        S::Str,
                        "Property field path. For fills/strokes use indexed format: \"fills/0/color\", \"strokes/0/color\". For FLOAT scalars: \"opacity\", \"width\", \"height\", \"cornerRadius\", \"fontSize\", \"letterSpacing\", \"lineHeight\", \"itemSpacing\", \"strokeWeight\", \"paddingLeft/Right/Top/Bottom\", \"counterAxisSpacing\", \"rotation\", \"x\", \"y\", \"minWidth\", \"maxWidth\", \"minHeight\", \"maxHeight\", \"topLeftRadius\", \"topRightRadius\", \"bottomLeftRadius\", \"bottomRightRadius\", \"borderTopWeight\", \"borderBottomWeight\", \"borderLeftWeight\", \"borderRightWeight\", \"gridRowGap\", \"gridColumnGap\". For STRING: \"fontFamily\". For STRING or FLOAT: \"text\", a number shown as text. For BOOLEAN or STRING: \"visible\", text showing the layer unless empty or \"false\", \"no\", \"off\".",
                    ),
                ),
                ("variable_id", described(S::Str, "Variable ID")),
            ]),
            variables::bind_variable,
        ),
        tool(
            "unbind_variable",
            "Remove a variable binding from a node property.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("node_id", node_id()),
                (
                    "field",
                    described(
                        S::Str,
                        "Property field path to unbind. For fills/strokes use indexed format: \"fills/0/color\", \"strokes/0/color\". For FLOAT scalars: \"opacity\", \"width\", \"height\", \"cornerRadius\", \"fontSize\", \"letterSpacing\", \"lineHeight\", \"itemSpacing\", \"strokeWeight\", \"paddingLeft/Right/Top/Bottom\", \"counterAxisSpacing\", \"rotation\", \"x\", \"y\", \"minWidth\", \"maxWidth\", \"minHeight\", \"maxHeight\", \"topLeftRadius\", \"topRightRadius\", \"bottomLeftRadius\", \"bottomRightRadius\", \"borderTopWeight\", \"borderBottomWeight\", \"borderLeftWeight\", \"borderRightWeight\", \"gridRowGap\", \"gridColumnGap\", \"effects/<i>/radius\", \"effects/<i>/spread\", \"effects/<i>/x\", \"effects/<i>/y\", \"effects/<i>/color\", \"layoutGrids/<i>/numSections\", \"layoutGrids/<i>/offset\", \"layoutGrids/<i>/sectionSize\", \"layoutGrids/<i>/gutterSize\". Text: \"text\", \"fontFamily\". Visibility: \"visible\".",
                    ),
                ),
            ]),
            variables::unbind_variable,
        ),
        tool(
            "set_fill",
            "Set fill on a node. Solid: color=\"#ff0000\" (rgba() and color(display-p3 … / a) keep their alpha). A token by name: color=\"var(--color/brand)\" paints its colour and binds the fill. Direction gradient: gradient=\"top-bottom\" or \"left-right\" with color (start) and color_end (end). A CSS gradient string from get_css, such as gradient=\"linear-gradient(180deg, #FF0000 0%, #0000FF 100%)\" or gradient=\"diamond-gradient(#FF0000, #0000FF)\", carries its own colours; gradient stops take colours, not tokens.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                (
                    "color",
                    opt(described(
                        S::Str,
                        "Color (hex, rgba(), or color(display-p3 …)).",
                    )),
                ),
                (
                    "color_end",
                    opt(described(S::Str, "End color for a direction gradient")),
                ),
                (
                    "gradient",
                    opt(S::Union(vec![
                        described(
                            S::Pick(vec!["top-bottom", "bottom-top", "left-right", "right-left"]),
                            "Gradient direction",
                        ),
                        described(
                            S::Str,
                            "A CSS gradient string from get_css, e.g. linear-gradient(180deg, …)",
                        ),
                    ])),
                ),
            ]),
            fill::set_fill,
        ),
        tool(
            "set_stroke",
            "Set the stroke (border) of a node.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                ("color", described(S::Str, "Stroke color (hex)")),
                (
                    "weight",
                    opt_default(
                        tool_number(vec![act(Act::MinVal(0.1)), desc("Stroke weight")]),
                        1.0,
                    ),
                ),
                (
                    "align",
                    opt_default_text(
                        described(
                            S::Pick(vec!["INSIDE", "CENTER", "OUTSIDE"]),
                            "Stroke alignment",
                        ),
                        "INSIDE",
                    ),
                ),
            ]),
            fill::set_stroke,
        ),
        {
            let mut image = tool(
                "set_image_fill",
                "Set an image fill on a node from base64-encoded image data or an image URL (http, https, or data). A URL is fetched as figma.createImageAsync fetches it, up to 64 MB.",
                ("async", "document"),
                &[],
                S::Strict(vec![
                    ("id", node_id()),
                    (
                        "image_data",
                        opt(described(
                            S::Str,
                            "Base64-encoded image bytes (PNG, JPEG, or WEBP)",
                        )),
                    ),
                    (
                        "url",
                        opt(pipe(
                            S::Str,
                            vec![
                                act(Act::NonEmpty),
                                desc(
                                    "Image URL to fetch (http, https, or data), instead of image_data",
                                ),
                            ],
                        )),
                    ),
                    (
                        "scale_mode",
                        opt_default_text(
                            described(
                                S::Pick(vec!["FILL", "FIT", "CROP", "TILE", "STRETCH"]),
                                "Image scale mode. STRETCH stretches the whole image to the layer, ignoring its aspect ratio, as the Stretch mode of the image fill panel does.",
                            ),
                            "FILL",
                        ),
                    ),
                ]),
                fill::set_image_fill,
            );
            image.declared_capabilities = Some(vec!["document:write", "network:access"]);
            image
        },
        tool(
            "get_jsx",
            "Get JSX representation of a node and its children. Compact round-trip format \u{2014} same syntax as the render tool.",
            ("sync", "none"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                (
                    "path",
                    opt(described(
                        S::Str,
                        "Write JSX to this path instead of returning it (requires PAIRDRAW_MCP_ROOT)",
                    )),
                ),
            ]),
            jsx::get_jsx,
        ),
        tool(
            "diff_jsx",
            "Structural diff between two nodes in JSX format. Shows added/removed children, changed props.",
            ("sync", "none"),
            &[],
            S::Strict(vec![
                ("from", described(S::Str, "Source node ID")),
                ("to", described(S::Str, "Target node ID")),
            ]),
            jsx::diff_jsx,
        ),
        tool(
            "query_nodes",
            "Query nodes using XPath selectors. Returns id, name, and type, plus text for TEXT nodes. Node types are element names (FRAME, TEXT, RECTANGLE, ELLIPSE, etc.). Attributes: id, name, width, height, x, y, visible, opacity, cornerRadius, fontSize, fontFamily, fontWeight, layoutMode, itemSpacing, paddingTop/Right/Bottom/Left, strokeWeight, rotation, locked, blendMode, text, lineHeight, letterSpacing.\n\nExamples:\n//FRAME \u{2014} all frames\n//FRAME[@width < 300] \u{2014} frames narrower than 300px\n//COMPONENT[starts-with(@name, 'Button')] \u{2014} components starting with \"Button\"\n//SECTION/FRAME \u{2014} direct frame children of sections\n//SECTION//TEXT \u{2014} all text nodes inside sections\n//*[@cornerRadius > 0] \u{2014} any node with corner radius\n//TEXT[contains(@text, 'Hello')] \u{2014} text nodes containing \"Hello\"\n//*[@id='1:2']//TEXT[not(ancestor-or-self::*[@visible='false'])] \u{2014} visible text inside a frame, in layer order",
            ("async", "none"),
            &[("webmcp", false)],
            S::Strict(vec![
                ("selector", described(S::Str, "XPath selector")),
                (
                    "page",
                    opt(described(S::Str, "Page name (default: current page)")),
                ),
                (
                    "limit",
                    opt(tool_number(vec![desc("Max results (default: 1000)")])),
                ),
            ]),
            xpath::query_nodes,
        ),
        tool(
            "get_font_status",
            "Report whether fonts used on the current page are faithfully available. Returns requested faces, their loaded source, active substitutions, why an installed face could not be loaded, and affected nodes.",
            ("sync", "none"),
            &[("webmcp", false)],
            S::Strict(Vec::new()),
            fonts::get_font_status,
        ),
        tool(
            "list_fonts",
            "List fonts used in the current page as families with their weights. Pass scope \"document\" for every face used anywhere in the document, with whether the host has it and how many text layers use it, missing faces first; use replace_fonts to swap one for an available face.",
            ("sync", "none"),
            &[("webmcp", false)],
            S::Strict(vec![
                (
                    "family",
                    opt(described(S::Str, "Filter by family name (substring)")),
                ),
                (
                    "scope",
                    opt(described(
                        S::Pick(vec!["page", "document"]),
                        "page (default): families and weights of the current page. document: every face across the document with missing and layerCount",
                    )),
                ),
            ]),
            fonts::list_fonts,
        ),
        tool(
            "list_available_fonts",
            "List font families the host can render: installed, bundled, and online families. Use this to discover what fonts are available to set on a text node \u{2014} distinct from list_fonts which only reports families currently used in the page.",
            ("async", "none"),
            &[("webmcp", false)],
            S::Strict(vec![(
                "family",
                opt(described(
                    S::Str,
                    "Filter by family name (substring, case-insensitive)",
                )),
            )]),
            fonts::list_available_fonts,
        ),
        tool(
            "set_text_properties",
            "Set text layout properties: alignment, auto-resize, text case, decoration, truncation, OpenType features, and a link for the whole text.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", described(S::Str, "Text node ID")),
                (
                    "align_horizontal",
                    opt(described(
                        S::Pick(vec!["LEFT", "CENTER", "RIGHT", "JUSTIFIED"]),
                        "Horizontal text alignment",
                    )),
                ),
                (
                    "align_vertical",
                    opt(described(
                        S::Pick(vec!["TOP", "CENTER", "BOTTOM"]),
                        "Vertical text alignment",
                    )),
                ),
                (
                    "auto_resize",
                    opt(described(
                        S::Pick(vec!["NONE", "WIDTH_AND_HEIGHT", "HEIGHT", "TRUNCATE"]),
                        "Text auto-resize mode",
                    )),
                ),
                (
                    "direction",
                    opt(described(
                        S::Pick(vec!["AUTO", "LTR", "RTL"]),
                        "Text direction",
                    )),
                ),
                (
                    "text_decoration",
                    opt(described(
                        S::Pick(vec!["NONE", "UNDERLINE", "STRIKETHROUGH"]),
                        "Text decoration",
                    )),
                ),
                (
                    "hyperlink",
                    opt(described(
                        nullable(S::Str),
                        "Link the text opens: an http(s) or mailto address (\"example.com\" becomes https://example.com, \"hi@example.com\" becomes mailto:). null or \"\" removes the link. Links are not underlined automatically; set text_decoration for that.",
                    )),
                ),
                (
                    "font_features",
                    opt(described(
                        S::ObjectWithRest(Box::new(S::Bool)),
                        "OpenType feature toggles by four-letter tag (e.g. {\"TNUM\": true, \"LIGA\": false, \"SS02\": true}); tags left out keep their state. Only features the font has take effect.",
                    )),
                ),
            ]),
            text::set_text_properties,
        ),
        tool(
            "set_font",
            "Set font properties of a text node.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                ("family", opt(described(S::Str, "Font family name"))),
                (
                    "size",
                    opt(tool_number(vec![act(Act::MinVal(1.0)), desc("Font size")])),
                ),
                (
                    "style",
                    opt(described(
                        S::Str,
                        "Font style (e.g. \"Bold\", \"Regular\", \"Bold Italic\")",
                    )),
                ),
                (
                    "variations",
                    opt(described(
                        S::ObjectWithRest(Box::new(S::Num)),
                        "Variable font axis values by OpenType tag (e.g. {\"wght\": 550, \"wdth\": 75}); axes left out keep the style's values. Without a style, the nearest named style is picked.",
                    )),
                ),
            ]),
            font_tools::set_font,
        ),
        tool(
            "set_font_range",
            "Set font properties, OpenType features, color, or a link for a text range.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                (
                    "start",
                    tool_number(vec![
                        act(Act::Integer),
                        act(Act::MinVal(0.0)),
                        desc("Start character index, in UTF-16 code units"),
                    ]),
                ),
                (
                    "end",
                    tool_number(vec![
                        act(Act::Integer),
                        act(Act::MinVal(0.0)),
                        desc("End character index, in UTF-16 code units"),
                    ]),
                ),
                ("family", opt(described(S::Str, "Font family name"))),
                (
                    "size",
                    opt(tool_number(vec![act(Act::MinVal(1.0)), desc("Font size")])),
                ),
                ("style", opt(described(S::Str, "Font style"))),
                (
                    "variations",
                    opt(described(
                        S::ObjectWithRest(Box::new(S::Num)),
                        "Variable font axis values by OpenType tag (e.g. {\"wght\": 550, \"wdth\": 75}); axes left out keep the style's values. Without a style, the nearest named style is picked.",
                    )),
                ),
                (
                    "font_features",
                    opt(described(
                        S::ObjectWithRest(Box::new(S::Bool)),
                        "OpenType feature toggles by four-letter tag (e.g. {\"TNUM\": true, \"LIGA\": false, \"SS02\": true}); tags left out keep their state. Only features the font has take effect.",
                    )),
                ),
                ("color", opt(described(S::Str, "Text color (hex)"))),
                (
                    "hyperlink",
                    opt(described(
                        nullable(S::Str),
                        "Link the text opens: an http(s) or mailto address (\"example.com\" becomes https://example.com, \"hi@example.com\" becomes mailto:). null or \"\" removes the link. Links are not underlined automatically; set text_decoration for that.",
                    )),
                ),
            ]),
            font_tools::set_font_range,
        ),
        tool(
            "set_text_range_style",
            "Set line height, letter spacing, text case, or decoration for a character range. Indices are UTF-16 code units, as the editor's text ranges are.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                (
                    "start",
                    tool_number(vec![
                        act(Act::Integer),
                        act(Act::MinVal(0.0)),
                        desc("Start index, in UTF-16 code units"),
                    ]),
                ),
                (
                    "end",
                    tool_number(vec![
                        act(Act::Integer),
                        act(Act::MinVal(0.0)),
                        desc("End index, in UTF-16 code units"),
                    ]),
                ),
                (
                    "line_height",
                    opt(tool_number(vec![
                        act(Act::MinVal(0.0)),
                        desc("Line height in pixels"),
                    ])),
                ),
                (
                    "letter_spacing",
                    opt(tool_number(vec![desc("Letter spacing in pixels")])),
                ),
                (
                    "text_case",
                    opt(described(
                        S::Pick(vec!["ORIGINAL", "UPPER", "LOWER", "TITLE"]),
                        "Letter case in the range",
                    )),
                ),
                (
                    "text_decoration",
                    opt(described(
                        S::Pick(vec!["NONE", "UNDERLINE", "STRIKETHROUGH"]),
                        "Decoration in the range",
                    )),
                ),
            ]),
            font_tools::set_text_range_style,
        ),
        tool(
            "set_text_resize",
            "Set text auto-resize mode.",
            ("sync", "properties"),
            &[],
            S::Strict(vec![
                ("id", node_id()),
                (
                    "mode",
                    described(
                        S::Pick(vec!["NONE", "WIDTH_AND_HEIGHT", "HEIGHT", "TRUNCATE"]),
                        "Resize mode",
                    ),
                ),
            ]),
            text_edit::set_text_resize,
        ),
        tool(
            "replace_fonts",
            "Replace font faces everywhere in the document: text layers, character runs, and text styles. Other faces keep their runs. One undoable step. Run list_fonts with scope \"document\" first to see the faces in use and which are missing.",
            ("sync", "document"),
            &[("webmcp", false)],
            S::Strict(vec![(
                "replacements",
                pipe(
                    arr(S::Strict(vec![
                        (
                            "from",
                            S::Strict(vec![
                                (
                                    "family",
                                    described(
                                        S::Str,
                                        "Font family, as list_fonts or a text node names it",
                                    ),
                                ),
                                (
                                    "style",
                                    described(
                                        S::Str,
                                        "Face style, such as \"Regular\" or \"Semi Bold\"",
                                    ),
                                ),
                            ]),
                        ),
                        (
                            "to",
                            S::Strict(vec![
                                (
                                    "family",
                                    described(
                                        S::Str,
                                        "Font family, as list_fonts or a text node names it",
                                    ),
                                ),
                                (
                                    "style",
                                    described(
                                        S::Str,
                                        "Face style, such as \"Regular\" or \"Semi Bold\"",
                                    ),
                                ),
                            ]),
                        ),
                    ])),
                    vec![
                        act(Act::MinLen(1.0)),
                        desc(
                            "Faces to swap, each { from: { family, style }, to: { family, style } }. A source face may appear once.",
                        ),
                    ],
                ),
            )]),
            font_tools::replace_fonts,
        ),
    ]
}
