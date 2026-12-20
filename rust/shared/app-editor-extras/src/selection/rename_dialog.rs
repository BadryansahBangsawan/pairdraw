//! `src/app/editor/selection/rename-dialog.ts`: the rename request of the selection, as panel
//! state a UI seam holds.

/// The editor state the rename request reads and writes (`selectedIds`, `renameNodeId`,
/// `renameSelectionOpen`).
pub trait RenameState {
    fn selected_ids(&self) -> Vec<String>;
    fn set_rename_node_id(&mut self, id: Option<String>);
    fn set_rename_selection_open(&mut self, open: bool);
}

/// The side panels the request shows the design panel in (`layersPanelOpen`, `leftPanelView`).
pub trait RenamePanels {
    fn layers_panel_open(&self) -> bool;
    fn left_panel_view(&self) -> &str;
    fn show_design_panel(&mut self);
}

/// `requestRenameSelection(store)`: renames one selected layer where the user can see it, or
/// opens the rename dialog for several.
pub fn request_rename_selection(state: &mut dyn RenameState, panels: &mut dyn RenamePanels) {
    let selected_ids = state.selected_ids();
    if selected_ids.is_empty() {
        return;
    }
    if selected_ids.len() == 1 {
        // ⌘R renames where the user can see it: the Layers view renames its row, any other
        // sidebar state shows the design panel, whose heading renames in place.
        if !panels.layers_panel_open() || panels.left_panel_view() != "file" {
            panels.show_design_panel();
        }
        state.set_rename_node_id(Some(selected_ids[0].clone()));
        return;
    }
    state.set_rename_selection_open(true);
}
