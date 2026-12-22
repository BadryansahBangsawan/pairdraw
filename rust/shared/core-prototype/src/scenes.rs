//! `scenes.ts`: `createPlayScenes`, the per-session driver of play that keeps the changed frames
//! as private copies, applies the session's variable values and modes, and runs reactions.

use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;
use js_value::JsValue as V;
use scene_graph::scene::Graph;
use scene_graph::scene::variables::{Fallback, VarValue, has_bound_paints};
use scene_graph::types::{
    Color, Field, JsString, NodeField, NodePatch, PrototypeAction, PrototypeConditionalAction,
    PrototypeReaction, PrototypeSetVariableAction, PrototypeSetVariableModeAction,
    PrototypeTransition, PrototypeTransitionType, PrototypeVariableValue, Slot,
};

use crate::ops::Evaluation;
use crate::play::{
    ComponentLayerResolver, PlayClick, PlaySession, ScrollChange, Vector, clamp_scroll, node_id,
    reactions_with_inherited, scroll_along, scroll_into_view, shown_frame, step as session_step,
};
use crate::port::rt::R;
use crate::scene::{PlayChange, PlayScene, change_target, create_play_scene};
use crate::smart_animate::{PlayFrame, SmartAnimation, create_smart_animation};
use crate::subgraph::{ExtractOptions, extract_page_context, find_page_id};

/// How many changed frames play keeps; a frame dropped beyond them starts again as designed.
pub use crate::play::PLAY_SCENE_LIMIT;

/// What a variable resolves to at play time.
pub type ResolvedValue = V;

/// An After delay reaction the layers a frame shows add (`PlayTimeout`).
#[derive(Clone, Debug, PartialEq)]
pub struct PlayTimeout {
    pub source_id: JsString,
    /// The main component an instance shows, or the main layer a copy stands for.
    pub variant_id: JsString,
    pub reaction_id: JsString,
    pub action: PrototypeAction,
    pub delay_ms: f64,
}

/// What a reaction did: the session after it and everything else the step reports (`PlayStep`).
pub struct PlayStep {
    pub session: PlaySession,
    pub changed: Option<PlayChange>,
    pub scrolled: Option<Vec<ScrollChange>>,
    /// `Some(None)` is `null`, `Some(Some(v))` a point, `None` absent (`undefined`).
    pub reveal: Option<Option<Vector>>,
    pub animation: Option<SmartAnimation>,
    pub variables_refused: Option<String>,
    pub action: Option<PrototypeAction>,
    pub repaint: Option<bool>,
}

impl PlayStep {
    fn plain(session: &PlaySession, action: Option<PrototypeAction>) -> Self {
        PlayStep {
            session: session.clone(),
            changed: None,
            scrolled: None,
            reveal: None,
            animation: None,
            variables_refused: None,
            action,
            repaint: None,
        }
    }
}

/// How to undo a While hovering or While pressing reaction (`PlayRevert`).
#[derive(Clone, Debug, PartialEq)]
pub enum PlayRevert {
    Change {
        watch_id: JsString,
        root_id: JsString,
        instance_id: JsString,
        from: JsString,
        to: JsString,
        transition: Option<PrototypeTransition>,
    },
    Overlay {
        watch_id: JsString,
        frame_id: JsString,
    },
    Back {
        watch_id: JsString,
        frame_id: JsString,
    },
}

/// The result of `resolve`: the action a Conditional would run, or why it cannot be evaluated.
#[derive(Clone, Debug, PartialEq)]
pub enum ResolveOutcome {
    Action(PrototypeAction),
    Refused(String),
}

/// The result of `resolveBranch`: the taken branch's actions, or why it cannot be evaluated.
#[derive(Clone, Debug, PartialEq)]
pub enum BranchOutcome {
    Actions(Vec<PrototypeAction>),
    Refused(String),
}

struct ChangeOutcome {
    changed: Option<PlayChange>,
    animation: Option<SmartAnimation>,
}

/// `createPlayScenes(getDocument, limit)`: the frames play changed, each kept as a private copy so
/// the document never changes.
pub struct PlayScenes<'d> {
    document: &'d Graph,
    limit: usize,
    // Insertion order is use order: a frame changed again moves to the end, and the first goes.
    scenes: IndexMap<JsString, PlayScene>,
    scroll: HashMap<JsString, Vector>,
    // The play session's variable values and mode overrides, applied only to frame copies.
    values: IndexMap<JsString, ResolvedValue>,
    modes: IndexMap<JsString, JsString>,
}

/// What play keeps between two runs, without the document it reads: a caller that edits its document
/// while a prototype plays lends the document for one run at a time (`PlayScenes::resume`) and takes
/// this back after it (`PlayScenes::suspend`).
#[derive(Default)]
pub struct PlayMemory {
    limit: Option<usize>,
    scenes: IndexMap<JsString, PlayScene>,
    scroll: HashMap<JsString, Vector>,
    values: IndexMap<JsString, ResolvedValue>,
    modes: IndexMap<JsString, JsString>,
}

impl PlayMemory {
    /// The changed frames play keeps, in use order, by frame id.
    pub fn views(&self) -> &IndexMap<JsString, PlayScene> {
        &self.scenes
    }

    /// How far play scrolled each frame that scrolls, by frame id.
    pub fn scroll(&self) -> &HashMap<JsString, Vector> {
        &self.scroll
    }

    /// Whether nothing is kept: no changed frame, scroll offset, variable value or mode.
    pub fn is_empty(&self) -> bool {
        self.scenes.is_empty()
            && self.scroll.is_empty()
            && self.values.is_empty()
            && self.modes.is_empty()
    }

    /// The copy play keeps of `root_id`, to hit-test on, and the scroll offsets beside it.
    pub fn scene_and_scroll(
        &mut self,
        root_id: &JsString,
    ) -> (Option<&mut Graph>, &HashMap<JsString, Vector>) {
        (
            self.scenes.get_mut(root_id).map(|scene| &mut scene.graph),
            &self.scroll,
        )
    }
}

fn color_js(color: &Color) -> V {
    let mut o = js_value::JsObject::new();
    o.insert("r", V::Number(color.r));
    o.insert("g", V::Number(color.g));
    o.insert("b", V::Number(color.b));
    o.insert("a", V::Number(color.a));
    V::Object(o)
}

fn literal_of(value: &VarValue) -> Option<ResolvedValue> {
    match value {
        VarValue::Bool(v) => Some(V::Bool(*v)),
        VarValue::Num(n) => Some(V::Number(*n)),
        VarValue::Str(s) => Some(V::String(s.0.clone())),
        VarValue::Color(c) => Some(color_js(c)),
        _ => None,
    }
}

fn resolved_to_var_value(value: &V) -> Option<VarValue> {
    match value {
        V::Bool(v) => Some(VarValue::Bool(*v)),
        V::Number(n) => Some(VarValue::Num(*n)),
        V::String(units) => Some(VarValue::Str(JsString(units.clone()))),
        V::Object(o) => {
            let number = |key: &str| match o.get(key) {
                Some(V::Number(n)) => Some(*n),
                _ => None,
            };
            match (number("r"), number("g"), number("b"), number("a")) {
                (Some(r), Some(g), Some(b), Some(a)) => Some(VarValue::Color(Color { r, g, b, a })),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether an evaluated variable counts as true for a Conditional.
fn truthy_resolved(value: &ResolvedValue) -> bool {
    match value {
        V::Bool(true) => true,
        V::Number(n) => *n != 0.0,
        V::String(units) => !units.is_empty(),
        _ => false,
    }
}

fn string_units(text: &str) -> JsString {
    JsString(text.encode_utf16().collect())
}

fn js_string_value(units: &[u16]) -> V {
    V::String(units.to_vec())
}

/// A typed `PrototypeVariableValue` as the JS value `evaluateVariable` reads.
fn variable_value_to_js(value: &PrototypeVariableValue) -> V {
    let mut o = js_value::JsObject::new();
    match value {
        PrototypeVariableValue::PrototypeVariableValueAlias(alias) => {
            o.insert("kind", V::string("alias"));
            o.insert("variableId", js_string_value(&alias.variable_id.0));
        }
        PrototypeVariableValue::PrototypeVariableValueBoolean(boolean) => {
            o.insert("kind", V::string("boolean"));
            o.insert("value", V::Bool(boolean.value));
        }
        PrototypeVariableValue::PrototypeVariableValueColor(color) => {
            o.insert("kind", V::string("color"));
            o.insert("value", color_js(&color.value));
        }
        PrototypeVariableValue::PrototypeVariableValueNumber(number) => {
            o.insert("kind", V::string("number"));
            o.insert("value", V::Number(number.value));
        }
        PrototypeVariableValue::PrototypeVariableValueString(text) => {
            o.insert("kind", V::string("string"));
            o.insert("value", js_string_value(&text.value.0));
        }
        PrototypeVariableValue::PrototypeVariableValueExpression(expression) => {
            o.insert("kind", V::string("expression"));
            o.insert("fn", js_string_value(&expression.fn_.0));
            o.insert(
                "args",
                V::Array(expression.args.iter().map(variable_value_to_js).collect()),
            );
        }
    }
    V::Object(o)
}

fn apply_values(
    values: &IndexMap<JsString, ResolvedValue>,
    graph: &mut Graph,
) -> Result<(), String> {
    for (variable_id, value) in values {
        let Some(variable) = graph.vars().variables().get(variable_id).cloned() else {
            continue;
        };
        let mode_ids: Vec<JsString> = graph
            .vars()
            .collections()
            .get(&variable.collection_id)
            .map(|collection| collection.modes.iter().map(|m| m.mode_id.clone()).collect())
            .unwrap_or_default();
        let Some(stored) = resolved_to_var_value(value) else {
            continue;
        };
        let mut values_by_mode = variable.values_by_mode.clone();
        for mode_id in mode_ids {
            values_by_mode.insert(mode_id, stored.clone());
        }
        if let Some(target) = graph.variable_mut(variable_id) {
            target.values_by_mode = values_by_mode;
        }
    }
    Ok(())
}

fn apply_modes(modes: &IndexMap<JsString, JsString>, graph: &mut Graph) -> Result<(), String> {
    if modes.is_empty() {
        return Ok(());
    }
    let ids: Vec<JsString> = graph
        .nodes()
        .filter_map(|node| node.id.value().cloned())
        .collect();
    for id in ids {
        let Some(node) = graph.node(&id).cloned() else {
            continue;
        };
        let current = node.variable_modes.value().cloned().unwrap_or_default();
        if modes.iter().all(|(collection, mode)| {
            current.get(&String::from_utf16_lossy(&collection.0)) == Some(mode)
        }) {
            continue;
        }
        let mut overrides = current;
        for (collection, mode) in modes {
            overrides.insert(collection.clone(), mode.clone());
        }
        graph.update_node(
            &id,
            NodePatch(vec![NodeField::Variablemodes(Slot::Value(overrides))]),
        )?;
    }
    Ok(())
}

fn refresh_touched_bound_paints(scene: &mut PlayScene) -> Result<(), String> {
    if scene.touched.is_empty() {
        return Ok(());
    }
    let ids: Vec<JsString> = scene.touched.iter().cloned().collect();
    for id in ids {
        let has_paint = scene.graph.node(&id).is_some_and(has_bound_paints);
        if has_paint {
            scene.graph.refresh_bound_paints(&id)?;
        }
    }
    Ok(())
}

impl<'d> PlayScenes<'d> {
    /// `createPlayScenes(getDocument)`: play over a document with the default scene limit.
    pub fn new(document: &'d Graph) -> Self {
        Self::with_limit(document, PLAY_SCENE_LIMIT)
    }

    /// `createPlayScenes(getDocument, limit)`.
    pub fn with_limit(document: &'d Graph, limit: usize) -> Self {
        PlayScenes {
            document,
            limit,
            scenes: IndexMap::new(),
            scroll: HashMap::new(),
            values: IndexMap::new(),
            modes: IndexMap::new(),
        }
    }

    /// Play over `document` with what an earlier run kept.
    pub fn resume(document: &'d Graph, memory: PlayMemory) -> Self {
        PlayScenes {
            document,
            limit: memory.limit.unwrap_or(PLAY_SCENE_LIMIT),
            scenes: memory.scenes,
            scroll: memory.scroll,
            values: memory.values,
            modes: memory.modes,
        }
    }

    /// Gives the document back and keeps the rest for the next run.
    pub fn suspend(self) -> PlayMemory {
        PlayMemory {
            limit: Some(self.limit),
            scenes: self.scenes,
            scroll: self.scroll,
            values: self.values,
            modes: self.modes,
        }
    }

    /// The document graph play reads from.
    pub fn document(&self) -> &'d Graph {
        self.document
    }

    /// The changed frames play keeps, in use order, by frame id.
    pub fn views(&self) -> &IndexMap<JsString, PlayScene> {
        &self.scenes
    }

    /// How far play scrolled each frame that scrolls, by frame id.
    pub fn scroll(&self) -> &HashMap<JsString, Vector> {
        &self.scroll
    }

    /// Whether this session has changed a variable's value or a collection's mode.
    pub fn has_variables(&self) -> bool {
        !self.values.is_empty() || !self.modes.is_empty()
    }

    /// The mode a top-level frame shows a collection in during play: the session's, else the one
    /// the canvas resolves for the frame, then the active mode.
    fn mode_in(
        &self,
        graph: &Graph,
        collection_id: &JsString,
        root_id: Option<&JsString>,
    ) -> JsString {
        if let Some(mode) = self.modes.get(collection_id)
            && !mode.0.is_empty()
        {
            return mode.clone();
        }
        match root_id {
            Some(root) if graph.node(root).is_some() => {
                graph.get_node_variable_mode_id(root, collection_id, Fallback::Active)
            }
            _ => graph.get_active_mode_id(collection_id),
        }
    }

    fn scene_for(&mut self, root_id: &JsString) -> R<()> {
        if self.scenes.contains_key(root_id) {
            return Ok(());
        }
        let mut scene = create_play_scene(self.document, root_id)?;
        apply_values(&self.values, &mut scene.graph)?;
        apply_modes(&self.modes, &mut scene.graph)?;
        self.scenes.insert(root_id.clone(), scene);
        Ok(())
    }

    /// The graph play reads a top-level frame from: its copy once changed, else the document.
    pub fn graph_for(&mut self, root_id: &JsString) -> R<&Graph> {
        if self.values.is_empty() && self.modes.is_empty() {
            if !self.scenes.contains_key(root_id) {
                return Ok(self.document);
            }
        } else {
            self.scene_for(root_id)?;
        }
        match self.scenes.get(root_id) {
            Some(scene) => Ok(&scene.graph),
            None => Ok(self.document),
        }
    }

    /// The copy play keeps of `root_id`, when one exists.
    pub fn scenes_get(&self, root_id: &JsString) -> Option<&Graph> {
        self.scenes.get(root_id).map(|scene| &scene.graph)
    }

    /// A mutable graph for the frame play shows, making its private copy when none exists yet
    /// (hit testing builds the spatial cache on the graph).
    pub fn graph_for_mut(&mut self, root_id: &JsString) -> R<&mut Graph> {
        self.scene_for(root_id)?;
        match self.scenes.get_mut(root_id) {
            Some(scene) => Ok(&mut scene.graph),
            None => Err("Error: play scene unavailable".to_owned()),
        }
    }

    /// A fresh copy of `root_id` with the session's variable values and modes applied.
    pub fn clone_graph_for(&self, root_id: &JsString) -> R<Graph> {
        let mut scene = create_play_scene(self.document, root_id)?;
        apply_values(&self.values, &mut scene.graph)?;
        apply_modes(&self.modes, &mut scene.graph)?;
        Ok(scene.graph)
    }

    fn graph_ref(&self, root_id: &JsString) -> &Graph {
        self.scenes
            .get(root_id)
            .map(|scene| &scene.graph)
            .unwrap_or(self.document)
    }

    /// A variable's value in play, following aliases; an alias cycle has no value.
    fn value_of(
        &mut self,
        variable_id: &JsString,
        root_id: Option<&JsString>,
        seen: &mut HashSet<JsString>,
    ) -> R<Option<ResolvedValue>> {
        if seen.contains(variable_id) {
            return Ok(None);
        }
        seen.insert(variable_id.clone());
        if let Some(overlay) = self.values.get(variable_id) {
            return Ok(Some(overlay.clone()));
        }
        if let Some(root) = root_id {
            if self.values.is_empty() && self.modes.is_empty() {
                // graphFor returns the document or an existing copy.
            } else {
                self.scene_for(root)?;
            }
        }
        let graph = match root_id {
            Some(root) => self.graph_ref(root),
            None => self.document,
        };
        let Some(variable) = graph.vars().variables().get(variable_id).cloned() else {
            return Ok(None);
        };
        let mode = self.mode_in(graph, &variable.collection_id, root_id);
        let raw = variable
            .values_by_mode
            .get(&String::from_utf16_lossy(&mode.0))
            .cloned();
        if let Some(VarValue::Alias(alias_id)) = &raw {
            return self.value_of(&alias_id.clone(), root_id, seen);
        }
        Ok(raw.as_ref().and_then(literal_of))
    }

    fn evaluate_value(
        &mut self,
        value: &PrototypeVariableValue,
        root_id: Option<&JsString>,
    ) -> R<Evaluation> {
        let js = variable_value_to_js(value);
        let mut failure: Option<String> = None;
        let mut resolve = |id: &str| -> Option<ResolvedValue> {
            if failure.is_some() {
                return None;
            }
            let id = string_units(id);
            match self.value_of(&id, root_id, &mut HashSet::new()) {
                Ok(value) => value,
                Err(error) => {
                    failure = Some(error);
                    None
                }
            }
        };
        let result = crate::ops::evaluate(&js, &mut resolve);
        if let Some(error) = failure {
            return Err(error);
        }
        result
    }

    fn taken_branch(
        &mut self,
        action: &PrototypeConditionalAction,
        root_id: Option<&JsString>,
    ) -> R<BranchOutcome> {
        for block in &action.blocks {
            if let Field::Value(condition) = &block.condition {
                match self.evaluate_value(condition, root_id)? {
                    Evaluation::Refused(reason) => return Ok(BranchOutcome::Refused(reason)),
                    Evaluation::Ok(value) => {
                        if !truthy_resolved(&value) {
                            continue;
                        }
                    }
                }
            }
            return Ok(BranchOutcome::Actions(block.actions.clone()));
        }
        Ok(BranchOutcome::Actions(Vec::new()))
    }

    /// The action a Conditional would run now, resolving nested conditionals.
    pub fn resolve(
        &mut self,
        action: &PrototypeAction,
        root_id: Option<&JsString>,
    ) -> R<ResolveOutcome> {
        self.resolve_action(action, root_id)
    }

    fn resolve_action(
        &mut self,
        action: &PrototypeAction,
        root_id: Option<&JsString>,
    ) -> R<ResolveOutcome> {
        let PrototypeAction::PrototypeConditionalAction(conditional) = action else {
            return Ok(ResolveOutcome::Action(action.clone()));
        };
        match self.taken_branch(conditional, root_id)? {
            BranchOutcome::Refused(reason) => Ok(ResolveOutcome::Refused(reason)),
            BranchOutcome::Actions(actions) => match actions.first() {
                None => Ok(ResolveOutcome::Action(action.clone())),
                Some(first) => self.resolve_action(&first.clone(), root_id),
            },
        }
    }

    /// The actions of the first matching Conditional branch, or `[action]` for any other action.
    pub fn resolve_branch(
        &mut self,
        action: &PrototypeAction,
        root_id: Option<&JsString>,
    ) -> R<BranchOutcome> {
        let PrototypeAction::PrototypeConditionalAction(conditional) = action else {
            return Ok(BranchOutcome::Actions(vec![action.clone()]));
        };
        self.taken_branch(conditional, root_id)
    }

    fn set_variable_step(
        &mut self,
        session: &PlaySession,
        action: &PrototypeSetVariableAction,
        root_id: &JsString,
    ) -> R<PlayStep> {
        let variable_id = action.variable_id.clone().filter(|id| !id.0.is_empty());
        let Some(variable_id) = variable_id else {
            return Ok(PlayStep::plain(
                session,
                Some(PrototypeAction::PrototypeSetVariableAction(action.clone())),
            ));
        };
        let typed = PrototypeAction::PrototypeSetVariableAction(action.clone());
        match self.evaluate_value(&action.value, Some(root_id))? {
            Evaluation::Refused(reason) => {
                let mut step = PlayStep::plain(session, Some(typed));
                step.variables_refused = Some(reason);
                Ok(step)
            }
            Evaluation::Ok(value) => {
                self.values.insert(variable_id, value);
                self.scene_for(root_id)?;
                let values = self.values.clone();
                for scene in self.scenes.values_mut() {
                    apply_values(&values, &mut scene.graph)?;
                    refresh_touched_bound_paints(scene)?;
                }
                let mut step = PlayStep::plain(session, Some(typed));
                step.repaint = Some(true);
                Ok(step)
            }
        }
    }

    fn set_mode_step(
        &mut self,
        session: &PlaySession,
        action: &PrototypeSetVariableModeAction,
        root_id: &JsString,
    ) -> R<PlayStep> {
        let typed = PrototypeAction::PrototypeSetVariableModeAction(action.clone());
        let (Some(collection_id), Some(mode_id)) = (
            action.collection_id.clone().filter(|id| !id.0.is_empty()),
            action.mode_id.clone().filter(|id| !id.0.is_empty()),
        ) else {
            return Ok(PlayStep::plain(session, Some(typed)));
        };
        self.modes.insert(collection_id, mode_id);
        self.scene_for(root_id)?;
        let modes = self.modes.clone();
        for scene in self.scenes.values_mut() {
            apply_modes(&modes, &mut scene.graph)?;
            refresh_touched_bound_paints(scene)?;
        }
        let mut step = PlayStep::plain(session, Some(typed));
        step.repaint = Some(true);
        Ok(step)
    }

    fn merge_step(target: &mut PlayStep, next: &PlayStep) {
        target.session = next.session.clone();
        if let Some(changed) = &next.changed {
            target.changed = Some(changed.clone());
        }
        if next.repaint == Some(true) {
            target.repaint = Some(true);
        }
        if let Some(scrolled) = &next.scrolled
            && !scrolled.is_empty()
        {
            target
                .scrolled
                .get_or_insert_with(Vec::new)
                .extend(scrolled.iter().cloned());
        }
        if next.reveal.is_some() {
            target.reveal = next.reveal;
        }
    }

    fn conditional_step(
        &mut self,
        session: &PlaySession,
        action: &PrototypeConditionalAction,
        source_id: &JsString,
        root_id: &JsString,
    ) -> R<PlayStep> {
        let typed = PrototypeAction::PrototypeConditionalAction(action.clone());
        let branch = self.taken_branch(action, Some(root_id))?;
        let actions = match branch {
            BranchOutcome::Refused(reason) => {
                let mut step = PlayStep::plain(session, Some(typed));
                step.variables_refused = Some(reason);
                return Ok(step);
            }
            BranchOutcome::Actions(actions) => actions,
        };
        if actions.is_empty() {
            return Ok(PlayStep::plain(session, Some(typed)));
        }
        let mut merged = PlayStep::plain(session, Some(typed));
        let mut current_root = root_id.clone();
        let mut primary: Option<PrototypeAction> = None;
        for item in &actions {
            let prev_session = merged.session.clone();
            let transition = match item {
                PrototypeAction::PrototypeNodeAction(node) => Some(node.transition.clone()),
                _ => None,
            };
            let next = self.run_action(
                &prev_session,
                &PlayClick {
                    source_id: source_id.clone(),
                    action: item.clone(),
                    transition,
                },
                &current_root,
            )?;
            let session_changed = next.session != prev_session;
            let changed_present = next.changed.is_some();
            let animation_present = next.animation.is_some();
            let scrolled_present = next
                .scrolled
                .as_ref()
                .is_some_and(|items| !items.is_empty());
            let next_action = next.action.clone();
            let next_refused = next.variables_refused.clone();
            Self::merge_step(&mut merged, &next);
            if let Some(animation) = next.animation {
                merged.animation = Some(animation);
            }
            if session_changed {
                current_root = shown_frame(&merged.session);
            }
            let transitioned =
                session_changed || changed_present || animation_present || scrolled_present;
            if let Some(action) = next_action {
                merged.action = Some(action.clone());
                if transitioned {
                    primary = Some(action);
                }
            }
            if let Some(refused) = next_refused {
                merged.variables_refused = Some(refused);
                return Ok(merged);
            }
        }
        if let Some(action) = primary {
            merged.action = Some(action);
        }
        Ok(merged)
    }

    fn run_action(
        &mut self,
        session: &PlaySession,
        click: &PlayClick,
        root_id: &JsString,
    ) -> R<PlayStep> {
        let action = &click.action;
        match action {
            PrototypeAction::PrototypeSetVariableAction(set) => {
                self.set_variable_step(session, set, root_id)
            }
            PrototypeAction::PrototypeSetVariableModeAction(mode) => {
                self.set_mode_step(session, mode, root_id)
            }
            PrototypeAction::PrototypeConditionalAction(conditional) => {
                self.conditional_step(session, conditional, &click.source_id, root_id)
            }
            PrototypeAction::PrototypeNodeAction(node)
                if node.navigation == scene_graph::types::PrototypeNavigationType::ChangeTo =>
            {
                let Some(variant_id) = node.node_id.clone() else {
                    return Ok(PlayStep::plain(session, Some(action.clone())));
                };
                let outcome = self.change_with(
                    root_id,
                    &click.source_id,
                    &variant_id,
                    Some(&node.transition),
                )?;
                Ok(PlayStep {
                    session: session.clone(),
                    changed: outcome.changed,
                    scrolled: None,
                    reveal: None,
                    animation: outcome.animation,
                    variables_refused: None,
                    action: Some(action.clone()),
                    repaint: None,
                })
            }
            PrototypeAction::PrototypeNodeAction(node)
                if node.navigation == scene_graph::types::PrototypeNavigationType::ScrollTo =>
            {
                let Some(target) = node.node_id.clone() else {
                    let mut step = PlayStep::plain(session, Some(action.clone()));
                    step.scrolled = Some(Vec::new());
                    step.reveal = Some(None);
                    return Ok(step);
                };
                let (scrolled, reveal) = self.scroll_into_view_in(root_id, &target)?;
                let mut step = PlayStep::plain(session, Some(action.clone()));
                step.scrolled = Some(scrolled);
                step.reveal = Some(reveal);
                Ok(step)
            }
            _ => {
                let next_session = session_step(self.document, session, action);
                Ok(PlayStep::plain(session, Some(action.clone())).with_session(next_session))
            }
        }
    }

    /// Runs a reaction of a layer in `root_id`, the shown frame unless a timer names another.
    pub fn run(
        &mut self,
        session: &PlaySession,
        click: &PlayClick,
        root_id: Option<&JsString>,
    ) -> R<PlayStep> {
        let shown = shown_frame(session);
        let root = root_id.cloned().unwrap_or(shown);
        self.run_action(session, click, &root)
    }

    /// `frameBefore`: a copy of the frame as play shows it before a change, when play already
    /// holds a copy of it; `None` means the document itself.
    fn frame_before_copy(&self, root_id: &JsString) -> R<Option<Graph>> {
        let Some(scene) = self.scenes.get(root_id) else {
            return Ok(None);
        };
        let page_id =
            find_page_id(&scene.graph, root_id).unwrap_or_else(|| scene.graph.root_id().clone());
        let copy = extract_page_context(
            &scene.graph,
            std::slice::from_ref(&page_id),
            std::slice::from_ref(root_id),
            ExtractOptions {
                component_sets: false,
                share_tables: true,
            },
        )?;
        Ok(Some(copy))
    }

    fn change_with(
        &mut self,
        root_id: &JsString,
        source_id: &JsString,
        variant_id: &JsString,
        transition: Option<&PrototypeTransition>,
    ) -> R<ChangeOutcome> {
        let smart = transition
            .is_some_and(|t| t.type_ == PrototypeTransitionType::SmartAnimate && t.duration > 0.0);
        let has_target = if smart {
            let graph = self.graph_for(root_id)?;
            change_target(graph, root_id, source_id, variant_id).is_some()
        } else {
            false
        };
        let from_copy = if has_target {
            self.frame_before_copy(root_id)?
        } else {
            None
        };
        let changed = self.change_in(root_id, source_id, variant_id)?;
        if changed.is_none() || !has_target {
            return Ok(ChangeOutcome {
                changed,
                animation: None,
            });
        }
        let document = self.document;
        let graph = self.graph_for(root_id)?;
        let from_frame = PlayFrame {
            graph: match &from_copy {
                Some(copy) => copy,
                None => document,
            },
            root_id: root_id.clone(),
        };
        let to_frame = PlayFrame {
            graph,
            root_id: root_id.clone(),
        };
        let easing = transition.and_then(|t| t.easing.value().copied());
        let playback = crate::play::EasingPlayback {
            curve: transition.and_then(|t| t.easing_curve.value().cloned()),
            spring: transition.and_then(|t| t.easing_spring.value().cloned()),
            duration: transition.map(|t| t.duration),
        };
        let animation = create_smart_animation(&from_frame, &to_frame, easing, playback)?;
        Ok(ChangeOutcome {
            changed,
            animation: Some(animation),
        })
    }

    fn change_in(
        &mut self,
        root_id: &JsString,
        source_id: &JsString,
        variant_id: &JsString,
    ) -> R<Option<PlayChange>> {
        let has_target = {
            let graph = self.graph_for(root_id)?;
            change_target(graph, root_id, source_id, variant_id).is_some()
        };
        if !has_target {
            return Ok(None);
        }
        self.scene_for(root_id)?;
        let change = match self.scenes.get_mut(root_id) {
            Some(scene) => scene.change_to(source_id, variant_id)?,
            None => None,
        };
        let Some(scene) = self.scenes.shift_remove(root_id) else {
            return Ok(change);
        };
        if change.is_some() {
            clamp_scroll(&scene.graph, &mut self.scroll);
        }
        self.scenes.insert(root_id.clone(), scene);
        while self.scenes.len() > self.limit {
            let Some(oldest) = self.scenes.keys().next().cloned() else {
                break;
            };
            self.scenes.shift_remove(&oldest);
        }
        Ok(change)
    }

    /// Undoes a While hovering or While pressing reaction unless play moved on from what it did.
    pub fn revert(&mut self, session: &PlaySession, revert: &PlayRevert) -> R<PlayStep> {
        match revert {
            PlayRevert::Change {
                root_id,
                instance_id,
                from,
                to,
                transition,
                ..
            } => {
                let current_main = {
                    let graph = self.graph_for(root_id)?;
                    graph
                        .instance_main_component(instance_id)
                        .unwrap_or_default()
                };
                if current_main != *to {
                    return Ok(PlayStep::plain(session, None));
                }
                let outcome = self.change_with(root_id, instance_id, from, transition.as_ref())?;
                Ok(PlayStep {
                    session: session.clone(),
                    changed: outcome.changed,
                    scrolled: None,
                    reveal: None,
                    animation: outcome.animation,
                    variables_refused: None,
                    action: None,
                    repaint: None,
                })
            }
            PlayRevert::Overlay { frame_id, .. } => {
                let shown = session.overlays.last() == Some(frame_id);
                if !shown {
                    return Ok(PlayStep::plain(session, None));
                }
                let action = PrototypeAction::PrototypeCloseAction(
                    scene_graph::types::PrototypeCloseAction {
                        type_: scene_graph::types::PrototypeCloseActionType::Close,
                    },
                );
                let next = session_step(self.document, session, &action);
                Ok(PlayStep::plain(session, None).with_session(next))
            }
            PlayRevert::Back { frame_id, .. } => {
                if session.frame_id != *frame_id {
                    return Ok(PlayStep::plain(session, None));
                }
                let action =
                    PrototypeAction::PrototypeBackAction(scene_graph::types::PrototypeBackAction {
                        type_: scene_graph::types::PrototypeBackActionType::Back,
                    });
                let next = session_step(self.document, session, &action);
                Ok(PlayStep::plain(session, None).with_session(next))
            }
        }
    }

    /// The After delay reactions of the instances `root_id` shows and of the copies inside them.
    pub fn instance_timeouts(&mut self, root_id: &JsString) -> R<Vec<PlayTimeout>> {
        let graph = self.graph_for(root_id)?;
        let mut resolver = ComponentLayerResolver::new();
        let mut timeouts = Vec::new();
        fn collect_timeouts(
            node: &scene_graph::types::SceneNode,
            variant_id: JsString,
            inherited: &[PrototypeReaction],
            timeouts: &mut Vec<PlayTimeout>,
        ) {
            for reaction in reactions_with_inherited(node, inherited) {
                if reaction.trigger.type_ != scene_graph::types::PrototypeTriggerType::AfterTimeout
                {
                    continue;
                }
                let Some(action) = reaction.actions.first().cloned() else {
                    continue;
                };
                timeouts.push(PlayTimeout {
                    source_id: node_id(node),
                    variant_id: variant_id.clone(),
                    reaction_id: reaction.id.clone(),
                    action,
                    delay_ms: reaction.trigger.delay * 1000.0,
                });
            }
        }
        fn visit(
            graph: &Graph,
            resolver: &mut ComponentLayerResolver,
            id: &JsString,
            timeouts: &mut Vec<PlayTimeout>,
        ) {
            for child_id in graph.get_children(id) {
                let Some(child) = graph.node(&child_id).cloned() else {
                    continue;
                };
                if crate::play::kind(&child) == "INSTANCE" {
                    if let Some(main_id) = graph.instance_main_component(&child_id)
                        && let Some(main) = graph.node(&main_id)
                    {
                        let inherited = main
                            .prototype_reactions
                            .value()
                            .cloned()
                            .unwrap_or_default();
                        collect_timeouts(&child, main_id, &inherited, timeouts);
                    }
                } else if let Some(source) = resolver.resolve(graph, &child)
                    && node_id(&source) != node_id(&child)
                {
                    let inherited = source
                        .prototype_reactions
                        .value()
                        .cloned()
                        .unwrap_or_default();
                    collect_timeouts(&child, node_id(&source), &inherited, timeouts);
                }
                visit(graph, resolver, &child_id, timeouts);
            }
        }
        visit(graph, &mut resolver, root_id, &mut timeouts);
        Ok(timeouts)
    }

    /// Drops the copies of frames that hold any of these document layers, after an edit to them.
    pub fn forget(&mut self, node_ids: &[JsString]) {
        let mut drop_ids: Vec<JsString> = Vec::new();
        for (root_id, scene) in &self.scenes {
            for id in node_ids {
                let held = match scene.graph.node(id) {
                    Some(copied) => {
                        crate::play::kind(copied) != "CANVAS" && *id != *scene.graph.root_id()
                    }
                    None => false,
                };
                if self.document.is_descendant(id, root_id) || held {
                    drop_ids.push(root_id.clone());
                    break;
                }
            }
        }
        for id in drop_ids {
            self.scenes.shift_remove(&id);
        }
    }

    /// Forgets every changed frame, scroll offset and variable value.
    pub fn clear(&mut self) {
        self.scenes.clear();
        self.scroll.clear();
        self.values.clear();
        self.modes.clear();
    }

    fn scroll_into_view_in(
        &mut self,
        root_id: &JsString,
        target: &JsString,
    ) -> R<(Vec<ScrollChange>, Option<Vector>)> {
        if self.values.is_empty() && self.modes.is_empty() {
            if let Some(scene) = self.scenes.get(root_id) {
                return Ok(scroll_into_view(
                    &scene.graph,
                    &mut self.scroll,
                    root_id,
                    target,
                ));
            }
            return Ok(scroll_into_view(
                self.document,
                &mut self.scroll,
                root_id,
                target,
            ));
        }
        self.scene_for(root_id)?;
        let Some(scene) = self.scenes.get(root_id) else {
            return Ok((Vec::new(), None));
        };
        Ok(scroll_into_view(
            &scene.graph,
            &mut self.scroll,
            root_id,
            target,
        ))
    }

    /// Sets one frame's offset, as an animated Scroll to steps it toward where it ends.
    pub fn set_scroll(&mut self, id: JsString, offset: Vector) {
        self.scroll.insert(id, offset);
    }

    /// Scrolls the frames along `path`, a pointer's path in `root_id`, innermost first.
    pub fn scroll_by(
        &mut self,
        root_id: &JsString,
        path: &[JsString],
        dx: f64,
        dy: f64,
    ) -> R<Vector> {
        if self.values.is_empty() && self.modes.is_empty() {
            if let Some(scene) = self.scenes.get(root_id) {
                return Ok(scroll_along(&scene.graph, &mut self.scroll, path, dx, dy));
            }
            return Ok(scroll_along(self.document, &mut self.scroll, path, dx, dy));
        }
        self.scene_for(root_id)?;
        let Some(scene) = self.scenes.get(root_id) else {
            return Ok(Vector { x: dx, y: dy });
        };
        Ok(scroll_along(&scene.graph, &mut self.scroll, path, dx, dy))
    }
}

/// `revertFor(before, done, click, shown)` (`pointer.ts:141`): how to undo what a While hovering or
/// While pressing reaction did; `None` when it changed nothing. `shown` is the graph play shows the
/// frame from after it ran.
pub fn revert_for(
    before: &PlaySession,
    done: &PlayStep,
    click: &PlayClick,
    shown: &Graph,
) -> Option<PlayRevert> {
    use scene_graph::types::PrototypeNavigationType;
    if let Some(changed) = &done.changed {
        // A layer inside the instance went with the switch; leaving the instance undoes it then.
        let watch_id = if shown.node(&click.source_id).is_some() {
            click.source_id.clone()
        } else {
            changed.instance_id.clone()
        };
        return Some(PlayRevert::Change {
            watch_id,
            root_id: changed.root_id.clone(),
            instance_id: changed.instance_id.clone(),
            from: changed.from.clone(),
            to: changed.to.clone(),
            transition: click.transition.clone(),
        });
    }
    let PrototypeAction::PrototypeNodeAction(action) = &click.action else {
        return None;
    };
    let frame_id = action.node_id.clone().filter(|id| !id.0.is_empty())?;
    let after = &done.session;
    let watch_id = click.source_id.clone();
    match action.navigation {
        PrototypeNavigationType::Overlay if after.overlays.len() > before.overlays.len() => {
            Some(PlayRevert::Overlay { watch_id, frame_id })
        }
        PrototypeNavigationType::Navigate if after.frame_id != before.frame_id => {
            Some(PlayRevert::Back { watch_id, frame_id })
        }
        _ => None,
    }
}

impl PlayStep {
    fn with_session(mut self, session: PlaySession) -> Self {
        self.session = session;
        self
    }
}
