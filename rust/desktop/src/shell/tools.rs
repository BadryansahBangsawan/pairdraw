//! Runs one of the engine's document tools (`packages/core/src/tools`) on the open document, for
//! the panels whose edit is that tool.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use core_editor::Editor;
use core_editor::driver::{swap_editor, with_editor};
use core_editor::e4::{Change, Recording};
pub(super) use core_editor::e8::value::V as Value;
use js_value::JsValue;
use scene_graph::scene::Graph;
use sg_script::{Op, Script};

use crate::App;

const OP: &str = "desktopTool";

struct Call {
    editor: Option<Editor>,
    graph: Option<Graph>,
    name: &'static str,
    args: JsValue,
    answer: Option<Result<(Value, Change), String>>,
}

thread_local! {
    /// The document goes through here: the script's operations are plain functions.
    static CALL: RefCell<Option<Call>> = const { RefCell::new(None) };
}

fn operation(
    script: &mut Script,
    _: &mut Graph,
    name: &str,
    _: Op<'_>,
) -> Option<Result<String, String>> {
    if name != OP {
        return None;
    }
    let mut call = CALL.with(|cell| cell.borrow_mut().take())?;
    if let Some(mut graph) = call.graph.take() {
        swap_editor(script, &mut call.editor);
        call.answer = Some(execute(script, &mut graph, call.name, &call.args));
        swap_editor(script, &mut call.editor);
        call.graph = Some(graph);
    }
    CALL.with(|cell| *cell.borrow_mut() = Some(call));
    Some(Ok("null".to_owned()))
}

fn execute(
    script: &mut Script,
    graph: &mut Graph,
    name: &str,
    args: &JsValue,
) -> Result<(Value, Change), String> {
    if with_editor(script, |editor| Ok(editor.e8.api.is_none()))? {
        core_editor::e11::run_op(script, graph, "toolsCreate", &[])
            .ok_or_else(|| "toolsCreate is not an operation".to_owned())??;
    }
    let recording = Recording::start(graph);
    let value = core_editor::e10::execute_tool_raw(script, graph, name, args);
    let change = recording.finish(graph);
    Ok((value?, change))
}

/// The tool's answer and what it changed. The change is made and not recorded: the caller puts it
/// in the undo history.
pub(super) fn run_tool(
    app: &mut App,
    name: &'static str,
    args: JsValue,
) -> Result<(Value, Change), String> {
    let next = Cell::new(0_u32);
    let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        next.set(next.get() + 1);
        format!("placeholder:{}", next.get())
    }));
    let graph = Graph::new(ids)?;
    let editor = Editor::new(&graph)?;
    let call = Call {
        graph: Some(app.document.swap_graph(graph)),
        editor: Some(std::mem::replace(&mut app.editor, editor)),
        name,
        args,
        answer: None,
    };
    CALL.with(|cell| *cell.borrow_mut() = Some(call));
    let ran = sg_script::run_graph_script_with(&format!(r#"[{{"op":"{OP}"}}]"#), operation);
    let Some(call) = CALL.with(|cell| cell.borrow_mut().take()) else {
        return Err("the tool lost the document".to_owned());
    };
    if let Some(graph) = call.graph {
        app.document.swap_graph(graph);
    }
    if let Some(editor) = call.editor {
        app.editor = editor;
    }
    ran?;
    call.answer
        .unwrap_or_else(|| Err("the tool did not run".to_owned()))
}
