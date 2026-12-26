//! Comment threads: `comments/` (slice S2). The graph-taking exports: threads stored in the
//! document node's plugin data, and where a thread's pin sits on the canvas. Threads are the
//! [`JsValue`]s `commentThreadsSchema` outputs; the pure helpers are gated in `sg-comments-rs`.

use js_value::{JsObject, JsValue};

use super::plugin_data::schema::{self, Obj, member, units};
use super::plugin_data::{PluginDataField, PluginDataRole, read_plugin_data};
use super::{Graph, GraphResult, kind_of};
use crate::types::{JsString, SceneNode};

/// `MAX_COMMENT_REGION_POINTS` (schema.ts:24).
pub const MAX_COMMENT_REGION_POINTS: usize = 512;

/// `PAIRDRAW_PLUGIN_DATA.comments` (fields.ts:237).
pub const COMMENTS: PluginDataField = PluginDataField::json(
    "comments",
    PluginDataRole::Bookkeeping,
    comment_threads_schema,
);

fn empty() -> JsValue {
    units("")
}

/// `commentAuthorColorSchema`'s inner `v.object({ r, g, b, a })`.
fn author_color(value: &JsValue) -> Option<JsValue> {
    Obj::new(value)?
        .req("r", schema::any_number)?
        .req("g", schema::any_number)?
        .req("b", schema::any_number)?
        .req("a", schema::any_number)?
        .end()
}

/// The `commentEntry` keys (schema.ts:13).
fn entry(obj: Obj<'_>) -> Option<Obj<'_>> {
    obj.or("author", empty(), schema::any_string)?
        .opt_or_undefined("authorColor", author_color)?
        .or("text", empty(), schema::any_string)?
        .or("createdAt", empty(), schema::any_string)?
        .opt("deleted", schema::boolean)
}

/// `commentReplySchema` (schema.ts:21).
fn reply(value: &JsValue) -> Option<JsValue> {
    entry(Obj::new(value)?.req("id", schema::any_string)?)?.end()
}

/// `v.nullable(v.string())`.
fn nullable_string(value: &JsValue) -> Option<JsValue> {
    match value {
        JsValue::Null => Some(JsValue::Null),
        _ => schema::any_string(value),
    }
}

/// `v.pipe(v.number(), v.finite())` as an output.
fn finite(value: &JsValue) -> Option<JsValue> {
    schema::finite(value).map(JsValue::Number)
}

/// `commentPointSchema` (schema.ts:28): a tuple of two finite numbers, extra items dropped.
fn point(value: &JsValue) -> Option<JsValue> {
    let JsValue::Array(items) = value else {
        return None;
    };
    let x = finite(items.first()?)?;
    let y = finite(items.get(1)?)?;
    Some(JsValue::Array(vec![x, y]))
}

/// `commentRegionSchema` (schema.ts:31).
fn region(value: &JsValue) -> Option<JsValue> {
    let width = |v: &JsValue| schema::finite(v).filter(|w| *w >= 0.0).map(JsValue::Number);
    let bounds = |v: &JsValue| {
        Obj::new(v)?
            .req("minX", finite)?
            .req("minY", finite)?
            .req("maxX", finite)?
            .req("maxY", finite)?
            .end()
    };
    Obj::new(value)?
        .req("points", |v| {
            schema::array(v, 2, MAX_COMMENT_REGION_POINTS, point)
        })?
        .req("width", width)?
        .req("bounds", bounds)?
        .end()
}

/// `commentThreadSchema` (schema.ts:46).
fn thread(value: &JsValue) -> Option<JsValue> {
    let obj = Obj::new(value)?
        .req("id", schema::any_string)?
        .req("pageId", schema::any_string)?
        .opt("pageName", schema::any_string)?
        .opt("nodeId", nullable_string)?
        .opt("nodeName", nullable_string)?
        .opt("offsetX", schema::any_number)?
        .opt("offsetY", schema::any_number)?
        .or("x", JsValue::Number(0.0), schema::any_number)?
        .or("y", JsValue::Number(0.0), schema::any_number)?;
    entry(obj)?
        .or("updatedAt", empty(), schema::any_string)?
        .or("resolved", JsValue::Bool(false), schema::boolean)?
        .opt("resolvedAt", nullable_string)?
        .or("replies", JsValue::Array(Vec::new()), |v| {
            schema::array(v, 0, usize::MAX, reply)
        })?
        .end()
}

/// `commentThreadsSchema` (schema.ts:64): the threads that read, each with `updatedAt` falling
/// back to `createdAt` and its region when that reads too.
pub fn comment_threads_schema(value: &JsValue) -> Option<JsValue> {
    let JsValue::Array(items) = value else {
        return None;
    };
    let threads = items
        .iter()
        .filter_map(|item| {
            let JsValue::Object(mut out) = thread(item)? else {
                return None;
            };
            let blank = matches!(out.get("updatedAt"), Some(JsValue::String(s)) if s.is_empty());
            if blank {
                let created = out.get("createdAt").cloned().unwrap_or_else(empty);
                out.insert("updatedAt", created);
            }
            if let Some(r) = member(item, "region").and_then(region) {
                out.insert("region", r);
            }
            // The agent the note is for, which only the native app writes.
            if let Some(agent @ JsValue::String(id)) = member(item, "agent")
                && !id.is_empty()
            {
                out.insert("agent", agent.clone());
            }
            Some(JsValue::Object(out))
        })
        .collect();
    Some(JsValue::Array(threads))
}

/// Where a pin is kept: `commentAnchor`'s result (threads.ts:63).
#[derive(Clone, Debug, PartialEq)]
pub struct CommentAnchor {
    pub node_id: Option<JsString>,
    /// `layer?.name ?? null`: `None` for no layer or a layer without a name.
    pub node_name: Option<JsString>,
    pub offset_x: f64,
    pub offset_y: f64,
    pub x: f64,
    pub y: f64,
}

/// What `createCommentThread` takes besides the graph (threads.ts:85); `node` is a node id.
pub struct NewCommentThread {
    pub page_id: JsString,
    pub at: (f64, f64),
    pub node: Option<JsString>,
    /// The region as given; any truthy value is stored.
    pub region: Option<JsValue>,
    pub author: JsString,
    pub author_color: Option<JsValue>,
    pub text: JsString,
    pub now: JsString,
}

fn js(text: &JsString) -> JsValue {
    JsValue::String(text.0.clone())
}

fn js_or_null(text: Option<&JsString>) -> JsValue {
    text.map_or(JsValue::Null, js)
}

/// The entries of a thread's `replies`.
fn replies_of(thread: &JsValue) -> &[JsValue] {
    match member(thread, "replies") {
        Some(JsValue::Array(replies)) => replies,
        _ => &[],
    }
}

fn with_id<'t>(list: &'t [JsValue], id: Option<&JsValue>) -> Option<&'t JsValue> {
    list.iter().find(|one| member(one, "id") == id)
}

/// The threads a document node holds.
pub fn comment_threads_of(root: &SceneNode) -> Vec<JsValue> {
    match read_plugin_data(root.plugin_data.value().map(Vec::as_slice), &COMMENTS) {
        Some(JsValue::Array(threads)) => threads,
        _ => Vec::new(),
    }
}

/// The threads `now` with the edit that made `from` out of `to` taken back; the two the other way
/// round make it again. Only what the edit changed moves: the replies it wrote, and whether a
/// thread is resolved while nobody changed that since. Every other thread and reply stays.
pub fn put_back_comments(now: &[JsValue], from: &[JsValue], to: &[JsValue]) -> Vec<JsValue> {
    let put_back = |thread: &JsValue| -> Option<JsValue> {
        let id = member(thread, "id");
        let (was, goal) = (with_id(from, id)?, with_id(to, id)?);
        let JsValue::Object(fields) = thread else {
            return None;
        };
        if was == goal {
            return None;
        }
        let mut fields = fields.clone();
        let (old, new) = (replies_of(was), replies_of(goal));
        let mut replies: Vec<JsValue> = replies_of(thread)
            .iter()
            .filter(|reply| {
                let id = member(reply, "id");
                with_id(old, id).is_none() || with_id(new, id).is_some()
            })
            .cloned()
            .collect();
        for reply in new {
            let id = member(reply, "id");
            if with_id(old, id).is_none() && with_id(&replies, id).is_none() {
                replies.push(reply.clone());
            }
        }
        fields.insert("replies", JsValue::Array(replies));
        let same = |key: &str| member(thread, key) == member(was, key);
        let mut keys = Vec::new();
        if same("resolved") && same("resolvedAt") {
            keys.extend(["resolved", "resolvedAt"]);
        }
        if same("updatedAt") {
            keys.push("updatedAt");
        }
        for key in keys {
            match member(goal, key) {
                Some(value) => {
                    fields.insert(key, value.clone());
                }
                None => {
                    fields.remove(key);
                }
            }
        }
        Some(JsValue::Object(fields))
    };
    now.iter()
        .map(|thread| put_back(thread).unwrap_or_else(|| thread.clone()))
        .collect()
}

/// Whether a value is truthy, as `region ? … : …` reads it.
fn truthy(value: &JsValue) -> bool {
    match value {
        JsValue::Undefined | JsValue::Null => false,
        JsValue::Bool(b) => *b,
        JsValue::Number(n) => *n != 0.0 && !n.is_nan(),
        JsValue::String(s) => !s.is_empty(),
        _ => true,
    }
}

impl Graph {
    /// `readComments(graph)` (document.ts:19): the threads, deleted ones included.
    pub fn read_comments(&self) -> JsValue {
        read_plugin_data(self.root_entries(), &COMMENTS)
            .unwrap_or_else(|| JsValue::Array(Vec::new()))
    }

    /// The threads of [`Graph::read_comments`] as a list.
    pub fn comment_threads(&self) -> Vec<JsValue> {
        self.node(self.root_id())
            .map(comment_threads_of)
            .unwrap_or_default()
    }

    /// `writeComments(graph, threads)` (document.ts:27): stores the threads on the document
    /// node, or removes the field for none.
    pub fn write_comments(&mut self, threads: &[JsValue]) -> GraphResult<()> {
        let value = (!threads.is_empty()).then(|| JsValue::Array(threads.to_vec()));
        self.write_root_plugin_data(&COMMENTS, value.as_ref())
    }

    /// `commentLayer(graph, node, pageId)` (threads.ts:51).
    fn comment_layer(&self, node: &JsString, page_id: &JsString) -> GraphResult<JsString> {
        let found = self.closest(node, &mut |graph: &Graph, layer: &SceneNode| {
            let parent = layer.parent_id.value().and_then(Option::as_ref);
            Ok(parent.is_some_and(|p| {
                p == page_id
                    || (!p.0.is_empty() && graph.node(p).is_some_and(|n| kind_of(n) == "SECTION"))
            }))
        })?;
        Ok(found.unwrap_or_else(|| node.clone()))
    }

    /// `commentAnchor(graph, pageId, at, node)` (threads.ts:63); `node` must exist.
    pub fn comment_anchor(
        &mut self,
        page_id: &JsString,
        at: (f64, f64),
        node: Option<&JsString>,
    ) -> GraphResult<CommentAnchor> {
        let target = match node {
            Some(id) => Some(id.clone()),
            None => self.hit_test(at.0, at.1, Some(page_id))?,
        };
        let Some(target) = target else {
            return Ok(CommentAnchor {
                node_id: None,
                node_name: None,
                offset_x: 0.0,
                offset_y: 0.0,
                x: at.0,
                y: at.1,
            });
        };
        let layer = self.comment_layer(&target, page_id)?;
        let name = self.node(&layer).and_then(|n| n.name.value().cloned());
        let abs = self.spatial().absolute_position(&layer);
        Ok(CommentAnchor {
            node_id: Some(layer),
            node_name: name,
            offset_x: at.0 - abs.0,
            offset_y: at.1 - abs.1,
            x: at.0,
            y: at.1,
        })
    }

    /// `commentPosition(graph, thread)` (threads.ts:78) of a thread's `nodeId`, `x`, `y`,
    /// `offsetX` and `offsetY`.
    pub fn comment_position(
        &mut self,
        node_id: Option<&JsString>,
        (x, y): (f64, f64),
        offset: (Option<f64>, Option<f64>),
    ) -> (f64, f64) {
        let node = node_id.filter(|id| !id.0.is_empty() && self.node(id).is_some());
        let Some(id) = node else {
            return (x, y);
        };
        let abs = self.spatial().absolute_position(id);
        (
            abs.0 + offset.0.unwrap_or(0.0),
            abs.1 + offset.1.unwrap_or(0.0),
        )
    }

    /// `createCommentThread(graph, options)` (threads.ts:85) with the thread's `id` given, since
    /// the original draws it from `randomHex`.
    pub fn create_comment_thread(
        &mut self,
        id: JsString,
        options: NewCommentThread,
    ) -> GraphResult<JsValue> {
        let page_name = self
            .node(&options.page_id)
            .and_then(|n| n.name.value())
            .map_or(JsValue::Undefined, js);
        let anchor = self.comment_anchor(&options.page_id, options.at, options.node.as_ref())?;
        let mut out = JsObject::new();
        out.insert("id", js(&id));
        out.insert("pageId", js(&options.page_id));
        out.insert("pageName", page_name);
        out.insert("nodeId", js_or_null(anchor.node_id.as_ref()));
        out.insert("nodeName", js_or_null(anchor.node_name.as_ref()));
        out.insert("offsetX", JsValue::Number(anchor.offset_x));
        out.insert("offsetY", JsValue::Number(anchor.offset_y));
        out.insert("x", JsValue::Number(anchor.x));
        out.insert("y", JsValue::Number(anchor.y));
        out.insert("author", js(&options.author));
        out.insert(
            "authorColor",
            options.author_color.unwrap_or(JsValue::Undefined),
        );
        out.insert("text", js(&options.text));
        out.insert("createdAt", js(&options.now));
        out.insert("updatedAt", js(&options.now));
        out.insert("resolved", JsValue::Bool(false));
        if let Some(region) = options.region.filter(truthy) {
            out.insert("region", region);
        }
        out.insert("replies", JsValue::Array(Vec::new()));
        Ok(JsValue::Object(out))
    }
}
