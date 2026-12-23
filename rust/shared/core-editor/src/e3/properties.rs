//! Paste properties (`editor/clipboard/paste/properties.ts`): Figma's Paste properties, the look
//! of the one copied layer applied to every selected layer. Position, size, rotation, name,
//! constraints, export settings, content and structure never move.
//!
//! `importClipboardDependenciesWithUndo` (`clipboard/dependencies.ts`) imports a foreign
//! snapshot's styles and variables, remaps the copied layers' bindings and applies existing
//! style values; a same-document snapshot arrives as copied.

use indexmap::{IndexMap, IndexSet};
use scene_graph::scene::Graph;
use scene_graph::scene::extra::{AUTO_LAYOUT_FIELDS, PAINT_FIELDS, STYLE_LINK_FIELDS};
use scene_graph::scene::fields::{self, PatchExt, to_patch};
use scene_graph::scene::shared_styles::shared_style_ref_key;
use scene_graph::types::{
    CharacterStyleOverride, CharacterStyleOverrideVariableBindingScales,
    CharacterStyleOverrideVariableBindingScalesEntry, Field, JsString, NodeField, NodePatch,
    Record, SceneNode, Slot, StyleRun, TextBoundVariables, TextBoundVariablesEntry,
};

use super::clipboard::{ClipboardSnapshot, DependencyImport, Tree};
use super::clipboard_dependencies::{
    ClipboardImportChoice, detach_tree, match_clipboard_components,
};
use super::clipboard_variables::{
    ImportedVariables, apply_existing_styles, clear_style_link, import_clipboard_variables,
    match_clipboard_collections, match_clipboard_styles, numbered_name,
    remap_clipboard_variable_bindings, style_creation_patch, style_link_value,
};
use super::{fig_paste, pairdraw};
use crate::e6::style::{ALL_KEYS, own, remove_key};
use crate::e7::Scope;
use crate::{Editor, R};

const LABEL: &str = "Paste properties";

/// `STROKE_FIELDS` (`packages/scene-graph/src/fields/appearance.ts:13`).
const STROKE_FIELDS: [&str; 11] = [
    "strokeWeight",
    "strokeAlign",
    "strokeCap",
    "strokeJoin",
    "strokeMiterLimit",
    "dashPattern",
    "independentStrokeWeights",
    "borderTopWeight",
    "borderRightWeight",
    "borderBottomWeight",
    "borderLeftWeight",
];

/// `CORNER_FIELDS` (`packages/scene-graph/src/fields/appearance.ts:27`).
const CORNER_FIELDS: [&str; 7] = [
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomRightRadius",
    "bottomLeftRadius",
    "independentCorners",
    "cornerSmoothing",
];

/// `TEXT_STYLE_FIELDS` (`packages/scene-graph/src/fields/text.ts:48`).
const TEXT_STYLE_FIELDS: [&str; 20] = [
    "fontFamily",
    "fontSize",
    "fontWeight",
    "italic",
    "lineHeight",
    "letterSpacing",
    "paragraphSpacing",
    "paragraphIndent",
    "textAlignHorizontal",
    "textAlignVertical",
    "textCase",
    "textDecoration",
    "textDecorationStyle",
    "textDecorationThickness",
    "textUnderlineOffset",
    "textDecorationFills",
    "textDecorationSkipInk",
    "fontFeatures",
    "fontVariations",
    "opticalSizeFromFontSize",
];

/// `NO_APPEARANCE`: layers whose look cannot be pasted and do not take one.
const NO_APPEARANCE: [&str; 3] = ["CANVAS", "SECTION", "CONNECTOR"];

/// `FRAME_TYPES`: layers that take auto layout and layout grids.
const FRAME_TYPES: [&str; 3] = ["FRAME", "COMPONENT", "INSTANCE"];

/// `RUN_OVERRIDES`: the run overrides each pasted field replaces.
const RUN_OVERRIDES: [(&str, &[&str]); 3] = [
    ("fills", &["fills", "fillStyleId"]),
    ("fillStyleId", &["fills", "fillStyleId"]),
    ("textStyleId", &["textStyleId"]),
];

fn appearance_fields() -> Vec<&'static str> {
    let mut fields: Vec<&'static str> = Vec::new();
    fields.extend(PAINT_FIELDS);
    fields.extend(STROKE_FIELDS);
    for kind in ["fill", "stroke", "effect"] {
        if let Some(key) = shared_style_ref_key(kind) {
            fields.push(key);
        }
    }
    fields
}

fn frame_fields() -> Vec<&'static str> {
    let mut fields: Vec<&'static str> = Vec::new();
    fields.extend(AUTO_LAYOUT_FIELDS);
    fields.push("itemReverseZIndex");
    fields.push("layoutGrids");
    if let Some(key) = shared_style_ref_key("grid") {
        fields.push(key);
    }
    fields
}

fn text_fields() -> Vec<&'static str> {
    let mut fields: Vec<&'static str> = Vec::new();
    fields.extend(TEXT_STYLE_FIELDS);
    if let Some(key) = shared_style_ref_key("text") {
        fields.push(key);
    }
    fields
}

fn field_of(key: &str) -> &str {
    key.split('/').next().unwrap_or(key)
}

/// Fields a text layer's character runs override, which Figma treats as mixed and leaves alone.
fn mixed_fields(source: &SceneNode) -> Vec<String> {
    fn add(mixed: &mut Vec<String>, name: &str) {
        if !mixed.iter().any(|other| other == name) {
            mixed.push(name.to_owned());
        }
    }
    let mut mixed: Vec<String> = Vec::new();
    for run in source.style_runs.value().map_or(&[][..], Vec::as_slice) {
        for key in ALL_KEYS {
            if own(&run.style, key) {
                add(&mut mixed, key);
            }
        }
        if let Field::Value(bound) = &run.style.bound_variables {
            for entry in &bound.0 {
                add(&mut mixed, entry.key());
            }
        }
    }
    if mixed
        .iter()
        .any(|key| key == "fills" || key == "fillStyleId")
    {
        add(&mut mixed, "fills");
        add(&mut mixed, "fillStyleId");
    }
    mixed
}

fn pasted_fields(source: &SceneNode, target: &SceneNode) -> Vec<&'static str> {
    let source_kind = crate::kind(source);
    let target_kind = crate::kind(target);
    let mut fields = appearance_fields();
    // A text layer has no corners in Figma.
    if source_kind != "TEXT" && target_kind != "TEXT" {
        fields.extend(CORNER_FIELDS);
    }
    if FRAME_TYPES.contains(&source_kind) && FRAME_TYPES.contains(&target_kind) {
        fields.extend(frame_fields());
    }
    if source_kind == "TEXT" && target_kind == "TEXT" {
        fields.extend(text_fields());
    }
    let mixed = if source_kind == "TEXT" {
        mixed_fields(source)
    } else {
        Vec::new()
    };
    fields
        .into_iter()
        .filter(|field| !mixed.iter().any(|name| name == field))
        .collect()
}

fn entry_slot(entry: &TextBoundVariablesEntry) -> &Slot<JsString> {
    match entry {
        TextBoundVariablesEntry::Fontfamily(slot)
        | TextBoundVariablesEntry::Fontsize(slot)
        | TextBoundVariablesEntry::Fontstyle(slot)
        | TextBoundVariablesEntry::Fontweight(slot)
        | TextBoundVariablesEntry::Letterspacing(slot)
        | TextBoundVariablesEntry::Lineheight(slot)
        | TextBoundVariablesEntry::Paragraphindent(slot)
        | TextBoundVariablesEntry::Paragraphspacing(slot) => slot,
    }
}

/// `withBoundBindingScales(style)` (`packages/scene-graph/src/variables/units.ts:33`).
fn with_bound_binding_scales(style: &mut CharacterStyleOverride) {
    let scales = style.variable_binding_scales.clone();
    match scales {
        Field::Absent => {}
        Field::Undefined => remove_key(style, "variableBindingScales"),
        Field::Value(scales) => {
            let bound = |key: &str| {
                matches!(
                    &style.bound_variables,
                    Field::Value(bound) if bound.0.iter().any(|entry| {
                        entry.key() == key && !matches!(entry_slot(entry), Slot::Undefined)
                    })
                )
            };
            let kept: Vec<CharacterStyleOverrideVariableBindingScalesEntry> = scales
                .0
                .iter()
                .filter(|entry| bound(entry.key()))
                .cloned()
                .collect();
            if kept.is_empty() {
                remove_key(style, "variableBindingScales");
            } else {
                style.variable_binding_scales =
                    Field::Value(CharacterStyleOverrideVariableBindingScales(kept));
            }
        }
    }
}

/// The target's runs without the overrides the pasted fields replace, so they cover all of it.
fn runs_without(runs: &[StyleRun], fields: &[&str]) -> Vec<StyleRun> {
    let mut overrides: Vec<&str> = Vec::new();
    for field in fields {
        match RUN_OVERRIDES
            .iter()
            .find(|(name, _)| name == field)
            .map(|(_, keys)| *keys)
        {
            Some(keys) => overrides.extend(keys),
            None => overrides.push(field),
        }
    }
    let mut out: Vec<StyleRun> = Vec::new();
    for run in runs {
        let mut style = run.style.clone();
        for key in ALL_KEYS {
            if overrides.contains(&key) && own(&style, key) {
                remove_key(&mut style, key);
            }
        }
        if let Field::Value(bound) = &style.bound_variables {
            let kept: Vec<TextBoundVariablesEntry> = bound
                .0
                .iter()
                .filter(|entry| !fields.contains(&entry.key()))
                .cloned()
                .collect();
            if kept.is_empty() {
                remove_key(&mut style, "boundVariables");
            } else {
                style.bound_variables = Field::Value(TextBoundVariables(kept));
            }
        }
        with_bound_binding_scales(&mut style);
        if ALL_KEYS.iter().any(|key| own(&style, key)) {
            out.push(StyleRun {
                start: run.start,
                length: run.length,
                style,
            });
        }
    }
    out
}

/// Whether `source` is a layer whose look can be pasted.
pub fn has_pastable_properties(source: &SceneNode) -> bool {
    !NO_APPEARANCE.contains(&crate::kind(source))
}

/// `Object.entries(value)` of a `boundVariables` object: a missing one throws in TS.
fn bound_entries(node: &SceneNode) -> R<&[(JsString, JsString)]> {
    match &node.bound_variables {
        Field::Value(record) => Ok(&record.0),
        Field::Absent | Field::Undefined => {
            Err("TypeError: Cannot convert undefined or null to object".to_owned())
        }
    }
}

/// What pasting the look of `source` onto `target` changes, or `None` when the target takes none
/// (a page, a section, a connector). Locked layers take it, as in Figma.
pub fn pasted_property_changes(source: &SceneNode, target: &SceneNode) -> R<Option<NodePatch>> {
    if !has_pastable_properties(source) || NO_APPEARANCE.contains(&crate::kind(target)) {
        return Ok(None);
    }
    let fields = pasted_fields(source, target);
    let mut changes = NodePatch::default();
    for name in &fields {
        if let Some(field) = fields::get(source, name) {
            changes.put(field);
        }
    }
    if crate::kind(target) == "TEXT"
        && let Some(target_runs) = target.style_runs.value()
        && !target_runs.is_empty()
    {
        let runs = runs_without(target_runs, &fields);
        changes.put(NodeField::Styleruns(Slot::Value(runs)));
    }
    // Bindings of the fields being replaced go; the copied ones come in.
    let mut bound = Record::<JsString>::default();
    for (key, value) in bound_entries(target)? {
        if !fields.contains(&field_of(key.to_rust().as_deref().unwrap_or_default())) {
            bound.insert(key.clone(), value.clone());
        }
    }
    for (key, value) in bound_entries(source)? {
        if fields.contains(&field_of(key.to_rust().as_deref().unwrap_or_default())) {
            bound.insert(key.clone(), value.clone());
        }
    }
    changes.put(NodeField::Boundvariables(Slot::Value(bound)));
    Ok(Some(changes))
}

/// A copied layer from another document, keeping only the style and variable links `graph` can
/// resolve; the copied values stay either way.
pub fn with_resolvable_links(source: &SceneNode, graph: &Graph) -> R<SceneNode> {
    let mut resolved = source.clone();
    for field in STYLE_LINK_FIELDS {
        if let Some(Some(id)) = style_link_value(&resolved, field)
            && !id.0.is_empty()
            && graph.node(&id).is_none()
        {
            clear_style_link(&mut resolved, field);
        }
    }
    let bound = match &resolved.bound_variables {
        Field::Value(record) => record.clone(),
        Field::Absent | Field::Undefined => {
            return Err("TypeError: Cannot convert undefined or null to object".to_owned());
        }
    };
    let kept: Vec<(JsString, JsString)> = bound
        .0
        .into_iter()
        .filter(|(_, id)| graph.vars().variables().contains_key(id))
        .collect();
    resolved.bound_variables = Field::Value(Record(kept));
    Ok(resolved)
}

/// The one layer a clipboard payload from another app or tab holds, or `None`.
#[expect(
    clippy::type_complexity,
    reason = "the copied layer and its image bytes, as the source is"
)]
fn source_from_html_html(html: &[u16]) -> R<Option<(SceneNode, IndexMap<JsString, Vec<u8>>)>> {
    match pairdraw::source_from_pairdraw_html(html) {
        None => fig_paste::source_from_figma_html(html),
        Some(None) => Ok(None),
        Some(Some((node, images))) => Ok(Some((node, images.into_iter().collect()))),
    }
}

/// What `importClipboardDependencies` brings for a snapshot.
pub(super) struct ClipboardDependencyImport {
    pub nodes: Vec<Tree>,
    pub component_dependencies: Vec<Tree>,
    pub paste: DependencyImport,
}

fn style_source_id(node: &SceneNode) -> Option<&JsString> {
    node.source
        .value()
        .and_then(|source| source.id.as_ref())
        .filter(|id| !id.0.is_empty())
}

fn remap_tree(
    g: &Graph,
    tree: &Tree,
    variables: &ImportedVariables,
    style_ids: &IndexMap<JsString, JsString>,
    existing_styles: &IndexMap<JsString, SceneNode>,
) -> R<Tree> {
    let mut node = tree.node.clone();
    remap_clipboard_variable_bindings(
        &mut node,
        &variables.variable_ids,
        &variables.collection_ids,
        &variables.mode_ids,
        style_ids,
        &variables.dropped_modes,
    )?;
    apply_existing_styles(g, &mut node, existing_styles)?;
    let children = tree
        .children
        .iter()
        .map(|child| remap_tree(g, child, variables, style_ids, existing_styles))
        .collect::<R<Vec<Tree>>>()?;
    Ok(Tree { node, children })
}

impl Editor {
    /// `importClipboardDependenciesWithUndo(ctx, snapshot, choice)`
    /// (`clipboard/dependencies.ts:40`): a same-document copy arrives with its layers; a foreign
    /// one imports its styles and variables (or, with a choice, reuses this document's by name
    /// unless it adds them renamed), remaps the layers' bindings and applies the reusing styles'
    /// values, with one undo step for each import. As is, it keeps the values its layers showed.
    pub(super) fn import_clipboard_dependencies_with_undo(
        &mut self,
        g: &mut Graph,
        snapshot: &ClipboardSnapshot,
        choice: Option<&ClipboardImportChoice>,
    ) -> R<ClipboardDependencyImport> {
        if &snapshot.source_root_id == g.root_id() {
            return Ok(ClipboardDependencyImport {
                nodes: snapshot.nodes.clone(),
                component_dependencies: snapshot
                    .component_dependencies
                    .iter()
                    .filter(|tree| g.node(&crate::node_id(&tree.node)).is_none())
                    .cloned()
                    .collect(),
                paste: DependencyImport::default(),
            });
        }
        if choice == Some(&ClipboardImportChoice::AsIs) {
            let detach = |trees: &[Tree]| {
                trees
                    .iter()
                    .map(|tree| detach_tree(tree, &snapshot.resolved_bindings))
                    .collect()
            };
            return Ok(ClipboardDependencyImport {
                nodes: detach(&snapshot.nodes),
                component_dependencies: detach(&snapshot.component_dependencies),
                paste: DependencyImport::default(),
            });
        }
        let style_matches = match choice {
            Some(_) => match_clipboard_styles(g, &snapshot.style_definitions),
            None => IndexMap::new(),
        };
        let mut taken_style_names: Vec<JsString> = g
            .nodes()
            .filter(|node| node.shared_style_type.value().is_some_and(Option::is_some))
            .filter_map(|node| node.name.value().cloned())
            .collect();
        let mut style_ids: IndexMap<JsString, JsString> = IndexMap::new();
        let mut existing_styles: IndexMap<JsString, SceneNode> = IndexMap::new();
        let mut style_snapshots: Vec<SceneNode> = Vec::new();
        let page = self.state.current_page_id.clone();
        for definition in &snapshot.style_definitions {
            let Some(source_style_id) = style_source_id(definition) else {
                continue;
            };
            let renamed = ClipboardImportChoice::adds_renamed(choice, source_style_id);
            if !renamed
                && let Some(matched) = style_matches.get(source_style_id)
                && let Some(match_source) = style_source_id(matched)
            {
                style_ids.insert(source_style_id.clone(), match_source.clone());
                existing_styles.insert(match_source.clone(), matched.clone());
                continue;
            }
            let pasted_style_id = JsString::from(self.next_uuid().as_str());
            let mut name = definition.name.value().cloned().unwrap_or_default();
            if renamed {
                name = numbered_name(&name, &taken_style_names);
            }
            taken_style_names.push(name.clone());
            let patch = style_creation_patch(definition, &name, &pasted_style_id);
            let kind = crate::kind(definition).to_owned();
            let created =
                g.preserve_source_metadata_during(|g| g.create_node(&kind, &page, &patch))?;
            let Some(pasted) = g.node(&created).cloned() else {
                continue;
            };
            style_ids.insert(source_style_id.clone(), pasted_style_id);
            style_snapshots.push(pasted);
        }
        let collections = &snapshot.variable_dependencies.collections;
        let renamed: IndexSet<JsString> = collections
            .iter()
            .map(|collection| collection.id.clone())
            .filter(|id| ClipboardImportChoice::adds_renamed(choice, id))
            .collect();
        let mut merges = match choice {
            Some(_) => match_clipboard_collections(g, collections),
            None => IndexMap::new(),
        };
        merges.retain(|id, _| !renamed.contains(id));
        let variables =
            import_clipboard_variables(g, &snapshot.variable_dependencies, &merges, &renamed)?;
        let remap = |trees: &[Tree]| {
            trees
                .iter()
                .map(|tree| remap_tree(g, tree, &variables, &style_ids, &existing_styles))
                .collect::<R<Vec<Tree>>>()
        };
        let nodes = remap(&snapshot.nodes)?;
        let component_dependencies = remap(&snapshot.component_dependencies)?;
        variables.apply(g)?;
        let component_matches =
            match_clipboard_components(g, &snapshot.source_root_id, &component_dependencies);
        if !style_snapshots.is_empty() {
            let forward = style_snapshots.clone();
            let inverse: Vec<JsString> = style_snapshots
                .iter()
                .map(|style| style.id.value().cloned().unwrap_or_default())
                .collect();
            self.push_undo_entry(
                g,
                &JsString::from("Import clipboard styles"),
                move |e, g| {
                    let page = e.state.current_page_id.clone();
                    for style in &forward {
                        let kind = crate::kind(style);
                        let patch = to_patch(style);
                        g.preserve_source_metadata_during(|g| g.create_node(kind, &page, &patch))?;
                    }
                    Ok(())
                },
                move |_e, g| {
                    for id in &inverse {
                        g.delete_node(id)?;
                    }
                    Ok(())
                },
            );
        }
        let forward_variables = variables.clone();
        let inverse_variables = variables;
        self.push_undo_entry(
            g,
            &JsString::from("Import clipboard variables"),
            move |_e, g| forward_variables.apply(g),
            move |_e, g| inverse_variables.revert(g),
        );
        Ok(ClipboardDependencyImport {
            nodes,
            component_dependencies,
            paste: DependencyImport {
                component_matches,
                clipboard_origin: Some(snapshot.source_root_id.clone()),
                resolve_bindings: !snapshot.variable_dependencies.variables.is_empty(),
            },
        })
    }

    /// `targets()`: the selected layers whose look can be pasted.
    fn property_targets(&self, g: &Graph) -> Vec<SceneNode> {
        self.state
            .selected_ids
            .iter()
            .filter_map(|id| g.node(id))
            .filter(|node| !NO_APPEARANCE.contains(&crate::kind(node)))
            .cloned()
            .collect()
    }

    /// `apply(source, images, nodes)`: the look of `source` onto `nodes` in the running batch.
    fn apply_pasted_properties(
        &mut self,
        g: &mut Graph,
        source: &SceneNode,
        images: &IndexMap<JsString, Vec<u8>>,
        nodes: &[SceneNode],
    ) -> R<Vec<JsString>> {
        let mut hashes: Vec<&JsString> = Vec::new();
        for fill in source.fills.value().map_or(&[][..], Vec::as_slice) {
            if let Some(hash) = fill.image_hash.value().filter(|hash| !hash.0.is_empty()) {
                hashes.push(hash);
            }
        }
        for stroke in source.strokes.value().map_or(&[][..], Vec::as_slice) {
            if let Some(hash) = stroke.image_hash.value().filter(|hash| !hash.0.is_empty()) {
                hashes.push(hash);
            }
        }
        for hash in hashes {
            if let Some(bytes) = images.get(hash)
                && !g.images.contains_key(hash)
            {
                g.images.insert(hash.clone(), bytes.clone());
            }
        }
        let mut changed: Vec<JsString> = Vec::new();
        for target in nodes {
            let Some(changes) = pasted_property_changes(source, target)? else {
                continue;
            };
            let id = crate::node_id(target);
            self.update_node_with_undo(g, &id, &changes, JsString::from(LABEL))?;
            changed.push(id);
        }
        Ok(changed)
    }

    /// `resolveBindings(changed)`: resolves the bindings brought onto `changed` against this
    /// document's variables, now and again on redo after the pasted values return.
    fn resolve_property_bindings(&mut self, g: &mut Graph, changed: &[JsString]) -> R<()> {
        let affected = self.reconcile_variable_layouts(g, &Scope::Subtrees(changed.to_vec()))?;
        crate::e6::load_bound_fonts(g, &affected)?;
        let forward_changed = changed.to_vec();
        // Undoing the paste puts back every field it set, so this step has nothing of its own
        // to undo.
        self.push_undo_entry(
            g,
            &JsString::from(LABEL),
            move |e, g| {
                let affected =
                    e.reconcile_variable_layouts(g, &Scope::Subtrees(forward_changed.clone()))?;
                crate::e6::load_bound_fonts(g, &affected)
            },
            |_e, _g| Ok(()),
        );
        Ok(())
    }

    /// `finish(changed)`: the font load and layout a paste runs once its layers changed.
    fn finish_property_paste(&mut self, g: &mut Graph, changed: Vec<JsString>) -> R<usize> {
        if changed.is_empty() {
            return Ok(0);
        }
        let page = self.state.current_page_id.clone();
        crate::layout::compute_all_layouts(&mut self.layout, g, Some(&page))?;
        self.request_render();
        Ok(changed.len())
    }

    /// Paste properties from a copy made in this app: the look of its one layer onto every
    /// selected layer in one undo step. Returns how many changed.
    pub fn paste_properties_from_snapshot(
        &mut self,
        g: &mut Graph,
        snapshot: &ClipboardSnapshot,
    ) -> R<usize> {
        let targets = self.property_targets(g);
        if snapshot.nodes.len() != 1 || !has_pastable_properties(&snapshot.nodes[0].node) {
            return Ok(0);
        }
        if targets.is_empty() {
            return Ok(0);
        }
        let changed = self.run_batch(g, &JsString::from(LABEL), |e, g| {
            let choice = ClipboardImportChoice::Import {
                add_renamed: Vec::new(),
            };
            let dependencies =
                e.import_clipboard_dependencies_with_undo(g, snapshot, Some(&choice))?;
            let Some(source) = dependencies.nodes.first() else {
                return Ok(Vec::new());
            };
            let pasted = e.apply_pasted_properties(g, &source.node, &snapshot.images, &targets)?;
            if dependencies.paste.resolve_bindings && !pasted.is_empty() {
                e.resolve_property_bindings(g, &pasted)?;
            }
            Ok(pasted)
        })?;
        self.finish_property_paste(g, changed)
    }

    /// Paste properties from clipboard HTML, such as a Figma copy; links it cannot resolve drop.
    pub fn paste_properties_from_html(&mut self, g: &mut Graph, html: &[u16]) -> R<usize> {
        let targets = self.property_targets(g);
        if targets.is_empty() {
            return Ok(0);
        }
        let Some((source, images)) = source_from_html_html(html)? else {
            return Ok(0);
        };
        if !has_pastable_properties(&source) {
            return Ok(0);
        }
        let resolved = with_resolvable_links(&source, g)?;
        let changed = self.run_batch(g, &JsString::from(LABEL), |e, g| {
            e.apply_pasted_properties(g, &resolved, &images, &targets)
        })?;
        self.finish_property_paste(g, changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_pairdraw_source_reports_missing_bound_variables() {
        let html = format!(
            "<!--(pairdraw){}(/pairdraw)-->",
            "eyJmb3JtYXQiOiJwYWlyZHJhdy92MSIsIm5vZGVzIjpbeyJpZCI6Ijk6MSIsInR5cGUiOiJGUkFNRSIsIngiOjUsInkiOjYsIndpZHRoIjo1MCwiaGVpZ2h0Ijo0MCwibmFtZSI6IkhhbmQiLCJjaGlsZElkcyI6W10sInBhcmVudElkIjpudWxsLCJjb3JuZXJSYWRpdXMiOjV9XSwiaW1hZ2VzIjp7fX0="
        );
        let units: Vec<u16> = html.encode_utf16().collect();
        let (source, _images) = source_from_html_html(&units)
            .unwrap_or_else(|e| panic!("source error: {e}"))
            .expect("source layer");
        assert!(
            matches!(source.bound_variables, Field::Absent),
            "bound_variables: {:?}",
            source.bound_variables
        );
        let mut next = 0u64;
        let ids: scene_graph::scene::IdGen =
            std::rc::Rc::new(std::cell::RefCell::new(move |_: &Graph| {
                next += 1;
                format!("test:{next}")
            }));
        let graph = Graph::new(ids).expect("graph");
        let error = with_resolvable_links(&source, &graph).expect_err("TypeError");
        assert_eq!(
            error,
            "TypeError: Cannot convert undefined or null to object"
        );
    }
}
