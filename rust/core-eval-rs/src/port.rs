//! The Rust port of `packages/core/src/tools/analyze/eval/`.
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_ast::ast::Statement;
use oxc_parser::{ParseOptions, Parser};
use oxc_semantic::SemanticBuilder;
use oxc_span::{GetSpan, SourceType, Span};

/// `s.trim()` with JavaScript's whitespace set (`String.prototype.trim`).
fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| {
        matches!(
            c,
            '\u{9}'..='\u{d}'
                | ' '
                | '\u{a0}'
                | '\u{1680}'
                | '\u{2000}'..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
        )
    })
}

/// The top-level statements acorn would list in `Program.body`, directives included, in source
/// order, as `(span, is an expression statement)`; `None` when acorn would reject the code.
fn top_level_statements(code: &str) -> Option<Vec<(Span, bool)>> {
    let allocator = Allocator::default();
    let options = ParseOptions {
        allow_return_outside_function: true,
        parse_regular_expression: true,
        ..ParseOptions::default()
    };
    let parsed = Parser::new(&allocator, code, SourceType::mjs())
        .with_options(options)
        .parse();
    if parsed.fatal_error || parsed.diagnostics.has_errors() {
        return None;
    }
    let program = parsed.program;
    let semantic = SemanticBuilder::new()
        .with_check_syntax_error(true)
        .with_build_nodes(true)
        .build(&program);
    if semantic.diagnostics.has_errors() {
        return None;
    }
    // Source-phase and deferred imports are proposals acorn 8.18 does not parse.
    let phased = semantic
        .semantic
        .nodes()
        .iter()
        .any(|node| match node.kind() {
            AstKind::ImportExpression(e) => e.phase.is_some(),
            AstKind::ImportDeclaration(d) => d.phase.is_some(),
            _ => false,
        });
    if phased {
        return None;
    }
    let mut statements: Vec<(Span, bool)> = program
        .directives
        .iter()
        .map(|d| (d.span, true))
        .chain(
            program
                .body
                .iter()
                .map(|s| (s.span(), matches!(s, Statement::ExpressionStatement(_)))),
        )
        .collect();
    statements.sort_by_key(|(span, _)| span.start);
    Some(statements)
}

/// Port of `wrapEvalCode` (`packages/core/src/tools/analyze/eval/wrap.ts:14`).
pub fn wrap_eval_code(code: String) -> Result<String, String> {
    let trimmed = js_trim(&code);
    if trimmed.starts_with("return") {
        return Ok(trimmed.to_string());
    }
    let iife = || format!("return (async () => {{ {trimmed} }})()");
    let Some(body) = top_level_statements(trimmed) else {
        return Ok(iife());
    };
    let Some((span, is_expression)) = body.last() else {
        return Ok(trimmed.to_string());
    };
    if !is_expression {
        return Ok(iife());
    }
    let before = &trimmed[..span.start as usize];
    let expr = &trimmed[span.start as usize..span.end as usize];
    let expr = expr.strip_suffix(';').unwrap_or(expr);
    Ok(format!("{before}return ({expr})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_the_last_expression() {
        assert_eq!(wrap_eval_code("42;".into()), Ok("return (42)".into()));
        assert_eq!(
            wrap_eval_code("const x = 10\nx * 2".into()),
            Ok("const x = 10\nreturn (x * 2)".into())
        );
        assert_eq!(wrap_eval_code(" return 1 ".into()), Ok("return 1".into()));
        assert_eq!(
            wrap_eval_code("{".into()),
            Ok("return (async () => { { })()".into())
        );
        assert_eq!(wrap_eval_code("".into()), Ok("".into()));
    }
}
