//! `editor/variations.ts` and `variations/{create,pick}.ts`: sets of variations, copies of a layer
//! side by side in a section beside it, one of which can replace it.

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::plugin_data::schema::units;
use scene_graph::scene::variations::{VariationSetView, with_variation_set};
use scene_graph::types::{JsString, NodeField, NodePatch, Record, SceneNode, Slot};
use sg_script::encode::{enc_ids, enc_js};

use crate::text::js_trim;
use crate::{Editor, R, assert_node_editable, kind, node_id, patch, truthy_parent};

const SECTION_PADDING: f64 = 80.0;
const GAP: f64 = 80.0;
const MAX_COUNT: f64 = 8.0;
const LABEL_MAX_LENGTH: usize = 40;
const MAX_LAYERS: f64 = 10_000.0;
const SECTION_REFUSAL: &str = "A section cannot be varied; select a frame inside it";

#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// What a request on a layer copies (`VariationSource`, create.ts:44).
struct Source {
    source: JsString,
    original: JsString,
    section: Option<JsString>,
}

/// `rectsOverlap(rect, obstacle, gap)` (space.ts:31).
fn rects_overlap(rect: Rect, obstacle: Rect, gap: f64) -> bool {
    rect.x < obstacle.x + obstacle.width + gap
        && rect.x + rect.width + gap > obstacle.x
        && rect.y < obstacle.y + obstacle.height + gap
        && rect.y + rect.height + gap > obstacle.y
}

#[derive(Clone, Copy, PartialEq)]
enum Direction {
    Right,
    Below,
}

/// `spaceToward(request, anchor, direction)` (space.ts:43).
fn space_toward(
    obstacles: &[Rect],
    size: (f64, f64),
    gap: f64,
    anchor: Rect,
    direction: Direction,
) -> Rect {
    let (width, height) = size;
    let horizontal = direction == Direction::Right;
    let start = match direction {
        Direction::Right => anchor.x + anchor.width + gap,
        Direction::Below => anchor.y + anchor.height + gap,
    };
    let mut candidates = vec![start];
    for obstacle in obstacles {
        let edge = match direction {
            Direction::Right => obstacle.x + obstacle.width + gap,
            Direction::Below => obstacle.y + obstacle.height + gap,
        };
        if edge > start {
            candidates.push(edge);
        }
    }
    candidates.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let place = |offset: f64| {
        if horizontal {
            Rect {
                x: offset,
                y: anchor.y,
                width,
                height,
            }
        } else {
            Rect {
                x: anchor.x,
                y: offset,
                width,
                height,
            }
        }
    };
    for offset in &candidates {
        let rect = place(*offset);
        if !obstacles.iter().any(|o| rects_overlap(rect, *o, gap)) {
            return rect;
        }
    }
    place(candidates.last().copied().unwrap_or(start))
}

/// `findEmptySpace` with the directions `right` then `below` (space.ts:83).
fn find_empty_space(obstacles: &[Rect], size: (f64, f64), anchor: Rect) -> Rect {
    let mut best: Option<(Rect, f64)> = None;
    for direction in [Direction::Right, Direction::Below] {
        let rect = space_toward(obstacles, size, GAP, anchor, direction);
        let away = match direction {
            Direction::Right => rect.x - (anchor.x + anchor.width + GAP),
            Direction::Below => rect.y - (anchor.y + anchor.height + GAP),
        };
        if best.is_none_or(|(_, d)| away < d) {
            best = Some((rect, away));
        }
    }
    best.map_or(anchor, |(rect, _)| rect)
}

fn num(field: &scene_graph::types::Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

fn name_text(node: &SceneNode) -> String {
    node.name.value().map(|n| n.spelled()).unwrap_or_default()
}

/// `variationSource(graph, node)` (create.ts:56): what to copy, or the reason it cannot be varied.
fn variation_source(g: &Graph, node: &SceneNode) -> R<Result<Source, String>> {
    let id = node_id(node);
    if let Some(view) = g.variation_set_of(&id)? {
        let Some(version) = g.version_of(&view, &id)? else {
            return Ok(Err(SECTION_REFUSAL.to_owned()));
        };
        let Some(original) = view.original.clone() else {
            return Ok(Err("The layer these are variations of is gone".to_owned()));
        };
        return Ok(Ok(Source {
            source: version,
            original,
            section: Some(view.section),
        }));
    }
    let refusal = match kind(node) {
        "CANVAS" => Some("A page cannot be varied; select a layer on it"),
        "SECTION" => Some(SECTION_REFUSAL),
        "COMPONENT_SET" => Some("A component set cannot be varied; select one of its variants"),
        _ => None,
    };
    if let Some(refusal) = refusal {
        return Ok(Err(refusal.to_owned()));
    }
    if let Some(parent) = truthy_parent(node)
        && g.find_instance_ancestor(parent).is_some()
    {
        return Ok(Err(
            "A layer inside an instance cannot be varied; vary the instance or its \
            main component"
                .to_owned(),
        ));
    }
    if assert_node_editable(g, &id).is_err() {
        return Ok(Err(format!(
            "\"{}\" belongs to a library and cannot be changed here",
            name_text(node)
        )));
    }
    Ok(Ok(Source {
        source: id.clone(),
        original: id.clone(),
        section: g.variation_set_for_original(&id).map(|v| v.section),
    }))
}

/// `variationRefusal(graph, nodeId)` (create.ts:84).
fn variation_refusal(g: &Graph, id: &JsString) -> R<Option<String>> {
    let Some(node) = g.node(id) else {
        return Ok(Some(format!("Node \"{}\" not found", id.spelled())));
    };
    Ok(variation_source(g, node)?.err())
}

fn page_obstacles(g: &Graph, page: &JsString, except: Option<&JsString>) -> Vec<Rect> {
    g.get_children(page)
        .iter()
        .filter(|id| Some(*id) != except)
        .filter_map(|id| g.node(id))
        .map(|n| {
            let b = g.axis_aligned_bounds_in_parent(&[n], page);
            Rect {
                x: b.x,
                y: b.y,
                width: b.width,
                height: b.height,
            }
        })
        .collect()
}

/// `spaceBeside(graph, pageId, original, size, sectionId)` (create.ts:122).
fn space_beside(
    g: &Graph,
    page: &JsString,
    original: &SceneNode,
    size: (f64, f64),
    section: Option<&JsString>,
) -> R<Rect> {
    let top = g
        .closest(&node_id(original), &mut |_, n| {
            Ok(truthy_parent(n) == Some(page))
        })?
        .and_then(|id| g.node(&id).cloned())
        .unwrap_or_else(|| original.clone());
    let b = g.axis_aligned_bounds_in_parent(&[&top], page);
    let anchor = Rect {
        x: b.x,
        y: b.y,
        width: b.width,
        height: b.height,
    };
    Ok(find_empty_space(
        &page_obstacles(g, page, section),
        size,
        anchor,
    ))
}

fn set_value(original: &JsString, fingerprint: &str) -> JsValue {
    let mut object = js_value::JsObject::new();
    object.insert("version", JsValue::Number(1.0));
    object.insert("originalId", JsValue::String(original.0.clone()));
    object.insert("originalFingerprint", units(fingerprint));
    JsValue::Object(object)
}

/// `createVariations(graph, nodeId, request)` (create.ts:178): the section, original and versions.
pub(crate) fn create_variations(
    g: &mut Graph,
    id: &JsString,
    count: f64,
    labels: &[JsString],
) -> R<(JsString, JsString, Vec<JsString>)> {
    let Some(node) = g.node(id).cloned() else {
        return Err(format!("Error: Node \"{}\" not found", id.spelled()));
    };
    let found = variation_source(g, &node)?.map_err(|text| format!("Error: {text}"))?;
    let source = g.node(&found.source).cloned().ok_or("Error: source gone")?;
    let original = g
        .node(&found.original)
        .cloned()
        .ok_or("Error: original gone")?;
    // `checkRequest`.
    if count.fract() != 0.0 || !(1.0..=MAX_COUNT).contains(&count) {
        return Err(format!("Error: Ask for 1 to 8 versions, not {count}"));
    }
    if labels.len() as f64 > count {
        return Err(format!(
            "Error: {} labels for {count} versions",
            labels.len()
        ));
    }
    if let Some(long) = labels
        .iter()
        .find(|l| js_trim(&l.0).len() > LABEL_MAX_LENGTH)
    {
        return Err(format!(
            "Error: Label \"{}\" is longer than 40 characters",
            long.spelled()
        ));
    }
    let layers = g.count_descendants(&found.source) + 1.0;
    if layers * count > MAX_LAYERS {
        return Err(format!(
            "Error: {count} copies of {layers} layers make {} layers, more than the 10000 one \
             request may copy; ask for fewer versions or vary a smaller layer",
            layers * count
        ));
    }
    let section_id = match &found.section {
        Some(section) => section.clone(),
        None => create_section(g, &original, &source, count)?,
    };
    if found.section.is_some()
        && let Some(set) = g
            .node(&section_id)
            .and_then(scene_graph::scene::variations::read_variation_set)
    {
        let fingerprint = g.variation_fingerprint(&found.original)?;
        let mut next = set.clone();
        if let JsValue::Object(object) = &mut next {
            object.insert("originalFingerprint", units(&fingerprint));
        }
        let section = g.node(&section_id).cloned().ok_or("Error: section gone")?;
        let entries = with_variation_set(&section, Some(&next))?;
        g.update_node(
            &section_id,
            patch(vec![NodeField::Plugindata(Slot::Value(entries))]),
        )?;
    }
    let existing = g.get_children(&section_id);
    let mut right = SECTION_PADDING - GAP;
    for child in &existing {
        if let Some(n) = g.node(child) {
            right = right.max(num(&n.x) + num(&n.width));
        }
    }
    let mut versions: Vec<JsString> = Vec::new();
    for index in 0..(count as usize) {
        let text = labels
            .get(index)
            .map(|l| js_trim(&l.0).to_vec())
            .filter(|t| !t.is_empty());
        let mut name: Vec<u16> = format!("V{}", existing.len() + index + 1)
            .encode_utf16()
            .collect();
        if let Some(text) = text {
            name.extend(" \u{b7} ".encode_utf16());
            name.extend(text);
        }
        let overrides = patch(vec![
            NodeField::Name(Slot::Value(JsString(name))),
            NodeField::X(Slot::Value(
                right + GAP + index as f64 * (num(&source.width) + GAP),
            )),
            NodeField::Y(Slot::Value(SECTION_PADDING)),
            NodeField::Rotation(Slot::Value(0.0)),
            NodeField::Visible(Slot::Value(true)),
            NodeField::Locked(Slot::Value(false)),
        ]);
        if let Some(copy) = g.copy_version(&found.source, &section_id, &overrides)? {
            versions.push(copy);
        }
    }
    if let Some(last) = versions.last().and_then(|id| g.node(id)).cloned() {
        let section = g.node(&section_id).cloned().ok_or("Error: section gone")?;
        let bottom = g
            .get_children(&section_id)
            .iter()
            .filter_map(|c| g.node(c))
            .map(|v| num(&v.y) + num(&v.height))
            .fold(f64::NEG_INFINITY, f64::max);
        let size = (
            num(&section.width).max(num(&last.x) + num(&last.width) + SECTION_PADDING),
            num(&section.height).max(bottom + SECTION_PADDING),
        );
        fit_section(g, &section, &original, size)?;
    }
    Ok((section_id, found.original, versions))
}

/// `fitSection(graph, section, original, size)` (create.ts:143).
fn fit_section(
    g: &mut Graph,
    section: &SceneNode,
    original: &SceneNode,
    size: (f64, f64),
) -> R<()> {
    let Some(page) = truthy_parent(section).cloned() else {
        return Ok(());
    };
    let id = node_id(section);
    let grown = Rect {
        x: num(&section.x),
        y: num(&section.y),
        width: size.0,
        height: size.1,
    };
    let covers = page_obstacles(g, &page, Some(&id))
        .iter()
        .any(|b| rects_overlap(grown, *b, 0.0));
    let space = if covers {
        space_beside(g, &page, original, size, Some(&id))?
    } else {
        grown
    };
    g.update_node(
        &id,
        patch(vec![
            NodeField::X(Slot::Value(space.x)),
            NodeField::Y(Slot::Value(space.y)),
            NodeField::Width(Slot::Value(size.0)),
            NodeField::Height(Slot::Value(size.1)),
        ]),
    )?;
    Ok(())
}

/// `createSection(graph, original, source, count)` (create.ts:153).
fn create_section(
    g: &mut Graph,
    original: &SceneNode,
    source: &SceneNode,
    count: f64,
) -> R<JsString> {
    let Some(page) = g.page_of(&node_id(original)) else {
        return Err(format!("Error: \"{}\" is on no page", name_text(original)));
    };
    let size = (
        SECTION_PADDING * 2.0 + count * num(&source.width) + (count - 1.0) * GAP,
        SECTION_PADDING * 2.0 + num(&source.height),
    );
    let space = space_beside(g, &page, original, size, None)?;
    let modes = match truthy_parent(original) {
        Some(parent) => g.resolved_variable_modes(parent),
        None => Record::default(),
    };
    let mut name: Vec<u16> = "Variations \u{b7} ".encode_utf16().collect();
    name.extend(&original.name.value().cloned().unwrap_or_default().0);
    let overrides: NodePatch = patch(vec![
        NodeField::Name(Slot::Value(JsString(name))),
        NodeField::X(Slot::Value(space.x)),
        NodeField::Y(Slot::Value(space.y)),
        NodeField::Width(Slot::Value(size.0)),
        NodeField::Height(Slot::Value(size.1)),
        NodeField::Variablemodes(Slot::Value(modes)),
    ]);
    let section_id = g.create_node("SECTION", &page, &overrides)?;
    let fingerprint = g.variation_fingerprint(&node_id(original))?;
    let section = g.node(&section_id).cloned().ok_or("Error: section gone")?;
    let entries = with_variation_set(&section, Some(&set_value(&node_id(original), &fingerprint)))?;
    g.update_node(
        &section_id,
        patch(vec![NodeField::Plugindata(Slot::Value(entries))]),
    )?;
    Ok(section_id)
}

impl Editor {
    /// `pickProblemOf(graph, view, versionId)` (pick.ts:15).
    fn pick_problem_of(
        &self,
        g: &Graph,
        view: &VariationSetView,
        version: &JsString,
    ) -> Option<String> {
        let problem = g.variation_pick_problem(view, version);
        if problem.is_some() {
            return problem.map(|p| p.as_str().to_owned());
        }
        let original = view.original.as_ref()?;
        assert_node_editable(g, original)
            .err()
            .map(|_| "original-not-editable".to_owned())
    }

    /// `getVariationSet(nodeId)`, encoded as the driver spells it.
    pub fn get_variation_set(&self, g: &Graph, id: &JsString) -> R<String> {
        let Some(view) = g.variation_set_of(id)? else {
            return Ok("null".to_owned());
        };
        let version = g.version_of(&view, id)?;
        let problem = match &version {
            Some(v) => self.pick_problem_of(g, &view, v),
            None => Some("not-a-version".to_owned()),
        };
        Ok(format!(
            "{{\"sectionId\":{},\"originalId\":{},\"versionIds\":{},\"versionId\":{},\"pickProblem\":{}}}",
            enc_js(&view.section),
            view.original
                .as_ref()
                .map_or_else(|| "null".to_owned(), enc_js),
            enc_ids(&view.versions),
            version.as_ref().map_or_else(|| "null".to_owned(), enc_js),
            problem.map_or_else(|| "null".to_owned(), |p| format!("\"{p}\"")),
        ))
    }

    /// `isVariationOriginalChanged(nodeId)`.
    pub fn is_variation_original_changed(&self, g: &Graph, id: &JsString) -> R<bool> {
        match g.variation_set_of(id)? {
            Some(view) => g.original_changed_since(&view),
            None => Ok(false),
        }
    }

    /// `canCreateVariations(nodeId)`.
    pub fn can_create_variations(&self, g: &Graph, id: &JsString) -> R<bool> {
        Ok(variation_refusal(g, id)?.is_none())
    }

    /// `createVariations(nodeId, request)`, encoded as the driver spells it.
    pub fn create_variations_of(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        count: f64,
        labels: &[JsString],
    ) -> R<(JsString, JsString, Vec<JsString>)> {
        let created = self.record_edit(g, "Create variations", true, false, |_, g| {
            create_variations(g, id, count, labels)
        })?;
        self.request_render();
        Ok(created)
    }

    /// `duplicateAsVariation(nodeId)`.
    pub fn duplicate_as_variation(
        &mut self,
        g: &mut Graph,
        id: &JsString,
    ) -> R<(JsString, JsString, Vec<JsString>)> {
        let created = self.create_variations_of(g, id, 1.0, &[])?;
        self.set_selected_ids(created.2.clone());
        Ok(created)
    }

    /// `pickVariation(versionId)`.
    pub fn pick_variation(&mut self, g: &mut Graph, version: &JsString) -> R<JsString> {
        // `assertVariationPickable`.
        let (view, _, problem) = g.variation_to_pick(version)?;
        if let Some(problem) = problem {
            return Err(problem.error(version));
        }
        if let Some(original) = &view.original {
            assert_node_editable(g, original)?;
        }
        let original = self.record_edit(g, "Use variation", true, false, |e, g| {
            let picked = g.apply_variation(version)?;
            e.run_layout_for_node(g, &picked)?;
            Ok(picked)
        })?;
        self.set_selected_ids(vec![original.clone()]);
        self.request_render();
        Ok(original)
    }

    /// `discardVariations(nodeId)`.
    pub fn discard_variations(&mut self, g: &mut Graph, id: &JsString) -> R<Option<JsString>> {
        let original = self.record_edit(g, "Discard variations", true, false, |_, g| {
            g.discard_variations(id)
        })?;
        self.set_selected_ids(original.iter().cloned().collect());
        self.request_render();
        Ok(original)
    }
}

/// The driver's spelling of a created set: `{sectionId, originalId, versionIds}`.
pub(super) fn created_text(created: &(JsString, JsString, Vec<JsString>)) -> String {
    format!(
        "{{\"sectionId\":{},\"originalId\":{},\"versionIds\":{}}}",
        enc_js(&created.0),
        enc_js(&created.1),
        enc_ids(&created.2)
    )
}
