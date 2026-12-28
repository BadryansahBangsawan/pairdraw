//! A document that stays open across tool calls (`packages/cli/src/session/open.ts`): a file, or
//! the document the running app has open.

use std::path::Path;

use base64::Engine as _;
use scene_graph::scene::Graph;
use serde_json::{Map, Value, json};

use crate::citty::{Ctx, Error};
use crate::cmds::{self, plain};
use crate::doc::Doc;
use crate::{Out, app, rpc};

pub enum Session {
    File(Box<Doc>),
    /// The document and page every call names.
    App(Map<String, Value>),
}

fn page_load(error: String) -> Error {
    Error::Decline(format!("page load: {error}"))
}

/// `toolErrorMessage`: what a tool that answers with an error says.
pub fn tool_error(result: &Value) -> Option<&str> {
    result["error"].as_str()
}

impl Session {
    /// `openToolSession`: with every page of the file loaded and its text measured, or only the
    /// page `--page` or `--page-id` names, which then is the current page.
    pub fn open(ctx: &Ctx) -> Result<Self, Error> {
        let Some(file) = cmds::file_arg(ctx) else {
            return Ok(Self::App(app::page_target(ctx)?));
        };
        let page = cmds::requested_page(ctx)?;
        let mut doc = cmds::open_document(&file)?;
        if page.is_some() {
            if let Some(id) = cmds::require_page(&doc, &page)? {
                doc.load_page(&id).map_err(page_load)?;
                doc.current_page = Some(id);
            }
        } else {
            doc.load_all().map_err(page_load)?;
        }
        Self::of_file(doc)
    }

    /// A session on a file already read, with the pages its tools need.
    pub fn of_file(doc: Doc) -> Result<Self, Error> {
        // Text is measured before a tool runs, so an edit lays out against the faces it asks for
        // rather than the estimate.
        cmds::prepare_tool_session(doc.graph())?;
        if let Some(gap) = &doc.layout_gap {
            return Err(Error::Decline(gap.clone()));
        }
        Ok(Self::File(Box::new(doc)))
    }

    /// `session.call(tool, args)`; `refuse` undoes an edit the design memory does not allow
    /// instead of warning about it.
    pub fn call(
        &mut self,
        name: &str,
        args: Map<String, Value>,
        refuse: bool,
    ) -> Result<Value, Error> {
        let design_memory = if refuse { "refuse" } else { "warn" };
        let doc = match self {
            Self::App(target) => {
                let mut call = target.clone();
                call.insert("name".to_owned(), Value::from(name));
                call.insert("args".to_owned(), Value::Object(args));
                call.insert("designMemory".to_owned(), Value::from(design_memory));
                return app::rpc("tool", call);
            }
            Self::File(doc) => doc,
        };
        if name == "render" {
            // The headless render tool, whose web fonts resolve before layout.
            return cmds::run_render_tool(doc, &args);
        }
        let call = json!({
            "op": "toolRun",
            "name": name,
            "args": args,
            "designMemory": design_memory,
        });
        let mut results = rpc::run_tool_ops(doc, &[call]).map_err(Error::Decline)?;
        let result = results.get_mut(3).map(Value::take).unwrap_or_default();
        match result["error"].as_str() {
            Some(error) => Err(plain(error)),
            None => Ok(result.get("ok").cloned().unwrap_or(Value::Null)),
        }
    }

    /// A PNG of the current page as it is now.
    pub fn preview(&mut self, scale: f64) -> Result<Vec<u8>, String> {
        let target = match self {
            Self::File(doc) => return cmds::preview_render(doc, scale),
            Self::App(target) => target,
        };
        let mut call = target.clone();
        call.insert("name".to_owned(), Value::from("export_image"));
        call.insert(
            "args".to_owned(),
            json!({ "format": "PNG", "scale": scale }),
        );
        let result = app::rpc("tool", call).map_err(|error| error.message().to_owned())?;
        if let Some(error) = tool_error(&result) {
            return Err(error.to_owned());
        }
        result["base64"]
            .as_str()
            .and_then(decode_base64)
            .ok_or_else(|| "export_image returned no preview image".to_owned())
    }

    /// Saves the document at `path`; the app saves to the document's own file without one.
    pub fn save(&mut self, path: Option<&Path>, out: &mut Out) -> Result<(), Error> {
        match (self, path) {
            (Self::File(doc), Some(path)) => {
                rpc::flush_tool_pending_layout(doc);
                let format = cmds::named_format(path)?;
                cmds::write_document_file(doc, path, format, None, out)?;
            }
            (Self::File(_), None) => {
                return Err(plain("A headless document needs a path to save to"));
            }
            (Self::App(target), path) => {
                let mut args = target.clone();
                if let Some(path) = path {
                    // The app resolves paths against its own working directory.
                    let path = cmds::resolve_path(path).to_string_lossy().into_owned();
                    args.insert("path".to_owned(), Value::String(path));
                }
                app::rpc("save_file", args)?;
            }
        }
        Ok(())
    }

    /// The file's graph; the app keeps its own.
    pub fn graph(&self) -> Option<&Graph> {
        match self {
            Self::File(doc) => Some(doc.graph()),
            Self::App(_) => None,
        }
    }

    pub fn is_app(&self) -> bool {
        matches!(self, Self::App(_))
    }
}

/// The bytes of a tool's `base64`.
pub fn decode_base64(text: &str) -> Option<Vec<u8>> {
    base64::engine::general_purpose::STANDARD.decode(text).ok()
}
