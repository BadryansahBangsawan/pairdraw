//! Slice E5 of the Core engine (`MAP.md` row 2.1): the editor actions for shapes, alignment, scale
//! and guides, the read helpers for document and selection colours, and the parity driver's
//! operations for them (`rust/parity/core-engine/e5.ts`).

pub mod align;
mod arrange;
pub use arrange::{Direction, Layout, Options as ArrangeOptions};
pub mod boolean;
pub mod colors;
pub mod connector_line;
pub mod connectors;
pub mod eyedropper;
pub mod figjam;
pub mod gradient_edit;
pub mod guides;
pub mod image_edit;
pub mod lineends;
pub mod pen;
pub mod route;
pub mod scale;
pub mod shape_text;
pub mod shapes;
pub mod vectorize;

use std::cell::RefCell;
use std::rc::Rc;

use js_json::Json;
use scene_graph::scene::Graph;
use scene_graph::scene::figjam::fig_jam_color_names;
use scene_graph::types::{CanvasGuide, JsString, Shared, SourceMetadata};
use scene_graph::types::{ConnectorLineType, StrokeCap};
use sg_script::encode::{UNDEFINED, enc_js};
use sg_script::read::{field, invalid, num, optional_bool, optional_num, optional_text, text};
use sg_script::{Op, Script};

use crate::driver::with_editor;
use crate::e4::Subtree;
use crate::{Editor, R};

/// What an undo step of this slice does (the plain field writes use the root `Act`s).
#[derive(Clone, Debug)]
pub enum Act {
    /// A guide list written to its owner, with the source marks `replaceGuides` adds.
    Guides(JsString, Rc<Vec<CanvasGuide>>),
    /// Source metadata put back without touching values (`restoreSources`).
    Sources(Rc<Vec<(JsString, Shared<SourceMetadata>)>>),
    /// Redo (`true`) or undo (`false`) of `createShape`'s step (shapes.ts:58).
    Shape {
        id: JsString,
        parent: JsString,
        snapshots: Rc<RefCell<Subtree>>,
        redo: bool,
    },
    /// Redo (`true`) or undo (`false`) of an adopt (adopt.ts:50).
    Adopt(Rc<shapes::Adopted>, bool),
    /// A frame preset resize, forward (`0`), back with the originals (`1`) or the plain restore
    /// of the originals (`2`) (frame-presets.ts:119).
    Resize(Rc<shapes::ResizeStep>, shapes::ResizeSide),
    /// A boolean wrap, redo (`true`) or undo (`false`) (boolean.ts:107).
    Boolean(Rc<boolean::BooleanStep>, bool),
    /// A Flatten or outline-text step, redo (`true`) or undo (`false`) (flatten.ts:23).
    Flatten(Rc<boolean::FlattenStep>, bool),
    /// An Outline stroke step, redo (`true`) or undo (`false`) (outline-stroke.ts:52).
    OutlineStroke(Rc<boolean::OutlineStep>, bool),
    /// A boolean layer's operation set (boolean.ts:75).
    BooleanSet(JsString, String),
    /// Layers created with their selection, redo (`true`) or undo (`false`).
    Created(Rc<figjam::CreatedStep>, bool),
    /// A connector's carried ends put back (`recordCarriedEnds`): redo (`true`) or undo.
    Ends(Rc<Vec<connectors::CarriedEnds>>, bool),
    /// The vector frame `addVectorFrameBeside` added, redo (`true`) or undo (`false`).
    Vectorize(Rc<RefCell<vectorize::VectorizeStep>>, bool),
}

/// The slice's state on the editor.
#[derive(Debug, Default)]
pub struct State {
    /// `crypto.randomUUID` calls so far: the driver's deterministic stand-in counts them.
    pub uuids: u64,
    /// The scale session in progress.
    scale: Option<scale::Session>,
    /// The line end drag in progress.
    drag: Option<lineends::LineDrag>,
    /// The kind the shape tool places (`state.shapeWithTextKind`).
    shape_kind: Option<scene_graph::types::ShapeWithTextType>,
    /// The gradient being edited (`state.gradientEdit`).
    gradient_edit: Option<gradient_edit::GradientEdit>,
    /// The image edit in progress.
    image_edit: Option<image_edit::ImageEdit>,
    /// The path the pen is drawing.
    pen: Option<pen::PenState>,
    /// The stroke the pencil is drawing.
    pencil: Option<pen::PencilState>,
    /// The last layer the pencil drew.
    pencil_last: Option<JsString>,
    /// The node the last commit created: its creation event arrives as an update, which TS's
    /// `lastNodeId` still pointed away from, so it must not become the remembered style.
    pencil_created: Option<JsString>,
    /// The style that layer was restyled to, which new strokes take.
    pencil_style: Option<pen::PencilStyle>,
    /// Connector ends moved since the last undo step, as they were before (`unrecorded`).
    unrecorded: Vec<(JsString, connectors::EndPair)>,
    /// The drag on a connector's line.
    line: Option<connector_line::LineDrag>,
    /// The connector being drawn.
    draft: Option<connectors::ConnectorDraft>,
    /// The connector end being dragged.
    endpoint: Option<connectors::EndpointDrag>,
    /// The layer a connector end would attach to (`state.connectorTarget`).
    connector_target: Option<(JsString, String)>,
    /// The colour the sticky tool places notes in, once one was picked.
    sticky_color: Option<scene_graph::scene::sticky::Rgba>,
    /// The name new notes are signed with (`getUserName`).
    user_name: String,
}

impl Editor {
    pub(crate) fn run_e5_act(&mut self, g: &mut Graph, act: &Act) -> R<()> {
        match act {
            Act::Guides(owner, guides) => self.replace_guides(g, owner, guides),
            Act::Sources(sources) => Self::restore_sources(g, sources),
            Act::Shape {
                id,
                parent,
                snapshots,
                redo,
            } => self.run_shape_step(g, id, parent, snapshots, *redo),
            Act::Adopt(adopted, redo) => Self::run_adopt(g, adopted, *redo),
            Act::Resize(step, side) => self.run_resize(g, step, *side),
            Act::Boolean(step, redo) => self.run_boolean_step(g, step, *redo),
            Act::Flatten(step, redo) => self.run_flatten_step(g, step, *redo),
            Act::OutlineStroke(step, redo) => self.run_outline_stroke_step(g, step, *redo),
            Act::BooleanSet(id, operation) => self.apply_boolean_operation(g, id, operation),
            Act::Vectorize(step, forward) => step.borrow().apply(self, g, *forward),
            Act::Created(step, redo) => self.run_created_step(g, step, *redo),
            Act::Ends(moves, redo) => Self::run_carried_ends(g, moves, *redo),
        }
    }
}

/// The node types the editor knows (the E1 driver's `NODE_TYPES`).
const NODE_TYPES: [&str; 21] = [
    "CANVAS",
    "FRAME",
    "RECTANGLE",
    "ROUNDED_RECTANGLE",
    "ELLIPSE",
    "TEXT",
    "LINE",
    "STAR",
    "POLYGON",
    "VECTOR",
    "BOOLEAN_OPERATION",
    "GROUP",
    "SECTION",
    "COMPONENT",
    "COMPONENT_SET",
    "INSTANCE",
    "CONNECTOR",
    "SHAPE_WITH_TEXT",
    "STICKY",
    "SLICE",
    "SCRIPT",
];

fn id_list(op: Op<'_>, key: &str) -> R<Vec<JsString>> {
    let bad = || invalid(format!("\"{key}\" must be a list of strings"));
    match field(op, key) {
        None | Some(Json::Null) => Ok(Vec::new()),
        Some(Json::Arr(items)) => items
            .iter()
            .map(|item| match item {
                Json::Str(units) => Ok(JsString(units.clone())),
                _ => Err(bad()),
            })
            .collect(),
        Some(_) => Err(bad()),
    }
}

fn choice(op: Op<'_>, key: &str, options: &[&'static str]) -> R<&'static str> {
    let value = text(op, key)?;
    options
        .iter()
        .find(|o| value == ***o)
        .copied()
        .ok_or_else(|| invalid(format!("\"{key}\" must be one of {}", options.join(", "))))
}

/// The op's `key`: a colour `{r, g, b, a}`.
fn read_color(op: Op<'_>, key: &str) -> R<scene_graph::types::Color> {
    let bad = || invalid(format!("\"{key}\" must be a colour"));
    let Some(color @ Json::Obj(_)) = field(op, key) else {
        return Err(bad());
    };
    let channel = |name: &str| match color.get(name) {
        Some(Json::Num(n)) => Ok(*n),
        _ => Err(bad()),
    };
    Ok(scene_graph::types::Color {
        r: channel("r")?,
        g: channel("g")?,
        b: channel("b")?,
        a: channel("a")?,
    })
}

const CAPS: [&str; 8] = [
    "ARROW_EQUILATERAL",
    "ARROW_LINES",
    "CIRCLE_FILLED",
    "DIAMOND_FILLED",
    "NONE",
    "ROUND",
    "SQUARE",
    "TRIANGLE_FILLED",
];

fn read_mods(op: Op<'_>) -> R<connectors::AttachModifiers> {
    Ok(connectors::AttachModifiers {
        pin: optional_bool(op, "pin")?.unwrap_or(false),
        centre: optional_bool(op, "centre")?.unwrap_or(false),
    })
}

const TEXT_SIZES: [&str; 5] = ["small", "medium", "large", "extraLarge", "huge"];

fn need_bool(op: Op<'_>, key: &str) -> R<bool> {
    optional_bool(op, key)?.ok_or_else(|| invalid(format!("\"{key}\" must be a boolean")))
}

fn bool_text(b: bool) -> String {
    if b { "true" } else { "false" }.to_owned()
}

fn opt_id(id: Option<&JsString>) -> String {
    id.map_or_else(|| "null".to_owned(), enc_js)
}

/// The ops that go through `editorOf(graph).editor` in the TS driver, which refuses before it reads
/// any argument.
const EDITOR_OPS: [&str; 80] = [
    "setPageColor",
    "editorSetGradientEdit",
    "editorGradientEdit",
    "editorEditedGradient",
    "editorEditedGradientLayout",
    "editorConnectorLineDrag",
    "editorConnectorLineCommit",
    "editorConnectorLineCancel",
    "editorCanEditImage",
    "editorStartImageEdit",
    "editorEndImageEdit",
    "editorPenAddVertex",
    "editorPenSetDragTangent",
    "editorPenSetClosingToFirst",
    "editorPenSetPendingClose",
    "editorPenSetKnotPosition",
    "editorPenCommit",
    "editorPenCancel",
    "editorPencilBegin",
    "editorPencilAddPoint",
    "editorPencilCommit",
    "editorPencilCancel",
    "editorConnectorHover",
    "editorConnectorBegin",
    "editorConnectorDrag",
    "editorConnectorRelease",
    "editorConnectorCancel",
    "editorConnectorEndpointBegin",
    "editorConnectorEndpointDrag",
    "editorConnectorEndpointCommit",
    "editorConnectorEndpointCancel",
    "editorSetConnectorLineType",
    "editorSetConnectorCap",
    "editorSetConnectorColor",
    "editorSetConnectorThick",
    "editorSetConnectorDashed",
    "editorCreateStickyNote",
    "editorSetStickyColor",
    "editorSetStickyTextSize",
    "editorSetStickyAuthorVisible",
    "editorScaleStickyNote",
    "editorSetStickyWide",
    "editorSetShapeWithTextKind",
    "editorChangeShapesWithTextKind",
    "editorSetShapesWithTextColor",
    "editorSetShapesWithTextFillMode",
    "editorSetShapesWithTextLineStyle",
    "editorSetShapesWithTextLineColor",
    "editorSetShapesWithTextTextSize",
    "editorApplySampledColor",
    "editorBooleanOperationSelected",
    "editorFlattenSelected",
    "editorOutlineTextSelected",
    "editorOutlineStrokeSelected",
    "editorLineEndBegin",
    "editorLineEndDrag",
    "editorLineEndCommit",
    "editorLineEndCancel",
    "editorAddGuide",
    "editorAdoptCoveredLayers",
    "editorAlignNodes",
    "editorBeginScale",
    "editorArrangeNodes",
    "editorCanArrangeNodes",
    "editorCanDistributeNodes",
    "editorCreateFrameFromPreset",
    "editorCreateShape",
    "editorDistributeNodes",
    "editorFlipNodes",
    "editorMoveGuide",
    "editorPackNodes",
    "editorRemoveGuide",
    "editorResizeFrameToPreset",
    "editorRotateNodes",
    "editorScaleNodes",
    "editorScaleSelectionBounds",
    "editorSelectionSpacing",
    "editorSetSelectionSpacing",
    "editorTidyNodes",
    "editorTransferGuide",
];

/// The slice's driver operations (`e5Ops`).
#[expect(
    clippy::too_many_lines,
    reason = "one arm per operation, as in the TS driver"
)]
pub fn e5_ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    let undefined = || Ok(UNDEFINED.to_owned());
    if EDITOR_OPS.contains(&name) && with_editor(script, |_| Ok(())).is_err() {
        return Some(Err(invalid("no editor")));
    }
    let result: R<String> = match name {
        // Alignment
        "editorAlignNodes" => (|| {
            let ids = id_list(op, "ids")?;
            let axis = choice(op, "axis", &["horizontal", "vertical"])?;
            let align = choice(op, "align", &["min", "center", "max"])?;
            with_editor(script, |e| {
                e.guard("alignNodes")?;
                e.align_nodes(g, &ids, axis == "horizontal", align)?;
                undefined()
            })
        })(),
        "editorDistributeNodes" => (|| {
            let ids = id_list(op, "ids")?;
            let axis = choice(op, "axis", &["horizontal", "vertical"])?;
            with_editor(script, |e| {
                e.guard("distributeNodes")?;
                e.distribute_nodes(g, &ids, axis == "horizontal")?;
                undefined()
            })
        })(),
        "editorCanDistributeNodes" => (|| {
            let ids = id_list(op, "ids")?;
            with_editor(script, |e| {
                e.guard("canDistributeNodes")?;
                Ok(bool_text(e.can_distribute_nodes(g, &ids)))
            })
        })(),
        "editorArrangeNodes" => {
            let ids = id_list(op, "ids");
            match ids {
                Err(error) => Err(error),
                Ok(ids) => {
                    let mut run = || -> R<String> {
                        // The guard runs before the action, then `arrangeLayers` reads `options.layout`
                        // before its first check (`layout/arrange/layers.ts`), so absent `options` is the
                        // driver's TypeError rather than defaults.
                        with_editor(script, |e| {
                            e.guard("arrangeNodes")?;
                            let options =
                        match field(op, "options") {
                            Some(Json::Null) => {
                                return Err(
                                    "TypeError: Cannot read properties of null (reading 'layout')"
                                        .to_owned(),
                                );
                            }
                            Some(options) => options,
                            None => return Err(
                                "TypeError: Cannot read properties of undefined (reading 'layout')"
                                    .to_owned(),
                            ),
                        };
                            let text_option = |key: &str| match options.get(key) {
                                Some(Json::Str(value)) => Some(String::from_utf16_lossy(value)),
                                _ => None,
                            };
                            let number_option = |key: &str| match options.get(key) {
                                Some(Json::Num(value)) => Some(*value),
                                _ => None,
                            };
                            // `ALGORITHMS[input.layout]`: a name ELK does not know is `undefined`, and
                            // ELK runs its default algorithm.
                            let layout = text_option("layout")
                                .and_then(|text| arrange::Layout::parse(&text))
                                .unwrap_or(arrange::Layout::Unknown);
                            // `ELK_DIRECTION[input.direction ?? 'TB']`: an unknown direction is
                            // `undefined`, which a flow layout then destructures and throws on
                            // (`boxes.ts`); other layouts drop the option and let ELK default.
                            let direction_field = options.get("direction");
                            let direction = text_option("direction")
                                .and_then(|text| arrange::Direction::parse(&text));
                            let unknown_direction = match direction_field {
                                None | Some(Json::Null) => false,
                                Some(_) => direction.is_none(),
                            };
                            let options = arrange::Options {
                                layout,
                                direction,
                                spacing: number_option("spacing"),
                                columns: number_option("columns"),
                                invalid_direction: unknown_direction,
                            };
                            let moved = e.arrange_layers(g, &ids, &options)?;
                            Ok(format!(
                                r#"{{"layers":{},"groups":{},"connectors":{}}}"#,
                                moved.layers, moved.groups, moved.connectors
                            ))
                        })
                    };
                    let result = run();
                    // `arrangeNodes` requests a render in its `finally` (`alignment/arrange.ts`), so
                    // every call that reaches the action renders — malformed options included. The
                    // read-only guard throws before it starts, and no editor means the driver's
                    // `editorOf` throws.
                    let _ = with_editor(script, |e| {
                        if e.guard("arrangeNodes").is_ok() {
                            e.request_render();
                        }
                        Ok(())
                    });
                    result
                }
            }
        }
        "editorAddVectorFrameBeside" => (|| {
            let v = vectorize::parse_vectorized(field(op, "vectorized"))?;
            let node = text(op, "nodeId")?;
            with_editor(script, |e| {
                if g.node(&node).is_none() {
                    return Ok("null".to_owned());
                }
                match vectorize::add_vector_frame_beside(e, g, &node, &v)? {
                    Some(id) => Ok(enc_js(&id)),
                    None => Ok("null".to_owned()),
                }
            })
        })(),
        "editorCanArrangeNodes" => (|| {
            let ids = id_list(op, "ids")?;
            with_editor(script, |e| {
                e.guard("canArrangeNodes")?;
                Ok(bool_text(e.can_arrange_nodes(g, &ids)))
            })
        })(),
        "editorSelectionSpacing" => (|| {
            let ids = id_list(op, "ids")?;
            with_editor(script, |e| {
                e.guard("selectionSpacing")?;
                Ok(e.selection_spacing_text(g, &ids))
            })
        })(),
        "editorSetSelectionSpacing" => (|| {
            let ids = id_list(op, "ids")?;
            let gap = num(op, "gap")?;
            with_editor(script, |e| {
                e.guard("setSelectionSpacing")?;
                e.set_selection_spacing(g, &ids, gap)?;
                undefined()
            })
        })(),
        "editorTidyNodes" => (|| {
            let ids = id_list(op, "ids")?;
            with_editor(script, |e| {
                e.guard("tidyNodes")?;
                e.tidy_nodes(g, &ids)?;
                undefined()
            })
        })(),
        "editorPackNodes" => (|| {
            let ids = id_list(op, "ids")?;
            let axis = choice(op, "axis", &["horizontal", "vertical"])?;
            with_editor(script, |e| {
                e.guard("packNodes")?;
                e.pack_nodes(g, &ids, axis == "horizontal")?;
                undefined()
            })
        })(),
        "editorFlipNodes" => (|| {
            let ids = id_list(op, "ids")?;
            let axis = choice(op, "axis", &["horizontal", "vertical"])?;
            with_editor(script, |e| {
                e.guard("flipNodes")?;
                e.flip_nodes(g, &ids, axis == "horizontal")?;
                undefined()
            })
        })(),
        "editorRotateNodes" => (|| {
            let ids = id_list(op, "ids")?;
            let degrees = num(op, "degrees")?;
            with_editor(script, |e| {
                e.guard("rotateNodes")?;
                e.rotate_nodes(g, &ids, degrees)?;
                undefined()
            })
        })(),
        // Guides
        "editorAddGuide" => (|| {
            let owner = text(op, "ownerId")?;
            let axis = choice(op, "axis", &["x", "y"])?;
            let position = num(op, "position")?;
            with_editor(script, |e| {
                e.guard("addGuide")?;
                Ok(opt_id(e.add_guide(g, &owner, axis, position)?.as_ref()))
            })
        })(),
        "editorMoveGuide" => (|| {
            let owner = text(op, "ownerId")?;
            let guide = text(op, "guideId")?;
            let position = num(op, "position")?;
            with_editor(script, |e| {
                e.guard("moveGuide")?;
                Ok(bool_text(e.move_guide(g, &owner, &guide, position)?))
            })
        })(),
        "editorRemoveGuide" => (|| {
            let owner = text(op, "ownerId")?;
            let guide = text(op, "guideId")?;
            with_editor(script, |e| {
                e.guard("removeGuide")?;
                Ok(bool_text(e.remove_guide(g, &owner, &guide)?))
            })
        })(),
        "editorTransferGuide" => (|| {
            let from = text(op, "fromOwnerId")?;
            let to = text(op, "toOwnerId")?;
            let guide = text(op, "guideId")?;
            let position = num(op, "position")?;
            with_editor(script, |e| {
                e.guard("transferGuide")?;
                Ok(bool_text(
                    e.transfer_guide(g, &from, &to, &guide, position)?,
                ))
            })
        })(),
        // Colours
        "documentColors" => (|| {
            let page = text(op, "pageId")?;
            Ok(colors::document_colors_text(g, &page))
        })(),
        "selectionColors" => (|| {
            let ids = id_list(op, "ids")?;
            Ok(colors::selection_colors_text(g, &ids))
        })(),
        "replaceSelectionColor" => colors::replace_selection_color_text(g, op),
        "selectionColorsShown" => (|| {
            let ids = id_list(op, "ids")?;
            Ok(bool_text(colors::selection_colors_shown(g, &ids)))
        })(),
        // Scale
        "editorScaleNodes" => (|| {
            let ids = id_list(op, "ids")?;
            let factor = num(op, "factor")?;
            let anchor = scale::read_anchor(op)?;
            with_editor(script, |e| {
                e.guard("scaleNodes")?;
                let scaled = e.scale_nodes(g, &ids, factor, &anchor)?;
                Ok(sg_script::encode::enc_ids(&scaled))
            })
        })(),
        "editorScaleSelectionBounds" => with_editor(script, |e| {
            e.guard("scaleSelectionBounds")?;
            Ok(e.scale_selection_bounds_text(g))
        }),
        "editorBeginScale" => (|| {
            let ids = id_list(op, "ids")?;
            let label = optional_text(op, "label")?.unwrap_or_else(|| JsString::from("Scale"));
            with_editor(script, |e| {
                e.guard("beginScale")?;
                e.begin_scale(g, &ids, label)
            })
        })(),
        // The TS driver keeps the session in a module variable and calls it with `?.`, so with no
        // session (or no editor) the arguments are not even read.
        "scaleUpdate" => {
            if !matches!(with_editor(script, |e| Ok(e.e5.scale.is_some())), Ok(true)) {
                return Some(undefined());
            }
            (|| {
                let factor = num(op, "factor")?;
                let anchor = scale::read_anchor(op)?;
                with_editor(script, |e| {
                    e.scale_update(g, factor, &anchor)?;
                    undefined()
                })
            })()
        }
        "scaleCommit" => {
            if !matches!(with_editor(script, |e| Ok(e.e5.scale.is_some())), Ok(true)) {
                return Some(undefined());
            }
            with_editor(script, |e| {
                e.scale_commit(g)?;
                undefined()
            })
        }
        "scaleCancel" => {
            if !matches!(with_editor(script, |e| Ok(e.e5.scale.is_some())), Ok(true)) {
                return Some(undefined());
            }
            with_editor(script, |e| {
                e.scale_cancel(g)?;
                undefined()
            })
        }
        // Structure ops that draw paths
        "editorBooleanOperationSelected" => (|| {
            let operation = choice(
                op,
                "operation",
                &["UNION", "SUBTRACT", "INTERSECT", "EXCLUDE"],
            )?;
            with_editor(script, |e| {
                e.guard("booleanOperationSelected")?;
                let nodes = e.selected_nodes(g);
                let made = e.boolean_operation_selected(g, nodes, operation)?;
                Ok(made.map_or_else(|| "null".to_owned(), |id| enc_js(&id)))
            })
        })(),
        "editorFlattenSelected" => with_editor(script, |e| {
            e.guard("flattenSelected")?;
            let nodes = e.selected_nodes(g);
            let made = e.flatten_selected(g, nodes)?;
            Ok(made.map_or_else(|| "null".to_owned(), |id| enc_js(&id)))
        }),
        "editorOutlineTextSelected" => with_editor(script, |e| {
            e.guard("outlineTextSelected")?;
            let nodes = e.selected_nodes(g);
            let made = e.outline_text_selected(g, nodes)?;
            Ok(made.map_or_else(|| "null".to_owned(), |id| enc_js(&id)))
        }),
        "editorOutlineStrokeSelected" => with_editor(script, |e| {
            e.guard("outlineStrokeSelected")?;
            let nodes = e.selected_nodes(g);
            let made = e.outline_stroke_selected(g, nodes)?;
            Ok(match made {
                Some(ids) => format!("[{}]", ids.iter().map(enc_js).collect::<Vec<_>>().join(",")),
                None => "null".to_owned(),
            })
        }),
        // Eyedropper
        "editorApplySampledColor" => (|| {
            let color = read_color(op, "color")?;
            let target = match optional_text(op, "target")? {
                None => eyedropper::Target::Fill,
                Some(t) if t.spelled() == "fill" => eyedropper::Target::Fill,
                Some(t) if t.spelled() == "stroke" => eyedropper::Target::Stroke,
                Some(_) => return Err(invalid("\"target\" must be one of fill, stroke")),
            };
            with_editor(script, |e| {
                Ok(e.apply_sampled_color(g, &color, target)?.to_string())
            })
        })(),
        // Line ends
        "editorLineEndBegin" => (|| {
            let id = text(op, "nodeId")?;
            let end = choice(op, "end", &["start", "end"])?;
            let x = num(op, "x")?;
            let y = num(op, "y")?;
            with_editor(script, |e| {
                e.guard("lineEndBegin")?;
                e.line_end_begin(g, &id, end == "end", x, y)?;
                undefined()
            })
        })(),
        "editorLineEndDrag" => (|| {
            let x = num(op, "x")?;
            let y = num(op, "y")?;
            let shift = optional_bool(op, "shift")?.unwrap_or(false);
            let alt = optional_bool(op, "alt")?.unwrap_or(false);
            with_editor(script, |e| {
                e.guard("lineEndDrag")?;
                e.line_end_drag(g, x, y, shift, alt)?;
                undefined()
            })
        })(),
        "editorLineEndCommit" => with_editor(script, |e| {
            e.guard("lineEndCommit")?;
            e.line_end_commit(g)?;
            undefined()
        }),
        "editorLineEndCancel" => with_editor(script, |e| {
            e.guard("lineEndCancel")?;
            e.line_end_cancel(g)?;
            undefined()
        }),
        // Shapes
        "editorCreateShape" => (|| {
            let kind = text(op, "type")?;
            if !NODE_TYPES.contains(&kind.spelled().as_str()) {
                return Err(invalid("unsupported node type"));
            }
            let x = num(op, "x")?;
            let y = num(op, "y")?;
            let w = num(op, "w")?;
            let h = num(op, "h")?;
            let parent = optional_text(op, "parentId")?;
            let shape_name = optional_text(op, "name")?;
            with_editor(script, |e| {
                e.guard("createShape")?;
                let kind = kind.spelled();
                let id = e.create_shape(g, &kind, x, y, w, h, parent.as_ref(), shape_name)?;
                Ok(enc_js(&id))
            })
        })(),
        "editorCreateFrameFromPreset" => (|| {
            let preset = shapes::read_preset(op)?;
            with_editor(script, |e| {
                e.guard("createFrameFromPreset")?;
                Ok(enc_js(&e.create_frame_from_preset(g, &preset)?))
            })
        })(),
        "editorResizeFrameToPreset" => (|| {
            let id = text(op, "id")?;
            let preset = shapes::read_preset(op)?;
            with_editor(script, |e| {
                e.guard("resizeFrameToPreset")?;
                e.resize_frame_to_preset(g, &id, &preset)?;
                undefined()
            })
        })(),
        "editorAdoptCoveredLayers" => (|| {
            let id = text(op, "containerId")?;
            with_editor(script, |e| {
                e.guard("adoptCoveredLayers")?;
                e.adopt_covered_layers(g, &id)?;
                undefined()
            })
        })(),
        // Image edit
        "setPageColor" => (|| {
            let c = scene_graph::types::Color {
                r: num(op, "r")?,
                g: num(op, "g")?,
                b: num(op, "b")?,
                a: num(op, "a")?,
            };
            with_editor(script, |e| {
                e.guard("setPageColor")?;
                e.set_page_color(g, &c)?;
                undefined()
            })
        })(),
        "editorSetImage" => (|| {
            let bytes = match field(op, "bytes") {
                Some(Json::Arr(items)) => items
                    .iter()
                    .map(|b| match b {
                        Json::Num(n) if n.fract() == 0.0 && (0.0..256.0).contains(n) => {
                            Some(*n as u8)
                        }
                        _ => None,
                    })
                    .collect::<Option<Vec<u8>>>(),
                _ => None,
            }
            .ok_or_else(|| invalid("\"bytes\" must be a list of bytes"))?;
            let hash = text(op, "hash")?;
            g.images.insert(hash, bytes);
            undefined()
        })(),
        "editorCanEditImage" => (|| {
            let id = text(op, "id")?;
            let index = optional_num(op, "index")?;
            with_editor(script, |e| {
                e.guard("canEditImage")?;
                Ok(e.can_edit_image(g, &id, index).to_string())
            })
        })(),
        "editorStartImageEdit" => (|| {
            let id = optional_text(op, "id")?;
            let index = optional_num(op, "index")?;
            with_editor(script, |e| {
                e.guard("startImageEdit")?;
                let started = e.start_image_edit(g, id.as_ref(), index)?;
                Ok(started.to_string())
            })
        })(),
        "editorEndImageEdit" => with_editor(script, |e| {
            e.guard("endImageEdit")?;
            e.end_image_edit();
            undefined()
        }),
        // Gradient edit
        "editorSetGradientEdit" => (|| {
            let edit = if field(op, "nodeId").is_none() {
                None
            } else {
                Some(gradient_edit::GradientEdit {
                    node: text(op, "nodeId")?,
                    paint: match choice(op, "paint", &["fills", "strokes"])? {
                        "fills" => gradient_edit::PaintList::Fills,
                        _ => gradient_edit::PaintList::Strokes,
                    },
                    index: num(op, "index")?,
                    stop: num(op, "stop")?,
                })
            };
            with_editor(script, |e| {
                e.e5.gradient_edit = edit;
                undefined()
            })
        })(),
        "editorGradientEdit" => with_editor(script, |e| {
            Ok(e.e5
                .gradient_edit
                .as_ref()
                .map_or_else(|| "null".to_owned(), gradient_edit::GradientEdit::encode))
        }),
        "editorEditedGradient" => with_editor(script, |e| Ok(e.edited_gradient_json(g))),
        "editorEditedGradientLayout" => (|| {
            let viewport = (num(op, "panX")?, num(op, "panY")?, num(op, "zoom")?);
            let preview = if field(op, "previewNodeId").is_none() {
                None
            } else {
                Some((text(op, "previewNodeId")?, num(op, "previewAngle")?))
            };
            with_editor(script, |e| {
                Ok(gradient_edit::edited_gradient_layout(
                    g,
                    e.e5.gradient_edit.as_ref(),
                    viewport,
                    preview.as_ref().map(|(id, angle)| (id, *angle)),
                ))
            })
        })(),
        // Pen and pencil
        "editorPenAddVertex" => (|| {
            let (x, y) = (num(op, "x")?, num(op, "y")?);
            with_editor(script, |e| {
                e.guard("penAddVertex")?;
                e.pen_add_vertex(x, y);
                undefined()
            })
        })(),
        "editorPenSetDragTangent" => (|| {
            let (x, y) = (num(op, "x")?, num(op, "y")?);
            let opposite_tangent = match field(op, "oppositeTangent") {
                None => None,
                Some(Json::Null) => Some(None),
                Some(t @ Json::Obj(_)) => match (t.get("x"), t.get("y")) {
                    (Some(Json::Num(x)), Some(Json::Num(y))) => Some(Some((*x, *y))),
                    _ => return Err(invalid("\"oppositeTangent\" must be {x, y} or null")),
                },
                Some(_) => return Err(invalid("\"oppositeTangent\" must be {x, y} or null")),
            };
            let options = pen::PenDragOptions {
                keep_opposite: optional_bool(op, "keepOpposite")?,
                constrain_to_opposite: optional_bool(op, "constrainToOpposite")?.unwrap_or(false),
                opposite_tangent,
            };
            with_editor(script, |e| {
                e.guard("penSetDragTangent")?;
                e.pen_set_drag_tangent(x, y, options);
                undefined()
            })
        })(),
        "editorPenSetClosingToFirst" => (|| {
            let closing = need_bool(op, "closing")?;
            with_editor(script, |e| {
                e.guard("penSetClosingToFirst")?;
                e.pen_set_closing_to_first(closing);
                undefined()
            })
        })(),
        "editorPenSetPendingClose" => (|| {
            let closing = need_bool(op, "closing")?;
            with_editor(script, |e| {
                e.guard("penSetPendingClose")?;
                e.pen_set_pending_close(closing);
                undefined()
            })
        })(),
        "editorPenSetKnotPosition" => (|| {
            let (x, y) = (num(op, "x")?, num(op, "y")?);
            with_editor(script, |e| {
                e.guard("penSetKnotPosition")?;
                e.pen_set_knot_position(x, y);
                undefined()
            })
        })(),
        "editorPenResume" => (|| {
            let state = String::from_utf16_lossy(&text(op, "state")?.0);
            let parsed = pen::parse_pen_state(&state)?;
            if !pen::valid_pen_state(&parsed) {
                return Err(invalid("\"state\" is malformed"));
            }
            let node_id = scene_graph::types::JsString(
                parsed
                    .get("nodeId")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .encode_utf16()
                    .collect(),
            );
            if g.node(&node_id).is_none() {
                return Err(invalid("\"nodeId\" names no layer"));
            }
            with_editor(script, |e| {
                e.guard("penResume")?;
                e.pen_resume(g, &state)?;
                undefined()
            })
        })(),
        "editorPenCommit" => (|| {
            let closed = need_bool(op, "closed")?;
            with_editor(script, |e| {
                e.guard("penCommit")?;
                e.pen_commit(g, closed)?;
                undefined()
            })
        })(),
        "editorPenCancel" => with_editor(script, |e| {
            e.guard("penCancel")?;
            e.pen_cancel();
            undefined()
        }),
        "editorPencilBegin" => (|| {
            let (x, y) = (num(op, "x")?, num(op, "y")?);
            with_editor(script, |e| {
                e.guard("pencilBegin")?;
                e.pencil_begin(x, y);
                undefined()
            })
        })(),
        "editorPencilAddPoint" => (|| {
            let (x, y) = (num(op, "x")?, num(op, "y")?);
            let straight = optional_bool(op, "straight")?.unwrap_or(false);
            with_editor(script, |e| {
                e.guard("pencilAddPoint")?;
                e.pencil_add_point(x, y, straight);
                undefined()
            })
        })(),
        "editorPencilCommit" => (|| {
            let parent = optional_text(op, "parentId")?;
            with_editor(script, |e| {
                e.guard("pencilCommit")?;
                let id = e.pencil_commit(g, parent.as_ref())?;
                Ok(id.map_or_else(|| "null".to_owned(), |id| enc_js(&id)))
            })
        })(),
        "editorPencilCancel" => with_editor(script, |e| {
            e.guard("pencilCancel")?;
            e.pencil_cancel();
            undefined()
        }),
        // Connectors
        "editorConnectorHover" => (|| {
            let (x, y, mods) = (num(op, "x")?, num(op, "y")?, read_mods(op)?);
            with_editor(script, |e| {
                e.guard("connectorHover")?;
                e.connector_hover(g, x, y, mods)?;
                undefined()
            })
        })(),
        "editorConnectorBegin" => (|| {
            let (x, y, mods) = (num(op, "x")?, num(op, "y")?, read_mods(op)?);
            with_editor(script, |e| {
                e.guard("connectorBegin")?;
                e.connector_begin(g, x, y, mods);
                undefined()
            })
        })(),
        "editorConnectorDrag" => (|| {
            let (x, y, mods) = (num(op, "x")?, num(op, "y")?, read_mods(op)?);
            with_editor(script, |e| {
                e.guard("connectorDrag")?;
                e.connector_drag(g, x, y, mods)?;
                undefined()
            })
        })(),
        "editorConnectorRelease" => (|| {
            let (x, y) = (num(op, "x")?, num(op, "y")?);
            let moved = need_bool(op, "moved")?;
            let mods = read_mods(op)?;
            with_editor(script, |e| {
                e.guard("connectorRelease")?;
                e.connector_release(g, x, y, moved, mods)?;
                undefined()
            })
        })(),
        "editorConnectorCancel" => with_editor(script, |e| {
            e.guard("connectorCancel")?;
            e.connector_cancel(g)?;
            undefined()
        }),
        "editorConnectorEndpointBegin" => (|| {
            let end = choice(op, "end", &["start", "end"])?;
            let id = text(op, "connectorId")?;
            with_editor(script, |e| {
                e.guard("connectorEndpointBegin")?;
                e.connector_endpoint_begin(g, &id, end == "end")?;
                undefined()
            })
        })(),
        "editorConnectorEndpointDrag" => (|| {
            let (x, y, mods) = (num(op, "x")?, num(op, "y")?, read_mods(op)?);
            with_editor(script, |e| {
                e.guard("connectorEndpointDrag")?;
                e.connector_endpoint_drag(g, x, y, mods)?;
                undefined()
            })
        })(),
        "editorConnectorEndpointCommit" => with_editor(script, |e| {
            e.guard("connectorEndpointCommit")?;
            e.connector_endpoint_commit(g)?;
            undefined()
        }),
        "editorConnectorEndpointCancel" => with_editor(script, |e| {
            e.guard("connectorEndpointCancel")?;
            e.connector_endpoint_cancel(g)?;
            undefined()
        }),
        "editorConnectorLineBegin" => (|| {
            let part = match field(op, "part") {
                Some(p @ Json::Obj(_)) => match p.get("kind") {
                    Some(Json::Str(k)) if k == &"segment".encode_utf16().collect::<Vec<_>>() => {
                        match p.get("index") {
                            Some(Json::Num(i)) => connector_line::LinePart::Segment(*i),
                            _ => return Err(invalid("\"part.index\" must be a number")),
                        }
                    }
                    Some(Json::Str(k)) if k == &"curve".encode_utf16().collect::<Vec<_>>() => {
                        connector_line::LinePart::Curve
                    }
                    Some(Json::Str(k)) if k == &"label".encode_utf16().collect::<Vec<_>>() => {
                        connector_line::LinePart::Label
                    }
                    _ => return Err(invalid("\"part.kind\" must be segment, curve or label")),
                },
                _ => return Err(invalid("\"part\" must be an object")),
            };
            // The TS checks `part` before `editorOf`, and reads the rest after it.
            if with_editor(script, |_| Ok(())).is_err() {
                return Err(invalid("no editor"));
            }
            let id = text(op, "connectorId")?;
            let (x, y) = (num(op, "x")?, num(op, "y")?);
            with_editor(script, |e| {
                e.guard("connectorLineBegin")?;
                e.connector_line_begin(g, &id, part, x, y)?;
                undefined()
            })
        })(),
        "editorConnectorLineDrag" => (|| {
            let (x, y) = (num(op, "x")?, num(op, "y")?);
            with_editor(script, |e| {
                e.guard("connectorLineDrag")?;
                e.connector_line_drag(g, x, y)?;
                undefined()
            })
        })(),
        "editorConnectorLineCommit" => with_editor(script, |e| {
            e.guard("connectorLineCommit")?;
            e.connector_line_commit(g)?;
            undefined()
        }),
        "editorConnectorLineCancel" => with_editor(script, |e| {
            e.guard("connectorLineCancel")?;
            e.connector_line_cancel(g)?;
            undefined()
        }),
        "editorSetConnectorLineType" => (|| {
            let ids = id_list(op, "ids")?;
            let line_type = choice(op, "lineType", &["CURVED", "ELBOWED", "STRAIGHT"])?;
            let line_type = match line_type {
                "CURVED" => ConnectorLineType::Curved,
                "ELBOWED" => ConnectorLineType::Elbowed,
                _ => ConnectorLineType::Straight,
            };
            with_editor(script, |e| {
                e.guard("setConnectorLineType")?;
                e.set_connector_line_type(g, &ids, line_type)?;
                undefined()
            })
        })(),
        "editorSetConnectorCap" => (|| {
            let ids = id_list(op, "ids")?;
            let end = choice(op, "end", &["start", "end"])?;
            let cap = choice(op, "cap", &CAPS)?;
            let cap = StrokeCap::from_units(&cap.encode_utf16().collect::<Vec<_>>())
                .ok_or_else(|| invalid("\"cap\" is not a cap"))?;
            with_editor(script, |e| {
                e.guard("setConnectorCap")?;
                e.set_connector_cap(g, &ids, end == "end", cap)?;
                undefined()
            })
        })(),
        "editorSetConnectorColor" => (|| {
            let ids = id_list(op, "ids")?;
            let names: Vec<&'static str> = fig_jam_color_names().collect();
            let name = choice(op, "name", &names)?;
            with_editor(script, |e| {
                e.guard("setConnectorColor")?;
                e.set_connector_color(g, &ids, name)?;
                undefined()
            })
        })(),
        "editorSetConnectorThick" => (|| {
            let ids = id_list(op, "ids")?;
            let thick = need_bool(op, "thick")?;
            with_editor(script, |e| {
                e.guard("setConnectorThick")?;
                e.set_connector_thick(g, &ids, thick)?;
                undefined()
            })
        })(),
        "editorSetConnectorDashed" => (|| {
            let ids = id_list(op, "ids")?;
            let dashed = need_bool(op, "dashed")?;
            with_editor(script, |e| {
                e.guard("setConnectorDashed")?;
                e.set_connector_dashed(g, &ids, dashed)?;
                undefined()
            })
        })(),
        "bendConnectorThrough" => route::bend_op(script, g, op),
        // Stickies
        "editorCreateStickyNote" => (|| {
            let parent = text(op, "parentId")?;
            let x = num(op, "x")?;
            let y = num(op, "y")?;
            with_editor(script, |e| {
                e.guard("createStickyNote")?;
                Ok(enc_js(&e.create_sticky_note(g, &parent, x, y)?))
            })
        })(),
        "editorSetStickyColor" => (|| {
            let ids = id_list(op, "ids")?;
            let c = read_color(op, "color")?;
            with_editor(script, |e| {
                e.guard("setStickyColor")?;
                e.set_sticky_color(g, &ids, [c.r, c.g, c.b, c.a])?;
                undefined()
            })
        })(),
        "editorSetStickyTextSize" => (|| {
            let ids = id_list(op, "ids")?;
            let size = choice(op, "size", &TEXT_SIZES)?;
            with_editor(script, |e| {
                e.guard("setStickyTextSize")?;
                e.set_sticky_text_size(g, &ids, size)?;
                undefined()
            })
        })(),
        "editorSetStickyAuthorVisible" => (|| {
            let ids = id_list(op, "ids")?;
            let visible = need_bool(op, "visible")?;
            with_editor(script, |e| {
                e.guard("setStickyAuthorVisible")?;
                e.set_sticky_author_visible(g, &ids, visible)?;
                undefined()
            })
        })(),
        "editorScaleStickyNote" => (|| {
            let id = text(op, "id")?;
            let scale = num(op, "scale")?;
            let x = num(op, "x")?;
            let y = num(op, "y")?;
            with_editor(script, |e| {
                e.guard("scaleStickyNote")?;
                e.scale_sticky_note(g, &id, scale, x, y)?;
                undefined()
            })
        })(),
        "editorSetStickyWide" => (|| {
            let id = text(op, "id")?;
            let wide = need_bool(op, "wide")?;
            let right = match optional_text(op, "anchor")? {
                None => false,
                Some(a) if a.spelled() == "left" => false,
                Some(a) if a.spelled() == "right" => true,
                Some(_) => return Err(invalid("\"anchor\" must be one of left, right")),
            };
            with_editor(script, |e| {
                e.guard("setStickyWide")?;
                e.set_sticky_wide(g, &id, wide, right)?;
                undefined()
            })
        })(),
        // Shapes with text
        "editorSetShapeWithTextKind" => (|| {
            let kind = choice(op, "kind", &shape_text::SHAPE_WITH_TEXT_TYPES)?;
            with_editor(script, |e| {
                e.guard("setShapeWithTextKind")?;
                e.set_shape_with_text_kind(kind);
                undefined()
            })
        })(),
        "editorChangeShapesWithTextKind" => (|| {
            let ids = id_list(op, "ids")?;
            let kind = choice(op, "kind", &shape_text::SHAPE_WITH_TEXT_TYPES)?;
            with_editor(script, |e| {
                e.guard("changeShapesWithTextKind")?;
                e.change_shapes_with_text_kind(g, &ids, kind)?;
                undefined()
            })
        })(),
        "editorSetShapesWithTextColor" => (|| {
            let ids = id_list(op, "ids")?;
            let names: Vec<&'static str> = fig_jam_color_names().collect();
            let name = choice(op, "name", &names)?;
            with_editor(script, |e| {
                e.guard("setShapesWithTextColor")?;
                e.set_shapes_with_text_color(g, &ids, name)?;
                undefined()
            })
        })(),
        "editorSetShapesWithTextFillMode" => (|| {
            let ids = id_list(op, "ids")?;
            let mode = choice(op, "mode", &["fill", "transparent", "none"])?;
            with_editor(script, |e| {
                e.guard("setShapesWithTextFillMode")?;
                e.set_shapes_with_text_fill_mode(g, &ids, mode)?;
                undefined()
            })
        })(),
        "editorSetShapesWithTextLineStyle" => (|| {
            let ids = id_list(op, "ids")?;
            let style = choice(op, "style", &["solid", "dashed", "none"])?;
            with_editor(script, |e| {
                e.guard("setShapesWithTextLineStyle")?;
                e.set_shapes_with_text_line_style(g, &ids, style)?;
                undefined()
            })
        })(),
        "editorSetShapesWithTextLineColor" => (|| {
            let ids = id_list(op, "ids")?;
            let names: Vec<&'static str> = fig_jam_color_names().collect();
            let name = choice(op, "name", &names)?;
            with_editor(script, |e| {
                e.guard("setShapesWithTextLineColor")?;
                e.set_shapes_with_text_line_color(g, &ids, name)?;
                undefined()
            })
        })(),
        "editorSetShapesWithTextTextSize" => (|| {
            let ids = id_list(op, "ids")?;
            let size = choice(op, "size", &TEXT_SIZES)?;
            with_editor(script, |e| {
                e.guard("setShapesWithTextTextSize")?;
                e.set_shapes_with_text_text_size(g, &ids, size)?;
                undefined()
            })
        })(),
        _ => return None,
    };
    Some(result)
}
