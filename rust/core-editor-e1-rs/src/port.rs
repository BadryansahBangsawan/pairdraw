//! The Rust port of `editor.ts` (slice E1a of the Core engine): the E1 parity driver of
//! `rust/shared/core-editor` (`driver.rs`), the editor operations chained before the S4/S6 and S3
//! operations on the shared S1 interpreter of `rust/shared/sg-script`.

#![forbid(unsafe_code)]

/// Port of `runEditorScript` (`editor.ts:10`).
pub fn run_editor_script(script: String) -> Result<String, String> {
    core_editor::driver::run_editor_script(&script)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_and_undoes() {
        let script = r#"[{"op":"editorCreate"},{"op":"createNode","type":"RECTANGLE","parent":"0:2","fields":{"x":10,"y":10,"width":20,"height":20}},{"op":"select","ids":["0:3"]},{"op":"groupSelected"},{"op":"undoAction"},{"op":"editorState"}]"#;
        let out = run_editor_script(script.into()).unwrap_or_default();
        assert!(
            out.starts_with(r#"{"results":[{"ok":{"$undefined":true}},{"ok":"0:3"},{"ok":{"$undefined":true}},{"ok":"0:4"},{"ok":{"$undefined":true}},{"ok":{"canRedo":true,"canUndo":false,"currentPageId":"0:2","enteredContainerId":null,"historyChanges":2,"redoLabel":"Create group","selectedIds":["0:3"],"undoLabel":null}}]"#),
            "{out}"
        );
    }
}
