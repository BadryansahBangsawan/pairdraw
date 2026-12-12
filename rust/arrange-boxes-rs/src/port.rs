//! The shared crate owns the port: `core-arrange` runs `arrange.ts`'s data-only `arrangeBoxes`
//! through `js-sandbox`, and this module re-exports it for the napi driver.
pub use core_arrange::run_arrange_boxes_script;

#[cfg(test)]
mod tests {
    use futures::executor::block_on;

    use super::run_arrange_boxes_script;

    #[test]
    fn refuses_an_unreadable_script() {
        let out = block_on(run_arrange_boxes_script("not json".to_owned())).expect("ran");
        assert_eq!(out, "{\"error\":\"invalid script\"}");
    }

    #[test]
    fn arranges_two_boxes_apart() {
        let script = concat!(
            r#"{"input":{"layout":"spread","boxes":[{"id":"a","width":10,"height":10},"#,
            r#"{"id":"b","width":10,"height":10}],"groups":[],"edges":[]}}"#
        )
        .to_owned();
        let out = block_on(run_arrange_boxes_script(script)).expect("ran");
        assert!(out.starts_with("{\"ok\":{\"boxes\""));
        assert!(out.contains("[\"a\",{"));
        assert!(out.contains("[\"b\",{"));
        assert!(out.contains("\"width\":10"));
        assert!(out.ends_with("}}"));
    }
}
