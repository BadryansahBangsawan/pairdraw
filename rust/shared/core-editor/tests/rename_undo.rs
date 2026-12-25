//! Undoing "Rename selection" (`editor/structure.ts:203`) puts back the name and whether the text
//! names the layer. Expected values come from the TS editor (`rust/parity/core-engine/e11.ts`).

fn auto_rename(steps: &str) -> Option<bool> {
    let script = format!(
        r#"[{{"op":"editorCreate"}},{{"op":"createNode","type":"TEXT","parent":"0:2","overrides":{{"name":"Hello","text":"Hello","autoRename":true,"width":80,"height":20}}}},{{"op":"select","ids":["0:3"]}},{{"op":"renameSelected","match":"","replacement":"Item","startNumber":1}}{steps}]"#
    );
    let out = core_editor::driver::run_editor_script(&script).unwrap_or_else(|e| panic!("{e}"));
    let out: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}"));
    let nodes = out["nodes"].as_array()?;
    nodes.iter().find(|n| n["id"] == "0:3")?["autoRename"].as_bool()
}

#[test]
fn undoing_a_rename_of_the_selection_keeps_the_text_naming_its_layer() {
    const UNDO: &str = r#",{"op":"undoAction"}"#;
    const REDO: &str = r#",{"op":"redoAction"}"#;
    assert_eq!(auto_rename(""), Some(false));
    assert_eq!(auto_rename(UNDO), Some(true));
    assert_eq!(auto_rename(&format!("{UNDO}{REDO}")), Some(false));
}
