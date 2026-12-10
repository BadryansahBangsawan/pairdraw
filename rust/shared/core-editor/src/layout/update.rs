//! The editor's `updateNode(id, changes)` (`editor/nodes.ts:86`) as the layout operations call
//! it: the layer takes the fields, the groups around it fit when it shows or hides, and its auto
//! layout and the auto layout frames above it lay out again (`runChangedLayout`). The rewrites
//! before the write (stroke lines, text auto-resize, path text, shared styles), the instance
//! override record and the layer modes are slice E6's `Editor::update_node`.

use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodePatch};

use crate::{Editor, R};

impl Editor {
    /// `updateNode(id, changes)`.
    pub fn update_node_with_layout(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        changes: NodePatch,
    ) -> R<()> {
        self.update_node(g, id, &changes)
    }
}
