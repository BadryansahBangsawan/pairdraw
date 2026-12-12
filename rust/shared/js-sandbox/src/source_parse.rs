//! The acorn 8.18.0 + sucrase 3.35.1 bundle the static JSX/TSX reader needs: sucrase turns
//! TypeScript and JSX into JavaScript, acorn parses it, and the reader traversal is Rust in
//! `rust/shared/dom-css-jsx-source`. No Pairdraw module is part of the bundle (ADR-019 is for
//! third-party tools). Rebuilt by `refresh-source-parse.sh`.

pub const BUNDLE: &str = include_str!("../vendor/jsx/acorn-sucrase.js.txt");

/// `parseSource`'s JS half: sucrase's TS/JSX transform, then acorn's ESTree program.
pub const PARSE: &str = r#"(() => {
  const code = __sucrase.transform(__jsx_source_input, {
    transforms: ['typescript', 'jsx'],
    jsxPragma: '__h',
    jsxFragmentPragma: '__fragment',
    production: true
  }).code
  return JSON.stringify(__sucrase.parse(code, {
    ecmaVersion: 'latest',
    sourceType: 'module',
    allowReturnOutsideFunction: true
  }))
})()"#;
