//! Port of `listCommentThreads` (`packages/scene-graph/src/comments/list.ts:35`).

#![forbid(unsafe_code)]

use std::cmp::Ordering;

use serde_json::Value;

use crate::js;

type R<T> = Result<T, String>;

fn type_error(msg: &str) -> String {
    format!("TypeError: {msg}")
}

fn prop(obj: &Value, key: &str) -> R<Value> {
    match obj {
        Value::Null => Err(type_error(&format!(
            "Cannot read properties of null (reading '{key}')"
        ))),
        _ if js::is_undefined(obj) => Err(type_error(&format!(
            "Cannot read properties of undefined (reading '{key}')"
        ))),
        Value::Object(map) => Ok(map.get(key).cloned().unwrap_or_else(js::undefined)),
        _ => Ok(js::undefined()),
    }
}

fn prop_opt<'a>(obj: &'a Value, key: &str) -> R<Option<&'a Value>> {
    match obj {
        Value::Null => Err(type_error(&format!(
            "Cannot read properties of null (reading '{key}')"
        ))),
        _ if js::is_undefined(obj) => Err(type_error(&format!(
            "Cannot read properties of undefined (reading '{key}')"
        ))),
        Value::Object(map) => Ok(map.get(key).filter(|v| !js::is_undefined(v))),
        _ => Ok(None),
    }
}

fn is_truthy(v: &Value) -> bool {
    if js::is_undefined(v) {
        return false;
    }
    if let Some(n) = js::as_number(v) {
        return n != 0.0 && !n.is_nan();
    }
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Object(_) | Value::Array(_) => true,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
    }
}

fn strict_eq(a: &Value, b: &Value) -> bool {
    if js::is_undefined(a) && js::is_undefined(b) {
        return true;
    }
    if js::is_undefined(a) || js::is_undefined(b) {
        return false;
    }
    if let (Some(na), Some(nb)) = (js::as_number(a), js::as_number(b)) {
        return na == nb;
    }
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::String(x), Value::String(y)) => x == y,
        _ => false,
    }
}

fn require_str<'a>(v: &'a Value, method: &str, path: Option<&str>) -> R<&'a str> {
    if js::is_undefined(v) {
        return Err(type_error(&format!(
            "Cannot read properties of undefined (reading '{method}')"
        )));
    }
    if v.is_null() {
        return Err(type_error(&format!(
            "Cannot read properties of null (reading '{method}')"
        )));
    }
    match v {
        Value::String(s) => Ok(s.as_str()),
        _ => Err(type_error(&match path {
            Some(path) => format!("{path}.{method} is not a function"),
            None => format!("{method} is not a function"),
        })),
    }
}

fn is_js_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

fn to_js_string(v: &Value) -> String {
    if js::is_undefined(v) {
        return "undefined".to_owned();
    }
    if let Some(n) = js::as_number(v) {
        return js::number_to_string(n);
    }
    match v {
        Value::Null => "null".to_owned(),
        Value::Bool(b) => b.to_string(),
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| {
                if matches!(item, Value::Null) || js::is_undefined(item) {
                    String::new()
                } else {
                    to_js_string(item)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".to_owned(),
        Value::Number(n) => n.as_f64().map_or_else(String::new, js::number_to_string),
    }
}

fn locale_compare(a: &str, b: &str) -> f64 {
    let Ok(collator) = icu_collator::Collator::try_new(Default::default(), Default::default())
    else {
        return 0.0;
    };
    let a16: Vec<u16> = a.encode_utf16().collect();
    let b16: Vec<u16> = b.encode_utf16().collect();
    match collator.compare_utf16(&a16, &b16) {
        Ordering::Less => -1.0,
        Ordering::Equal => 0.0,
        Ordering::Greater => 1.0,
    }
}

fn live_replies(thread: &Value) -> R<Vec<Value>> {
    if thread.is_null() {
        return Err(type_error(
            "Cannot read properties of null (reading 'replies')",
        ));
    }
    if js::is_undefined(thread) {
        return Err(type_error(
            "Cannot read properties of undefined (reading 'replies')",
        ));
    }
    let replies = match thread {
        Value::Object(map) => map.get("replies").cloned().unwrap_or_else(js::undefined),
        _ => js::undefined(),
    };
    if replies.is_null() {
        return Err(type_error(
            "Cannot read properties of null (reading 'filter')",
        ));
    }
    if js::is_undefined(&replies) {
        return Err(type_error(
            "Cannot read properties of undefined (reading 'filter')",
        ));
    }
    let Value::Array(items) = replies else {
        return Err(type_error("thread.replies.filter is not a function"));
    };
    let mut out = Vec::with_capacity(items.len());
    for entry in items {
        let deleted = prop_opt(&entry, "deleted")?.is_some_and(is_truthy);
        if !deleted {
            out.push(entry);
        }
    }
    Ok(out)
}

fn takes_part_in_thread(thread: &Value, author: &str) -> R<bool> {
    let thread_author = prop_opt(thread, "author")?;
    if thread_author.is_some_and(|a| matches!(a, Value::String(s) if s == author)) {
        return Ok(true);
    }
    for entry in live_replies(thread)? {
        if prop_opt(&entry, "author")?.is_some_and(|a| matches!(a, Value::String(s) if s == author))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn matches_query(thread: &Value, query: &str) -> R<bool> {
    let text = prop_opt(thread, "text")?.unwrap_or(&Value::Null);
    let author = prop_opt(thread, "author")?.unwrap_or(&Value::Null);
    let node_name_opt = prop_opt(thread, "nodeName")?;
    let node_name = match node_name_opt {
        Some(Value::Null) | None => None,
        Some(v) => Some(v),
    };
    let page_name_opt = prop_opt(thread, "pageName")?;
    let page_name = match page_name_opt {
        Some(Value::Null) | None => None,
        Some(v) => Some(v),
    };

    let mut words: Vec<String> = vec![
        require_str(text, "toLocaleLowerCase", None)?.to_owned(),
        require_str(author, "toLocaleLowerCase", None)?.to_owned(),
        match node_name {
            Some(v) => require_str(v, "toLocaleLowerCase", None)?.to_owned(),
            None => String::new(),
        },
        match page_name {
            Some(v) => require_str(v, "toLocaleLowerCase", None)?.to_owned(),
            None => String::new(),
        },
    ];

    for entry in live_replies(thread)? {
        let e_text = prop_opt(&entry, "text")?.unwrap_or(&Value::Null);
        let e_author = prop_opt(&entry, "author")?.unwrap_or(&Value::Null);
        words.push(require_str(e_text, "toLocaleLowerCase", None)?.to_owned());
        words.push(require_str(e_author, "toLocaleLowerCase", None)?.to_owned());
    }

    Ok(words.into_iter().any(|w| w.to_lowercase().contains(query)))
}

/// Port of `listCommentThreadsDriver` (`comments-list.ts:10`).
pub fn list_comment_threads_driver(
    threads: Value,
    options: Value,
) -> Result<Vec<Value>, String> {
    let raw_query = prop(&options, "query")?;
    let query = js_trim(require_str(&raw_query, "trim", Some("options.query"))?).to_lowercase();
    let raw_author = prop(&options, "author")?;
    let author = js_trim(require_str(&raw_author, "trim", Some("options.author"))?);

    let show_resolved = prop_opt(&options, "showResolved")?.is_some_and(is_truthy);
    let only_page = prop_opt(&options, "onlyPage")?.is_some_and(is_truthy);
    let only_mine = prop_opt(&options, "onlyMine")?.is_some_and(is_truthy);

    if threads.is_null() {
        return Err(type_error(
            "Cannot read properties of null (reading 'filter')",
        ));
    }
    if js::is_undefined(&threads) {
        return Err(type_error(
            "Cannot read properties of undefined (reading 'filter')",
        ));
    }
    let Value::Array(threads) = threads else {
        return Err(type_error("threads.filter is not a function"));
    };
    let mut listed = Vec::new();
    for thread in &threads {
        if prop_opt(thread, "deleted")?.is_some_and(is_truthy) {
            continue;
        }
        if !show_resolved && prop_opt(thread, "resolved")?.is_some_and(is_truthy) {
            continue;
        }
        if only_page {
            let t_page = prop_opt(thread, "pageId")?;
            let o_page = prop_opt(&options, "pageId")?;
            let eq = match (t_page, o_page) {
                (Some(a), Some(b)) => strict_eq(a, b),
                (None, None) => true,
                _ => false,
            };
            if !eq {
                continue;
            }
        }
        if only_mine && (author.is_empty() || !takes_part_in_thread(thread, author)?) {
            continue;
        }
        if !query.is_empty() && !matches_query(thread, &query)? {
            continue;
        }
        listed.push(thread.clone());
    }

    let direction = match prop_opt(&options, "sort")? {
        Some(Value::String(s)) if s == "newest" => -1.0,
        _ => 1.0,
    };

    let mut failed: Option<String> = None;
    js::sort(&mut listed, |a, b| {
        if failed.is_some() {
            return 0.0;
        }
        let ca = match prop_opt(a, "createdAt") {
            Ok(Some(v)) => match require_str(v, "localeCompare", None) {
                Ok(s) => s,
                Err(e) => {
                    failed = Some(e);
                    return 0.0;
                }
            },
            Ok(None) => {
                failed = Some(type_error("localeCompare called on undefined"));
                return 0.0;
            }
            Err(e) => {
                failed = Some(e);
                return 0.0;
            }
        };
        let cb = match prop_opt(b, "createdAt") {
            Ok(Some(v)) => to_js_string(v),
            Ok(None) => "undefined".to_owned(),
            Err(e) => {
                failed = Some(e);
                return 0.0;
            }
        };
        direction * locale_compare(ca, &cb)
    });

    if let Some(err) = failed {
        return Err(err);
    }

    Ok(listed)
}
