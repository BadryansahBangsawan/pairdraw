//! `parseJSXAttributes` from `packages/design-jsx/src/attributes.ts`: each attribute of
//! `<Frame ${source} />` as written, or the `SyntaxError` message the TS function throws.
//!
//! The TS function reads a Lezer tree, and Lezer's error recovery is the behaviour callers see:
//! the diff tools refuse an input whose tree has an error node or a spread, and the recorded
//! recovery spans differ from what a hand scanner produces. So the parse runs on the real
//! `@lezer/javascript` package, pinned and vendored by `refresh-lezer.sh`, inside the shared
//! QuickJS sandbox — the same treatment `transform.ts` gives sucrase/acorn. The wrapper string is
//! `attributes.ts`'s own loop, verbatim.
//!
//! One wire limit: the sandbox input is a `str`, so a lone surrogate in `source` (which JSON can
//! carry) becomes U+FFFD. Nothing in the document pipeline produces one; the differential fuzz
//! skips them.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use js_sandbox::{Limits, Sandbox};

/// The pinned `@lezer/javascript` 1.5.4 bundle, configured for the JSX dialect and
/// `SingleExpression` top node exactly as `attributes.ts` configures it.
const LEZER_BUNDLE: &str = include_str!("../vendor/lezer/lezer-jsx.js.txt");

/// `attributes.ts`'s body over `globalThis.__lezer_jsx`.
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
    /// The bundle and wrapper, joined once; the first call evaluates it into the sandbox's context
    /// and later calls reuse `__host_entry`, so the 200 KB parse is paid once per thread.
    static ENTRY: String = format!("{LEZER_BUNDLE}\n{WRAPPER}");
    static LOADED: Cell<bool> = const { Cell::new(false) };
}

/// One attribute as written: the name identifier and the full span, both UTF-16 code units.
pub struct AttributeSource {
    pub name: Vec<u16>,
    pub source: Vec<u16>,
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

/// `parseJSXAttributes(source)`: each attribute as written, or the thrown message.
pub fn parse_jsx_attributes(source: &[u16]) -> Result<Vec<AttributeSource>, String> {
    let text = String::from_utf16_lossy(source);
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
                &text,
                Box::new(|_, _| Err("no host".to_owned())),
                Some(TIMEOUT),
            )
            .map_err(|error| error.to_string())?;
        if first {
            LOADED.with(|loaded| loaded.set(true));
        }
        Ok(reply)
    })?;
    let parsed: js_json::Json = js_json::parse(&reply.encode_utf16().collect::<Vec<_>>())
        .ok_or_else(|| "invalid engine reply".to_owned())?;
    if let Some(js_json::Json::Str(units)) = parsed.get("error") {
        return Err(String::from_utf16_lossy(units));
    }
    let Some(js_json::Json::Arr(attributes)) = parsed.get("ok") else {
        return Err("invalid engine reply".to_owned());
    };
    Ok(attributes
        .iter()
        .map(|attribute| AttributeSource {
            name: string_units(attribute.get("name")),
            source: string_units(attribute.get("source")),
        })
        .collect())
}

fn string_units(value: Option<&js_json::Json>) -> Vec<u16> {
    match value {
        Some(js_json::Json::Str(units)) => units.clone(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn reads_names_and_values() {
        let attributes = parse_jsx_attributes(&units("w={200} bg=\"#fff\"")).expect("attributes");
        let spelled: Vec<(String, String)> = attributes
            .into_iter()
            .map(|attribute| {
                (
                    String::from_utf16_lossy(&attribute.name),
                    String::from_utf16_lossy(&attribute.source),
                )
            })
            .collect();
        assert_eq!(
            spelled,
            vec![
                ("w".to_owned(), "w={200}".to_owned()),
                ("bg".to_owned(), "bg=\"#fff\"".to_owned()),
            ]
        );
    }

    #[test]
    fn refuses_spreads() {
        assert!(
            matches!(
                parse_jsx_attributes(&units("{...s}")),
                Err(message) if message == "Invalid JSX attributes: {...s}"
            ),
            "a spread must be refused"
        );
    }

    #[test]
    fn recovers_like_lezer() {
        // A bare member name is read as two attributes, split at the dot, as the recorded TS
        // cases show (`{"source":"Switch.Root"}` gives `Switch`/`Switch.` and `Root`/`Root`).
        let attributes = parse_jsx_attributes(&units("Switch.Root")).expect("attributes");
        let spelled: Vec<(String, String)> = attributes
            .into_iter()
            .map(|attribute| {
                (
                    String::from_utf16_lossy(&attribute.name),
                    String::from_utf16_lossy(&attribute.source),
                )
            })
            .collect();
        assert_eq!(
            spelled,
            vec![
                ("Switch".to_owned(), "Switch.".to_owned()),
                ("Root".to_owned(), "Root".to_owned()),
            ]
        );
        // The same member name with a value is an error node, which the TS function throws on.
        assert!(parse_jsx_attributes(&units("Switch.Root={1}")).is_err());
    }
}
