//! The properties beside the values of `panels.rs`: where the selected layer comes from, the parts the "..." menu
//! adds, and what the page links to (`ui/props-state.slint`).

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::types::{
    ConstraintType, Field, JsString, LayoutWrap, SceneNode, SceneNodeLayoutPositioning,
    SceneNodeTextTruncation, TextAlignVertical, TextCase, TextDecoration, TextDirection,
};
use serde_json::Value;
use slint::ComponentHandle as _;
use ui_commands::MenuLabels as _;

use super::Shell;
use super::canvas::tool_label;
use super::context_menu::{ListPlace, MenuAction, MenuEntry};
use super::language::{fill as fill_slots, native, tr, tr_count};
use super::panels::{kind, name_of, num};
use crate::{App, MainWindow, Panels, Props};

/// A part of the properties the drawings leave out. It shows when the person asked for it, or while the selection has
/// something set in it, so that nothing a layer has stays unseen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Part {
    Place,
    Preset,
    Constraints,
    LayoutDetails,
    TextDetails,
    Look,
    Corners,
    Colours,
    Guides,
    Description,
    Annotations,
    Rules,
    Exports,
    Document,
}

impl Part {
    const ALL: [Self; 14] = [
        Self::Place,
        Self::Preset,
        Self::Constraints,
        Self::LayoutDetails,
        Self::TextDetails,
        Self::Look,
        Self::Corners,
        Self::Colours,
        Self::Guides,
        Self::Description,
        Self::Annotations,
        Self::Rules,
        Self::Exports,
        Self::Document,
    ];

    /// The name it is kept under.
    fn id(self) -> &'static str {
        match self {
            Self::Place => "place",
            Self::Preset => "preset",
            Self::Constraints => "constraints",
            Self::LayoutDetails => "layout",
            Self::TextDetails => "text",
            Self::Look => "look",
            Self::Corners => "panelCorners",
            Self::Colours => "colours",
            Self::Guides => "guides",
            Self::Description => "description",
            Self::Annotations => "annotations",
            Self::Rules => "rules",
            Self::Exports => "exports",
            Self::Document => "document",
        }
    }

    fn of(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|part| part.id() == id)
    }

    fn label(self) -> String {
        match self {
            Self::Place => tr("panels", "position", "Position"),
            Self::Preset => tr("panels", "framePreset", "Frame preset"),
            Self::Constraints => tr("panels", "constraints", "Constraints"),
            Self::LayoutDetails => native("panelLayoutDetails"),
            Self::TextDetails => native("panelTextDetails"),
            Self::Look => tr("panels", "appearance", "Appearance"),
            Self::Corners => native("panelCornerDetails"),
            Self::Colours => tr("panels", "selectionColors", "Selection colors"),
            Self::Guides => tr("panels", "layoutGrids", "Layout guide"),
            Self::Description => tr("panels", "description", "Description"),
            Self::Annotations => tr("panels", "annotations", "Annotations"),
            Self::Rules => native("designMemoryForLayer"),
            Self::Exports => native("panelExportSettings"),
            Self::Document => tr("panels", "document", "Document"),
        }
        .to_owned()
    }
}

/// Where the parts asked for are kept.
const KEPT: [&str; 2] = ["workspace", "propertyParts"];

fn has<T>(list: Option<&Vec<T>>) -> bool {
    list.is_some_and(|list| !list.is_empty())
}

/// Whether a text has something only its "Text details" show: a link, a line under or through it,
/// another case or direction, an ending, a place in its box, or space between paragraphs.
fn detailed_text(node: &SceneNode) -> bool {
    let spaced = [&node.paragraph_spacing, &node.paragraph_indent]
        .into_iter()
        .any(|space| space.value().is_some_and(|space| *space > 0.0));
    let linked = (node.style_runs.value().into_iter().flatten())
        .any(|run| matches!(run.style.hyperlink, Field::Value(Some(_))));
    kind(node) == "TEXT"
        && (linked
            || spaced
            || (node.text_decoration.value()).is_some_and(|line| *line != TextDecoration::None)
            || (node.text_case.value()).is_some_and(|case| *case != TextCase::Original)
            || (node.text_truncation.value())
                .is_some_and(|end| *end != SceneNodeTextTruncation::Disabled)
            || node.text_direction.value() == Some(&TextDirection::Rtl)
            || (node.text_align_vertical.value()).is_some_and(|at| *at != TextAlignVertical::Top))
}

/// The parts in which one of `nodes` has something set.
pub(super) fn parts_in_use(nodes: &[&SceneNode]) -> BTreeSet<Part> {
    let mut parts = BTreeSet::new();
    let mut add = |part: Part, set: bool| {
        if set {
            parts.insert(part);
        }
    };
    for node in nodes {
        add(
            Part::Place,
            node.rotation.value().is_some_and(|turn| *turn != 0.0),
        );
        let moved = |constraint: Option<&ConstraintType>| {
            constraint.is_some_and(|c| *c != ConstraintType::Min)
        };
        add(
            Part::Constraints,
            moved(node.horizontal_constraint.value()) || moved(node.vertical_constraint.value()),
        );
        let limited = [
            &node.min_width,
            &node.max_width,
            &node.min_height,
            &node.max_height,
        ]
        .into_iter()
        .any(|limit| limit.value().is_some_and(Option::is_some));
        // A value that follows a variable shows, with the variable's name.
        let follows = |paths: &[&str]| paths.iter().any(|path| super::dp::is_bound(node, path));
        add(
            Part::LayoutDetails,
            limited
                || follows(&[
                    "paddingTop",
                    "paddingRight",
                    "paddingBottom",
                    "paddingLeft",
                    "itemSpacing",
                    "counterAxisSpacing",
                ])
                || node.layout_wrap.value() == Some(&LayoutWrap::Wrap)
                || node.layout_positioning.value() == Some(&SceneNodeLayoutPositioning::Absolute)
                || node
                    .layout_mode
                    .value()
                    .is_some_and(|mode| mode.as_str() == "GRID"),
        );
        let blends = (node.blend_mode.value())
            .is_some_and(|mode| !matches!(mode.as_str(), "PASS_THROUGH" | "NORMAL"));
        add(
            Part::Look,
            blends
                || follows(&["opacity"])
                || node
                    .opacity
                    .value()
                    .is_some_and(|opacity| (opacity - 1.0).abs() > 1e-6)
                || node.visible.value() == Some(&false),
        );
        add(
            Part::Corners,
            node.independent_corners.value() == Some(&true)
                || node
                    .corner_smoothing
                    .value()
                    .is_some_and(|smooth| *smooth > 0.0),
        );
        add(Part::TextDetails, detailed_text(node));
        add(Part::Guides, has(node.layout_grids.value()));
        add(Part::Exports, has(node.export_settings.value()));
        add(
            Part::Description,
            node.symbol_description
                .value()
                .is_some_and(|text| !text.0.is_empty()),
        );
    }
    parts
}

/// The word for a layer's kind: the tool that draws it, or the kind's own.
fn kind_word(node: &SceneNode) -> String {
    match kind(node) {
        "VECTOR" => native("panelKindVector").to_owned(),
        "GROUP" => native("panelKindGroup").to_owned(),
        "BOOLEAN_OPERATION" => native("panelKindShape").to_owned(),
        "COMPONENT" | "COMPONENT_SET" => tr("panels", "component", "Component").to_owned(),
        known => tool_label(known).to_owned(),
    }
}

/// `Primary` of a variant called `Type=Primary`, `Primary, Large` of one with two properties.
fn variant_words(name: &str) -> String {
    name.split(',')
        .map(|pair| pair.split_once('=').map_or(pair, |(_, value)| value).trim())
        .collect::<Vec<_>>()
        .join(", ")
}

fn parent_of<'g>(graph: &'g Graph, node: &SceneNode) -> Option<&'g SceneNode> {
    graph.node(node.parent_id.value()?.as_ref()?)
}

/// The line under the name: `Button / Primary` of an instance, `Text in Detail`, `In Popular` of several layers of one
/// parent, `3 frames` of a page.
pub(super) fn detail(graph: &Graph, page: &JsString, nodes: &[&SceneNode]) -> String {
    let inside = |node: &SceneNode| {
        parent_of(graph, node)
            .filter(|parent| kind(parent) != "CANVAS")
            .map(name_of)
    };
    match nodes {
        [] => {
            let frames = graph
                .node(page)
                .and_then(|page| page.child_ids.value())
                .map_or(0, |ids| {
                    ids.iter()
                        .filter_map(|id| graph.node(id))
                        .filter(|node| {
                            matches!(
                                kind(node),
                                "FRAME" | "SECTION" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE"
                            )
                        })
                        .count()
                });
            tr_count(
                "native",
                "panelFrameCount",
                frames,
                "{count} frame",
                "{count} frames",
            )
        }
        [node] => {
            let main = (kind(node) == "INSTANCE")
                .then(|| graph.instance_main_component(node.id.value()?))
                .flatten()
                .and_then(|id| graph.node(&id));
            if let Some(main) = main {
                return match parent_of(graph, main).filter(|parent| kind(parent) == "COMPONENT_SET")
                {
                    Some(set) => format!("{} / {}", name_of(set), variant_words(&name_of(main))),
                    None => name_of(main),
                };
            }
            let word = kind_word(node);
            match inside(node) {
                Some(parent) if !word.is_empty() => fill_slots(
                    native("panelKindIn"),
                    &[("kind", &word), ("parent", &parent)],
                ),
                _ => word,
            }
        }
        [first, rest @ ..] => {
            let same = rest
                .iter()
                .all(|node| node.parent_id.value() == first.parent_id.value());
            match inside(first).filter(|_| same) {
                Some(parent) => fill_slots(native("panelInParent"), &[("parent", &parent)]),
                None => String::new(),
            }
        }
    }
}

/// Fields of an override by the word the person knows them under.
fn change_word(field: &str) -> Option<&'static str> {
    Some(match field {
        "text" | "characters" | "componentPropertyValues" => native("panelChangedText"),
        "fills" | "strokes" | "effects" => native("panelChangedColour"),
        "fontSize" | "fontFamily" | "fontWeight" | "styleRuns" | "lineHeight" | "letterSpacing" => {
            tr("panels", "typography", "Typography")
        }
        "width" | "height" | "x" | "y" => native("panelChangedSize"),
        "visible" => native("panelChangedVisible"),
        "opacity" | "cornerRadius" | "blendMode" => tr("panels", "appearance", "Appearance"),
        _ => return None,
    })
}

/// How many things an instance changes, and which: `2`, `Label, colour`.
fn changes(app: &App, id: &JsString) -> (usize, String) {
    let fields = app
        .editor
        .instance_override_fields(app.document.graph(), id);
    let mut words: Vec<&str> = Vec::new();
    for field in &fields {
        let word = change_word(field).unwrap_or(native("panelChangedOther"));
        if !words.contains(&word) {
            words.push(word);
        }
    }
    (fields.len(), words.join(", "))
}

/// The components and sets of the document, a variant counted with its set.
fn component_count(graph: &Graph) -> usize {
    fn walk(graph: &Graph, id: &JsString) -> usize {
        let Some(node) = graph.node(id) else { return 0 };
        if node.internal_only.value() == Some(&true) {
            return 0;
        }
        match kind(node) {
            "COMPONENT" | "COMPONENT_SET" => 1,
            "INSTANCE" => 0,
            _ => node
                .child_ids
                .value()
                .map_or(0, |ids| ids.iter().map(|id| walk(graph, id)).sum()),
        }
    }
    graph
        .get_pages(false)
        .iter()
        .map(|page| walk(graph, page))
        .sum()
}

fn show(props: &Props<'_>, parts: &BTreeSet<Part>) {
    let shown = |part: Part| parts.contains(&part);
    props.set_place(shown(Part::Place));
    props.set_preset(shown(Part::Preset));
    props.set_constraints(shown(Part::Constraints));
    props.set_layout_details(shown(Part::LayoutDetails));
    props.set_text_details(shown(Part::TextDetails));
    props.set_look(shown(Part::Look));
    props.set_corners(shown(Part::Corners));
    props.set_colours(shown(Part::Colours));
    props.set_guides(shown(Part::Guides));
    props.set_description(shown(Part::Description));
    props.set_rules(shown(Part::Rules));
    props.set_exports(shown(Part::Exports));
    props.set_document(shown(Part::Document));
}

/// An entry of the "..." menu that is no command of the app.
#[derive(Clone, Debug, PartialEq)]
pub enum PropsAction {
    /// Shows a part of the properties, or hides it.
    Part(String),
    /// A button of the first properties panel (`Panels.action`).
    Panel(&'static str),
    /// A component's own (`U4.component-action`).
    Component(&'static str),
    /// Opens a list of the shell under the menu's button.
    Swap,
    LinkContent,
    UpdateInstance,
    Modes,
    /// Union, subtract, intersect, exclude, flatten.
    Shapes,
    JsxReference,
    HtmlOptions,
}

impl Shell {
    fn asked_parts(&self) -> BTreeSet<Part> {
        self.workspace
            .borrow()
            .preference(&KEPT)
            .and_then(Value::as_array)
            .map(|ids| ids.iter().filter_map(|id| Part::of(id.as_str()?)).collect())
            .unwrap_or_default()
    }

    /// Whether the Annotations part shows: asked for, or the layer has one.
    pub(super) fn annotations_asked(&self) -> bool {
        self.asked_parts().contains(&Part::Annotations)
    }

    /// Asks for a part of the properties, or gives it up.
    pub fn toggle_part(&mut self, id: &str) {
        let Some(part) = Part::of(id) else { return };
        let mut asked = self.asked_parts();
        if !asked.remove(&part) {
            asked.insert(part);
        }
        let ids = asked
            .into_iter()
            .map(|part| Value::from(part.id()))
            .collect();
        self.workspace
            .borrow_mut()
            .set_preference(&KEPT, Value::Array(ids));
        self.refresh_panels(true);
    }

    /// The parts of the properties beside the values, after a change of the document or the selection.
    pub(super) fn refresh_props(&self) {
        let Some(window) = self.window() else { return };
        let Some(app) = self.app() else { return };
        let Ok(app) = app.try_borrow() else { return };
        let graph = app.document.graph();
        let page = &app.editor.state.current_page_id;
        let nodes: Vec<&SceneNode> = app
            .editor
            .state
            .selected_ids
            .iter()
            .filter_map(|id| graph.node(id))
            .collect();
        let props = window.global::<Props>();
        props.set_detail(detail(graph, page, &nodes).into());
        let mut parts = self.asked_parts();
        parts.extend(parts_in_use(&nodes));
        show(&props, &parts);
        let (count, words) = match app.editor.state.selected_ids.as_slice() {
            [id] if nodes.first().is_some_and(|node| kind(node) == "INSTANCE") => changes(&app, id),
            _ => (0, String::new()),
        };
        props.set_change_count(count as i32);
        props.set_changes(words.into());
        props.set_radius_most(match nodes.as_slice() {
            [node] => (num(&node.width).min(num(&node.height)) / 2.0).max(1.0) as f32,
            _ => 100.0,
        });
        if nodes.is_empty() {
            props.set_component_count(component_count(graph) as i32);
            let groups = graph
                .vars()
                .collections()
                .values()
                .filter(|c| !c.is_deleted())
                .count();
            props.set_variable_groups(groups as i32);
        }
        let pages = graph.get_pages(false).len();
        let panels = window.global::<Panels>();
        panels.set_page_name(graph.node(page).map(name_of).unwrap_or_default().into());
        panels.set_page_count_label(
            tr_count(
                "native",
                "panelPageCount",
                pages,
                "{count} page",
                "{count} pages",
            )
            .into(),
        );
    }

    /// The parts the menu offers for the selection.
    fn offered_parts(&self, app: &App) -> Vec<Part> {
        let Some(window) = self.window() else {
            return Vec::new();
        };
        let panels = window.global::<Panels>();
        let u4 = window.global::<crate::U4>();
        if app.editor.state.selected_ids.is_empty() {
            return vec![Part::Document, Part::Exports];
        }
        Part::ALL
            .into_iter()
            .filter(|part| match part {
                Part::Place | Part::Look | Part::LayoutDetails | Part::Exports => true,
                Part::Preset => panels.get_show_frame_preset(),
                Part::Constraints => panels.get_show_constraints(),
                Part::TextDetails => panels.get_show_typography(),
                Part::Corners => panels.get_show_radius() && !panels.get_radius_disabled(),
                Part::Colours => panels.get_show_selection_colors(),
                Part::Guides => panels.get_show_layout_grids(),
                Part::Description => u4.get_comp_show_docs(),
                Part::Annotations => app.editor.state.selected_ids.len() == 1,
                Part::Rules => u4.get_dm_show_selection(),
                Part::Document => false,
            })
            .collect()
    }

    /// What the "..." menu holds: what can be done with the selection, then the parts it can show, ticked.
    pub fn props_menu_entries(&self) -> Vec<MenuEntry> {
        let (Some(window), Some(app)) = (self.window(), self.app()) else {
            return Vec::new();
        };
        let app = app.borrow();
        let u4 = window.global::<crate::U4>();
        let comp = window.global::<crate::Comp>();
        let panels = window.global::<Panels>();
        let act =
            |label: String, action: PropsAction| MenuEntry::new(label, MenuAction::Props(action));
        let mut entries: Vec<MenuEntry> = Vec::new();
        if self.u6.properties_tab == "code" {
            let vue = |id: &str| self.u6.code_source == id;
            entries.push(
                act("Vue".to_owned(), PropsAction::Part("code:vue".to_owned())).checked(vue("vue")),
            );
            entries.push(
                act(
                    "React".to_owned(),
                    PropsAction::Part("code:react".to_owned()),
                )
                .checked(vue("react")),
            );
            entries.push(MenuEntry::separator());
            entries.push(act(
                window.global::<crate::Code>().get_reference_label().into(),
                PropsAction::JsxReference,
            ));
            entries.push(act(
                tr("panels", "exportHTMLOptions", "HTML export options").to_owned(),
                PropsAction::HtmlOptions,
            ));
            return entries;
        }
        if !app.editor.state.selected_ids.is_empty() {
            let component = |id, label: &str| act(label.to_owned(), PropsAction::Component(id));
            if u4.get_show_add_variant() {
                entries.push(component(
                    "add-variant",
                    tr("panels", "addVariant", "Add variant"),
                ));
            }
            if u4.get_show_combine_variants() {
                entries.push(component(
                    "combine-as-variants",
                    tr("panels", "combineAsVariants", "Combine as variants"),
                ));
            }
            if u4.get_is_instance() {
                entries.push(act(
                    tr("panels", "swapInstance", "Swap instance").to_owned(),
                    PropsAction::Swap,
                ));
            }
            if window.global::<crate::U9>().get_instance_update_available() {
                entries.push(act(
                    tr("panels", "updateInstance", "Update instance").to_owned(),
                    PropsAction::UpdateInstance,
                ));
            }
            if u4.get_is_replaced_layer() {
                entries.push(
                    component(
                        "restore-layer",
                        tr("panels", "restoreComponentLayer", "Restore component layer"),
                    )
                    .disabled(!u4.get_can_edit_selected()),
                );
            }
            if u4.get_can_reset_layer_overrides() {
                entries.push(component(
                    "reset-layer-overrides",
                    tr("commands", "resetLayerChanges", "Reset layer changes"),
                ));
            }
            if comp.get_can_link_content() {
                entries.push(act(
                    comp.get_link_content_label().into(),
                    PropsAction::LinkContent,
                ));
            }
            let flows = panels.get_show_flow() || panels.get_auto_layout();
            if panels.get_auto_layout() {
                entries.push(act(
                    tr("panels", "removeAutoLayout", "Remove auto layout").to_owned(),
                    PropsAction::Panel("remove-auto-layout"),
                ));
            } else {
                let label = if flows {
                    tr("panels", "addAutoLayout", "Add auto layout").to_owned()
                } else {
                    super::Labels.command("selection.wrapInAutoLayout")
                };
                entries.push(act(label, PropsAction::Panel("add-auto-layout")));
            }
            if slint::Model::row_count(&panels.get_strokes()) > 0 {
                entries.push(
                    act(
                        tr("panels", "strokeSettings", "Stroke settings").to_owned(),
                        PropsAction::Panel("stroke-settings-toggle"),
                    )
                    .checked(panels.get_stroke_settings_open()),
                );
            }
            entries.push(act(
                panels.get_mask_label().into(),
                PropsAction::Panel("mask"),
            ));
            if panels.get_show_bool_ops() {
                entries.push(act(
                    tr("commands", "booleanOperations", "Boolean operations").to_owned(),
                    PropsAction::Shapes,
                ));
            }
            for (offered, id) in [
                (
                    panels.get_fill_style_can_create(),
                    "style-create-start:fill",
                ),
                (
                    panels.get_stroke_style_can_create()
                        && slint::Model::row_count(&panels.get_strokes()) > 0,
                    "style-create-start:stroke",
                ),
                (
                    panels.get_effect_style_can_create()
                        && slint::Model::row_count(&panels.get_effects()) > 0,
                    "style-create-start:effect",
                ),
            ] {
                if offered {
                    let key = match id {
                        "style-create-start:fill" => "panelKeepFillStyle",
                        "style-create-start:stroke" => "panelKeepStrokeStyle",
                        _ => "panelKeepEffectStyle",
                    };
                    entries.push(act(native(key).to_owned(), PropsAction::Panel(id)));
                }
            }
        }
        if panels.get_has_mode_choices() {
            entries.push(act(
                tr("panels", "applyVariableMode", "Apply variable mode").to_owned(),
                PropsAction::Modes,
            ));
        }
        if !entries.is_empty() {
            entries.push(MenuEntry::separator());
        }
        let graph = app.document.graph();
        let nodes: Vec<&SceneNode> = app
            .editor
            .state
            .selected_ids
            .iter()
            .filter_map(|id| graph.node(id))
            .collect();
        let (asked, used) = (self.asked_parts(), parts_in_use(&nodes));
        for part in self.offered_parts(&app) {
            // What is in use cannot be hidden.
            entries.push(
                act(part.label(), PropsAction::Part(part.id().to_owned()))
                    .checked(asked.contains(&part) || used.contains(&part))
                    .disabled(used.contains(&part)),
            );
        }
        entries
    }

    fn open_props_more(&mut self, x: f32, y: f32, width: f32) {
        self.props_button = (x, y, width);
        let entries = self.props_menu_entries();
        self.open_dropdown(
            entries,
            ListPlace::under((x + width - 32.0, y, 32.0), width),
        );
    }

    pub(super) fn run_props_action(&mut self, action: &PropsAction) {
        let (x, y, width) = self.props_button;
        let Some(window) = self.window() else { return };
        match action {
            PropsAction::Part(id) => match id.strip_prefix("code:") {
                Some(source) if self.u6.code_source == source => self.set_code_source("design-jsx"),
                Some(source) => self.set_code_source(source),
                None => self.toggle_part(id),
            },
            PropsAction::Panel(id) => self.design_action(id),
            PropsAction::Component(id) => self.component_action(id),
            PropsAction::Swap => self.comp_open("swap", x + width - 32.0, y, 32.0, 32.0),
            PropsAction::LinkContent => {
                self.comp_open("link\u{1f}TEXT", x + width - 32.0, y, 32.0, 32.0)
            }
            PropsAction::UpdateInstance => window
                .global::<crate::U9>()
                .invoke_instance_update_toggle_menu(x, y + 36.0),
            PropsAction::Modes => self.toggle_mode_menu(y),
            PropsAction::Shapes => self.open_menu("bool-ops", x, y + 36.0, width),
            PropsAction::JsxReference => self.copy_jsx_reference(),
            PropsAction::HtmlOptions => self.toggle_html_export_popover(),
        }
    }
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    // As in `panels.rs`: a call while the shell is busy is dropped.
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let props = window.global::<Props>();
    {
        let with = with.clone();
        props.on_more(move |x, y, width| with(&|shell| shell.open_props_more(x, y, width)));
    }
    {
        let with = with.clone();
        props.on_export(move |x, y, width| with(&|shell| shell.open_export_card(x, y, width)));
    }
    props.on_check(move |on| {
        with(&|shell| shell.set_properties_tab(if on { "lint" } else { "design" }))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_variant_is_named_by_its_values() {
        assert_eq!(variant_words("Type=Primary"), "Primary");
        assert_eq!(variant_words("Type=Primary, Size=Large"), "Primary, Large");
        assert_eq!(variant_words("Button"), "Button");
    }

    #[test]
    fn a_plain_layer_uses_no_extra_part() {
        let node = SceneNode::default();
        assert!(parts_in_use(&[&node]).is_empty());
    }

    #[test]
    fn what_a_layer_has_set_shows_its_part() {
        let node = SceneNode {
            opacity: Field::Value(0.5),
            rotation: Field::Value(30.0),
            ..SceneNode::default()
        };
        assert_eq!(
            parts_in_use(&[&node]),
            BTreeSet::from([Part::Place, Part::Look])
        );
        let plain = SceneNode::default();
        assert_eq!(
            parts_in_use(&[&plain, &node]),
            BTreeSet::from([Part::Place, Part::Look]),
            "one of several layers is enough"
        );
    }

    #[test]
    fn every_part_is_kept_under_a_name_of_its_own() {
        for part in Part::ALL {
            assert_eq!(Part::of(part.id()), Some(part));
        }
        assert_eq!(Part::of("nothing"), None);
    }
}
