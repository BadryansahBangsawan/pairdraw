//! `src/app/editor/tokens/dialog.ts`: the variables dialog state, as a plain state struct (the
//! Vue `shallowRef` and `WeakMap` are the UI store's fields).

/// `variablesOpen` and the token files the dialog has yet to read into an import.
#[derive(Clone, Debug, Default)]
pub struct VariablesDialogState {
    pub variables_open: bool,
    /// `pendingTokenImport(store)`: the file names or paths picked for import, `None` before any.
    pub pending_imports: Option<Vec<String>>,
}

/// `openVariablesDialog(store)`.
pub fn open_variables_dialog(state: &mut VariablesDialogState) {
    state.variables_open = true;
}

/// `pendingTokenImport(store)`: the files waiting for the dialog's import.
pub fn pending_token_import(state: &VariablesDialogState) -> Option<&Vec<String>> {
    state.pending_imports.as_ref()
}

/// `importTokenFiles(store, files)`: opens the dialog on an import of these token files.
pub fn import_token_files(state: &mut VariablesDialogState, files: Vec<String>) {
    state.pending_imports = Some(files);
    open_variables_dialog(state);
}
