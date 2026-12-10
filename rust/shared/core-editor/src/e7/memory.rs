//! `editor/design-memory.ts`: the document's design memory and the command that replaces it.

use std::rc::Rc;

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::plugin_data::{fields, read_plugin_data, with_plugin_data};
use scene_graph::scene::undo::Program;
use scene_graph::types::{JsString, NodeField, Slot};

use crate::{Editor, R, patch};

/// The undo steps' actions.
#[derive(Clone, Debug)]
pub enum Act {
    /// `write(value)` (design-memory.ts:21): `None` removes the memory.
    Write(Option<Rc<JsValue>>),
}

impl Editor {
    /// `write(value)`: the memory on the document node, then a render.
    fn write_design_memory(&mut self, g: &mut Graph, value: Option<&JsValue>) -> R<()> {
        let root = g.root_id().clone();
        let Some(node) = g.node(&root) else {
            return Ok(());
        };
        let entries = with_plugin_data(
            node.plugin_data.value().map(Vec::as_slice),
            &fields::DESIGN_MEMORY,
            value,
        )?;
        g.update_node(
            &root,
            patch(vec![NodeField::Plugindata(Slot::Value(entries))]),
        )?;
        self.request_render();
        Ok(())
    }

    pub(super) fn run_memory_act(&mut self, g: &mut Graph, act: &Act) -> R<()> {
        match act {
            Act::Write(value) => self.write_design_memory(g, value.as_deref()),
        }
    }

    /// `designMemory()`.
    pub fn design_memory(g: &Graph) -> Option<JsValue> {
        g.read_design_memory()
    }

    /// `setDesignMemory(next, label)` (design-memory.ts:17).
    pub fn set_design_memory(
        &mut self,
        g: &mut Graph,
        next: Option<JsValue>,
        label: Option<JsString>,
    ) -> R<()> {
        let root = g.root_id().clone();
        let previous = g.node(&root).and_then(|n| {
            read_plugin_data(
                n.plugin_data.value().map(Vec::as_slice),
                &fields::DESIGN_MEMORY,
            )
        });
        self.write_design_memory(g, next.as_ref())?;
        let label = label.unwrap_or_else(|| JsString::from("Edit design memory"));
        let entry = self.undo.entry(
            label,
            Program::Run(crate::Act::E7(super::Act::Memory(Act::Write(
                next.map(Rc::new),
            )))),
            Program::Run(crate::Act::E7(super::Act::Memory(Act::Write(
                previous.map(Rc::new),
            )))),
            None,
        );
        let marks = self.undo.uses_marks().then(|| g.take_source_marks());
        self.undo.record(entry, marks);
        Ok(())
    }
}
