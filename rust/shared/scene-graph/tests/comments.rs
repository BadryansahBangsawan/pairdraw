//! Taking back one edit of the comments while everything written since stays.

use js_value::JsValue;
use scene_graph::scene::comments::{comment_threads_schema, put_back_comments};

fn read(threads: &[String]) -> Vec<JsValue> {
    let threads = format!("[{}]", threads.join(","));
    let threads = js_value::from_marker_json(&threads).expect("json");
    match comment_threads_schema(&threads) {
        Some(JsValue::Array(threads)) => threads,
        other => panic!("{other:?}"),
    }
}

/// A thread with replies, by their ids; `done` is when it was resolved.
fn thread(id: &str, replies: &[&str], done: Option<&str>, updated: &str) -> String {
    let replies: Vec<String> = replies
        .iter()
        .map(|id| format!(r#"{{"id":"{id}","text":"{id}","createdAt":"1"}}"#))
        .collect();
    let resolved = done.is_some();
    let resolved_at = done.map_or("null".to_owned(), |at| format!("\"{at}\""));
    format!(
        r#"{{"id":"{id}","pageId":"0:1","createdAt":"1","updatedAt":"{updated}","resolved":{resolved},"resolvedAt":{resolved_at},"replies":[{}]}}"#,
        replies.join(",")
    )
}

#[test]
fn an_edit_goes_and_comes_back_whole() {
    let before = read(&[thread("a", &["r1"], None, "1")]);
    let after = read(&[thread("a", &["r1", "r2"], Some("5"), "5")]);
    assert_eq!(put_back_comments(&after, &after, &before), before);
    assert_eq!(put_back_comments(&before, &before, &after), after);
}

#[test]
fn what_others_wrote_since_stays() {
    let before = read(&[thread("a", &[], None, "1"), thread("b", &[], None, "1")]);
    let after = read(&[
        thread("a", &["agent"], Some("5"), "5"),
        thread("b", &[], None, "1"),
    ]);
    // The person answered, which opened it again, wrote in another and left a new one.
    let now = read(&[
        thread("a", &["agent", "person"], None, "7"),
        thread("b", &["other"], None, "8"),
        thread("c", &[], None, "9"),
    ]);
    let goal = read(&[
        thread("a", &["person"], None, "7"),
        thread("b", &["other"], None, "8"),
        thread("c", &[], None, "9"),
    ]);
    assert_eq!(put_back_comments(&now, &after, &before), goal);
}
