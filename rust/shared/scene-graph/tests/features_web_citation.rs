//! A web citation reads as `webCitationSchema` does under Node 26 (expected values from Node).

use scene_graph::scene::plugin_data::{fields, schema};
use scene_graph::types::JsString;

fn cited(url: &str, read_at: &str) -> Option<String> {
    let mut stored = Vec::new();
    js_json::quote(&url.encode_utf16().collect::<Vec<_>>(), &mut stored);
    let text = format!(
        r#"{{"readAt":"{read_at}","quote":" q ","title":" T ","url":{}}}"#,
        String::from_utf16_lossy(&stored)
    );
    fields::WEB_CITATION
        .decode(Some(&JsString::from(text.as_str())))
        .map(|value| String::from_utf16_lossy(&schema::stringify(&value)))
}

#[test]
fn a_citation_keeps_schema_order_and_trims_its_text() {
    assert_eq!(
        cited(" https://example.com/a b ", "2026-12-10T08:00:00Z").as_deref(),
        Some(
            r#"{"url":"https://example.com/a b","title":"T","quote":"q","readAt":"2026-12-10T08:00:00Z"}"#
        )
    );
}

#[test]
fn a_citation_names_an_http_page_with_a_host() {
    let at = "2026-12-10T08:00:00Z";
    for url in [
        "https://bücher.example/",
        "http://example.com:8080/x",
        "https://[::1]:3000/",
        "https://xn--/",
        "https://XN--ZZ.EXAMPLE/",
        "https://xn--a%2e/",
    ] {
        assert!(cited(url, at).is_some(), "{url}");
    }
    for url in [
        "ftp://example.com/",
        "https:///",
        "https://example.com:99999/",
        "https://exa mple.com/",
        "https://%C3%A4.xn--/",
        "https://\u{ff58}n--a/",
        "https://xn--a.1/",
        "example.com",
    ] {
        assert!(cited(url, at).is_none(), "{url}");
    }
}

#[test]
fn a_citation_is_read_at_an_iso_timestamp() {
    let url = "https://example.com/";
    for at in [
        "2026-12-10 08:00:00+07:00",
        "2026-12-10T08:00:00.123456789-0530",
        "2026-02-31T08:00:00 +07",
    ] {
        assert!(cited(url, at).is_some(), "{at}");
    }
    for at in [
        "2026-12-10",
        "2026-12-10T24:00:00Z",
        "2026-12-10T08:00:00.1234567890Z",
        "2026-12-10T08:00:00",
        "2026-12-10T08:00:00+7:00",
    ] {
        assert!(cited(url, at).is_none(), "{at}");
    }
}
