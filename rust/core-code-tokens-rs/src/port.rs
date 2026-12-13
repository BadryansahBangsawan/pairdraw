//! The Rust port of `tokens.ts`: the S1 and S3 interpreters with the code paste's layer count,
//! layer list and token binding from `shared/dom-css-code-import`.

#![forbid(unsafe_code)]

use scene_graph::scene::Graph;
use scene_graph::types::{JsString, Record};
use sg_script::encode::{enc_num, enc_units};
use sg_script::read::{text, text_list};
use sg_script::{Op, Script};

type R<T> = Result<T, String>;

fn bound_json(bound: &Record<JsString>) -> String {
    let parts: Vec<String> = bound
        .0
        .iter()
        .map(|(key, value)| format!("{}:{}", enc_units(&key.0), enc_units(&value.0)))
        .collect();
    format!("{{{}}}", parts.join(","))
}

fn code_ops(_script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    match name {
        "codeLayerCount" => Some(Ok(enc_num(dom_css_code_import::tokens::code_layer_count(
            g,
        )))),
        "codeLayerNodes" => Some((|| {
            let ids: Vec<JsString> = text_list(op, "ids")?
                .iter()
                .map(|id| JsString::from(id.as_str()))
                .collect();
            let nodes = dom_css_code_import::tokens::code_layer_nodes(g, &ids);
            let parts: Vec<String> = nodes.iter().map(|id| enc_units(&id.0)).collect();
            Ok(format!("[{}]", parts.join(",")))
        })()),
        "bindCodeTokens" => Some((|| {
            let ids: Vec<JsString> = text_list(op, "ids")?
                .iter()
                .map(|id| JsString::from(id.as_str()))
                .collect();
            let nodes = dom_css_code_import::tokens::code_layer_nodes(g, &ids);
            let mut report = dom_css_code_import::tokens::TokenBindingReport::default();
            dom_css_code_import::tokens::bind_code_tokens(g, &nodes, &mut report);
            Ok(format!(
                "{{\"tokensBound\":{},\"tokensAmbiguous\":{}}}",
                report.tokens_bound, report.tokens_ambiguous
            ))
        })()),
        "getBoundVariables" => Some((|| {
            let id = text(op, "id")?;
            let bound = g
                .node(&id)
                .and_then(|node| node.bound_variables.value().cloned())
                .unwrap_or_default();
            Ok(bound_json(&bound))
        })()),
        _ => None,
    }
}

fn all_ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    sg_variable_ops::variable_ops(script, g, name, op).or_else(|| code_ops(script, g, name, op))
}

/// Port of `runCodeTokensScript` (`tokens.ts`).
pub fn run_code_tokens_script(script: String) -> R<String> {
    sg_script::run_graph_script_with(&script, all_ops)
}
