//! The Rust port of `token-stylesheet.ts`: the S1 interpreter of `rust/shared/sg-script` with the
//! S3 variable operations (`rust/shared/sg-variable-ops`) and the `tokens` operation, a call into
//! `rust/shared/core-token-stylesheet`. The TS awaits the command; here it runs synchronously.

#![forbid(unsafe_code)]

use scene_graph::scene::Graph;
use sg_script::read::optional_text;
use sg_script::read::{field, invalid, text as op_text};
use sg_script::{Op, Script};

/// `Boolean(value)`.
fn truthy(value: &js_json::Json) -> bool {
    match value {
        js_json::Json::Null => false,
        js_json::Json::Bool(flag) => *flag,
        js_json::Json::Num(number) => *number != 0.0 && !number.is_nan(),
        js_json::Json::Str(text) => !text.is_empty(),
        js_json::Json::Arr(items) => !items.is_empty(),
        js_json::Json::Obj(entries) => !entries.is_empty(),
    }
}

fn text(op: Op<'_>, key: &str) -> Result<Option<String>, String> {
    Ok(optional_text(op, key)?.map(|t| String::from_utf16_lossy(&t.0)))
}

fn ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    if name == "validatorDeclaration" {
        return Some((|| {
            let name = op_text(op, "name")?;
            let value = op_text(op, "value")?;
            Ok(core_token_stylesheet::validator_declaration(
                &String::from_utf16_lossy(&name.0),
                &String::from_utf16_lossy(&value.0),
            )
            .to_string())
        })());
    }
    if name == "validatorCondition" {
        return Some((|| {
            let condition = op_text(op, "condition")?;
            Ok(
                core_token_stylesheet::validator_condition(&String::from_utf16_lossy(&condition.0))
                    .to_string(),
            )
        })());
    }
    if name == "cssExpressionProblem" {
        return Some((|| {
            let css = op_text(op, "css")?;
            let unit = op_text(op, "unit")?;
            let mut tokens = Vec::new();
            match field(op, "tokens") {
                Some(js_json::Json::Arr(items)) => {
                    for item in items {
                        let js_json::Json::Str(text) = item else {
                            return Err(invalid("\"tokens\" must hold strings"));
                        };
                        tokens.push(String::from_utf16_lossy(text));
                    }
                }
                Some(_) => return Err(invalid("\"tokens\" must be a list")),
                None => {}
            }
            let supported = field(op, "support").map(truthy);
            let problem = dom_css_tokens::expression::css_expression_problem(
                &String::from_utf16_lossy(&css.0),
                &String::from_utf16_lossy(&unit.0),
                &tokens,
                supported,
            );
            Ok(match problem {
                None => "{\"$undefined\":true}".to_owned(),
                Some(problem) => {
                    let mut entries = vec![(
                        "kind".encode_utf16().collect::<Vec<_>>(),
                        js_json::Json::Str(problem.kind().encode_utf16().collect()),
                    )];
                    if let Some(detail) = problem.detail() {
                        let key = if problem.kind() == "unknown-token" {
                            "name"
                        } else {
                            "property"
                        };
                        entries.push((
                            key.encode_utf16().collect(),
                            js_json::Json::Str(detail.encode_utf16().collect()),
                        ));
                    } else if problem.kind() == "invalid" {
                        entries.push((
                            "property".encode_utf16().collect(),
                            js_json::Json::Obj(vec![(
                                "$undefined".encode_utf16().collect(),
                                js_json::Json::Bool(true),
                            )]),
                        ));
                    }
                    String::from_utf16_lossy(&js_json::stringify(&js_json::Json::Obj(entries)))
                }
            })
        })());
    }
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
