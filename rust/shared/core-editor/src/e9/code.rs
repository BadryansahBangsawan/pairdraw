//! `readCodeDocument` for the E9 driver (`../e9.ts` `codeRead`): the layers a pasted JSX/TSX or
//! HTML source draws, the report of what it could not keep, and how the source was read. The
//! reader is `dom-css-code-import`'s `read_code_document` (the JSX reader, the Tailwind compiler
//! in the sandbox, the headless CSS runtime and the graph builder); the driver's deferred op
//! answers the reader's errors as results, as `deferHtml` does in TS.

use std::cell::RefCell;
use std::rc::Rc;

use js_json::Json;
use js_value::JsValue;
use scene_graph::scene::{Graph, IdGen};
use sg_script::read::{field, invalid, optional_text, text};
use sg_script::{Op, Script};

use crate::R;

/// `String(error)` for the reader's errors: the class name the TS classes carry, then the message.
/// `read_code_document` keeps messages without a class, so the size refusals and the reader's own
/// errors are named here; everything else keeps the `Error` an ordinary throw gives.
fn error_text(message: &str) -> String {
    let (name, rest) = if let Some(rest) = message.strip_prefix("Error: ") {
        let too_large = message.starts_with("Error: The paste is longer")
            || message.starts_with("Error: The paste draws more than");
        (
            if too_large {
                "CodeTooLargeError"
            } else {
                "Error"
            },
            rest,
        )
    } else {
        ("CodeSourceError", message)
    };
    format!("{name}: {rest}")
}

/// `codeRead`: `readCodeDocument` on a new graph, then the graph, report and kind as data.
pub fn code_read(_script: &mut Script, op: Op<'_>) -> R<String> {
    // TS reads the arguments before `deferHtml`, so a wrong type is the op's own error.
    let _ = text(op, "code")?;
    for key in ["css", "tokensCSS", "pageName", "kind"] {
        let _ = optional_text(op, key)?;
    }
    if let Some(kind) = optional_text(op, "kind")? {
        let kind = kind.spelled();
        if kind != "jsx" && kind != "html" {
            return Err(invalid("\"kind\" must be \"jsx\" or \"html\""));
        }
    }
    match field(op, "tailwind") {
        None | Some(Json::Bool(_)) => {}
        Some(_) => return Err(invalid("\"tailwind\" must be a boolean")),
    }
    Ok(super::defer_read(op, code_read_now))
}

fn code_read_now(script: &mut Script, op: Op<'_>) -> R<String> {
    let code = String::from_utf16_lossy(&text(op, "code")?.0);
    let css = optional_text(op, "css")?.map(|value| value.spelled());
    let tokens_css = optional_text(op, "tokensCSS")?.map(|value| value.spelled());
    let page_name = optional_text(op, "pageName")?.map(|value| value.spelled());
    let kind = optional_text(op, "kind")?.map(|value| value.spelled());
    if let Some(kind) = &kind
        && kind != "jsx"
        && kind != "html"
    {
        return Err(invalid("\"kind\" must be \"jsx\" or \"html\""));
    }
    // `readCodeDocument` compiles Tailwind unless the caller says false.
    let tailwind = match field(op, "tailwind") {
        None => true,
        Some(Json::Bool(value)) => *value,
        Some(_) => return Err(invalid("\"tailwind\" must be a boolean")),
    };
    let ids: IdGen = Rc::new(RefCell::new(|_: &Graph| pen::read::ids::generate_id()));
    let read = match dom_css_code_import::read_code_document(
        &code,
        &dom_css_code_import::ReadCodeOptions {
            css: css.as_deref(),
            tokens_css: tokens_css.as_deref(),
            kind: kind.as_deref(),
            tailwind,
            page_name: page_name.as_deref(),
        },
        ids,
    ) {
        Ok(read) => read,
        Err(error) => {
            return Ok(format!(
                r#"{{"error":{}}}"#,
                pen::encode(&JsValue::string(&error_text(&error)))
            ));
        }
    };
    let mut graph = read.graph;
    let report =
        serde_json::to_string(&read.report.to_json()).map_err(|error| error.to_string())?;
    let dump = super::graph_dump(script, &mut graph)?;
    Ok(format!(
        r#"{{"graph":{dump},"report":{report},"kind":{}}}"#,
        pen::encode(&JsValue::string(&read.kind))
    ))
}
