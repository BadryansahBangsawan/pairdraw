//! The Rust port of `token-stylesheet.ts`: the S1 interpreter of `rust/shared/sg-script` with the
//! S3 variable operations (`rust/shared/sg-variable-ops`) and the `tokens` operation, a call into
//! `rust/shared/core-token-stylesheet`. The TS awaits the command; here it runs synchronously.

#![forbid(unsafe_code)]

use scene_graph::scene::Graph;
use sg_script::read::optional_text;
use sg_script::{Op, Script};

fn text(op: Op<'_>, key: &str) -> Result<Option<String>, String> {
    Ok(optional_text(op, key)?.map(|t| String::from_utf16_lossy(&t.0)))
}

fn ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    if name != "tokens" {
        return sg_variable_ops::variable_ops(script, g, name, op);
    }
    Some((|| {
        let format = text(op, "format")?;
        let collection = text(op, "collection")?;
        let type_ = text(op, "type")?;
        let result = core_token_stylesheet::tokens_command(
            g,
            format.as_deref(),
            collection.as_deref(),
            type_.as_deref(),
        )?;
        Ok(result.codec())
    })())
}

/// Port of `runTokenStylesheetScript` (`token-stylesheet.ts:37`).
pub async fn run_token_stylesheet_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, ops)
}
