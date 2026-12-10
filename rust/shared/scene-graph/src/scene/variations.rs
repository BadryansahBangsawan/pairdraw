//! Sets of variations (slice S6): `variations/`. A section marked with a `variationSet` holds
//! versions of one original layer; `copy_version` makes a version, `apply_variation` makes the
//! original look like one, and `discard_variations` drops the set.
//!
//! The TS code reads node objects that `updateNode` writes in place; here every read goes back to
//! the graph, which gives the same values.

use indexmap::{IndexMap, IndexSet};
use js_value::JsValue;

use super::fields::{PatchExt, get};
use super::plugin_data::fields::{VARIATION_SET, VARIATION_STAND_IN};
use super::plugin_data::{read_plugin_data, schema, with_plugin_data};
use super::rules::normalize_effects;
use super::values::deep_eq;
use super::{Graph, GraphResult, child_ids, kind_of, truthy_id};
use crate::types::{
    Field, JsString, NodeField, NodePatch, PluginDataEntry, PrototypeAction, SceneNode, Slot,
};

/// `variationSetSchema` (schema.ts:20).
pub fn variation_set_schema(value: &JsValue) -> Option<JsValue> {
    schema::Obj::new(value)?
        .req("version", |v| {
            matches!(v, JsValue::Number(n) if *n == 1.0).then(|| v.clone())
        })?
        .req("originalId", schema::non_empty)?
        .opt("originalFingerprint", schema::any_string)?
        .end()
}

/// The keys of a node as `createDefaultNode` lays them out, the order `Object.keys(node)` gives.
pub(crate) const NODE_KEY_ORDER: [&str; 176] = [
    "id",
    "type",
    "name",
    "parentId",
    "childIds",
    "x",
    "y",
    "width",
    "height",
    "rotation",
    "source",
    "derivedLayout",
    "fills",
    "strokes",
    "effects",
    "layoutGrids",
    "guides",
    "fillStyleId",
    "strokeStyleId",
    "textStyleId",
    "effectStyleId",
    "gridStyleId",
    "sharedStyleType",
    "opacity",
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomRightRadius",
    "bottomLeftRadius",
    "independentCorners",
    "cornerSmoothing",
    "visible",
    "locked",
    "clipsContent",
    "overflowDirection",
    "scrollBehavior",
    "text",
    "fontSize",
    "fontFamily",
    "fontWeight",
    "italic",
    "fontStyle",
    "textAlignHorizontal",
    "textDirection",
    "textLanguage",
    "leadingTrim",
    "lineHeight",
    "letterSpacing",
    "layoutMode",
    "layoutDirection",
    "layoutWrap",
    "primaryAxisAlign",
    "counterAxisAlign",
    "primaryAxisSizing",
    "counterAxisSizing",
    "itemSpacing",
    "counterAxisSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "blendMode",
    "layoutPositioning",
    "layoutGrow",
    "layoutAlignSelf",
    "vectorNetwork",
    "handleMirroring",
    "fillGeometry",
    "strokeGeometry",
    "arcData",
    "textAlignVertical",
    "textAutoResize",
    "textCase",
    "textDecoration",
    "textDecorationStyle",
    "textDecorationThickness",
    "textDecorationFills",
    "textDecorationSkipInk",
    "textUnderlineOffset",
    "maxLines",
    "textParagraphs",
    "listSpacing",
    "paragraphSpacing",
    "paragraphIndent",
    "hangingList",
    "styleRuns",
    "fontVariations",
    "opticalSizeFromFontSize",
    "fontFeatures",
    "horizontalConstraint",
    "verticalConstraint",
    "strokeCap",
    "strokeJoin",
    "dashPattern",
    "borderTopWeight",
    "borderRightWeight",
    "borderBottomWeight",
    "borderLeftWeight",
    "independentStrokeWeights",
    "strokeWeight",
    "strokeAlign",
    "strokeMiterLimit",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "targetAspectRatio",
    "connectorStart",
    "connectorEnd",
    "connectorLineType",
    "connectorStartCap",
    "connectorEndCap",
    "connectorControlPoints",
    "connectorCurveHandles",
    "connectorLabelPosition",
    "isMask",
    "maskType",
    "maskIsOutline",
    "gridTemplateColumns",
    "gridChildHorizontalAlign",
    "gridChildVerticalAlign",
    "gridTemplateRows",
    "gridColumnGap",
    "gridRowGap",
    "gridPosition",
    "counterAxisAlignContent",
    "itemReverseZIndex",
    "strokesIncludedInLayout",
    "expanded",
    "textTruncation",
    "autoRename",
    "pointCount",
    "starInnerRadius",
    "shapeWithTextType",
    "shapeUserHeight",
    "shapeTruncates",
    "componentId",
    "instanceOverrides",
    "componentPropertyDefinitions",
    "componentPropertyReferences",
    "componentPropertyAssignments",
    "componentPropertyValues",
    "componentKey",
    "sourceLibraryKey",
    "publishId",
    "overrideKey",
    "sharedSymbolVersion",
    "publishedVersion",
    "librarySource",
    "isPublishable",
    "isSymbolPublishable",
    "isExposedInstance",
    "symbolDescription",
    "symbolLinks",
    "annotations",
    "measurements",
    "variantPropSpecs",
    "boundVariables",
    "variableBindingScales",
    "variableAssignmentScales",
    "componentScale",
    "variableModes",
    "exportSettings",
    "status",
    "pluginData",
    "pluginRelaunchData",
    "prototypeReactions",
    "internalOnly",
    "flipX",
    "flipY",
    "textPicture",
    "derivedTextGlyphs",
    "derivedTextHeight",
    "textPathData",
    "textPathBox",
    "booleanOperation",
];

/// `MAIN_COMPONENT_FIELDS` (fields/components.ts:7).
const MAIN_COMPONENT_FIELDS: [&str; 13] = [
    "componentKey",
    "componentPropertyDefinitions",
    "variantPropSpecs",
    "sourceLibraryKey",
    "publishId",
    "overrideKey",
    "sharedSymbolVersion",
    "publishedVersion",
    "librarySource",
    "isPublishable",
    "isSymbolPublishable",
    "symbolDescription",
    "symbolLinks",
];

/// `OWN_FIELDS` (pick.ts:50): never taken from a version.
const OWN_FIELDS: [&str; 5] = ["id", "parentId", "childIds", "source", "status"];

/// `ORIGINAL_PLACE_FIELDS` (pick.ts:59): what the original keeps of its own place.
const ORIGINAL_PLACE_FIELDS: [&str; 14] = [
    "name",
    "x",
    "y",
    "rotation",
    "horizontalConstraint",
    "verticalConstraint",
    "layoutPositioning",
    "layoutGrow",
    "layoutAlignSelf",
    "gridPosition",
    "gridChildHorizontalAlign",
    "gridChildVerticalAlign",
    "visible",
    "locked",
];

/// `VariationPickProblem` (pick.ts:15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickProblem {
    NotInSet,
    NotAVersion,
    OriginalMissing,
    OriginalInInstance,
    OriginalLocked,
    VersionTypeDiffers,
}

impl PickProblem {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotInSet => "not-in-set",
            Self::NotAVersion => "not-a-version",
            Self::OriginalMissing => "original-missing",
            Self::OriginalInInstance => "original-in-instance",
            Self::OriginalLocked => "original-locked",
            Self::VersionTypeDiffers => "version-type-differs",
        }
    }

    /// `new VariationError(problem, nodeId)` as error text (pick.ts:23).
    pub fn error(self, node_id: &JsString) -> String {
        let message = match self {
            Self::NotInSet => format!("\"{node_id}\" is not in a set of variations"),
            Self::NotAVersion => {
                format!("\"{node_id}\" is not a version: pick one of the set's layers")
            }
            Self::OriginalMissing => {
                "The layer these are variations of is gone; discard them instead".into()
            }
            Self::OriginalInInstance => "The layer these are variations of is inside an \
                instance; vary the instance or its main component"
                .into(),
            Self::OriginalLocked => "The layer these are variations of is locked; unlock it \
                to replace it with a version"
                .into(),
            Self::VersionTypeDiffers => "This version is a different kind of layer than the \
                original (such as a frame for an instance), so it cannot replace it; change the \
                layers inside a version instead of replacing the version, or make a new version"
                .into(),
        };
        format!("VariationError: {message}")
    }
}

/// `VariationSetView` (model.ts:8), by ids.
#[derive(Clone, Debug)]
pub struct VariationSetView {
    pub section: JsString,
    pub set: JsValue,
    /// The original, or `None` when it is gone or unusable.
    pub original: Option<JsString>,
    pub versions: Vec<JsString>,
}

fn entries(node: &SceneNode) -> Option<&[PluginDataEntry]> {
    node.plugin_data.value().map(Vec::as_slice)
}

/// The stand-in mark of a layer (`standInMark`, pick.ts:72).
fn stand_in_mark(node: &SceneNode) -> Option<JsString> {
    match read_plugin_data(entries(node), &VARIATION_STAND_IN)? {
        JsValue::String(s) => Some(JsString(s)),
        _ => None,
    }
}

/// `withStandIn(node, mainId)` (copy.ts:11).
pub fn with_stand_in(
    node: &SceneNode,
    main_id: Option<&JsString>,
) -> GraphResult<Vec<PluginDataEntry>> {
    let value = main_id.map(|id| JsValue::String(id.0.clone()));
    with_plugin_data(entries(node), &VARIATION_STAND_IN, value.as_ref())
}

/// `readVariationSet(node)` (model.ts:21).
pub fn read_variation_set(node: &SceneNode) -> Option<JsValue> {
    if kind_of(node) != "SECTION" {
        return None;
    }
    read_plugin_data(entries(node), &VARIATION_SET)
}

/// `withVariationSet(node, set)` (model.ts:29).
pub fn with_variation_set(
    node: &SceneNode,
    set: Option<&JsValue>,
) -> GraphResult<Vec<PluginDataEntry>> {
    with_plugin_data(entries(node), &VARIATION_SET, set)
}

/// `standsIn(version, original)` (match.ts:43).
pub fn stands_in(version: &SceneNode, original: &SceneNode) -> bool {
    if !is_main(Some(original)) {
        return false;
    }
    stand_in_mark(version).is_some_and(|mark| original.id.value() == Some(&mark))
}

fn is_main(node: Option<&SceneNode>) -> bool {
    node.is_some_and(|n| matches!(kind_of(n), "COMPONENT" | "COMPONENT_SET"))
}

fn plugin_patch(entries: Vec<PluginDataEntry>) -> NodePatch {
    NodePatch(vec![NodeField::Plugindata(Slot::Value(entries))])
}

fn id_of(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

/// A field as `Array.prototype.join` writes it: `undefined` and `null` are empty.
fn join_text(field: Option<NodeField>) -> String {
    let Some(field) = field else {
        return String::new();
    };
    let text = super::values::value_text(&field);
    match text.as_str() {
        r#"{"$undefined":true}"# | "null" => String::new(),
        r#"{"$num":"NaN"}"# => "NaN".into(),
        r#"{"$num":"Infinity"}"# => "Infinity".into(),
        r#"{"$num":"-Infinity"}"# => "-Infinity".into(),
        r#"{"$num":"-0"}"# => "0".into(),
        _ => match field {
            NodeField::Type(Slot::Value(t)) => t.as_str().into(),
            NodeField::Name(Slot::Value(s)) | NodeField::Text(Slot::Value(s)) => s.to_string(),
            _ => text,
        },
    }
}

fn length_of(node: &SceneNode, name: &str) -> GraphResult<String> {
    let len = match name {
        "fills" => node.fills.value().map(Vec::len),
        _ => node.child_ids.value().map(Vec::len),
    };
    len.map(|n| n.to_string()).ok_or_else(|| {
        "TypeError: Cannot read properties of undefined (reading 'length')".to_owned()
    })
}

/// `hashText(hash, text)` (model.ts:94), over UTF-16 units.
fn hash_text(hash: u32, text: &[u16]) -> u32 {
    text.iter().fold(hash, |next, unit| {
        (next ^ u32::from(*unit)).wrapping_mul(0x0100_0193)
    })
}

impl Graph {
    /// `plainFrameFields()` (copy.ts:16).
    fn plain_frame_fields(&self) -> GraphResult<NodePatch> {
        let frame = super::defaults::create_default_node(
            JsString::default(),
            "FRAME",
            &NodePatch::default(),
        )?;
        let mut patch = NodePatch(vec![]);
        if let Some(t) = get(&frame, "type") {
            patch.put(t);
        }
        for key in MAIN_COMPONENT_FIELDS {
            if let Some(field) = get(&frame, key) {
                patch.put(field);
            }
        }
        Ok(patch)
    }

    /// `instanceInPlace(graph, component, copy, index)` (copy.ts:26).
    fn instance_in_place(
        &mut self,
        component: &JsString,
        copy: &JsString,
        index: usize,
    ) -> GraphResult<()> {
        let Some(node) = self.nodes.get(copy) else {
            return Ok(());
        };
        let parent = truthy_id(&node.parent_id).cloned();
        let instance = match &parent {
            Some(parent) => {
                let overrides = NodePatch(
                    ["name", "x", "y"]
                        .iter()
                        .map(|key| get(node, key).unwrap_or_else(|| undefined_named(key)))
                        .collect(),
                );
                self.create_instance(component, parent, &overrides)?
            }
            None => None,
        };
        let (Some(instance), Some(parent)) = (instance, parent) else {
            let fields = self.plain_frame_fields()?;
            return self.update_node(copy, fields);
        };
        if let Some(node) = self.nodes.get(&instance) {
            let marked = with_stand_in(node, Some(component))?;
            self.update_node(&instance, plugin_patch(marked))?;
        }
        self.insert_child_at(&instance, &parent, index as f64)?;
        self.delete_node(copy)
    }

    /// `copyVersion(graph, sourceId, parentId, overrides)` (copy.ts:48).
    pub fn copy_version(
        &mut self,
        source: &JsString,
        parent: &JsString,
        overrides: &NodePatch,
    ) -> GraphResult<Option<JsString>> {
        let Some(copy) = self.clone_tree(source, parent, overrides)? else {
            return Ok(None);
        };
        if is_main(self.nodes.get(&copy)) {
            let fields = self.plain_frame_fields()?;
            self.update_node(&copy, fields)?;
        }
        let mut pending: Vec<(JsString, JsString)> = vec![(source.clone(), copy.clone())];
        let mut at = 0;
        while let Some((from_id, to_id)) = pending.get(at).cloned() {
            at += 1;
            let (Some(from), Some(to)) = (self.nodes.get(&from_id), self.nodes.get(&to_id)) else {
                continue;
            };
            if kind_of(from) == "INSTANCE" {
                continue;
            }
            let copied = child_ids(to).to_vec();
            let children = child_ids(from).to_vec();
            for (index, child_id) in children.iter().enumerate() {
                let Some(child_copy) = copied.get(index).cloned() else {
                    continue;
                };
                let (Some(child), true) = (
                    self.nodes.get(child_id),
                    self.nodes.contains_key(&child_copy),
                ) else {
                    continue;
                };
                let kind = kind_of(child);
                if let Some(mark) = stand_in_mark(child)
                    && let Some(node) = self.nodes.get(&child_copy)
                {
                    let marked = with_stand_in(node, Some(&mark))?;
                    self.update_node(&child_copy, plugin_patch(marked))?;
                }
                if kind == "COMPONENT" {
                    self.instance_in_place(child_id, &child_copy, index)?;
                    continue;
                }
                if kind == "COMPONENT_SET"
                    && let Some(node) = self.nodes.get(&child_copy)
                {
                    let mut fields = self.plain_frame_fields()?;
                    fields.put(NodeField::Plugindata(Slot::Value(with_stand_in(
                        node,
                        Some(child_id),
                    )?)));
                    self.update_node(&child_copy, fields)?;
                }
                pending.push((child_id.clone(), child_copy));
            }
        }
        Ok(self.nodes.contains_key(&copy).then_some(copy))
    }

    /// `matchLayers(graph, originalId, versionId)` (match.ts:18): version id to original id.
    pub fn match_layers(
        &self,
        original: &JsString,
        version: &JsString,
    ) -> IndexMap<JsString, JsString> {
        let mut pairs = IndexMap::new();
        pairs.insert(version.clone(), original.clone());
        let mut pending = vec![(version.clone(), original.clone())];
        while let Some((version_parent, original_parent)) = pending.pop() {
            let versions = self.get_children(&version_parent);
            let originals = self.get_children(&original_parent);
            for (v, o) in self.match_children(&versions, &originals) {
                let same = match (self.nodes.get(&v), self.nodes.get(&o)) {
                    (Some(a), Some(b)) => kind_of(a) == kind_of(b),
                    _ => false,
                };
                pairs.insert(v.clone(), o.clone());
                if same {
                    pending.push((v, o));
                }
            }
        }
        pairs
    }

    /// `matchChildren(versions, originals)` (match.ts:70).
    fn match_children(
        &self,
        versions: &[JsString],
        originals: &[JsString],
    ) -> Vec<(JsString, JsString)> {
        let nodes: Vec<&SceneNode> = originals
            .iter()
            .filter_map(|id| self.nodes.get(id))
            .collect();
        let name_key = |n: &SceneNode| -> Vec<u16> {
            let mut key: Vec<u16> = kind_of(n).encode_utf16().collect();
            key.push(0);
            match n.name.value() {
                Some(name) => key.extend_from_slice(&name.0),
                None => key.extend("undefined".encode_utf16()),
            }
            key
        };
        let mut by_name: IndexMap<Vec<u16>, Vec<JsString>> = IndexMap::new();
        let mut by_type: IndexMap<&str, Vec<JsString>> = IndexMap::new();
        for n in &nodes {
            by_name.entry(name_key(n)).or_default().push(id_of(n));
            by_type.entry(kind_of(n)).or_default().push(id_of(n));
        }
        let mut name_cursors: IndexMap<Vec<u16>, usize> = IndexMap::new();
        let mut type_cursors: IndexMap<&str, usize> = IndexMap::new();
        let mut taken: IndexSet<JsString> = IndexSet::new();
        let mut pairs = Vec::new();
        let mut left = Vec::new();
        for version_id in versions {
            let Some(version) = self.nodes.get(version_id) else {
                continue;
            };
            let main = stand_in_mark(version).and_then(|mark| {
                nodes
                    .iter()
                    .find(|n| is_main(Some(n)) && n.id.value() == Some(&mark))
                    .copied()
            });
            if let Some(main) = main
                && !taken.contains(&id_of(main))
                && stands_in(version, main)
            {
                taken.insert(id_of(main));
                pairs.push((version_id.clone(), id_of(main)));
                continue;
            }
            let key = name_key(version);
            let named = take_next(
                by_name.get(&key),
                name_cursors.entry(key.clone()),
                &mut taken,
            );
            match named {
                Some(found) => pairs.push((version_id.clone(), found)),
                None => left.push(version_id.clone()),
            }
        }
        for version_id in left {
            let Some(version) = self.nodes.get(&version_id) else {
                continue;
            };
            let kind = kind_of(version);
            if let Some(found) = take_next(by_type.get(kind), type_cursors.entry(kind), &mut taken)
            {
                pairs.push((version_id, found));
            }
        }
        pairs
    }

    fn view_of(&self, section: &JsString) -> Option<VariationSetView> {
        let set = read_variation_set(self.nodes.get(section)?)?;
        let original_id = match schema::member(&set, "originalId") {
            Some(JsValue::String(s)) => JsString(s.clone()),
            _ => return None,
        };
        let usable = self.nodes.get(&original_id).is_some_and(|original| {
            kind_of(original) != "CANVAS"
                && self.page_of(&original_id).is_some()
                && !self.is_descendant(&original_id, section)
        });
        Some(VariationSetView {
            section: section.clone(),
            set,
            original: usable.then_some(original_id),
            versions: self.get_children(section),
        })
    }

    /// `variationSetOf(graph, nodeId)` (model.ts:56).
    pub fn variation_set_of(&self, node_id: &JsString) -> GraphResult<Option<VariationSetView>> {
        let section = self.closest(node_id, &mut |_, n| Ok(read_variation_set(n).is_some()))?;
        Ok(section.and_then(|s| self.view_of(&s)))
    }

    /// `versionOf(graph, view, nodeId)` (model.ts:62).
    pub fn version_of(
        &self,
        view: &VariationSetView,
        node_id: &JsString,
    ) -> GraphResult<Option<JsString>> {
        self.closest(node_id, &mut |_, n| {
            Ok(matches!(&n.parent_id, Field::Value(Some(p)) if *p == view.section))
        })
    }

    /// `variationSetsOnPage(graph, pageId)` (model.ts:71).
    pub fn variation_sets_on_page(&self, page: &JsString) -> Vec<VariationSetView> {
        self.get_children(page)
            .iter()
            .filter_map(|id| self.view_of(id))
            .collect()
    }

    /// `variationSetForOriginal(graph, originalId)` (model.ts:76).
    pub fn variation_set_for_original(&self, original: &JsString) -> Option<VariationSetView> {
        let page = self.page_of(original)?;
        self.variation_sets_on_page(&page)
            .into_iter()
            .find(|view| view.original.as_ref() == Some(original))
    }

    /// `variationFingerprint(graph, nodeId)` (model.ts:111).
    pub fn variation_fingerprint(&self, node_id: &JsString) -> GraphResult<String> {
        let mut hash: u32 = 0x811c_9dc5;
        let mut pending = vec![node_id.clone()];
        while let Some(id) = pending.pop() {
            let Some(node) = self.nodes.get(&id) else {
                continue;
            };
            let root = id == *node_id;
            let at = |key: &str| join_text(get(node, key));
            let parts = [
                at("type"),
                at("name"),
                if root { String::new() } else { at("x") },
                if root { String::new() } else { at("y") },
                at("width"),
                at("height"),
                at("rotation"),
                at("visible"),
                at("opacity"),
                at("text"),
                length_of(node, "fills")?,
                length_of(node, "childIds")?,
            ];
            let text: Vec<u16> = parts.join("\u{0}").encode_utf16().collect();
            hash = hash_text(hash, &text);
            pending.extend(child_ids(node).iter().cloned());
        }
        Ok(format!("{hash:08x}"))
    }

    /// `originalChangedSince(graph, view)` (model.ts:139).
    pub fn original_changed_since(&self, view: &VariationSetView) -> GraphResult<bool> {
        let Some(original) = &view.original else {
            return Ok(false);
        };
        let Some(saved) = schema::member(&view.set, "originalFingerprint") else {
            return Ok(false);
        };
        let now = JsValue::String(
            self.variation_fingerprint(original)?
                .encode_utf16()
                .collect(),
        );
        Ok(now != *saved)
    }

    /// `variationPickProblem(graph, view, versionId)` (pick.ts:113).
    pub fn variation_pick_problem(
        &self,
        view: &VariationSetView,
        version_id: &JsString,
    ) -> Option<PickProblem> {
        let version = self
            .nodes
            .get(version_id)
            .filter(|v| matches!(&v.parent_id, Field::Value(Some(p)) if *p == view.section));
        let Some(version) = version else {
            return Some(PickProblem::NotAVersion);
        };
        let Some(original) = view.original.as_ref().and_then(|id| self.nodes.get(id)) else {
            return Some(PickProblem::OriginalMissing);
        };
        if let Some(parent) = truthy_id(&original.parent_id)
            && self.find_instance_ancestor(parent).is_some()
        {
            return Some(PickProblem::OriginalInInstance);
        }
        if original.locked.value().copied().unwrap_or(false) {
            return Some(PickProblem::OriginalLocked);
        }
        let (v, o) = (kind_of(version), kind_of(original));
        let replaces = v == o || (o == "COMPONENT" && v == "FRAME");
        (!replaces).then_some(PickProblem::VersionTypeDiffers)
    }

    /// `variationToPick(graph, versionId)` (pick.ts:134): the view, the version and its problem.
    pub fn variation_to_pick(
        &self,
        version_id: &JsString,
    ) -> GraphResult<(VariationSetView, JsString, Option<PickProblem>)> {
        let Some(view) = self.variation_set_of(version_id)? else {
            return Err(PickProblem::NotInSet.error(version_id));
        };
        let Some(version) = self.version_of(&view, version_id)? else {
            return Err(PickProblem::NotAVersion.error(version_id));
        };
        let problem = self.variation_pick_problem(&view, &version);
        Ok((view, version, problem))
    }

    /// `applyVariation(graph, versionId)` (pick.ts:263): the original's id.
    pub fn apply_variation(&mut self, version_id: &JsString) -> GraphResult<JsString> {
        let (view, version, problem) = self.variation_to_pick(version_id)?;
        let original = match (problem, &view.original) {
            (None, Some(original)) => original.clone(),
            (problem, _) => {
                return Err(problem
                    .unwrap_or(PickProblem::OriginalMissing)
                    .error(version_id));
            }
        };
        let pairs = self.match_layers(&original, &version);
        let paired: IndexSet<JsString> = pairs.values().cloned().collect();
        let mut pending = vec![(version, original.clone())];
        let mut at = 0;
        while let Some((version_layer, original_layer)) = pending.get(at).cloned() {
            at += 1;
            let (Some(v), Some(o)) = (
                self.nodes.get(&version_layer),
                self.nodes.get(&original_layer),
            ) else {
                continue;
            };
            if let Some(changes) = changed_fields(v, o, original_layer == original)? {
                self.update_node(&original_layer, changes)?;
            }
            let next = self.apply_children(&pairs, &paired, &version_layer, &original_layer)?;
            pending.extend(next);
        }
        self.retarget_copied_overrides(&pairs)?;
        self.rename_references(&original, &pairs)?;
        self.delete_node(&view.section)?;
        Ok(original)
    }

    /// `discardVariations(graph, nodeId)` (pick.ts:286): the original's id, if usable.
    pub fn discard_variations(&mut self, node_id: &JsString) -> GraphResult<Option<JsString>> {
        let Some(view) = self.variation_set_of(node_id)? else {
            return Err(PickProblem::NotInSet.error(node_id));
        };
        self.delete_node(&view.section)?;
        Ok(view.original)
    }

    /// The layer at `root` and every layer inside it, as `subtree` (pick.ts:87) yields them.
    fn version_subtree(&self, root: &JsString) -> Vec<JsString> {
        let mut out = Vec::new();
        let mut pending = vec![root.clone()];
        while let Some(id) = pending.pop() {
            let Some(node) = self.nodes.get(&id) else {
                continue;
            };
            pending.extend(child_ids(node).iter().cloned());
            out.push(id);
        }
        out
    }

    /// `clearStandInMarks(graph, rootId)` (pick.ts:77).
    fn clear_stand_in_marks(&mut self, root: &JsString) -> GraphResult<()> {
        for id in self.version_subtree(root) {
            let Some(node) = self.nodes.get(&id) else {
                continue;
            };
            if stand_in_mark(node).is_some() {
                let cleared = with_stand_in(node, None)?;
                self.update_node(&id, plugin_patch(cleared))?;
            }
        }
        Ok(())
    }

    /// `applyChildren(graph, pairs, paired, versionLayer, originalLayer)` (pick.ts:205).
    fn apply_children(
        &mut self,
        pairs: &IndexMap<JsString, JsString>,
        paired: &IndexSet<JsString>,
        version_layer: &JsString,
        original_layer: &JsString,
    ) -> GraphResult<Vec<(JsString, JsString)>> {
        let original_children = self
            .nodes
            .get(original_layer)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();
        let main = |g: &Graph, id: &JsString| is_main(g.nodes.get(id));
        let kept_mains: Vec<(usize, JsString)> = original_children
            .iter()
            .enumerate()
            .filter(|(_, id)| !paired.contains(*id) && main(self, id))
            .map(|(index, id)| (index, id.clone()))
            .collect();
        let unpaired: Vec<JsString> = original_children
            .iter()
            .filter(|id| !paired.contains(*id) && !main(self, id))
            .cloned()
            .collect();
        for id in &unpaired {
            self.delete_node(id)?;
        }
        let version_children = self
            .nodes
            .get(version_layer)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();
        let mut next = Vec::new();
        let mut order: Vec<JsString> = Vec::new();
        for child in &version_children {
            let paired_id = pairs.get(child);
            let mark = match paired_id {
                None => self.nodes.get(child).and_then(stand_in_mark),
                Some(_) => None,
            };
            if let Some(mark) = mark
                && !self.nodes.contains_key(&mark)
            {
                continue;
            }
            order.push(paired_id.unwrap_or(child).clone());
            match paired_id {
                None => self.clear_stand_in_marks(child)?,
                Some(paired_id) => {
                    let kind = |id: &JsString| self.nodes.get(id).map(kind_of);
                    if kind(child) == kind(paired_id) {
                        next.push((child.clone(), paired_id.clone()));
                    }
                }
            }
        }
        for (index, id) in kept_mains {
            order.insert(index.min(order.len()), id);
        }
        for (index, target) in order.iter().enumerate() {
            let in_place = self
                .nodes
                .get(original_layer)
                .and_then(|n| child_ids(n).get(index))
                == Some(target);
            if !in_place {
                self.insert_child_at(target, original_layer, index as f64)?;
            }
        }
        Ok(next)
    }

    /// `renameReferences(graph, rootId, pairs)` (pick.ts:180).
    fn rename_references(
        &mut self,
        root: &JsString,
        pairs: &IndexMap<JsString, JsString>,
    ) -> GraphResult<()> {
        let rename = |id: &JsString| pairs.get(id).unwrap_or(id).clone();
        for id in self.version_subtree(root) {
            let Some(node) = self.nodes.get(&id) else {
                continue;
            };
            let mut changes = NodePatch(vec![]);
            for end in ["connectorStart", "connectorEnd"] {
                let field = if end == "connectorStart" {
                    &node.connector_start
                } else {
                    &node.connector_end
                };
                let Field::Value(Some(endpoint)) = field else {
                    continue;
                };
                let Some(target) = endpoint.node_id.as_ref().filter(|t| !t.0.is_empty()) else {
                    continue;
                };
                if !pairs.contains_key(target) {
                    continue;
                }
                let mut next = endpoint.clone();
                next.node_id = Some(rename(target));
                changes.put(if end == "connectorStart" {
                    NodeField::Connectorstart(Slot::Value(Some(next)))
                } else {
                    NodeField::Connectorend(Slot::Value(Some(next)))
                });
            }
            if let Field::Value(reactions) = &node.prototype_reactions {
                let renamed = |a: &PrototypeAction| match a {
                    PrototypeAction::PrototypeNodeAction(a) => {
                        a.node_id.as_ref().is_some_and(|n| rename(n) != *n)
                    }
                    _ => false,
                };
                if reactions.iter().any(|r| r.actions.iter().any(renamed)) {
                    let mut next = reactions.clone();
                    for reaction in &mut next {
                        for action in &mut reaction.actions {
                            if let PrototypeAction::PrototypeNodeAction(a) = action
                                && let Some(n) = &a.node_id
                            {
                                a.node_id = Some(rename(n));
                            }
                        }
                    }
                    changes.put(NodeField::Prototypereactions(Slot::Value(next)));
                }
            }
            if !changes.0.is_empty() {
                self.update_node(&id, changes)?;
            }
        }
        Ok(())
    }
}

/// `undefined` under `key`, for a missing member read as `node[key]`.
fn undefined_named(key: &str) -> NodeField {
    super::fields::undefined_field(key).unwrap_or(NodeField::Name(Slot::Undefined))
}

/// `takeNext(bucket, cursors, taken)` (match.ts:49).
fn take_next<K>(
    bucket: Option<&Vec<JsString>>,
    cursor: indexmap::map::Entry<'_, K, usize>,
    taken: &mut IndexSet<JsString>,
) -> Option<JsString> {
    let bucket = bucket?;
    let slot = cursor.or_insert(0);
    let mut index = *slot;
    while index < bucket.len() && taken.contains(&bucket[index]) {
        index += 1;
    }
    *slot = (index + 1).min(bucket.len());
    let found = bucket.get(index)?.clone();
    taken.insert(found.clone());
    Some(found)
}

/// `changedFields(versionLayer, original, isRoot)` (pick.ts:146): the version's fields that differ
/// from the original's, as `cloneNodeProps(version, null)` copies them, in node key order.
fn changed_fields(
    version: &SceneNode,
    original: &SceneNode,
    is_root: bool,
) -> GraphResult<Option<NodePatch>> {
    let unmarked = match stand_in_mark(version) {
        Some(_) => Some(with_stand_in(version, None)?),
        None => None,
    };
    let main_root = is_root && kind_of(original) == "COMPONENT";
    let kept = |key: &str| {
        OWN_FIELDS.contains(&key)
            || (is_root && ORIGINAL_PLACE_FIELDS.contains(&key))
            || (main_root && (key == "type" || MAIN_COMPONENT_FIELDS.contains(&key)))
    };
    let mut patch = NodePatch(vec![]);
    for key in NODE_KEY_ORDER {
        let mut field = match (key, &unmarked) {
            ("pluginData", Some(entries)) => {
                Some(NodeField::Plugindata(Slot::Value(entries.clone())))
            }
            _ => get(version, key),
        };
        let Some(value) = field.take() else {
            continue;
        };
        if kept(key) || deep_eq(Some(&value), get(original, key).as_ref()) {
            continue;
        }
        patch.put(match value {
            NodeField::Effects(Slot::Value(mut effects)) => {
                normalize_effects(&mut effects);
                NodeField::Effects(Slot::Value(effects))
            }
            NodeField::Vectornetwork(Slot::Value(Some(mut network))) => {
                network.rebuild_regions();
                NodeField::Vectornetwork(Slot::Value(Some(network)))
            }
            other => other,
        });
    }
    Ok((!patch.0.is_empty()).then_some(patch))
}
