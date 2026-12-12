//! `editor/components/focus.ts`: selecting a component and centring it, and following an instance
//! to its main component. The caller's async `switchPage` is E3's `show_page`; the headless
//! viewport is the 800×600 canvas `getViewportSize` reports.

use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use crate::view::VIEWPORT;
use crate::{Editor, R, kind};

/// `focusComponent(componentId, switchPage)`: only a component or a component set, on its own page,
/// centred in the viewport at the current zoom.
pub fn focus_component(e: &mut Editor, g: &mut Graph, component_id: &JsString) -> R<bool> {
    let Some(component) = g.node(component_id) else {
        return Ok(false);
    };
    if !matches!(kind(component), "COMPONENT" | "COMPONENT_SET") {
        return Ok(false);
    }
    let mut current = Some(component_id.clone());
    let mut page = None;
    while let Some(id) = current {
        let Some(node) = g.node(&id) else { break };
        if kind(node) == "CANVAS" {
            page = Some(id);
            break;
        }
        current = node.parent_id.value().and_then(|parent| parent.clone());
    }
    if let Some(page) = page
        && page != e.state.current_page_id
    {
        e.show_page(g, &page)?;
    }
    e.set_selected_ids(vec![component_id.clone()]);
    let (width, height) = match g.node(component_id) {
        Some(component) => (
            component.width.value().copied().unwrap_or(0.0),
            component.height.value().copied().unwrap_or(0.0),
        ),
        None => return Ok(true),
    };
    let (x, y) = g.get_absolute_position(component_id);
    let zoom = e.view.place.zoom;
    e.view.place.pan_x = VIEWPORT.0 / 2.0 - (x + width / 2.0) * zoom;
    e.view.place.pan_y = VIEWPORT.1 / 2.0 - (y + height / 2.0) * zoom;
    e.request_render();
    Ok(true)
}

/// `goToMainComponent(selectedNode, switchPage)`: the selected instance's main component, focused.
pub fn go_to_main_component(e: &mut Editor, g: &mut Graph, selected: Option<&JsString>) -> R<bool> {
    let Some(selected) = selected else {
        return Ok(false);
    };
    let Some(main) = g.get_main_component(selected) else {
        return Ok(false);
    };
    focus_component(e, g, &main)
}
