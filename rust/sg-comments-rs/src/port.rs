//! The Rust port of the pure helpers in `packages/scene-graph/src/comments/`: thread order and
//! numbering, merging two copies of a document's comments, and the thread edits that copy a
//! thread. Exports that take a `SceneGraph` or a function, read the clock, or make a random id
//! stay in TypeScript.
//!
//! The originals run as plain JavaScript, so arguments arrive as JavaScript values
//! ([`jsv::J`]) and fail where the originals do. `localeCompare` is ICU's root collation, as
//! V8 runs it, through ICU4X.

#![forbid(unsafe_code)]

mod jsv;
mod pinned;

use serde_json::{Value, json};

use jsv::{J, R, merge};

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `new Date(ms).toISOString()`.
fn iso_from_ms(ms: f64) -> String {
    let days = (ms / 86_400_000.0).floor();
    let day_ms = (ms - days * 86_400_000.0) as i64;
    let (y, m, d) = civil_from_days(days as i64);
    let year = if (0..=9999).contains(&y) {
        format!("{y:04}")
    } else if y < 0 {
        format!("-{:06}", -y)
    } else {
        format!("+{y:06}")
    };
    format!(
        "{year}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        day_ms / 3_600_000,
        (day_ms / 60_000) % 60,
        (day_ms / 1000) % 60,
        day_ms % 1000
    )
}

/// Port of `commentTimestamp` (`packages/scene-graph/src/comments/threads.ts:17`): the clock is
/// the pinned one while recording and diffing, the real one otherwise.
pub fn comment_timestamp() -> Result<String, String> {
    Ok(iso_from_ms(pinned::now_ms()))
}

fn v(value: &Value) -> J {
    J::from(value)
}

fn out(result: R<J>) -> Result<Value, String> {
    result.map(|j| j.to_value())
}

/// `text.localeCompare(other)` with V8's default collator.
fn locale_compare(text: &[u16], other: &[u16]) -> f64 {
    let collator = icu_collator::Collator::try_new(Default::default(), Default::default());
    match collator {
        Ok(c) => match c.compare_utf16(text, other) {
            std::cmp::Ordering::Less => -1.0,
            std::cmp::Ordering::Equal => 0.0,
            std::cmp::Ordering::Greater => 1.0,
        },
        // The compiled data always holds the root collation.
        Err(_) => 0.0,
    }
}

fn by_created(a: &J, b: &J) -> R<f64> {
    let text = match a.get("createdAt")? {
        J::Str(text) => text,
        J::Null => {
            return Err(
                "TypeError: Cannot read properties of null (reading 'localeCompare')".into(),
            );
        }
        J::Undef => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'localeCompare')".into(),
            );
        }
        _ => return Err("TypeError: a.createdAt.localeCompare is not a function".into()),
    };
    let other = b.get("createdAt")?.to_string16();
    Ok(locale_compare(&text, &other))
}

/// `items.sort(byCreatedAt)`, failing as soon as a comparison does.
fn sort_by_created(items: &mut [J]) -> R<()> {
    let mut failed = None;
    crate::js::sort(items, |a, b| {
        if failed.is_some() {
            return 0.0;
        }
        by_created(a, b).unwrap_or_else(|e| {
            failed = Some(e);
            0.0
        })
    });
    failed.map_or(Ok(()), Err)
}

/// A `Map` keyed by JavaScript values, in insertion order.
struct JsMap(Vec<(J, J)>);

impl JsMap {
    fn get(&self, key: &J) -> J {
        self.0
            .iter()
            .find(|(k, _)| jsv::same_key(k, key))
            .map_or(J::Undef, |(_, v)| v.clone())
    }

    fn set(&mut self, key: J, value: J) {
        match self.0.iter_mut().find(|(k, _)| jsv::same_key(k, &key)) {
            Some(slot) => slot.1 = value,
            None => self.0.push((key, value)),
        }
    }

    fn values(self) -> Vec<J> {
        self.0.into_iter().map(|(_, v)| v).collect()
    }
}

fn is_comments_entry(entry: &J) -> R<bool> {
    let plugin = entry.get("pluginId")?;
    Ok((plugin.is("pairdraw") || plugin.is("open-pencil")) && entry.get("key")?.is("comments"))
}

/// Port of `withLiveComments` (`packages/scene-graph/src/comments/document.ts:43`).
pub fn with_live_comments(entries: Value, live: Value) -> Result<Value, String> {
    let (entries, live) = (v(&entries), v(&live));
    out((|| {
        let mut kept = Vec::new();
        for entry in entries.filter_list("entries", false)? {
            if !is_comments_entry(entry)? {
                kept.push(entry.clone());
            }
        }
        for entry in live.filter_list("live", true)? {
            if is_comments_entry(entry)? {
                kept.push(entry.clone());
            }
        }
        Ok(J::Arr(kept))
    })())
}

/// Port of `commentThreadNumbers` (`packages/scene-graph/src/comments/list.ts:30`).
pub fn comment_thread_numbers(threads: Value) -> Result<Value, String> {
    let threads = v(&threads);
    let mut started = threads.to_sorted("threads")?;
    sort_by_created(&mut started)?;
    let mut numbers = JsMap(Vec::new());
    for (index, thread) in started.iter().enumerate() {
        numbers.set(thread.get("id")?, J::Num(index as f64 + 1.0));
    }
    let pairs: Vec<Value> = numbers
        .0
        .iter()
        .map(|(k, n)| json!([k.to_value(), n.to_value()]))
        .collect();
    Ok(json!({ "$map": pairs }))
}

fn merge_replies(first: &J, second: &J) -> R<J> {
    let mut by_id = JsMap(Vec::new());
    for reply in first
        .iter_named("first")?
        .into_iter()
        .chain(second.iter_named("second")?)
    {
        let id = reply.get("id")?;
        let existing = by_id.get(&id);
        let value = if existing.truthy() {
            let deleted = jsv::or_else(existing.get("deleted")?, reply.get("deleted")?);
            let joined = merge(existing.spread(), reply.spread());
            merge(joined.spread(), vec![("deleted".into(), deleted)])
        } else {
            reply
        };
        by_id.set(id, value);
    }
    let mut replies = by_id.values();
    sort_by_created(&mut replies)?;
    Ok(J::Arr(replies))
}

/// Port of `mergeCommentThreads` (`packages/scene-graph/src/comments/merge.ts:24`).
pub fn merge_comment_threads(local: Value, remote: Value) -> Result<Value, String> {
    let (local, remote) = (v(&local), v(&remote));
    out((|| {
        let mut by_id = JsMap(Vec::new());
        for thread in remote.iter_named("remote")? {
            by_id.set(thread.get("id")?, thread);
        }
        for thread in local.iter_named("local")? {
            let id = thread.get("id")?;
            let other = by_id.get(&id);
            if !other.truthy() {
                by_id.set(id, thread);
                continue;
            }
            let newer = if jsv::ge(&thread.get("updatedAt")?, &other.get("updatedAt")?) {
                thread.clone()
            } else {
                other.clone()
            };
            let region = newer
                .get("region")?
                .or(thread.get("region")?)
                .or(other.get("region")?);
            let deleted = jsv::or_else(thread.get("deleted")?, other.get("deleted")?);
            let replies = merge_replies(&other.get("replies")?, &thread.get("replies")?)?;
            let merged = merge(
                newer.spread(),
                vec![
                    ("region".into(), region),
                    ("deleted".into(), deleted),
                    ("replies".into(), replies),
                ],
            );
            by_id.set(id, merged);
        }
        let mut threads = by_id.values();
        sort_by_created(&mut threads)?;
        Ok(J::Arr(threads))
    })())
}

/// Port of `hasNewerComments` (`packages/scene-graph/src/comments/merge.ts:53`).
pub fn has_newer_comments(local: Value, remote: Value) -> Result<bool, String> {
    let (local, remote) = (v(&local), v(&remote));
    let mut remote_by_id = JsMap(Vec::new());
    for thread in remote.list_method("remote", "map")? {
        remote_by_id.set(thread.get("id")?, thread.clone());
    }
    for thread in local.list_method("local", "some")? {
        let other = remote_by_id.get(&thread.get("id")?);
        if !other.truthy() {
            return Ok(true);
        }
        if jsv::gt(&thread.get("updatedAt")?, &other.get("updatedAt")?)
            || (thread.get("deleted")?.truthy() && !other.get("deleted")?.truthy())
        {
            return Ok(true);
        }
        let mut replies = JsMap(Vec::new());
        for entry in other.get("replies")?.list_method("other.replies", "map")? {
            replies.set(entry.get("id")?, entry.clone());
        }
        for entry in thread
            .get("replies")?
            .list_method("thread.replies", "some")?
        {
            let known = replies.get(&entry.get("id")?);
            if !known.truthy()
                || (entry.get("deleted")?.truthy() && !known.get("deleted")?.truthy())
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Port of `byCreatedAt` (`packages/scene-graph/src/comments/threads.ts:22`).
pub fn by_created_at(a: Value, b: Value) -> Result<f64, String> {
    by_created(&v(&a), &v(&b))
}

fn live(thread: &J) -> R<Vec<J>> {
    let mut kept = Vec::new();
    for entry in thread
        .get("replies")?
        .filter_list("thread.replies", false)?
    {
        if !entry.get("deleted")?.truthy() {
            kept.push(entry.clone());
        }
    }
    Ok(kept)
}

/// Port of `liveReplies` (`packages/scene-graph/src/comments/threads.ts:27`).
pub fn live_replies(thread: Value) -> Result<Value, String> {
    out(live(&v(&thread)).map(J::Arr))
}

/// Port of `takesPartInThread` (`packages/scene-graph/src/comments/threads.ts:32`).
pub fn takes_part_in_thread(thread: Value, author: Value) -> Result<bool, String> {
    let (thread, author) = (v(&thread), v(&author));
    if jsv::strict_eq(&thread.get("author")?, &author) {
        return Ok(true);
    }
    for entry in live(&thread)? {
        if jsv::strict_eq(&entry.get("author")?, &author) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Port of `findLiveCommentThread` (`packages/scene-graph/src/comments/threads.ts:37`).
pub fn find_live_comment_thread(threads: Value, id: Value) -> Result<Value, String> {
    let (threads, id) = (v(&threads), v(&id));
    out((|| {
        for thread in threads.list_method("threads", "find")? {
            if jsv::strict_eq(&thread.get("id")?, &id) && !thread.get("deleted")?.truthy() {
                return Ok(thread.clone());
            }
        }
        Ok(J::Undef)
    })())
}

/// Port of `replyToCommentThread` (`packages/scene-graph/src/comments/threads.ts:137`).
pub fn reply_to_comment_thread(thread: Value, reply: Value) -> Result<Value, String> {
    let (thread, reply) = (v(&thread), v(&reply));
    out((|| {
        let mut replies = thread.get("replies")?.iter_named("thread.replies")?;
        replies.push(reply);
        Ok(merge(
            thread.spread(),
            vec![
                ("resolved".into(), J::Bool(false)),
                ("resolvedAt".into(), J::Null),
                ("replies".into(), J::Arr(replies)),
            ],
        ))
    })())
}

/// Port of `resolveCommentThread` (`packages/scene-graph/src/comments/threads.ts:141`).
pub fn resolve_comment_thread(thread: Value, resolved: Value, now: Value) -> Result<Value, String> {
    let resolved = v(&resolved);
    let at = if resolved.truthy() { v(&now) } else { J::Null };
    let entries = vec![("resolved".into(), resolved), ("resolvedAt".into(), at)];
    Ok(merge(v(&thread).spread(), entries).to_value())
}

/// Port of `deleteCommentThread` (`packages/scene-graph/src/comments/threads.ts:150`).
pub fn delete_comment_thread(thread: Value) -> Result<Value, String> {
    let entries = vec![("deleted".into(), J::Bool(true))];
    Ok(merge(v(&thread).spread(), entries).to_value())
}

/// Port of `deleteCommentReply` (`packages/scene-graph/src/comments/threads.ts:154`).
pub fn delete_comment_reply(thread: Value, reply_id: Value) -> Result<Value, String> {
    let (thread, reply_id) = (v(&thread), v(&reply_id));
    out((|| {
        let mut replies = Vec::new();
        for entry in thread
            .get("replies")?
            .list_method("thread.replies", "map")?
        {
            replies.push(if jsv::strict_eq(&entry.get("id")?, &reply_id) {
                merge(entry.spread(), vec![("deleted".into(), J::Bool(true))])
            } else {
                entry.clone()
            });
        }
        Ok(merge(
            thread.spread(),
            vec![("replies".into(), J::Arr(replies))],
        ))
    })())
}

/// `randomHex(bytes)` (`packages/scene-graph/src/random.ts:1`), pinned while recording: the
/// `random/load.mjs` hook fills the original's buffers with the same 1, 2, ... 255 sequence.
fn random_hex(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    if std::env::var("PAIRDRAW_PIN_RANDOM").is_ok_and(|value| value == "1") {
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = (index + 1) as u8;
        }
    } else {
        let _ = getrandom::fill(&mut buffer);
    }
    buffer.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Port of `createCommentReply` (`packages/scene-graph/src/comments/threads.ts:114`).
pub fn create_comment_reply(author: Value, text: String, now: String) -> Result<Value, String> {
    let author = J::from(&author);
    let name = author.get("name")?;
    let color = author.get("color")?;
    Ok(json!({
        "id": format!("r_{}", random_hex(8)),
        "author": name.to_value(),
        "authorColor": color.to_value(),
        "text": text,
        "createdAt": now,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn collates_as_icu_root() {
        assert_eq!(locale_compare(&units("a"), &units("B")), -1.0);
        assert_eq!(locale_compare(&units("hello"), &units("")), 1.0);
        assert_eq!(locale_compare(&units("abc"), &units("abc")), 0.0);
    }

    #[test]
    fn spreads_keep_first_places() {
        let out = delete_comment_thread(json!({"deleted": false, "id": "t"}));
        assert_eq!(out, Ok(json!({"deleted": true, "id": "t"})));
    }
}
