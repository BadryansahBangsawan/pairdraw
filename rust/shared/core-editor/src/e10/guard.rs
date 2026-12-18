//! The document's design memory around a tool call (`design-memory/guard.ts`): an agent's call
//! that uses values the memory does not allow is put back and answers with the refusal; a
//! person's call (the CLI's `warn`) carries what the memory warns about instead.

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::fields::{PatchExt, assign};
use scene_graph::types::{JsString, SceneNode};
use sg_script::Script;

use super::host::Host;
use super::table::Tool;
use crate::e7::{
    Findings, GuardEdit, GuardOptions, check_design_edit, refusal_message, warnings_message,
};
use crate::e8::value::{V, obj, s};
use crate::{R, e4, e7};

/// How a call answers to the memory: an agent's is refused, a person's only warned about.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Refuse,
    Warn,
}

/// The layers a copying call names: its `id`, `ids` or `component_id`.
fn copied_sources(args: &JsValue) -> Vec<JsString> {
    let JsValue::Object(object) = args else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    for key in ["id", "component_id"] {
        if let Some(JsValue::String(text)) = object.get(key) {
            ids.push(JsString(text.clone()));
        }
    }
    if let Some(JsValue::Array(items)) = object.get("ids") {
        for item in items {
            if let JsValue::String(text) = item {
                ids.push(JsString(text.clone()));
            }
        }
    }
    ids
}

/// The variables an edit created or changed: new ids, and those whose fields differ.
fn edited_variables(before: &scene_graph::scene::variables::Tables, g: &Graph) -> Vec<JsString> {
    let mut ids = Vec::new();
    for (id, variable) in g.vars().variables() {
        match before.variables().get(id) {
            None => ids.push(id.clone()),
            Some(previous) if previous != variable => ids.push(id.clone()),
            Some(_) => {}
        }
    }
    ids
}

/// Judges one change's layers and variables; `None` when the document has no rules to judge by.
fn judge_change(
    g: &Graph,
    change: &e4::Change,
    tables: &scene_graph::scene::variables::Tables,
    rules: &e7::Rules,
    options: &GuardOptions,
) -> R<Option<Findings>> {
    let created: Vec<&SceneNode> = change.created().iter().collect();
    let deleted: Vec<&SceneNode> = change.deleted().iter().collect();
    // Each updated layer with the fields it held before, read as they were where the edit
    // changed them.
    let mut before_nodes: Vec<SceneNode> = Vec::new();
    let mut updated_nodes: Vec<&SceneNode> = Vec::new();
    let mut changed_fields: Vec<Vec<String>> = Vec::new();
    for update in change.updated() {
        let Some(node) = g.node(update.id()) else {
            continue;
        };
        let mut before = node.clone();
        assign(&mut before, update.before());
        let mut changed: Vec<String> = update
            .after()
            .keys()
            .iter()
            .map(|key| (*key).to_owned())
            .collect();
        for absent in update.absent_after() {
            if !changed.contains(absent) {
                changed.push(absent.clone());
            }
        }
        before_nodes.push(before);
        updated_nodes.push(node);
        changed_fields.push(changed);
    }
    let updated: Vec<e7::EditEntry<'_>> = updated_nodes
        .iter()
        .zip(before_nodes.iter())
        .zip(changed_fields.iter())
        .map(|((node, before), changed)| e7::EditEntry {
            node,
            before: Some(before),
            changed: changed.clone(),
        })
        .collect();
    let variables = edited_variables(tables, g);
    let variable_refs: Vec<&JsString> = variables.iter().collect();
    let edit = GuardEdit {
        created,
        updated,
        deleted,
        variables: variable_refs,
    };
    check_design_edit(g, &edit, rules, options)
}

/// `DESIGN_MEMORY_GROUPS`: the groups a memory's rules hold.
const MEMORY_GROUPS: [&str; 5] = ["colors", "fonts", "fontSizes", "spacing", "radius"];

/// `permittedMemoryChange`: an agent may append decisions of its own; what the memory allows,
/// how it is enforced and the person's decisions stay as they were (`guard.ts`).
fn permitted_memory_change(before: Option<&JsValue>, after: Option<&JsValue>) -> bool {
    match (before, after) {
        (None, None) => true,
        (Some(before), Some(after)) => {
            if before == after {
                return true;
            }
            let (JsValue::Object(before), JsValue::Object(after)) = (before, after) else {
                return false;
            };
            if !MEMORY_GROUPS
                .iter()
                .all(|group| before.get(*group) == after.get(*group))
            {
                return false;
            }
            fn decisions(object: &js_value::JsObject) -> Option<&Vec<JsValue>> {
                match object.get("decisions") {
                    Some(JsValue::Array(items)) => Some(items),
                    _ => None,
                }
            }
            match (decisions(before), decisions(after)) {
                (Some(before), Some(after)) if after.len() >= before.len() => {
                    let kept = before
                        .iter()
                        .zip(after.iter())
                        .all(|(previous, next)| previous == next);
                    let added = after[before.len()..].iter().all(|decision| {
                        matches!(
                            decision,
                            JsValue::Object(object)
                                if object.get("author") == Some(&JsValue::String(js_value::units("agent")))
                        )
                    });
                    kept && added
                }
                _ => false,
            }
        }
        _ => false,
    }
}

/// An agent's change to the memory itself, put back: the refusal text `MEMORY_CHANGE_REFUSED`.
fn memory_refusal() -> V {
    let design = obj(vec![("refused", V::Arr(Vec::new()))]);
    obj(vec![
        ("error", s(e7::MEMORY_CHANGE_REFUSED)),
        ("design_memory", design),
    ])
}

/// A violations list as the tool result carries it.
fn violations_value(js: &JsValue) -> V {
    match js_json::parse(&js_value::units(&js_value::to_marker_json(js))) {
        Some(json) => crate::e8::value::decode(&json, true),
        None => V::Arr(Vec::new()),
    }
}

fn refusal_result(findings: &Findings, rules: &e7::Rules) -> V {
    let message = refusal_message(&findings.refused, rules);
    let design = obj(vec![("refused", violations_value(&findings.refused_js()))]);
    obj(vec![("error", s(&message)), ("design_memory", design)])
}

/// What a call that went through carries when the memory warned about it.
fn annotate(result: V, findings: &Findings, rules: &e7::Rules) -> V {
    if findings.warnings.is_empty() {
        return result;
    }
    let message = warnings_message(&findings.warnings, rules);
    let design = obj(vec![
        ("warnings", s(&message)),
        ("violations", violations_value(&findings.warnings_js())),
    ]);
    match result {
        V::Obj(mut fields) => {
            fields.push((js_value::units("design_memory"), design));
            V::Obj(fields)
        }
        other => obj(vec![("result", other), ("design_memory", design)]),
    }
}

/// Runs a tool with the document's design memory enforced around it: its edit is judged as it
/// was recorded, a refusal puts the layers and variables back, and what warned carries in the
/// result. A tool that fails is put back too, as one call is one undo step.
pub fn run(script: &mut Script, g: &mut Graph, tool: &Tool, parsed: &JsValue, mode: Mode) -> R<V> {
    // Without a memory nothing is judged; a call that creates one is still refused, as the
    // person's memory is not an agent's to write (`guard.ts` checks `permittedMemoryChange`
    // before it returns for a missing memory).
    let memory_before = g.read_design_memory();
    let rules = match &memory_before {
        Some(memory) => Some(e7::design_rules(g, memory)?),
        None => None,
    };
    let tables = g.vars().clone();
    let recording = e4::Recording::start(g);
    let outcome = (tool.run)(&mut Host { script, g }, parsed);
    let change = recording.finish(g);
    let rollback = |script: &mut Script, g: &mut Graph| -> R<()> {
        crate::driver::with_editor(script, |editor| editor.revert_document_change(g, &change))?;
        g.restore_variables(tables.clone());
        // A rolled-back call leaves nothing pending, sized or synced for the next call.
        crate::edit_scope::after_rollback(g);
        Ok(())
    };
    match outcome {
        Err(error) => {
            rollback(script, g)?;
            Err(error)
        }
        Ok(result) => {
            let person = mode == Mode::Warn;
            if !person
                && !permitted_memory_change(memory_before.as_ref(), g.read_design_memory().as_ref())
            {
                rollback(script, g)?;
                return Ok(memory_refusal());
            }
            let Some(rules) = rules.as_ref() else {
                return Ok(result);
            };
            let options = GuardOptions {
                warn_only: person || tool.content == Some("imported"),
                // Only a copying call vouches for its sources' values, as `guard.ts` does.
                copied_from: if matches!(tool.content, Some("copied") | Some("merged")) {
                    copied_sources(parsed)
                } else {
                    Vec::new()
                },
                merged: tool.content == Some("merged"),
            };
            let findings = judge_change(g, &change, &tables, rules, &options)?.unwrap_or_default();
            if !findings.refused.is_empty() {
                rollback(script, g)?;
                return Ok(refusal_result(&findings, rules));
            }
            Ok(annotate(result, &findings, rules))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chained(
        script: &mut Script,
        g: &mut Graph,
        name: &str,
        op: sg_script::Op<'_>,
    ) -> Option<R<String>> {
        crate::driver::editor_ops(script, g, name, op, Some(crate::e10::ops))
    }

    const MEMORY: &str = r#"{"version":1,"colors":{"fromSystem":false,"values":[],"enforce":"refuse"},"fonts":{"fromSystem":false,"values":[],"enforce":"refuse"},"fontSizes":{"fromSystem":false,"values":[12],"enforce":"refuse"},"spacing":{"fromSystem":false,"values":[],"enforce":"refuse"},"radius":{"fromSystem":false,"values":[4],"enforce":"refuse"},"decisions":[],"examples":[]}"#;

    fn script(design_memory: &str) -> String {
        format!(
            r#"[{{"op":"editorCreate"}},{{"op":"toolsCreate"}},{{"op":"createNode","type":"TEXT","parent":"0:2","overrides":{{"text":"Hi","fontFamily":"Inter","fontSize":12,"width":100,"height":20}}}},{{"op":"designMemorySet","memory":{MEMORY}}},{{"op":"toolRun","name":"update_node","args":{{"id":"0:3","font_size":13}},"designMemory":"{design_memory}"}},{{"op":"editorGetNode","id":"0:3"}}]"#
        )
    }

    #[test]
    fn refuses_an_off_system_edit_and_puts_it_back() {
        let out = sg_script::run_graph_script_with(&script("refuse"), chained).unwrap_or_default();
        assert!(
            out.contains("Refused by the document's design memory; nothing was changed."),
            "{out}"
        );
        assert!(out.contains("nearest allowed: 12"), "{out}");
        assert!(out.contains(r#""fontSize":12"#), "{out}");
    }

    fn parse_memory(text: &str) -> JsValue {
        let json = js_json::parse(&js_value::units(text)).expect("memory json");
        js_value::from_json(&json).expect("memory value")
    }

    /// No ported tool writes the memory, so `permittedMemoryChange` is tested on its own: an
    /// agent's appended decisions pass, and everything else it could touch is refused.
    #[test]
    fn permits_appended_agent_decisions_but_no_other_memory_change() {
        let base = parse_memory(MEMORY);
        assert!(permitted_memory_change(Some(&base), Some(&base)));
        assert!(permitted_memory_change(None, None));
        assert!(!permitted_memory_change(None, Some(&base)));
        assert!(!permitted_memory_change(Some(&base), None));
        let appended = parse_memory(&MEMORY.replace(
            "\"decisions\":[]",
            "\"decisions\":[{\"id\":\"d1\",\"author\":\"agent\",\"text\":\"Use 12\"}]",
        ));
        assert!(permitted_memory_change(Some(&base), Some(&appended)));
        let by_person = parse_memory(&MEMORY.replace(
            "\"decisions\":[]",
            "\"decisions\":[{\"id\":\"d1\",\"author\":\"person\",\"text\":\"Use 12\"}]",
        ));
        assert!(!permitted_memory_change(Some(&base), Some(&by_person)));
        let widened = parse_memory(&MEMORY.replace(
            "\"fontSizes\":{\"fromSystem\":false,\"values\":[12],\"enforce\":\"refuse\"}",
            "\"fontSizes\":{\"fromSystem\":false,\"values\":[12,13],\"enforce\":\"refuse\"}",
        ));
        assert!(!permitted_memory_change(Some(&base), Some(&widened)));
        let loosened = parse_memory(&MEMORY.replace(
            "\"radius\":{\"fromSystem\":false,\"values\":[4],\"enforce\":\"refuse\"}",
            "\"radius\":{\"fromSystem\":false,\"values\":[4],\"enforce\":\"off\"}",
        ));
        assert!(!permitted_memory_change(Some(&base), Some(&loosened)));
    }

    #[test]
    fn warns_about_an_off_system_edit_a_person_made() {
        let out = sg_script::run_graph_script_with(&script("warn"), chained).unwrap_or_default();
        assert!(
            out.contains("The edit used values the document's design memory warns about"),
            "{out}"
        );
        assert!(!out.contains("nothing was changed"), "{out}");
        assert!(out.contains(r#""fontSize":13"#), "{out}");
    }
}
