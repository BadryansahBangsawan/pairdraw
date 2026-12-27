//! Paste of Figma's clipboard HTML: `pasteFromHTML`'s Figma half (`clipboard.ts:255`), the payload
//! reader (`packages/fig/src/clipboard/import.ts`), the fragment normalizer
//! (`packages/fig/src/document/fragment.ts`) and the import (`packages/core/src/clipboard/fig-import.ts`),
//! over the gated `fig-kiwi` and `fig-session` crates.
//!
//! Not ported: `hydrateFigmaClipboardImages` runs after the paste and only asks the host for the
//! missing image bytes, and the Pairdraw payload that `pasteFromHTML` tries first. `figmaNodesBounds`
//! is not on this path.

use std::collections::HashSet;
use std::rc::Rc;

use fig_kiwi::container::{FIG_DATA_LIMITS, decompress_data, inflate_chunk, parse_chunks};
use fig_session::{Archive, Populate, Session};
use indexmap::IndexMap;
use js_value::{JsValue, to_marker_json};
use kiwi::{Compiled, Headers, decode_binary_schema};
use scene_graph::scene::Graph;
use scene_graph::scene::images::Images;
use scene_graph::scene::transfer::{
    GraphTransferInput, apply_graph_transfer, prepare_graph_transfer,
};
use scene_graph::types::{Field, GeometryPath, JsString, NodeField, NodePatch, SceneNode, Slot};
use serde_json::{Value, json};

use super::clipboard::{CreatedStep, PasteOptions, TransferStep};
use crate::R;

/// The `(figmeta)` and `(figma)` payload of Figma's clipboard HTML, unchecked
/// (`figmaClipboardPayload`, `import.ts:34`). `.` stops at a JS line terminator unless `/s`.
fn figma_payload(html: &[u16]) -> Option<(Vec<u16>, Vec<u16>)> {
    let meta = capture(html, "(figmeta)", "(/figmeta)", false)?;
    let buffer = capture(html, "(figma)", "(/figma)", true)?;
    (!meta.is_empty() && !buffer.is_empty()).then_some((meta, buffer))
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn find(haystack: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|i| i + from)
}

fn is_line_terminator(unit: u16) -> bool {
    matches!(unit, 0x0a | 0x0d | 0x2028 | 0x2029)
}

fn capture(text: &[u16], open: &str, close: &str, dot_all: bool) -> Option<Vec<u16>> {
    let (open, close) = (units(open), units(close));
    let mut start = 0;
    while let Some(at) = find(text, &open, start) {
        let body = at + open.len();
        let end = find(text, &close, body)?;
        let inner = &text[body..end];
        if dot_all || !inner.iter().copied().any(is_line_terminator) {
            return Some(inner.to_vec());
        }
        start = at + 1;
    }
    None
}

/// `isValid` of js-base64 3.7.7: whitespace ignored, up to two `=` dropped, and every character
/// from the standard alphabet or every one from the URL-safe alphabet.
pub(super) fn valid_base64(text: &[u16]) -> bool {
    // JS `\s`: the ASCII space characters, NBSP, ZWNBSP and Unicode's space separators.
    let stripped: Vec<u16> = text
        .iter()
        .copied()
        .filter(|unit| {
            !matches!(
                unit,
                0x09..=0x0d
                    | 0x20
                    | 0xa0
                    | 0x1680
                    | 0x2000..=0x200a
                    | 0x2028
                    | 0x2029
                    | 0x202f
                    | 0x205f
                    | 0x3000
                    | 0xfeff
            )
        })
        .collect();
    let mut end = stripped.len();
    for _ in 0..2 {
        if stripped.get(end.wrapping_sub(1)) == Some(&u16::from(b'=')) {
            end -= 1;
        }
    }
    let body = &stripped[..end];
    let standard =
        |unit: &u16| matches!(*unit, 0x30..=0x39 | 0x41..=0x5a | 0x61..=0x7a | 0x2b | 0x2f);
    let url_safe =
        |unit: &u16| matches!(*unit, 0x30..=0x39 | 0x41..=0x5a | 0x61..=0x7a | 0x2d | 0x5f);
    body.iter().all(standard) || body.iter().all(url_safe)
}

/// `toUint8Array` of js-base64 over `Uint8Array.fromBase64`: URL-safe letters become standard and
/// anything outside the alphabet (padding included) is dropped first. A tidied input whose length
/// leaves a single character throws as Node's decoder does.
pub(super) fn decode_base64(text: &[u16]) -> Result<Vec<u8>, String> {
    let tidied = text
        .iter()
        .filter(|unit| {
            matches!(**unit, 0x30..=0x39 | 0x41..=0x5a | 0x61..=0x7a | 0x2b | 0x2f | 0x2d | 0x5f)
        })
        .count();
    if tidied % 4 == 1 {
        return Err(
            "SyntaxError: The base64 input terminates with a single character, excluding padding (=)."
                .to_owned(),
        );
    }
    Ok(pen::images::decode_base64(text).unwrap_or_default())
}

/// `decodeText` of js-base64: UTF-8 as `TextDecoder` reads it.
fn decode_utf8(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `figmaClipboardMetaSchema`: `{fileKey: string, pasteID: number, dataType: string}`, and the
/// unknown entries of an object are left out, so only the shape is checked here.
fn valid_meta(text: &str) -> bool {
    let Ok(Value::Object(entries)) = serde_json::from_str::<Value>(text) else {
        return false;
    };
    entries.get("fileKey").is_some_and(Value::is_string)
        && entries.get("pasteID").is_some_and(Value::is_number)
        && entries.get("dataType").is_some_and(Value::is_string)
}

/// The decoded clipboard message: the records, the blobs and the paste asset type.
struct Payload {
    records: Vec<Value>,
    blobs: Vec<Value>,
    asset_type: String,
    fig_kiwi_version: f64,
    schema_deflated: Vec<u8>,
}

/// `parseFigmaClipboard` (`import.ts:42`), up to the pieces the paste reads. `Err` is its
/// `TypeError: Invalid Base64 string`; everything else it catches is `Ok(None)`.
fn parse_figma_clipboard(html: &[u16]) -> Result<Option<Payload>, String> {
    let Some((meta, buffer)) = figma_payload(html) else {
        return Ok(None);
    };
    if !valid_base64(&meta) || !valid_base64(&buffer) {
        return Err("TypeError: Invalid Base64 string".to_owned());
    }
    if !valid_meta(&decode_utf8(&decode_base64(&meta)?)) {
        return Ok(None);
    }
    let binary = decode_base64(&buffer)?;
    Ok(decode_payload(&binary))
}

fn decode_payload(binary: &[u8]) -> Option<Payload> {
    let chunks = parse_chunks(binary).ok().flatten()?;
    let schema_bytes = inflate_chunk(chunks[0], &FIG_DATA_LIMITS).ok()?;
    let schema = decode_binary_schema(&schema_bytes).ok()?;
    let headers = Headers::new();
    let compiled = Compiled::new(&schema, Some(&headers)).ok()?;
    let definition = compiled.definition(&units("Message")).ok()?;
    let data = decompress_data(chunks[1], &FIG_DATA_LIMITS).ok()?;
    let message = compiled.decode(definition, &data).ok()?;
    let message = serde_json::from_str::<Value>(&to_marker_json(&message.to_js())).ok()?;
    let entries = message.as_object()?;
    let records = match entries.get("nodeChanges") {
        None => Vec::new(),
        Some(Value::Array(items)) => items.clone(),
        Some(_) => return None,
    };
    let blobs = match entries.get("blobs") {
        None => Vec::new(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|blob| {
                blob.get("bytes")
                    .map(bytes_marker)
                    .unwrap_or(json!({"$bytes": []}))
            })
            .collect(),
        Some(_) => return None,
    };
    let asset_type = match entries.get("pasteAssetType") {
        Some(Value::String(text)) => text.clone(),
        _ => "UNKNOWN".to_owned(),
    };
    Some(Payload {
        records,
        blobs,
        asset_type,
        fig_kiwi_version: 0.0,
        schema_deflated: Vec::new(),
    })
}

/// A `Uint8Array` a decoded message carries, as the marker `fig-session` takes: a byte leaf
/// already is bytes, a plain object is `new Uint8Array(Object.values(bytes))`.
fn bytes_marker(value: &Value) -> Value {
    if let Some(bytes) = value.get("$bytes") {
        return json!({ "$bytes": bytes });
    }
    if let Value::Array(items) = value {
        return json!({ "$bytes": items });
    }
    match value.as_object() {
        Some(entries) => {
            let mut keys: Vec<f64> = entries
                .keys()
                .filter_map(|key| key.parse::<f64>().ok())
                .collect();
            keys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let bytes: Vec<Value> = keys
                .iter()
                .filter_map(|key| entries.get(&js_number_text(*key)).cloned())
                .collect();
            json!({ "$bytes": bytes })
        }
        None => json!({ "$bytes": [] }),
    }
}

fn bytes_of(value: &Value) -> Option<Vec<u8>> {
    let items = value.get("$bytes")?.as_array()?;
    (items.iter())
        .map(|byte| byte.as_u64().and_then(|byte| u8::try_from(byte).ok()))
        .collect()
}

/// The images `embedClipboardImages` put in the payload, by the hash the layers name them by.
fn embedded_images(payload: &Payload) -> IndexMap<JsString, Vec<u8>> {
    fn walk(value: &Value, blobs: &[Value], found: &mut IndexMap<JsString, Vec<u8>>) {
        match value {
            Value::Array(items) => items.iter().for_each(|item| walk(item, blobs, found)),
            Value::Object(entries) => {
                let blob = (entries.get("dataBlob").and_then(Value::as_f64))
                    .and_then(|index| blobs.get(index as usize));
                if let (Some(hash), Some(blob)) = (entries.get("hash").and_then(bytes_of), blob) {
                    let name: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
                    if let Some(bytes) = bytes_of(blob) {
                        found.entry(JsString::from(name.as_str())).or_insert(bytes);
                    }
                }
                (entries.iter())
                    .filter(|(key, _)| *key != "$bytes")
                    .for_each(|(_, value)| walk(value, blobs, found));
            }
            _ => {}
        }
    }
    let mut found = IndexMap::new();
    for record in &payload.records {
        walk(record, &payload.blobs, &mut found);
    }
    found
}

fn js_number_text(value: f64) -> String {
    String::from_utf16_lossy(
        &js_value::ops::to_js_string(&JsValue::Number(value)).unwrap_or_default(),
    )
}

fn text_of<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Some(Value::String(text)) => !text.is_empty(),
        Some(_) => true,
    }
}

/// `guidToString` of `packages/kiwi/src/fig/guid.ts`.
fn guid_text(value: &Value) -> String {
    let number = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_f64)
            .map(js_number_text)
            .unwrap_or_else(|| "undefined".to_owned())
    };
    format!("{}:{}", number("sessionID"), number("localID"))
}

/// `isUnsupportedFigFragmentType` (`node-classification.ts:29`), with FigJam's generated frames
/// kept (they are `GENERATED_FRAME_TYPES` in `scene-graph/src/generated`).
fn unsupported_fragment_type(kind: Option<&Value>) -> bool {
    const UNSUPPORTED: [&str; 12] = [
        "STYLE",
        "STYLE_SET",
        "INTERNAL_ONLY_NODE",
        "WIDGET",
        "STAMP",
        "SHAPE_WITH_TEXT",
        "CODE_BLOCK",
        "TABLE_NODE",
        "TABLE_CELL",
        "SECTION_OVERLAY",
        "SLIDE",
        "VARIABLE_COLLECTION",
    ];
    const GENERATED: [&str; 2] = ["ARTBOARD", "WIDGET_DEFINITION"];
    let Some(kind) = kind.and_then(Value::as_str) else {
        return false;
    };
    UNSUPPORTED.contains(&kind) && !GENERATED.contains(&kind)
}

/// `GUID` objects the normalizer allocates.
struct Allocator {
    reserved: HashSet<String>,
    local_id: f64,
}

impl Allocator {
    fn allocate(&mut self) -> Value {
        while self
            .reserved
            .contains(&format!("0:{}", js_number_text(self.local_id)))
        {
            self.local_id += 1.0;
        }
        let guid = json!({ "sessionID": 0, "localID": self.local_id });
        self.reserved.insert(guid_text(&guid));
        self.local_id += 1.0;
        guid
    }
}

fn assign(record: &mut Value, key: &str, value: Value) {
    if let Value::Object(entries) = record {
        entries.insert(key.to_owned(), value);
    }
}

fn delete(record: &mut Value, key: &str) {
    if let Value::Object(entries) = record {
        entries.remove(key);
    }
}

/// `indexFragment` (`fragment.ts:62`).
fn index_fragment(
    changes: &[Value],
) -> Result<(HashSet<String>, HashSet<String>, Allocator), String> {
    let mut ids = HashSet::new();
    let mut reserved = HashSet::new();
    let mut children = HashSet::new();
    for node in changes {
        let Some(guid) = node.get("guid").filter(|guid| !guid.is_null()) else {
            return Err("Error: Clipboard fragment node has no GUID".to_owned());
        };
        let id = guid_text(guid);
        if !ids.insert(id.clone()) {
            return Err(format!("Error: Duplicate fragment source {id}"));
        }
        reserved.insert(id);
        if let Some(guid) = node
            .get("parentIndex")
            .filter(|parent| !parent.is_null())
            .and_then(|parent| parent.get("guid"))
            .filter(|guid| !guid.is_null())
        {
            let parent_id = guid_text(guid);
            reserved.insert(parent_id.clone());
            children.insert(parent_id);
        }
        if let Some(symbol) = node.get("symbolData").and_then(|s| s.get("symbolID"))
            && !symbol.is_null()
        {
            reserved.insert(guid_text(symbol));
        }
    }
    Ok((
        ids,
        children,
        Allocator {
            reserved,
            local_id: 0.0,
        },
    ))
}

/// `normalizeMissingComponent` (`fragment.ts:87`).
fn normalize_missing_component(
    node: &mut Value,
    ids: &HashSet<String>,
    children: &HashSet<String>,
) -> Result<(), String> {
    if text_of(node, "type") != Some("INSTANCE") {
        return Ok(());
    }
    let Some(symbol) = node.get("symbolData").filter(|symbol| !symbol.is_null()) else {
        return Ok(());
    };
    let Some(symbol_id) = symbol.get("symbolID").filter(|id| !id.is_null()) else {
        return Ok(());
    };
    let symbol_id = guid_text(symbol_id);
    if ids.contains(&symbol_id) {
        return Ok(());
    }
    let has_claims = match symbol.as_object() {
        Some(entries) => entries.keys().any(|key| key != "symbolID"),
        None => false,
    } || node
        .get("componentPropAssignments")
        .is_some_and(|v| !v.is_null())
        || truthy(node.get("derivedSymbolData"));
    let own_id = node.get("guid").filter(|id| !id.is_null()).map(guid_text);
    if own_id.as_ref().is_none_or(|id| children.contains(id)) || has_claims {
        return Err(format!("Error: Missing fragment component {symbol_id}"));
    }
    assign(node, "type", json!("FRAME"));
    delete(node, "symbolData");
    Ok(())
}

/// `normalizeFigFragment` (`fragment.ts:105`).
fn normalize_fig_fragment(source: &[Value]) -> Result<Vec<Value>, String> {
    let mut changes: Vec<Value> = source
        .iter()
        .filter(|node| !unsupported_fragment_type(node.get("type")))
        .cloned()
        .collect();
    let (ids, children, mut allocator) = index_fragment(&changes)?;
    let documents: Vec<usize> = (0..changes.len())
        .filter(|at| text_of(&changes[*at], "type") == Some("DOCUMENT"))
        .collect();
    if documents.len() > 1 {
        return Err("Error: Multiple fragment documents".to_owned());
    }
    let document_guid: Value = match documents.first() {
        Some(at) => changes[*at]
            .get("guid")
            .cloned()
            .unwrap_or_else(|| json!(null)),
        None => allocator.allocate(),
    };
    if documents.is_empty() {
        changes.insert(
            0,
            json!({ "type": "DOCUMENT", "guid": document_guid.clone() }),
        );
    }
    let document_id = guid_text(&document_guid);
    let mut fragment_page: Option<Value> = None;
    for node in &mut changes {
        if text_of(node, "type") == Some("DOCUMENT") {
            continue;
        }
        let parent = node
            .get("parentIndex")
            .and_then(|parent| parent.get("guid"))
            .cloned();
        if text_of(node, "type") == Some("CANVAS") {
            let position = node
                .get("parentIndex")
                .and_then(|parent| parent.get("position"))
                .cloned()
                .unwrap_or_else(|| json!("!"));
            assign(
                node,
                "parentIndex",
                json!({ "guid": document_guid.clone(), "position": position }),
            );
        } else {
            let parent_id = parent.as_ref().map(guid_text);
            let to_page = match parent_id {
                None => true,
                Some(id) => !ids.contains(&id) || id == document_id,
            };
            if to_page {
                let page = match &fragment_page {
                    Some(page) => page.clone(),
                    None => {
                        let page = allocator.allocate();
                        fragment_page = Some(page.clone());
                        page
                    }
                };
                let position = node
                    .get("parentIndex")
                    .and_then(|parent| parent.get("position"))
                    .cloned()
                    .unwrap_or_else(|| json!("!"));
                assign(
                    node,
                    "parentIndex",
                    json!({ "guid": page, "position": position }),
                );
            }
        }
        normalize_missing_component(node, &ids, &children)?;
    }
    if let Some(page) = fragment_page {
        changes.push(json!({
            "type": "CANVAS",
            "guid": page,
            "name": "Clipboard",
            "parentIndex": { "guid": document_guid, "position": "!" }
        }));
    }
    Ok(changes)
}

/// What the fragment materialized to: the source graph and the paste's roots.
struct Fragment {
    session: Session,
    root_ids: Vec<JsString>,
    dependency_page_ids: Vec<JsString>,
}

fn materialize_fragment(payload: &Payload) -> Result<Fragment, String> {
    let records = normalize_fig_fragment(&payload.records)?;
    let archive = Archive {
        records: records.clone().into(),
        blobs: serde_json::Value::Array(payload.blobs.clone()).into(),
        images: Vec::new(),
        fig_kiwi_version: payload.fig_kiwi_version,
        fig_schema_deflated: payload.schema_deflated.clone(),
        kind: "design".to_owned(),
    };
    // `materializeDocument` reads every page in one pass; `Populate::All` reads the scene pages
    // and each internal page (where a paste's components live) is loaded after it.
    let session = Session::open(archive, Populate::All)?;
    let mut root_ids = Vec::new();
    let mut dependency_page_ids = Vec::new();
    for record in &records {
        if text_of(record, "type") != Some("CANVAS") {
            continue;
        }
        let Some(guid) = record.get("guid").filter(|guid| !guid.is_null()) else {
            continue;
        };
        let source_id = guid_text(guid);
        let Some(page_id) = session.graph_page_id(&source_id) else {
            continue;
        };
        if truthy(record.get("internalOnly")) {
            dependency_page_ids.push(page_id);
        } else if let Some(page) = session.graph.node(&page_id) {
            root_ids.extend(crate::child_ids(page).iter().cloned());
        }
    }
    Ok(Fragment {
        session,
        root_ids,
        dependency_page_ids,
    })
}

/// `sourceFromHTML`'s Figma half: the one copied layer and its document's images, or `None`.
pub(super) fn source_from_figma_html(html: &[u16]) -> R<Option<(SceneNode, Images)>> {
    let Some(payload) = parse_figma_clipboard(html)? else {
        return Ok(None);
    };
    let fragment = materialize_fragment(&payload)?;
    let node = if fragment.root_ids.len() == 1 {
        fragment.session.graph.node(&fragment.root_ids[0]).cloned()
    } else {
        None
    };
    Ok(node.map(|node| (node, fragment.session.graph.images.clone())))
}

/// A geometry path's `fills` or `fillStyleId` the reader stored as `undefined` reads as absent
/// in the plan, as it does to the TS graph, whose node dump leaves an undefined member out. The
/// source graph is left untouched: an edit there would land in the node's `editedFields`.
fn strip_undefined_geometry(props: &mut NodePatch) {
    fn clear(paths: &mut [GeometryPath]) {
        for path in paths {
            if matches!(path.fills, Field::Undefined) {
                path.fills = Field::Absent;
            }
            if matches!(path.fill_style_id, Field::Undefined) {
                path.fill_style_id = Field::Absent;
            }
        }
    }
    for field in &mut props.0 {
        match field {
            NodeField::Fillgeometry(Slot::Value(paths))
            | NodeField::Strokegeometry(Slot::Value(paths)) => clear(paths),
            _ => {}
        }
    }
}

/// `missingImageHashes(nodeIds)` (`clipboard.ts:515`): the IMAGE fill hashes among the layers
/// that this document has no bytes for, in the order the layers are walked.
fn missing_image_hashes(g: &Graph, ids: &[JsString]) -> Vec<JsString> {
    let mut missing: Vec<JsString> = Vec::new();
    for node in super::clipboard::collect_subtrees(g, ids) {
        let Some(fills) = node.fills.value() else {
            continue;
        };
        for fill in fills {
            if fill.type_ != scene_graph::types::FillType::Image {
                continue;
            }
            let Some(hash) = fill.image_hash.value().filter(|hash| !hash.0.is_empty()) else {
                continue;
            };
            if g.images.contains_key(hash) || missing.contains(hash) {
                continue;
            }
            missing.push(hash.clone());
        }
    }
    missing
}

/// `prepareClipboardImport` (`fig-import.ts:12`): the fragment's roots with Figma's status drop.
fn prepare_clipboard_import(
    payload: &Payload,
    target: &Graph,
    parent: &JsString,
    namespace: &str,
) -> R<(scene_graph::scene::transfer::GraphTransferPlan, Fragment)> {
    let fragment = materialize_fragment(payload)?;
    let mut plan = prepare_graph_transfer(&GraphTransferInput {
        source: &fragment.session.graph,
        root_ids: &fragment.root_ids,
        dependency_page_ids: &fragment.dependency_page_ids,
        target,
        parent_id: parent,
        namespace,
    })?;
    let roots: HashSet<&JsString> = plan.root_ids.iter().collect();
    for node in &mut plan.nodes {
        strip_undefined_geometry(&mut node.props);
        if roots.contains(&node.id) {
            drop_status(&mut node.props);
        }
    }
    Ok((plan, fragment))
}

/// Figma's paste drops statuses: a pasted copy is a new design nobody has reviewed
/// (`fig-import.ts:29`).
fn drop_status(props: &mut NodePatch) {
    let Some(status) = props.0.iter().position(
        |field| matches!(field, NodeField::Status(Slot::Value(Some(text))) if !text.0.is_empty()),
    ) else {
        return;
    };
    let source = props.0.iter().find_map(|field| match field {
        NodeField::Source(Slot::Value(metadata)) => Some(metadata.clone()),
        _ => None,
    });
    let Some(mut metadata) = source else {
        return;
    };
    metadata.edited_fields.push(JsString::from("status"));
    props.0[status] = NodeField::Status(Slot::Value(None));
    if let Some(at) = props
        .0
        .iter()
        .position(|field| matches!(field, NodeField::Source(_)))
    {
        props.0[at] = NodeField::Source(Slot::Value(metadata));
    }
}

impl crate::Editor {
    /// `pasteFromHTML`'s Figma half (`clipboard.ts:255`): one undoable paste of the payload's
    /// layers. Copy properties' look pastes no layers; `None` when the HTML holds no payload it can
    /// read.
    ///
    /// The images in the payload come along too: unlike the web app, which reads them only from its
    /// own memory, a window that did not make the copy has nowhere else to take them from.
    pub fn paste_figma_html(
        &mut self,
        g: &mut Graph,
        html: &[u16],
        cursor: Option<(f64, f64)>,
        options: PasteOptions,
    ) -> Result<Option<Vec<JsString>>, String> {
        let Some(payload) = parse_figma_clipboard(html)? else {
            return Ok(None);
        };
        let created = self.paste_figma_payload(g, &payload, cursor, options)?;
        if !created.is_empty() {
            for (hash, bytes) in embedded_images(&payload) {
                if !g.images.contains_key(&hash) {
                    g.images.insert(hash, bytes);
                }
            }
        }
        Ok(Some(created))
    }

    fn paste_figma_payload(
        &mut self,
        g: &mut Graph,
        payload: &Payload,
        cursor: Option<(f64, f64)>,
        options: PasteOptions,
    ) -> R<Vec<JsString>> {
        if payload.asset_type == "STYLE_PROPERTIES" {
            return Ok(Vec::new());
        }
        self.run_batch(g, &JsString::from("Paste"), |editor, g| {
            editor.place_figma_paste(g, payload, cursor, options)
        })
    }

    /// `pasteFromHTML` (`clipboard.ts:240`): the Pairdraw clipboard payload when the HTML carries
    /// one, else Figma's, as one undo step, and the pattern sources it could not find.
    pub(crate) fn paste_from_html(
        &mut self,
        g: &mut Graph,
        html: &[u16],
        cursor: Option<(f64, f64)>,
        options: PasteOptions,
    ) -> R<Vec<JsString>> {
        let created = match self.paste_pairdraw_html(g, html, cursor, options)? {
            Some(created) => created,
            None => match parse_figma_clipboard(html)? {
                Some(payload) => self.paste_figma_payload(g, &payload, cursor, options)?,
                None => Vec::new(),
            },
        };
        let (total, missing) = super::clipboard::pattern_source_report(g, &created);
        if missing > 0 {
            self.emit_e3(
                "clipboard:pattern-sources-missing",
                &[format!(r#"{{"total":{total},"missing":{missing}}}"#)],
            );
        }
        // `hydrateFigmaClipboardImages` with no host resolver: the pasted layers' image hashes
        // this document lacks are reported, and no bytes arrive.
        let missing_images = missing_image_hashes(g, &created);
        if !missing_images.is_empty() {
            let count = missing_images.len();
            self.emit_e3(
                "clipboard:images-missing",
                &[format!(
                    r#"{{"total":{count},"missing":{count},"fetchAttempted":false}}"#
                )],
            );
        }
        Ok(created)
    }

    fn place_figma_paste(
        &mut self,
        g: &mut Graph,
        payload: &Payload,
        cursor: Option<(f64, f64)>,
        options: PasteOptions,
    ) -> R<Vec<JsString>> {
        let previous = self.state.selected_ids.clone();
        let replacement_targets = if options.replace_selection {
            self.selected_replacement_targets(g)
        } else {
            Vec::new()
        };
        let instance_targets = if options.replace_in_instance {
            self.replaceable_instance_layers(g, &previous)
        } else {
            Vec::new()
        };
        let replaced_parent = replacement_targets
            .first()
            .and_then(|id| g.node(id))
            .and_then(|node| node.parent_id.value().cloned().flatten());
        let target = match replaced_parent {
            Some(parent) => super::clipboard::accepting_parent(g, &parent),
            None => self.resolve_paste_target(g),
        };
        if !self.prepare_slot_edits(g, std::slice::from_ref(&target))? {
            return Ok(Vec::new());
        }
        let page = self.state.current_page_id.clone();
        let namespace = self.next_uuid();
        let (plan, _fragment) = prepare_clipboard_import(payload, g, &target, &namespace)?;
        apply_graph_transfer(g, &plan)?;
        let created = plan.root_ids.clone();
        if created.is_empty() {
            return Ok(Vec::new());
        }
        let transfer = Rc::new(TransferStep::new(plan.clone()));
        if !replacement_targets.is_empty() {
            let copied: Vec<scene_graph::matrix::Mat3> = created
                .iter()
                .filter_map(|id| g.node(id))
                .map(scene_graph::scene::coordinate::node_local_matrix)
                .collect();
            self.keep_canvas_transforms(g, &created, &copied)?;
            self.replace_targets_with_created_with(
                g,
                &created,
                &replacement_targets,
                previous,
                Some(transfer),
            )?;
            return Ok(created);
        }
        self.place_foreign_paste(g, &created, &target, cursor)?;
        crate::layout::compute_all_layouts(&mut self.layout, g, Some(&page))?;
        self.set_selected_ids(created.clone());
        transfer.capture(g)?;
        let step = Rc::new(CreatedStep::pasted(&created, &page, &previous, transfer));
        self.push_created(g, "Paste", step);
        self.replace_instance_layers_with(g, &instance_targets, &created)?;
        Ok(created)
    }
}
