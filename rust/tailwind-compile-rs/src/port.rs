//! The Rust port of `tailwind-compile.ts`: tailwindcss v4's `compile`, run in the QuickJS
//! sandbox with its stylesheets bundled as text (ADR-019).

#![forbid(unsafe_code)]

use std::time::Duration;

use js_sandbox::{Limits, Sandbox};
use serde_json::Value;

const DEFAULT_CSS: &str = "@import \"tailwindcss\";";

/// `tailwindCompilerCSS`: the document's CSS behind Tailwind's import unless it already has one.
fn tailwind_css(document_css: Option<&str>) -> String {
    let Some(document_css) = document_css else {
        return DEFAULT_CSS.to_owned();
    };
    let trimmed = document_css.trim();
    if trimmed.is_empty() {
        return DEFAULT_CSS.to_owned();
    }
    let without_comments = strip_css_comments(trimmed);
    let has_import = without_comments.lines().any(|line| {
        let line = line.trim_start();
        line.starts_with("@import \"tailwindcss") || line.starts_with("@import 'tailwindcss")
    });
    if has_import {
        trimmed.to_owned()
    } else {
        format!("{DEFAULT_CSS}\n{trimmed}")
    }
}

fn strip_css_comments(css: &str) -> String {
    let mut out = String::new();
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        if let Some(end) = rest[start + 2..].find("*/") {
            rest = &rest[start + 2 + end + 2..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

/// `compileTailwindCSS(classes, { css })`: the stylesheet text Tailwind builds.
pub fn run_tailwind_compile(script: String) -> Result<String, String> {
    const INVALID: &str = r#"{"error":"invalid script"}"#;
    let Ok(input) = serde_json::from_str::<Value>(&script) else {
        return Ok(INVALID.to_owned());
    };
    let Some(items) = input.get("classes").and_then(Value::as_array) else {
        return Ok(INVALID.to_owned());
    };
    let mut classes = Vec::new();
    let mut each = |item: &Value| {
        let Some(text) = item.as_str() else {
            return false;
        };
        classes.extend(text.split_whitespace().map(str::to_owned));
        true
    };
    if !items.iter().all(&mut each) {
        return Ok(INVALID.to_owned());
    }
    if let Some(css) = input.get("css")
        && !css.is_string()
    {
        return Ok(INVALID.to_owned());
    }
    let css = tailwind_css(input.get("css").and_then(Value::as_str));
    let classes = serde_json::to_string(&classes).map_err(|error| error.to_string())?;
    let Ok(sandbox) = Sandbox::new(Limits::default()) else {
        return Ok(INVALID.to_owned());
    };
    match sandbox.compile_tailwind(&css, &classes, Some(Duration::from_secs(20))) {
        Ok(css) => Ok(css),
        Err(js_sandbox::SandboxError::Timeout) => Err("tailwind compile timed out".to_owned()),
        // The original throws for a stylesheet Tailwind refuses; the driver reports that as a
        // value so the compare sees the same answer on both sides.
        Err(_) => Ok(INVALID.to_owned()),
    }
}
