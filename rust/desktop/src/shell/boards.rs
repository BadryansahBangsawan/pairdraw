//! The board sections of the Design panel: sticky notes, shapes with text and connectors
//! (`packages/vue/src/controls/{sticky,shape-with-text,connector}`, `components/figjam`,
//! `components/shapes`). The edits are `core_editor::e5`'s.

use std::cell::RefCell;
use std::rc::Rc;

use scene_graph::scene::connectors::connector_line_style;
use scene_graph::scene::figjam::{
    fig_jam_color, fig_jam_color_name, fig_jam_color_names, fig_jam_fill_mode, fig_jam_line_style,
    fig_jam_text_size, fig_jam_typeface, fig_jam_typeface_fields,
};
use scene_graph::scene::sticky::sticky_color;
use scene_graph::types::{
    Color, ConnectorLineType, JsString, SceneNode, ShapeWithTextType, StrokeCap,
};
use slint::{ComponentHandle as _, Image, SharedString};

use super::layer_icons::shape_kind_icon;
use super::panels::{hex, kind, selected_nodes, slint_color, sync_rows};
use super::{Shell, text_or};
use crate::{App, BoardSelectData, BoardShapeData, BoardSwatchData, Boards, MainWindow, Panels};

/// `STICKY_COLORS`' names, in its order.
const STICKY_COLORS: [&str; 10] = [
    "white", "gray", "red", "orange", "yellow", "green", "teal", "blue", "violet", "pink",
];
const TEXT_SIZES: [(&str, &str, &str); 5] = [
    ("small", "textSmall", "Small"),
    ("medium", "textMedium", "Medium"),
    ("large", "textLarge", "Large"),
    ("extraLarge", "textExtraLarge", "Extra large"),
    ("huge", "textHuge", "Huge"),
];
const TYPEFACES: [(&str, &str, &str); 4] = [
    ("simple", "typefaceSimple", "Simple"),
    ("bookish", "typefaceBookish", "Bookish"),
    ("technical", "typefaceTechnical", "Technical"),
    ("scribbled", "typefaceScribbled", "Scribbled"),
];
const ROUTES: [(ConnectorLineType, &str, &str); 3] = [
    (ConnectorLineType::Elbowed, "connectorElbowed", "Elbowed"),
    (ConnectorLineType::Straight, "connectorStraight", "Straight"),
    (ConnectorLineType::Curved, "connectorCurved", "Curved"),
];
/// The caps FigJam offers at a connector's ends.
const CAPS: [(StrokeCap, &str, &str); 6] = [
    (StrokeCap::None, "strokeCapNone", "None"),
    (StrokeCap::ArrowLines, "strokeCapArrowLines", "Line arrow"),
    (
        StrokeCap::ArrowEquilateral,
        "strokeCapArrowEquilateral",
        "Triangle arrow",
    ),
    (
        StrokeCap::TriangleFilled,
        "strokeCapTriangleFilled",
        "Reversed triangle",
    ),
    (
        StrokeCap::DiamondFilled,
        "strokeCapDiamondFilled",
        "Diamond arrow",
    ),
    (
        StrokeCap::CircleFilled,
        "strokeCapCircleFilled",
        "Circle arrow",
    ),
];
/// `CONNECTOR_THICK_STROKE_WEIGHT`.
const THICK: f64 = 8.0;
/// A shape kind with its message and the English of it.
type ShapeName = (ShapeWithTextType, &'static str, &'static str);
/// `SHAPE_WITH_TEXT_GROUPS`, each kind with its message.
const SHAPES: [(&str, &str, &[ShapeName]); 2] = {
    use ShapeWithTextType as S;
    [
        (
            "basic",
            "Basic",
            &[
                (S::Square, "square", "Square"),
                (S::Ellipse, "ellipse", "Ellipse"),
                (S::Diamond, "diamond", "Diamond"),
                (S::TriangleUp, "triangleUp", "Triangle"),
                (
                    S::TriangleDown,
                    "triangleDown",
                    "Downward-pointing triangle",
                ),
                (S::RoundedRectangle, "roundedRectangle", "Rounded rectangle"),
                (S::Pentagon, "pentagon", "Pentagon"),
                (S::Octagon, "octagon", "Octagon"),
                (S::Plus, "plus", "Plus"),
                (S::ArrowLeft, "arrowLeft", "Left arrow"),
                (S::ArrowRight, "arrowRight", "Right arrow"),
                (S::Chevron, "chevron", "Chevron"),
                (S::Star, "star", "Star"),
                (S::SpeechBubble, "speechBubble", "Speech bubble"),
            ],
        ),
        (
            "flowchart",
            "Flowchart",
            &[
                (
                    S::ParallelogramRight,
                    "parallelogramRight",
                    "Right-leaning parallelogram",
                ),
                (
                    S::ParallelogramLeft,
                    "parallelogramLeft",
                    "Left-leaning parallelogram",
                ),
                (S::EngDatabase, "engDatabase", "Cylinder"),
                (S::EngQueue, "engQueue", "Horizontal cylinder"),
                (S::EngFile, "engFile", "File"),
                (S::EngFolder, "engFolder", "Folder"),
                (S::DocumentSingle, "documentSingle", "Document"),
                (
                    S::DocumentMultiple,
                    "documentMultiple",
                    "Multiple documents",
                ),
                (
                    S::PredefinedProcess,
                    "predefinedProcess",
                    "Predefined process",
                ),
                (S::Shield, "shield", "Shield"),
                (S::Trapezoid, "trapezoid", "Trapezoid"),
                (S::ManualInput, "manualInput", "Manual input"),
                (S::Hexagon, "hexagon", "Hexagon"),
                (S::InternalStorage, "internalStorage", "Internal storage"),
                (S::Or, "or", "Or"),
                (S::SummingJunction, "summingJunction", "Summing junction"),
            ],
        ),
    ]
};
/// The grid (`grid-cols-8 gap-0.5` in 272px), a group's label and the space between groups.
const COLUMNS: usize = 8;
const CELL: f32 = 34.25;
const HEADING: f32 = 25.0;
const GROUP_GAP: f32 = 8.0;

/// The state of the shape picker.
#[derive(Default)]
pub struct BoardsUiState {
    query: String,
    /// The rows of the grid as shown, by kind.
    grid: Vec<Vec<ShapeWithTextType>>,
    highlighted: Option<ShapeWithTextType>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Board {
    Sticky,
    Shape,
    Connector,
}

/// The board layers the selection is made of, when it is of one kind only.
fn board_of(nodes: &[SceneNode]) -> Option<Board> {
    let first = match nodes.first().map(kind)? {
        "STICKY" => Board::Sticky,
        "SHAPE_WITH_TEXT" => Board::Shape,
        "CONNECTOR" => Board::Connector,
        _ => return None,
    };
    nodes
        .iter()
        .all(|node| Some(kind(node)) == nodes.first().map(kind))
        .then_some(first)
}

fn icon_svg(bytes: &'static [u8]) -> Image {
    thread_local! {
        static ICONS: RefCell<Vec<(*const u8, Image)>> = const { RefCell::new(Vec::new()) };
    }
    ICONS.with(|icons| {
        let key = bytes.as_ptr();
        if let Some((_, image)) = icons.borrow().iter().find(|(known, _)| *known == key) {
            return image.clone();
        }
        let image = Image::load_from_svg_data(bytes).unwrap_or_default();
        icons.borrow_mut().push((key, image.clone()));
        image
    })
}

macro_rules! icon {
    ($name:literal) => {
        icon_svg(include_bytes!(concat!("../../ui/icons/", $name, ".svg")))
    };
}

fn route_icon(route: ConnectorLineType) -> Image {
    match route {
        ConnectorLineType::Elbowed => icon!("line-elbowed"),
        ConnectorLineType::Straight => icon!("line-straight"),
        ConnectorLineType::Curved => icon!("line-curved"),
    }
}

/// `connectorCapIcon(cap, side)`; a cap FigJam does not offer has none.
fn cap_icon(cap: StrokeCap, end: bool) -> Image {
    match (cap, end) {
        (StrokeCap::None, false) => icon!("cap-start-none"),
        (StrokeCap::None, true) => icon!("cap-end-none"),
        (StrokeCap::ArrowLines, false) => icon!("cap-start-arrow-lines"),
        (StrokeCap::ArrowLines, true) => icon!("cap-end-arrow-lines"),
        (StrokeCap::ArrowEquilateral, false) => icon!("cap-start-arrow-equilateral"),
        (StrokeCap::ArrowEquilateral, true) => icon!("cap-end-arrow-equilateral"),
        (StrokeCap::TriangleFilled, false) => icon!("cap-start-triangle-filled"),
        (StrokeCap::TriangleFilled, true) => icon!("cap-end-triangle-filled"),
        (StrokeCap::DiamondFilled, false) => icon!("cap-start-diamond-filled"),
        (StrokeCap::DiamondFilled, true) => icon!("cap-end-diamond-filled"),
        (StrokeCap::CircleFilled, false) => icon!("cap-start-circle-filled"),
        (StrokeCap::CircleFilled, true) => icon!("cap-end-circle-filled"),
        _ => Image::default(),
    }
}

/// `colorBlack` and the like, for the name of a palette colour.
fn color_label(namespace: &str, prefix: &str, name: &str) -> SharedString {
    let mut letters = name.chars();
    let key: String = prefix
        .chars()
        .chain(letters.next().into_iter().flat_map(char::to_uppercase))
        .chain(letters)
        .collect();
    // `lightGray` reads "Light gray".
    let mut spoken = String::new();
    for (index, letter) in name.chars().enumerate() {
        if index == 0 {
            spoken.extend(letter.to_uppercase());
        } else if letter.is_uppercase() {
            spoken.push(' ');
            spoken.extend(letter.to_lowercase());
        } else {
            spoken.push(letter);
        }
    }
    text_or(namespace, &key, &spoken).into()
}

fn palette(chosen: Option<&str>, none: Option<(String, bool)>) -> Vec<BoardSwatchData> {
    let closed = none.as_ref().is_some_and(|(_, active)| *active);
    let mut rows: Vec<BoardSwatchData> = fig_jam_color_names()
        .map(|name| BoardSwatchData {
            name: name.into(),
            label: color_label("figjam", "color", name),
            color: fig_jam_color(name)
                .map(|color| slint_color(&color, 1.0))
                .unwrap_or_default(),
            chosen: !closed && chosen == Some(name),
        })
        .collect();
    if let Some((label, active)) = none {
        rows.push(BoardSwatchData {
            name: "none".into(),
            label: label.into(),
            color: slint::Color::default(),
            chosen: active,
        });
    }
    rows
}

fn sticky_rgba(name: &str) -> Option<Color> {
    sticky_color(name).map(|[r, g, b, a]| Color { r, g, b, a })
}

fn figjam(key: &str, fallback: &str) -> String {
    text_or("figjam", key, fallback)
}

fn panel(key: &str, fallback: &str) -> String {
    text_or("panels", key, fallback)
}

fn shape_text(key: &str, fallback: &str) -> String {
    text_or("shapes", key, fallback)
}

fn shape_label(wanted: ShapeWithTextType) -> String {
    SHAPES
        .iter()
        .flat_map(|(_, _, kinds)| kinds.iter())
        .find(|(kind, _, _)| *kind == wanted)
        .map(|(_, key, fallback)| shape_text(key, fallback))
        .unwrap_or_default()
}

/// The text a sticky note or a shape is named by.
fn board_text(app: &App, node: &SceneNode) -> Option<SceneNode> {
    let graph = app.document.graph();
    graph
        .generated_frame_text(node)
        .and_then(|id| graph.node(&id).cloned())
}

fn text_fields(ui: &Boards<'_>, text: Option<&SceneNode>) {
    let size = text.map_or("small", fig_jam_text_size);
    let size = TEXT_SIZES.iter().find(|(name, _, _)| *name == size);
    ui.set_size(BoardSelectData {
        value: size
            .map(|(_, key, fallback)| figjam(key, fallback))
            .unwrap_or_default()
            .into(),
        ..BoardSelectData::default()
    });
    let face = text
        .and_then(fig_jam_typeface)
        .and_then(|face| TYPEFACES.iter().find(|(name, _, _)| *name == face));
    ui.set_typeface(match face {
        Some((_, key, fallback)) => BoardSelectData {
            value: figjam(key, fallback).into(),
            ..BoardSelectData::default()
        },
        // A face the menu does not offer shows by its family.
        None => BoardSelectData {
            value: text
                .and_then(|text| text.font_family.value())
                .map_or_else(|| figjam("typeface", "Typeface"), JsString::spelled)
                .into(),
            placeholder: true,
            ..BoardSelectData::default()
        },
    });
}

/// What a select field of a section offers.
pub(super) struct FieldMenu {
    pub label: String,
    pub options: Vec<(String, String)>,
    pub current: Option<String>,
    pub icons: Vec<Image>,
}

fn selected_ids(app: &App) -> Vec<JsString> {
    app.editor.state.selected_ids.clone()
}

fn set_typeface(app: &mut App, typeface: &str) -> Result<(), String> {
    let texts: Vec<SceneNode> = selected_nodes(app)
        .iter()
        .filter_map(|node| board_text(app, node))
        .collect();
    let mut patches = Vec::new();
    for text in &texts {
        let Some(id) = text.id.value().cloned() else {
            continue;
        };
        patches.push((id, fig_jam_typeface_fields(typeface, text)?));
    }
    let label = JsString::from("Change typeface");
    super::panels::with_measured_text(app, |app| {
        let App {
            document, editor, ..
        } = app;
        editor.run_batch(document.graph_mut(), &label, |editor, g| {
            for (id, patch) in &patches {
                editor.update_node_with_undo(g, id, patch, label.clone())?;
            }
            Ok(())
        })
    })
}

fn set_field(app: &mut App, field: &str, value: &str) -> Result<(), String> {
    let nodes = selected_nodes(app);
    let Some(board) = board_of(&nodes) else {
        return Ok(());
    };
    if field == "board-typeface" {
        return set_typeface(app, value);
    }
    let ids = selected_ids(app);
    let on = value == "on";
    let units: Vec<u16> = value.encode_utf16().collect();
    let App {
        document, editor, ..
    } = app;
    let g = document.graph_mut();
    match (board, field) {
        (Board::Sticky, "color") => match sticky_color(value) {
            Some(color) => editor.set_sticky_color(g, &ids, color),
            None => Ok(()),
        },
        (Board::Sticky, "author") => editor.set_sticky_author_visible(g, &ids, on),
        (Board::Sticky, "board-size") => editor.set_sticky_text_size(g, &ids, value),
        (Board::Shape, "board-size") => editor.set_shapes_with_text_text_size(g, &ids, value),
        (Board::Shape, "kind") => editor.change_shapes_with_text_kind(g, &ids, value),
        (Board::Shape, "color") if value == "none" => {
            editor.set_shapes_with_text_fill_mode(g, &ids, "none")
        }
        (Board::Shape, "color") => editor.set_shapes_with_text_color(g, &ids, value),
        (Board::Shape, "fill-mode") => editor.set_shapes_with_text_fill_mode(g, &ids, value),
        (Board::Shape, "line-color") if value == "none" => {
            editor.set_shapes_with_text_line_style(g, &ids, "none")
        }
        (Board::Shape, "line-color") => editor.set_shapes_with_text_line_color(g, &ids, value),
        (Board::Shape, "line-style") => editor.set_shapes_with_text_line_style(g, &ids, value),
        (Board::Connector, "color") => editor.set_connector_color(g, &ids, value),
        (Board::Connector, "thick") => editor.set_connector_thick(g, &ids, on),
        (Board::Connector, "dashed") => editor.set_connector_dashed(g, &ids, on),
        (Board::Connector, "board-route") => match ConnectorLineType::from_units(&units) {
            Some(route) => editor.set_connector_line_type(g, &ids, route),
            None => Ok(()),
        },
        (Board::Connector, "board-start" | "board-end") => match StrokeCap::from_units(&units) {
            Some(cap) => editor.set_connector_cap(g, &ids, field == "board-end", cap),
            None => Ok(()),
        },
        _ => Ok(()),
    }
}

/// `DesignPanel.vue`: a sticky note has no size, strokes or effects of its own, and a connector is
/// placed by its ends and styled by its line.
pub(super) fn hide_sections(panels: &Panels<'_>, nodes: &[&SceneNode]) {
    let sticky = |node: &&SceneNode| kind(node) == "STICKY";
    if nodes.iter().any(sticky) {
        panels.set_show_stroke(false);
        panels.set_show_effects(false);
    }
    let [node] = nodes else { return };
    if sticky(node) {
        panels.set_show_layout(false);
    }
    if kind(node) == "CONNECTOR" {
        panels.set_show_position(false);
        panels.set_show_constraints(false);
        panels.set_show_layout(false);
        panels.set_show_mask(false);
        panels.set_show_fill(false);
        panels.set_show_stroke(false);
        panels.set_show_effects(false);
    }
}

impl Shell {
    pub(super) fn refresh_boards(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Boards>();
        let Some(app) = self.app() else {
            ui.set_showing(SharedString::new());
            return;
        };
        let Ok(app) = app.try_borrow() else { return };
        let nodes = selected_nodes(&app);
        let (Some(board), Some(first)) = (board_of(&nodes), nodes.first()) else {
            ui.set_showing(SharedString::new());
            ui.set_picking(false);
            return;
        };
        let graph = app.document.graph();
        match board {
            Board::Sticky => {
                let color = first
                    .fills
                    .value()
                    .and_then(|fills| fills.first())
                    .map(|fill| hex(&fill.color));
                let rows = STICKY_COLORS
                    .iter()
                    .filter_map(|name| {
                        let own = sticky_rgba(name)?;
                        Some(BoardSwatchData {
                            name: (*name).into(),
                            label: color_label("panels", "stickyColor", name),
                            color: slint_color(&own, 1.0),
                            chosen: color.as_deref() == Some(hex(&own).as_str()),
                        })
                    })
                    .collect();
                sync_rows(ui.get_colors(), rows, |m| ui.set_colors(m));
                ui.set_title(panel("sticky", "Sticky note").into());
                ui.set_color_label(panel("stickyColor", "Color").into());
                let author = first
                    .id
                    .value()
                    .and_then(|id| graph.sticky_sublayers(id))
                    .and_then(|(_, author)| graph.node(&author))
                    .is_some_and(|author| author.visible.value() != Some(&false));
                ui.set_author(author);
                text_fields(&ui, board_text(&app, first).as_ref());
            }
            Board::Shape => {
                let fill = first.fills.value().and_then(|fills| fills.first());
                let mode = fig_jam_fill_mode(fill);
                let rows = palette(
                    fig_jam_color_name(fill.map(|fill| &fill.color)),
                    Some((shape_text("fillNone", "None"), mode == "none")),
                );
                sync_rows(ui.get_colors(), rows, |m| ui.set_colors(m));
                let stroke = first.strokes.value().and_then(|strokes| strokes.first());
                let line = fig_jam_line_style(first).unwrap_or("none");
                let rows = palette(
                    fig_jam_color_name(stroke.map(|stroke| &stroke.color)),
                    Some((shape_text("lineNone", "None"), line == "none")),
                );
                sync_rows(ui.get_line_colors(), rows, |m| ui.set_line_colors(m));
                ui.set_title(shape_text("kind", "Shape").into());
                ui.set_color_label(shape_text("fill", "Fill").into());
                ui.set_dashed_label(shape_text("lineDashed", "Dashed").into());
                ui.set_transparent(mode == "transparent");
                ui.set_dashed(line == "dashed");
                let shape = first
                    .shape_with_text_type
                    .value()
                    .copied()
                    .unwrap_or(ShapeWithTextType::Square);
                ui.set_kind(BoardSelectData {
                    value: shape_label(shape).into(),
                    icon: shape_kind_icon(shape),
                    placeholder: false,
                });
                ui.set_chosen_kind(shape.as_str().into());
                text_fields(&ui, board_text(&app, first).as_ref());
            }
            Board::Connector => {
                let line = graph
                    .connector_sublayers(first)
                    .and_then(|layers| graph.node(&layers.line))
                    .and_then(|line| connector_line_style(line).ok());
                let color = line.map(|([r, g, b, a], _, _)| Color { r, g, b, a });
                let rows = palette(fig_jam_color_name(color.as_ref()), None);
                sync_rows(ui.get_colors(), rows, |m| ui.set_colors(m));
                ui.set_title(panel("connector", "Connector").into());
                ui.set_color_label(panel("connectorColor", "Color").into());
                ui.set_dashed_label(panel("connectorDashed", "Dashed").into());
                ui.set_thick(line.is_some_and(|(_, weight, _)| weight >= THICK));
                ui.set_dashed(line.is_some_and(|(_, _, dashed)| dashed));
                let route = first
                    .connector_line_type
                    .value()
                    .copied()
                    .unwrap_or(ConnectorLineType::Elbowed);
                ui.set_route(BoardSelectData {
                    value: ROUTES
                        .iter()
                        .find(|(own, _, _)| *own == route)
                        .map(|(_, key, fallback)| panel(key, fallback))
                        .unwrap_or_default()
                        .into(),
                    icon: route_icon(route),
                    placeholder: false,
                });
                let cap = |cap: Option<&StrokeCap>, end: bool| {
                    let cap = cap.copied().unwrap_or(StrokeCap::None);
                    BoardSelectData {
                        value: CAPS
                            .iter()
                            .find(|(own, _, _)| *own == cap)
                            .map(|(_, key, fallback)| panel(key, fallback))
                            .unwrap_or_default()
                            .into(),
                        icon: cap_icon(cap, end),
                        placeholder: false,
                    }
                };
                ui.set_start(cap(first.connector_start_cap.value(), false));
                ui.set_end(cap(first.connector_end_cap.value(), true));
            }
        }
        if board != Board::Shape {
            ui.set_picking(false);
        }
        ui.set_showing(
            match board {
                Board::Sticky => "sticky",
                Board::Shape => "shape",
                Board::Connector => "connector",
            }
            .into(),
        );
    }

    fn set_board_field(&mut self, field: &str, value: &str) {
        let result = self.with_app(|app| set_field(app, field, value));
        if let Some(Err(error)) = result {
            self.toast(&error, super::ToastTone::Error);
        }
        self.after_panel_edit();
    }

    /// The menu of a select field of the sections.
    pub(super) fn board_menu(&self, app: &App, field: &str) -> Option<FieldMenu> {
        let named = |options: &[(&str, &str, &str)]| -> Vec<(String, String)> {
            options
                .iter()
                .map(|(value, key, fallback)| ((*value).to_owned(), figjam(key, fallback)))
                .collect()
        };
        let nodes = selected_nodes(app);
        let first = nodes.first()?;
        let text = board_text(app, first);
        Some(match field {
            "board-size" => FieldMenu {
                label: figjam("textSize", "Text size"),
                options: named(&TEXT_SIZES),
                current: Some(text.as_ref().map_or("small", fig_jam_text_size).to_owned()),
                icons: Vec::new(),
            },
            "board-typeface" => FieldMenu {
                label: figjam("typeface", "Typeface"),
                options: named(&TYPEFACES),
                current: text.as_ref().and_then(fig_jam_typeface).map(str::to_owned),
                icons: Vec::new(),
            },
            "board-route" => FieldMenu {
                label: panel("connectorLine", "Line"),
                options: ROUTES
                    .iter()
                    .map(|(route, key, fallback)| (route.as_str().to_owned(), panel(key, fallback)))
                    .collect(),
                current: first
                    .connector_line_type
                    .value()
                    .map(|route| route.as_str().to_owned()),
                icons: ROUTES
                    .iter()
                    .map(|(route, _, _)| route_icon(*route))
                    .collect(),
            },
            "board-start" | "board-end" => {
                let end = field == "board-end";
                FieldMenu {
                    label: if end {
                        panel("connectorEnd", "End point")
                    } else {
                        panel("connectorStart", "Start point")
                    },
                    options: CAPS
                        .iter()
                        .map(|(cap, key, fallback)| (cap.as_str().to_owned(), panel(key, fallback)))
                        .collect(),
                    current: if end {
                        &first.connector_end_cap
                    } else {
                        &first.connector_start_cap
                    }
                    .value()
                    .map(|cap| cap.as_str().to_owned()),
                    icons: CAPS.iter().map(|(cap, _, _)| cap_icon(*cap, end)).collect(),
                }
            }
            _ => return None,
        })
    }

    pub(super) fn shape_tool_kind(&self) -> ShapeWithTextType {
        self.app()
            .and_then(|app| {
                app.try_borrow()
                    .ok()
                    .map(|app| app.editor.shape_with_text_kind())
            })
            .unwrap_or(ShapeWithTextType::Square)
    }

    pub(super) fn pick_board_menu(&mut self, field: &str, value: &str) {
        self.set_board_field(field, value);
    }

    // -- the shape picker -----------------------------------------------------------------------

    /// The kinds for the shape tool (`ShapeToolButton.vue`).
    fn open_shape_tool(&mut self) {
        let kind = self.shape_tool_kind();
        if let Some(window) = self.window() {
            window.global::<Boards>().set_picks_tool(true);
        }
        self.show_shape_picker(&text_or("tools", "shape", "Shape"), kind);
    }

    /// The kinds for the selected shapes, beside their field.
    fn open_shape_picker(&mut self, y: f32) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Boards>();
        ui.set_pick_y(y);
        ui.set_picks_tool(false);
        let units: Vec<u16> = ui.get_chosen_kind().encode_utf16().collect();
        let chosen = ShapeWithTextType::from_units(&units).unwrap_or(ShapeWithTextType::Square);
        self.show_shape_picker(&shape_text("kind", "Shape"), chosen);
    }

    fn show_shape_picker(&mut self, title: &str, chosen: ShapeWithTextType) {
        let Some(window) = self.window() else { return };
        {
            let mut state = self.boards.borrow_mut();
            state.query.clear();
            state.highlighted = None;
        }
        let ui = window.global::<Boards>();
        ui.set_query(SharedString::new());
        ui.set_pick_title(title.into());
        ui.set_pick_kind(chosen.as_str().into());
        ui.set_picking(true);
        self.show_shapes();
    }

    fn close_shape_picker(&mut self) {
        if let Some(window) = self.window() {
            window.global::<Boards>().set_picking(false);
        }
        self.focus_canvas();
    }

    fn show_shapes(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Boards>();
        let mut state = self.boards.borrow_mut();
        let query = state.query.trim().to_lowercase();
        let mut rows: Vec<BoardShapeData> = Vec::new();
        let mut grid: Vec<Vec<ShapeWithTextType>> = Vec::new();
        let mut top = 0.0;
        for (group, fallback, kinds) in SHAPES {
            let found: Vec<(ShapeWithTextType, String)> = kinds
                .iter()
                .map(|(kind, key, fallback)| (*kind, shape_text(key, fallback)))
                .filter(|(_, label)| label.to_lowercase().contains(&query))
                .collect();
            if found.is_empty() {
                continue;
            }
            if top > 0.0 {
                top += GROUP_GAP;
            }
            rows.push(BoardShapeData {
                label: shape_text(group, fallback).into(),
                heading: true,
                top,
                ..BoardShapeData::default()
            });
            top += HEADING;
            for line in found.chunks(COLUMNS) {
                for (column, (kind, label)) in line.iter().enumerate() {
                    rows.push(BoardShapeData {
                        kind: kind.as_str().into(),
                        label: label.as_str().into(),
                        icon: shape_kind_icon(*kind),
                        heading: false,
                        column: column as i32,
                        top,
                    });
                }
                grid.push(line.iter().map(|(kind, _)| *kind).collect());
                top += CELL;
            }
        }
        ui.set_shapes_height(top + 8.0);
        sync_rows(ui.get_shapes(), rows, |m| ui.set_shapes(m));
        let shown = |kind: &ShapeWithTextType| grid.iter().flatten().any(|other| other == kind);
        if !state.highlighted.as_ref().is_some_and(shown) {
            // A search highlights what it finds first.
            state.highlighted = (!query.is_empty())
                .then(|| grid.first().and_then(|line| line.first()).copied())
                .flatten();
        }
        state.grid = grid;
        mark_shape(&ui, state.highlighted);
    }

    fn move_shape(&mut self, columns: i32, lines: i32) {
        let Some(window) = self.window() else { return };
        let mut state = self.boards.borrow_mut();
        let at = state.highlighted.and_then(|kind| {
            state.grid.iter().enumerate().find_map(|(line, kinds)| {
                kinds
                    .iter()
                    .position(|other| *other == kind)
                    .map(|column| (line, column))
            })
        });
        let next = match at {
            None => state.grid.first().and_then(|line| line.first()).copied(),
            Some((line, column)) if lines != 0 => {
                let line = (line as i32 + lines).clamp(0, state.grid.len() as i32 - 1) as usize;
                state
                    .grid
                    .get(line)
                    .and_then(|kinds| kinds.get(column).or_else(|| kinds.last()))
                    .copied()
            }
            Some((line, column)) => {
                let flat: Vec<ShapeWithTextType> = state.grid.iter().flatten().copied().collect();
                let before: usize = state.grid.iter().take(line).map(Vec::len).sum();
                let at = (before + column) as i32 + columns;
                flat.get(at.clamp(0, flat.len() as i32 - 1) as usize)
                    .copied()
            }
        };
        state.highlighted = next;
        mark_shape(&window.global::<Boards>(), next);
    }

    fn hover_shape(&mut self, kind: &str) {
        let units: Vec<u16> = kind.encode_utf16().collect();
        let kind = ShapeWithTextType::from_units(&units);
        self.boards.borrow_mut().highlighted = kind;
        if let Some(window) = self.window() {
            mark_shape(&window.global::<Boards>(), kind);
        }
    }

    fn pick_shape(&mut self, kind: &str) {
        let tool = self
            .window()
            .is_some_and(|window| window.global::<Boards>().get_picks_tool());
        self.close_shape_picker();
        if tool {
            if let Some(app) = self.app() {
                app.borrow_mut().editor.set_shape_with_text_kind(kind);
            }
            self.choose_tool("SHAPE_WITH_TEXT");
        } else {
            self.set_board_field("kind", kind);
        }
    }

    pub(super) fn escape_boards_overlay(&mut self) -> bool {
        let open = self
            .window()
            .is_some_and(|window| window.global::<Boards>().get_picking());
        if open {
            self.close_shape_picker();
        }
        open
    }
}

/// The footer names the highlighted shape, else the chosen one.
fn mark_shape(ui: &Boards<'_>, highlighted: Option<ShapeWithTextType>) {
    ui.set_highlighted(
        highlighted
            .map(|kind| kind.as_str())
            .unwrap_or_default()
            .into(),
    );
    ui.set_footer_strong(highlighted.is_some());
    ui.set_footer(match highlighted {
        Some(kind) => shape_label(kind).into(),
        None => {
            let units: Vec<u16> = ui.get_pick_kind().encode_utf16().collect();
            ShapeWithTextType::from_units(&units)
                .map(shape_label)
                .unwrap_or_default()
                .into()
        }
    });
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let ui = window.global::<Boards>();
    macro_rules! on {
        ($hook:ident, |$shell:ident $(, $arg:ident)*| $body:expr) => {{
            let with = with.clone();
            ui.$hook(move |$($arg),*| with(&|$shell| $body));
        }};
    }
    on!(on_set, |shell, field, value| shell
        .set_board_field(&field, &value));
    on!(on_open_picker, |shell, y| shell.open_shape_picker(y));
    on!(on_open_tool, |shell| shell.open_shape_tool());
    on!(on_close_picker, |shell| shell.close_shape_picker());
    on!(on_query_edited, |shell, query| {
        shell.boards.borrow_mut().query = query.to_string();
        shell.boards.borrow_mut().highlighted = None;
        shell.show_shapes();
    });
    on!(on_hover, |shell, kind| shell.hover_shape(&kind));
    on!(on_move, |shell, columns, lines| shell
        .move_shape(columns, lines));
    on!(on_pick, |shell, kind| shell.pick_shape(&kind));
    on!(on_pick_highlighted, |shell| {
        let kind = shell.boards.borrow().highlighted;
        if let Some(kind) = kind {
            shell.pick_shape(kind.as_str());
        }
    });
}

/// The texts that stay the same while the app runs.
pub(super) fn apply_labels(window: &MainWindow) {
    let ui = window.global::<Boards>();
    ui.set_size_label(figjam("textSize", "Text size").into());
    ui.set_typeface_label(figjam("typeface", "Typeface").into());
    ui.set_author_label(panel("stickyShowAuthor", "Show author").into());
    ui.set_line_label(shape_text("line", "Line").into());
    ui.set_transparent_label(shape_text("fillTransparent", "Transparent").into());
    ui.set_thick_label(panel("connectorThick", "Thick").into());
    ui.set_route_label(panel("connectorLine", "Line").into());
    ui.set_start_label(panel("connectorStart", "Start point").into());
    ui.set_end_label(panel("connectorEnd", "End point").into());
    ui.set_search_label(shape_text("search", "Search shapes").into());
    ui.set_empty_label(shape_text("noResults", "No shapes found").into());
    ui.set_close_label(text_or("common", "close", "Close").into());
}
