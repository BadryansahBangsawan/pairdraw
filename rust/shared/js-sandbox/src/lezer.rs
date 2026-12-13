//! The pinned `@lezer/javascript` JSX parser of `parseJSXAttributes`, run inside the sandbox.
//!
//! ADR-019 sanctions third-party parser bundles here: `attributes.ts` reads a Lezer tree and its
//! error recovery is the behaviour callers see, so the sandbox runs the real, pinned package
//! (`@lezer/javascript` 1.5.4, `@lezer/lr` 1.4.10, `@lezer/common` 1.5.2), vendored by
//! `design-jsx/refresh-lezer.sh`. The wrapper is `attributes.ts`'s own loop.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use crate::{Limits, Sandbox};

/// The pinned bundle, configured for the JSX dialect and `SingleExpression` top node.
const LEZER_BUNDLE: &str = include_str!("../vendor/lezer/lezer-jsx.js.txt");

const WRAPPER: &str = r#"
globalThis.__host_entry = function (source) {
  try {
    const element = '<Frame ' + source + ' />'
    const tree = globalThis.__lezer_jsx.parse(element)
    const attributes = []
    const invalid = () => new SyntaxError('Invalid JSX attributes: ' + source)
    tree.iterate({
      enter(node) {
        if (node.type.isError || node.name === 'JSXSpreadAttribute') throw invalid()
        if (node.name !== 'JSXAttribute') return undefined
        const key = node.node.firstChild
        if (key === null || key.name !== 'JSXIdentifier') throw invalid()
        attributes.push({ name: element.slice(key.from, key.to), source: element.slice(node.from, node.to) })
        return false
      }
    })
    return JSON.stringify({ ok: attributes })
  } catch (error) {
    const message = error && error.message !== undefined ? String(error.message) : String(error)
    return JSON.stringify({ error: message })
  }
}
"#;

const TIMEOUT: Duration = Duration::from_secs(60);

thread_local! {
    static SANDBOX: RefCell<Option<Sandbox>> = const { RefCell::new(None) };
    static ENTRY: String = format!("{LEZER_BUNDLE}\n{WRAPPER}");
    static LOADED: Cell<bool> = const { Cell::new(false) };
}

fn with_sandbox<T>(run: impl FnOnce(&Sandbox) -> Result<T, String>) -> Result<T, String> {
    SANDBOX.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(Sandbox::new(Limits::default()).map_err(|error| error.to_string())?);
        }
        let sandbox = slot.as_ref().ok_or_else(|| "no sandbox".to_owned())?;
        run(sandbox)
    })
}

/// One JSX attribute: its name and full span.
pub struct LezerAttribute {
    pub name: String,
    pub source: String,
}

/// `parseJSXAttributes(source)`: the attributes of `<Frame ${source} />`, or the thrown message.
pub fn parse_jsx_attributes(source: &str) -> Result<Vec<LezerAttribute>, String> {
    let reply = with_sandbox(|sandbox| {
        let first = !LOADED.with(Cell::get);
        let entry = if first {
            ENTRY.with(|entry| entry.clone())
        } else {
            String::new()
        };
        let reply = sandbox
            .run_host_entry(
                &entry,
                source,
                Box::new(|_, _| Err("no host".to_owned())),
                Some(TIMEOUT),
            )
            .map_err(|error| error.to_string())?;
        if first {
            LOADED.with(|loaded| loaded.set(true));
        }
        Ok(reply)
    })?;
    let parsed: serde_json::Value =
        serde_json::from_str(&reply).map_err(|_| "invalid engine reply".to_owned())?;
    if let Some(message) = parsed.get("error").and_then(serde_json::Value::as_str) {
        return Err(message.to_owned());
    }
    let Some(attributes) = parsed.get("ok").and_then(serde_json::Value::as_array) else {
        return Err("invalid engine reply".to_owned());
    };
    Ok(attributes
        .iter()
        .map(|attribute| LezerAttribute {
            name: attribute
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            source: attribute
                .get("source")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        })
        .collect())
}
