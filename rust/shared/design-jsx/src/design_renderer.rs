//! `packages/design-jsx/src/render.ts`: a renderer bound to an engine's services. The TS factory
//! closes over `services` for icons, inline SVG and layout; the Rust half is the tree render bound
//! to the host that provides them. `renderJSX` takes a JSX string and needs the sandbox transform
//! (`transform.ts`), so that entry stays with the sandbox's render path; everything after the
//! tree exists renders through this struct.

#![forbid(unsafe_code)]

use scene_graph::scene::Graph;

use crate::renderer::{
    RenderHost, RenderOptions, RenderResult, TreeNode, render_roots, render_tree,
};

/// `createDesignJSXRenderer(services)`: the three renders, bound to one host.
pub struct DesignJSXRenderer<'a> {
    host: &'a dyn RenderHost,
}

impl<'a> DesignJSXRenderer<'a> {
    /// The services a render needs, as `createDesignJSXRenderer` takes them.
    #[must_use]
    pub fn new(host: &'a dyn RenderHost) -> Self {
        Self { host }
    }

    /// `renderTree(graph, tree, options)`: render a tree built with the element functions.
    ///
    /// # Errors
    /// The renderer's message, such as a tree that is not an element.
    pub fn render_tree(
        &self,
        graph: &mut Graph,
        tree: &TreeNode,
        options: &RenderOptions,
    ) -> Result<RenderResult, String> {
        render_tree(self.host, graph, tree, options)
    }

    /// `renderRoots(graph, tree, options)`: render every top-level element, one result per root.
    ///
    /// # Errors
    /// The renderer's message.
    pub fn render_roots(
        &self,
        graph: &mut Graph,
        tree: &TreeNode,
        options: &RenderOptions,
    ) -> Result<Vec<RenderResult>, String> {
        render_roots(self.host, graph, tree, options)
    }
}
