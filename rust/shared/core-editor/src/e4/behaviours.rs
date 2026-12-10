//! `components/behaviours/index.ts`: the behaviour a component or set keeps in its plugin data.

use std::rc::Rc;

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::behaviours::{read_behaviour, with_behaviour};
use scene_graph::scene::undo::Program;
use scene_graph::types::{JsString, NodeField, PluginDataEntry, Slot};

use super::Act;
use crate::{Act as RootAct, Editor, R, kind, patch};

fn run(act: Act) -> Program<RootAct> {
    Program::Run(RootAct::E4(act))
}

impl Editor {
    /// `apply(pluginData)` of `setBehaviour`.
    pub(super) fn write_plugin_data(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        entries: &[PluginDataEntry],
    ) -> R<()> {
        g.update_node(
            id,
            patch(vec![NodeField::Plugindata(Slot::Value(entries.to_vec()))]),
        )?;
        self.request_render();
        Ok(())
    }

    /// `setBehaviour(ownerId, behaviour)` (behaviours/index.ts:19): stores or, with `None`,
    /// removes the behaviour, as one undo step.
    pub fn set_behaviour(
        &mut self,
        g: &mut Graph,
        owner_id: &JsString,
        behaviour: Option<JsValue>,
    ) -> R<()> {
        let Some(owner) = g.node(owner_id).cloned() else {
            return Ok(());
        };
        if !matches!(kind(&owner), "COMPONENT" | "COMPONENT_SET") {
            return Ok(());
        }
        let before: Vec<PluginDataEntry> = owner.plugin_data.value().cloned().unwrap_or_default();
        let after = with_behaviour(&owner, behaviour.as_ref())?;
        let label = if behaviour.is_none() || matches!(behaviour, Some(JsValue::Null)) {
            "Remove behaviour"
        } else if read_behaviour(&owner).is_some() {
            "Edit behaviour"
        } else {
            "Add behaviour"
        };
        self.write_plugin_data(g, owner_id, &after)?;
        let step = |entries: Vec<PluginDataEntry>| {
            run(Act::PluginData(owner_id.clone(), Rc::new(entries)))
        };
        self.push(g, &JsString::from(label), step(after), step(before));
        Ok(())
    }
}
