//! An opened file: its pages, its layers and their pictures.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use core_editor::e9;
use core_editor::layout::{State, compute_all_layouts};
use core_svg_export::SvgExportOptions;
use scene_graph::matrix::{IDENTITY, Mat3, multiply};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::node_local_matrix;
use scene_graph::types::{Field, JsString, NodeField, NodePatch, NodeType, SceneNode, Slot};
use serde_json::{Value, json};

use crate::fig::FigFile;
use crate::inspect;
use crate::letters::Letters;
use crate::outline;
use crate::setting::Measurer;
use crate::shapes;

/// Layers nested deeper than this are damage, not design; walking them would use up the stack.
const DEEPEST: usize = 512;

pub struct Document {
    /// A `.fig`, of which only the shown page is a graph.
    fig: Option<Box<FigFile>>,
    /// The page of `fig` in `graph`: its id in the file and in the graph.
    loaded: Option<(String, JsString)>,
    graph: Graph,
    letters: Rc<Letters>,
    /// The texts of the pages shown so far, as they were before they became shapes.
    texts: HashMap<JsString, SceneNode>,
    shown: HashSet<JsString>,
}

pub fn text(s: &JsString) -> String {
    String::from_utf16_lossy(&s.0)
}

pub fn units(s: &str) -> JsString {
    JsString::from(s)
}

fn number(field: &Field<f64>) -> f64 {
    field
        .value()
        .copied()
        .filter(|n| n.is_finite())
        .unwrap_or(0.0)
}

/// Two decimals are finer than a screen shows and half the text to send.
fn short(n: f64) -> f64 {
    (n * 100.0).round() / 100.0
}

impl Document {
    fn new(fig: Option<Box<FigFile>>, graph: Graph, letters: Rc<Letters>) -> Self {
        Self {
            fig,
            loaded: None,
            graph,
            letters,
            texts: HashMap::new(),
            shown: HashSet::new(),
        }
    }

    /// Reads a file by its kind: `fig`, `pen` or `svg`.
    pub fn open(kind: &str, bytes: &[u8]) -> Result<Self, String> {
        let letters = Rc::new(Letters::new().ok_or("the viewer's own letters cannot be read")?);
        let _measures = core_text::measure::install(Rc::new(Measurer(letters.clone())));
        if kind == "fig" {
            return Ok(Self::new(
                Some(Box::new(FigFile::read(bytes)?)),
                e9::fresh_pen_graph()?,
                letters,
            ));
        }
        pen::read::ids::reset(1);
        let mut graph = e9::fresh_pen_graph()?;
        let source = String::from_utf8_lossy(bytes);
        let source = source.strip_prefix('\u{feff}').unwrap_or(&source);
        if kind == "pen" {
            // Pictures and libraries a .pen names lie outside the tab, so none is looked for.
            e9::read_pen_document(&mut graph, None, source, &mut |_| None, &mut |_| None)?;
        } else {
            let page = graph
                .get_pages(false)
                .into_iter()
                .next()
                .ok_or("a document without a page")?;
            let options = e9::svg::Options {
                name: None,
                default_color: None,
                profile: None,
                x: Some(0.0),
                y: Some(0.0),
                keep_empty: false,
            };
            e9::svg::create_svg_nodes(&mut graph, &page, source, &options)?
                .ok_or("nothing is drawn in it")?;
        }
        Ok(Self::new(None, graph, letters))
    }

    /// The layers of the page shown last.
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// The pages by id and name, in their order.
    pub fn pages(&self) -> Vec<(String, String)> {
        if let Some(fig) = &self.fig {
            return fig.pages.clone();
        }
        let name = |id: &JsString| {
            self.graph
                .node(id)
                .and_then(|n| n.name.value())
                .map(text)
                .unwrap_or_default()
        };
        self.graph
            .get_pages(false)
            .iter()
            .map(|id| (text(id), name(id)))
            .collect()
    }

    /// Makes `page` the one in `graph`, and gives its id there.
    fn load(&mut self, page: &str) -> Result<JsString, String> {
        let Some(fig) = &self.fig else {
            return Ok(units(page));
        };
        if let Some((_, id)) = self.loaded.as_ref().filter(|(loaded, _)| loaded == page) {
            return Ok(id.clone());
        }
        self.loaded = None;
        self.texts.clear();
        self.shown.clear();
        // The page before goes first, so the two never stand in memory together.
        self.graph = e9::fresh_pen_graph()?;
        let (graph, id) = fig.page(page)?;
        self.graph = graph;
        self.loaded = Some((page.to_owned(), id.clone()));
        Ok(id)
    }

    /// Lays a page out as the app does when it opens it, and turns its texts into shapes.
    fn show(&mut self, page: &JsString) -> Result<(), String> {
        if !self.shown.insert(page.clone()) {
            return Ok(());
        }
        let _measures = core_text::measure::install(Rc::new(Measurer(self.letters.clone())));
        let mut state = State::default();
        self.graph
            .apply_derived_layout_during(|g| compute_all_layouts(&mut state, g, Some(page)))?;
        let mut texts = Vec::new();
        self.walk(page, |node, _, _| {
            if node.type_.value() == Some(&NodeType::Text) {
                texts.push(node.clone());
            }
        })?;
        for node in texts {
            self.draw_text(node)?;
        }
        Ok(())
    }

    fn draw_text(&mut self, original: SceneNode) -> Result<(), String> {
        let Some(id) = original.id.value().cloned() else {
            return Ok(());
        };
        let mut node = original.clone();
        if outline::saved_glyphs(&node).is_empty() {
            node.derived_text_glyphs = Field::Value(Some(self.letters.glyphs(&node)));
        }
        let borrowed = outline::borrowed_characters(&node);
        let Some(shape) = outline::as_shape(&node) else {
            return Ok(());
        };
        self.texts.insert(id.clone(), original);
        let shapes = outline::layered(shape.clone());
        let graph = &mut self.graph;
        if let ([only], true) = (&shapes[..], borrowed.is_empty()) {
            if let Some(slot) = graph.node_mut(&id) {
                *slot = only.clone();
            }
            return Ok(());
        }
        // Characters only the system can draw stand beside the outlines, in a frame of their own.
        let mut frame = shape;
        frame.type_ = Field::Value(NodeType::Frame);
        frame.fills = Field::Value(Vec::new());
        frame.strokes = Field::Value(Vec::new());
        frame.fill_geometry = Field::Value(Vec::new());
        frame.clips_content = Field::Value(false);
        frame.child_ids = Field::Value(Vec::new());
        if let Some(slot) = graph.node_mut(&id) {
            *slot = frame;
        }
        for mut shape in shapes {
            let drawn = graph.create_node("VECTOR", &id, &NodePatch(Vec::new()))?;
            shape.id = Field::Value(drawn.clone());
            shape.parent_id = Field::Value(Some(id.clone()));
            shape.x = Field::Value(0.0);
            shape.y = Field::Value(0.0);
            shape.rotation = Field::Value(0.0);
            shape.flip_x = Field::Value(false);
            shape.flip_y = Field::Value(false);
            shape.opacity = Field::Value(1.0);
            shape.effects = Field::Value(Vec::new());
            shape.is_mask = Field::Value(false);
            if let Some(slot) = graph.node_mut(&drawn) {
                *slot = shape;
            }
        }
        for (characters, x, y, size) in borrowed {
            let made = graph.create_node(
                "TEXT",
                &id,
                &NodePatch(vec![
                    NodeField::Text(Slot::Value(units(&characters))),
                    NodeField::Fontfamily(Slot::Value(units("sans-serif"))),
                    NodeField::Fontsize(Slot::Value(size)),
                    NodeField::X(Slot::Value(x)),
                    NodeField::Y(Slot::Value(y - size)),
                ]),
            )?;
            if let Some(slot) = graph.node_mut(&made) {
                slot.fills = node.fills.clone();
            }
        }
        Ok(())
    }

    /// Visits what lies under `root`, parents first, with each layer's place in the page.
    fn walk(
        &self,
        root: &JsString,
        mut visit: impl FnMut(&SceneNode, &Mat3, usize),
    ) -> Result<(), String> {
        let graph = self.graph();
        let children = |id: &JsString| {
            graph
                .node(id)
                .and_then(|n| n.child_ids.value())
                .map_or(&[][..], Vec::as_slice)
        };
        let mut left: Vec<(&JsString, Mat3, usize)> = children(root)
            .iter()
            .rev()
            .map(|id| (id, IDENTITY, 0))
            .collect();
        while let Some((id, parent, depth)) = left.pop() {
            let Some(node) = graph.node(id) else { continue };
            if depth > DEEPEST {
                return Err("its layers are nested too deep".to_owned());
            }
            let place = multiply(&parent, &node_local_matrix(node));
            visit(node, &place, depth);
            left.extend(
                children(id)
                    .iter()
                    .rev()
                    .map(|child| (child, place, depth + 1)),
            );
        }
        Ok(())
    }

    /// A page: its layers in drawing order, each with its place, and the fonts it lacks.
    pub fn page(&mut self, page: &str) -> Result<Value, String> {
        let page = self.load(page)?;
        let mut layers = Vec::new();
        let mut missing: Vec<String> = Vec::new();
        let first = !self.shown.contains(&page);
        if first {
            // Read before the texts become shapes: their own names, kinds and fonts.
            self.walk(&page, |node, _, _| {
                if node.type_.value() == Some(&NodeType::Text)
                    && outline::saved_glyphs(node).is_empty()
                {
                    let own = node.font_family.value();
                    let runs = node.style_runs.value().map_or(&[][..], Vec::as_slice);
                    for family in runs
                        .iter()
                        .filter_map(|r| r.style.font_family.value())
                        .chain(own)
                    {
                        let family = text(family);
                        if family != "Inter" && !missing.contains(&family) {
                            missing.push(family);
                        }
                    }
                }
            })?;
        }
        self.show(&page)?;
        self.walk(&page, |node, place, depth| {
            let Some(id) = node.id.value() else { return };
            let parent = node.parent_id.value().and_then(Option::as_ref);
            if parent.is_some_and(|p| self.texts.contains_key(p)) {
                return;
            }
            let kind = if self.texts.contains_key(id) {
                "TEXT"
            } else {
                node.type_.value().map_or("", |t| t.as_str())
            };
            let at = [place[0], place[3], place[1], place[4], place[2], place[5]]
                .map(|n| (n * 1e5).round() / 1e5);
            layers.push(json!({
                "id": text(id),
                "name": node.name.value().map(text).unwrap_or_default(),
                "kind": kind,
                "depth": depth,
                "hidden": node.visible.value() == Some(&false),
                "w": short(number(&node.width)),
                "h": short(number(&node.height)),
                "at": at,
            }));
        })?;
        Ok(json!({ "layers": layers, "missing": missing }))
    }

    fn options(&self) -> SvgExportOptions<'_> {
        SvgExportOptions {
            xml_declaration: false,
            boolean_path: Some(&shapes::boolean_path),
            stroke_outline: Some(&shapes::stroke_outline),
            ..SvgExportOptions::default()
        }
    }

    /// A layer with everything in it as an SVG, and where its top left corner lies on the page.
    pub fn picture(&self, id: &str) -> Result<Option<(f64, f64, String)>, String> {
        let id = units(id);
        let graph = self.graph();
        let page = graph.page_of(&id).ok_or("no such layer")?;
        let world = |id: &JsString| {
            let mut place = IDENTITY;
            let mut now = graph.node(id);
            let mut steps = 0;
            while let Some(node) = now.filter(|_| steps <= DEEPEST) {
                place = multiply(&node_local_matrix(node), &place);
                steps += 1;
                now = node
                    .parent_id
                    .value()
                    .and_then(Option::as_ref)
                    .and_then(|p| graph.node(p));
            }
            (place[2], place[5])
        };
        let ids = [id];
        let bounds = scene_graph::scene::geometry::visual::compute_descendant_visual_bounds(
            &ids,
            &|id| graph.node(id),
            &mut |id| world(id),
        )?;
        let svg = core_svg_export::render_nodes_to_svg(graph, &page, &ids, &self.options())?;
        Ok(bounds.zip(svg).map(|(b, svg)| (b.min_x, b.min_y, svg)))
    }

    /// What the small panel shows of a layer.
    pub fn inspect(&self, id: &str) -> Result<Value, String> {
        let id = units(id);
        let node = self
            .texts
            .get(&id)
            .or_else(|| self.graph().node(&id))
            .ok_or("no such layer")?;
        Ok(inspect::layer(self.graph(), node))
    }

    /// The whole page as one SVG, for comparing with the app's own export.
    pub fn page_svg(&mut self, page: &str) -> Result<String, String> {
        let page = self.load(page)?;
        self.show(&page)?;
        let ids = self
            .graph()
            .node(&page)
            .and_then(|p| p.child_ids.value().cloned())
            .unwrap_or_default();
        Ok(
            core_svg_export::render_nodes_to_svg(self.graph(), &page, &ids, &self.options())?
                .unwrap_or_default(),
        )
    }
}
