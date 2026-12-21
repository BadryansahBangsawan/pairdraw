//! `scene.ts`: the private copy of a top-level frame that play changes, and the Change to that
//! switches an instance on it (`createPlayScene`, `changeTarget`).

use std::cell::RefCell;
use std::rc::Rc;

use core_editor::e4::play::reflow;
use core_editor::layout::{State as LayoutState, compute_all_layouts, compute_layout};
use indexmap::IndexSet;
use scene_graph::scene::Graph;
use scene_graph::scene::node_events::{
    CreatedHandler, DeletedHandler, NodeEventHandlers, UpdatedHandler,
};
use scene_graph::types::{
    Field, JsString, LayoutMode, NodeField, NodePatch, PrototypeReaction, Slot,
};

use crate::play::{kind, node_id, parent_node_id, without_inherited_copies};
use crate::subgraph::{ExtractOptions, extract_page_context, find_page_id};

/// What play changed on a frame: the copy, a count growing with every change and the layers the
/// changes touched, whose cached drawings are stale (`PlaySceneView`).
pub struct PlayScene {
    /// The private copy of the root frame.
    pub graph: Graph,
    /// The layers the changes touched, in the order they were touched.
    pub touched: IndexSet<JsString>,
    /// Counts every change to the copy.
    pub revision: u64,
    /// The top-level frame the copy stands for.
    pub root_id: JsString,
}

/// One Change to: the instance it switched, in the frame it sits in, and the two variants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayChange {
    pub root_id: JsString,
    pub instance_id: JsString,
    pub from: JsString,
    pub to: JsString,
}

/// The instance a Change to from `source_id` to `variant_id` switches inside `root_id`, if any.
pub fn change_target(
    graph: &Graph,
    root_id: &JsString,
    source_id: &JsString,
    variant_id: &JsString,
) -> Option<JsString> {
    let variant = graph.node(variant_id)?;
    let set_id = parent_node_id(variant)?;
    if kind(variant) != "COMPONENT" {
        return None;
    }
    let instance = graph.variant_instance_for(source_id, &set_id)?;
    if !graph.is_descendant(&instance, root_id) {
        return None;
    }
    if graph.instance_main_component(&instance).as_ref() == Some(variant_id) {
        None
    } else {
        Some(instance)
    }
}

/// `layOutAround(graph, instanceId, rootId)`: lays out the switched instance, then each auto
/// layout around it up to the frame.
fn lay_out_around(
    graph: &mut Graph,
    instance_id: &JsString,
    root_id: &JsString,
) -> Result<(), String> {
    reflow(graph, instance_id)?;
    let mut state = LayoutState::default();
    compute_all_layouts(&mut state, graph, Some(instance_id))?;
    let mut current = graph.node(instance_id).cloned();
    while let Some(node) = current {
        if node_id(&node) == *root_id {
            break;
        }
        let Some(parent) = parent_node_id(&node) else {
            break;
        };
        current = graph.node(&parent).cloned();
        if let Some(parent_node) = &current
            && !matches!(parent_node.layout_mode, Field::Value(LayoutMode::None))
        {
            compute_layout(&mut state, graph, &node_id(parent_node))?;
        }
    }
    Ok(())
}

/// `createPlayScene(design, rootId)`: a private copy of the top-level frame with every variant
/// its instances can switch to, which the document, undo, autosave and collaborators never see.
pub fn create_play_scene(design: &Graph, root_id: &JsString) -> Result<PlayScene, String> {
    let page_id = find_page_id(design, root_id).unwrap_or_else(|| design.root_id().clone());
    let graph = extract_page_context(
        design,
        std::slice::from_ref(&page_id),
        std::slice::from_ref(root_id),
        ExtractOptions {
            component_sets: true,
            share_tables: true,
        },
    )?;
    Ok(PlayScene {
        graph,
        touched: IndexSet::new(),
        revision: 0,
        root_id: root_id.clone(),
    })
}

impl PlayScene {
    /// Shows `variant_id` on the instance a Change to from `source_id` switches: the source or
    /// its nearest instance ancestor that shows a variant of that set. `None` when there is none
    /// or it already shows the variant.
    pub fn change_to(
        &mut self,
        source_id: &JsString,
        variant_id: &JsString,
    ) -> Result<Option<PlayChange>, String> {
        let Some(instance_id) = change_target(&self.graph, &self.root_id, source_id, variant_id)
        else {
            return Ok(None);
        };
        let Some(instance) = self.graph.node(&instance_id).cloned() else {
            return Ok(None);
        };
        let instance_id = node_id(&instance);
        let Some(previous_id) = self.graph.instance_main_component(&instance_id) else {
            return Ok(None);
        };
        let previous_id_of = previous_id.clone();
        let previous = self.graph.node(&previous_id_of).cloned();
        let Some(previous) = previous else {
            return Ok(None);
        };
        let touched = Rc::new(RefCell::new(std::mem::take(&mut self.touched)));
        let created_seen = Rc::clone(&touched);
        let updated_seen = Rc::clone(&touched);
        let deleted_seen = Rc::clone(&touched);
        let created: CreatedHandler = Box::new(move |node| {
            if let Some(id) = node.id.value() {
                created_seen.borrow_mut().insert(id.clone());
            }
        });
        let updated: UpdatedHandler = Box::new(move |id, _| {
            updated_seen.borrow_mut().insert(id.clone());
        });
        let deleted: DeletedHandler = Box::new(move |id, _| {
            deleted_seen.borrow_mut().insert(id.clone());
        });
        let stop = self.graph.on_node_events(NodeEventHandlers {
            created: Some(created),
            updated: Some(updated),
            deleted: Some(deleted),
            ..NodeEventHandlers::default()
        });
        let result = (|| -> Result<(), String> {
            self.graph
                .swap_instance_component(&instance_id, variant_id, true, true)?;
            let own = instance
                .prototype_reactions
                .value()
                .cloned()
                .unwrap_or_default();
            let reactions: Vec<PrototypeReaction> = without_inherited_copies(&own, Some(&previous));
            self.graph.update_node(
                &instance_id,
                NodePatch(vec![NodeField::Prototypereactions(Slot::Value(reactions))]),
            )?;
            lay_out_around(&mut self.graph, &instance_id, &self.root_id)
        })();
        stop.unsubscribe();
        self.touched = Rc::try_unwrap(touched)
            .map(|cell| cell.into_inner())
            .unwrap_or_default();
        result?;
        let root_id = self.root_id.clone();
        let _ = self.graph.closest(&instance_id, &mut |_graph, node| {
            if let Some(id) = node.id.value() {
                self.touched.insert(id.clone());
            }
            Ok(node_id(node) == root_id)
        });
        self.revision += 1;
        Ok(Some(PlayChange {
            root_id: self.root_id.clone(),
            instance_id,
            from: previous.id.value().cloned().unwrap_or_default(),
            to: variant_id.clone(),
        }))
    }
}
