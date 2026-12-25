//! The website's file viewer. The page hands it a file's bytes in a worker and gets layers,
//! pictures and errors back as text; it asks the network for nothing.

pub mod document;
#[cfg(target_arch = "wasm32")]
mod ffi;
mod fig;
mod inspect;
mod letters;
mod outline;
mod setting;
mod shapes;

use document::Document;
use serde_json::{Value, json};

/// Answers one question about the open document, as the worker asks it.
pub fn answer(
    open: &mut Option<Document>,
    question: &str,
    argument: &str,
    bytes: &[u8],
) -> Result<Value, String> {
    if question == "open" {
        *open = None;
        let doc = open.insert(Document::open(argument, bytes)?);
        let pages: Vec<Value> = doc
            .pages()
            .into_iter()
            .map(|(id, name)| json!({ "id": id, "name": name }))
            .collect();
        return Ok(json!({ "pages": pages }));
    }
    let doc = open.as_mut().ok_or("no file is open")?;
    match question {
        "page" => doc.page(argument),
        "picture" => Ok(doc.picture(argument)?.map_or(
            Value::Null,
            |(x, y, svg)| json!({ "x": x, "y": y, "svg": svg }),
        )),
        "inspect" => doc.inspect(argument),
        _ => Err(format!("unknown question {question}")),
    }
}
