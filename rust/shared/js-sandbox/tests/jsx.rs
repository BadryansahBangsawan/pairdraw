//! The Design JSX entry points on the vendored modules, checked once here; the case-by-case proof
//! is the `design-jsx-transform-rs` and `design-jsx-render-rs` drivers.

use std::time::Duration;

use js_sandbox::{Limits, Sandbox};

fn sandbox() -> Sandbox {
    Sandbox::new(Limits::default()).expect("sandbox starts")
}

#[test]
fn transforms_one_jsx_expression() {
    let sandbox = sandbox();
    let out = sandbox
        .transform_design_jsx_expression("<Frame w={12} />", Some(Duration::from_secs(20)))
        .expect("call runs");
    assert_eq!(out, r#"{"ok":"return (__h(Frame, { w: 12,} ))"}"#);
}

#[test]
fn reports_a_transform_error() {
    let sandbox = sandbox();
    let out = sandbox
        .transform_design_jsx_expression("const a = 1", Some(Duration::from_secs(20)))
        .expect("call runs");
    assert_eq!(
        out,
        r#"{"error":"Design JSX is one JSX expression, or statements that end with `return` and the JSX; these statements return nothing."}"#
    );
}

#[test]
fn renders_a_tree_and_reports_helper_warnings() {
    let sandbox = sandbox();
    let out = sandbox
        .render_design_jsx(
            "<Frame w={12}><Text color={solid('#ff0000', { bogus: 1 })}>hi</Text></Frame>",
            Some(7.0),
            Some(Duration::from_secs(20)),
        )
        .expect("call runs");
    assert_eq!(
        out,
        concat!(
            r#"{"ok":{"tree":{"type":"frame","props":{"w":12},"children":[{"type":"text","#,
            r#""props":{"color":{"type":"SOLID","color":{"r":1,"g":0,"b":0,"a":1},"opacity":1,"#,
            r#""visible":true}},"children":["hi"]}]},"#,
            r#""warnings":["Unsupported option \"bogus\" in solid() is ignored. Supported options: opacity, visible, blendMode."]}}"#
        )
    );
}

#[test]
fn reports_a_render_error() {
    let sandbox = sandbox();
    let out = sandbox
        .render_design_jsx("return null", Some(7.0), Some(Duration::from_secs(20)))
        .expect("call runs");
    assert_eq!(
        out,
        r#"{"error":"JSX must return a Figma element (Frame, Text, etc)"}"#
    );
}
