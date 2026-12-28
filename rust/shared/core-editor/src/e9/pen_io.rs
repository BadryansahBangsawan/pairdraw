//! `io/formats/pen/index.ts` (`penFormat`): reading a `.pen` document from what a host gives
//! (`ReadDocumentInput`, here data: the files and imports the op names) and writing one.

use js_json::Json;
use js_value::{JsObject, JsValue};
use pen::read::ReadPenOptions;
use pen::read::js::{array_at, entries, get, s};
use scene_graph::scene::Graph;
use sg_script::read::invalid;

use super::layout;
use crate::R;

/// What a host gives a document it reads (`ReadDocumentInput`).
#[derive(Clone, Debug)]
pub struct Host {
    name: Option<String>,
    /// The file's text, as `new TextDecoder().decode(data)` gives it.
    data: String,
    /// `readAsset`: a file's bytes, `None` for one that fails; `None` without `readAsset`.
    files: Option<Vec<(String, Option<Vec<u8>>)>>,
    /// `openImport`: the document a path names, `None` for one it cannot open.
    imports: Option<Vec<(String, Option<Host>)>>,
}

fn key_text(key: &[u16]) -> String {
    String::from_utf16_lossy(key)
}

fn object(json: &Json) -> Option<&[(Vec<u16>, Json)]> {
    match json {
        Json::Obj(entries) => Some(entries),
        _ => None,
    }
}

/// `hostInput(raw, where)` of `e9.ts`.
pub fn host_input(raw: &Json, name: Option<String>, at: &str) -> R<Host> {
    let bad = |what: &str| invalid(format!("{at} {what}"));
    let Some(fields) = object(raw) else {
        return Err(bad("must be an object"));
    };
    let field = |key: &str| {
        fields
            .iter()
            .find(|(k, _)| key_text(k) == key)
            .map(|(_, v)| v)
    };
    // The name is `op.name` for the top-level input (already checked) and `raw.name` below it.
    let name = match name {
        Some(name) => Some(name),
        None => match field("name") {
            None => None,
            Some(Json::Str(units)) => Some(key_text(units)),
            Some(_) => return Err(bad(".name must be a string")),
        },
    };
    let Some(Json::Str(data)) = field("data") else {
        return Err(bad(".data must be a string"));
    };
    // `TextEncoder` writes a lone surrogate as U+FFFD, and `TextDecoder` drops a leading BOM.
    let text = String::from_utf16_lossy(data);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned();
    let files = match field("files") {
        None => None,
        Some(Json::Obj(entries)) => {
            let mut files = Vec::new();
            for (path, data) in entries {
                let bytes = match data {
                    Json::Null => None,
                    Json::Str(base64) => pen::images::decode_base64(base64).ok(),
                    _ => return Err(bad(".files values must be base64 text or null")),
                };
                files.push((key_text(path), bytes));
            }
            Some(files)
        }
        Some(_) => return Err(bad(".files must be an object")),
    };
    let imports = match field("imports") {
        None => None,
        Some(Json::Obj(entries)) => {
            let mut imports = Vec::new();
            for (path, entry) in entries {
                let path = key_text(path);
                let host = match entry {
                    Json::Null => None,
                    other => Some(host_input(
                        other,
                        None,
                        &format!("{at}.imports[\"{path}\"]"),
                    )?),
                };
                imports.push((path, host));
            }
            Some(imports)
        }
        Some(_) => return Err(bad(".imports must be an object")),
    };
    Ok(Host {
        name,
        data: text,
        files,
        imports,
    })
}

/// `readAsset(input, path)` of `e9.ts`.
fn read_asset(host: &Host, path: &str) -> Option<Vec<u8>> {
    let files = host.files.as_ref()?;
    files
        .iter()
        .find(|(file, _)| file == path)
        .and_then(|(_, bytes)| bytes.clone())
}

/// `openImport(input, path)` of `e9.ts`.
fn open_import<'h>(host: &'h Host, path: &str) -> Option<&'h Host> {
    host.imports
        .as_ref()?
        .iter()
        .find(|(file, _)| file == path)
        .and_then(|(_, found)| found.as_ref())
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn parse_document(host: &Host) -> Result<JsValue, String> {
    pen::parse_pen_document(&utf16(&host.data)).map_err(|message| message.spelled())
}

/// The imports a document opened without, by why (`UnresolvedImports`).
#[derive(Default)]
struct Unresolved {
    no_file_access: Vec<String>,
    unreadable: Vec<String>,
}

impl Unresolved {
    fn add(list: &mut Vec<String>, path: &str) {
        if !list.iter().any(|p| p == path) {
            list.push(path.to_owned());
        }
    }

    fn any(&self) -> bool {
        !self.no_file_access.is_empty() || !self.unreadable.is_empty()
    }

    fn warnings(&self) -> Vec<JsValue> {
        [
            ("no-file-access", &self.no_file_access),
            ("unreadable", &self.unreadable),
        ]
        .into_iter()
        .filter(|(_, paths)| !paths.is_empty())
        .map(|(reason, paths)| {
            let mut o = JsObject::new();
            o.insert("kind", s("unresolved-imports"));
            o.insert("reason", s(reason));
            o.insert(
                "paths",
                JsValue::Array(paths.iter().map(|p| s(p)).collect()),
            );
            JsValue::Object(o)
        })
        .collect()
    }
}

/// An import the host opened: its document, and what it loaded in turn (`OpenedImport`).
struct Opened<'h> {
    host: &'h Host,
    imports: Vec<(String, Opened<'h>)>,
}

type OpenedDocument<'h> = Option<(&'h Host, JsValue)>;

struct Loaded<'h> {
    imports: Vec<(String, pen::imports::PenImport)>,
    opened: Vec<(String, Opened<'h>)>,
}

/// What one read of a document and its imports shares (`ImportRead`).
struct ImportRead<'h> {
    unresolved: Unresolved,
    opened: Vec<(String, OpenedDocument<'h>)>,
    loaded: Vec<(String, std::rc::Rc<LoadedShared<'h>>)>,
}

/// `Loaded`, shared between the documents that import the same one.
struct LoadedShared<'h> {
    imports: Vec<(String, pen::imports::PenImport)>,
    opened: Vec<(String, Opened<'h>)>,
}

const MAX_IMPORT_DEPTH: usize = 16;

/// `dirname`, `isAbsolute` and `join` of pathe, for the forms `importPath` uses.
fn import_path(at: &str, path: &str) -> String {
    if at.is_empty() || path.starts_with('/') {
        return path.to_owned();
    }
    let dir = match at.rfind('/') {
        Some(0) => "/".to_owned(),
        Some(i) => at[..i].to_owned(),
        None => ".".to_owned(),
    };
    normalize(&format!("{dir}/{path}"))
}

/// pathe's `normalize` for relative and absolute paths: `.` and `..` resolved, empty parts dropped.
fn normalize(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|last| *last != "..") {
                    parts.pop();
                } else if !absolute {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }
    let joined = parts.join("/");
    if absolute {
        format!("/{joined}")
    } else if joined.is_empty() {
        ".".to_owned()
    } else {
        joined
    }
}

fn load_imports<'h>(
    doc: &JsValue,
    host: &'h Host,
    read: &mut ImportRead<'h>,
    at: &str,
    reading: &[String],
) -> R<Loaded<'h>> {
    let mut loaded = Loaded {
        imports: Vec::new(),
        opened: Vec::new(),
    };
    let doc_imports = get(doc, "imports");
    for (alias, path_value) in doc_imports.map(entries).unwrap_or_default() {
        let path = match path_value {
            JsValue::String(units) => String::from_utf16_lossy(units),
            _ => String::new(),
        };
        let shown = import_path(at, &path);
        if host.imports.is_none() {
            Unresolved::add(&mut read.unresolved.no_file_access, &shown);
            continue;
        }
        if reading.len() > MAX_IMPORT_DEPTH {
            continue;
        }
        let known = read.opened.iter().position(|(p, _)| *p == shown);
        let at_index = match known {
            Some(i) => i,
            None => {
                let given = open_import(host, &path);
                let parsed = given.and_then(|h| parse_document(h).ok().map(|d| (h, d)));
                read.opened.push((shown.clone(), parsed));
                read.opened.len() - 1
            }
        };
        let Some((input, nested_doc)) = read.opened[at_index].1.clone() else {
            Unresolved::add(&mut read.unresolved.unreadable, &shown);
            continue;
        };
        let name = input.name.clone().unwrap_or_else(|| shown.clone());
        if reading.contains(&name) {
            continue;
        }
        let nested = match read.loaded.iter().find(|(n, _)| *n == name) {
            Some((_, found)) => found.clone(),
            None => {
                let mut chain = reading.to_vec();
                chain.push(name.clone());
                let inner = load_imports(&nested_doc, input, read, &shown, &chain)?;
                let shared = std::rc::Rc::new(LoadedShared {
                    imports: inner.imports,
                    opened: inner.opened,
                });
                read.loaded.push((name, shared.clone()));
                shared
            }
        };
        loaded.imports.push((
            alias.clone(),
            pen::imports::imported_document(&alias, &path, &nested_doc, &nested.imports),
        ));
        loaded.opened.push((
            alias,
            Opened {
                host: input,
                imports: nested
                    .opened
                    .iter()
                    .map(|(a, o)| (a.clone(), clone_opened(o)))
                    .collect(),
            },
        ));
    }
    Ok(loaded)
}

fn clone_opened<'h>(opened: &Opened<'h>) -> Opened<'h> {
    Opened {
        host: opened.host,
        imports: opened
            .imports
            .iter()
            .map(|(a, o)| (a.clone(), clone_opened(o)))
            .collect(),
    }
}

/// `readImportedImage(opened, url)`.
fn read_imported_image(opened: &[(String, Opened<'_>)], url: &str) -> Option<Vec<u8>> {
    let (alias, inner) = pen::assets::parse_imported_image_url(url)?;
    let (_, source) = opened.iter().find(|(a, _)| *a == alias)?;
    if pen::assets::parse_imported_image_url(&inner).is_some() {
        return read_imported_image(&source.imports, &inner);
    }
    read_asset(source.host, &inner)
}

/// `decodeAssetPath(url)`.
fn decode_asset_path(url: &str) -> String {
    url.split('/')
        .map(|segment| {
            let Some(decoded) = decode_uri_component(segment) else {
                return segment.to_owned();
            };
            if decoded == "." || decoded == ".." {
                return segment.to_owned();
            }
            decoded.replace('/', "%2F").replace('\\', "%5C")
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// `decodeURIComponent(text)`: `None` where it throws `URIError`.
fn decode_uri_component(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = |at: usize| -> Option<u8> {
                let pair = bytes.get(at + 1..at + 3)?;
                u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()
            };
            let first = hex(i)?;
            if first < 0x80 {
                // `decodeURIComponent` decodes a reserved character's escape too.
                out.push(first);
                i += 3;
                continue;
            }
            let extra = match first {
                0xC2..=0xDF => 1,
                0xE0..=0xEF => 2,
                0xF0..=0xF4 => 3,
                _ => return None,
            };
            out.push(first);
            i += 3;
            for _ in 0..extra {
                if bytes.get(i) != Some(&b'%') {
                    return None;
                }
                let next = hex(i)?;
                if next & 0xC0 != 0x80 {
                    return None;
                }
                out.push(next);
                i += 3;
            }
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The URL standard's percent-decode of ASCII text.
fn percent_decode(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let pair = input
            .get(i + 1..i + 3)
            .filter(|p| p.iter().all(u8::is_ascii_hexdigit))
            .and_then(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok());
        match (input[i], pair) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 3;
            }
            (other, _) => {
                out.push(other);
                i += 1;
            }
        }
    }
    out
}

/// `dataURLBytes(url)` of `e9.ts`: what `fetch(new URL(url))` gives for a `data:` URL. `new URL`
/// drops leading and trailing C0 controls and spaces and every tab and newline, and serializes
/// the rest as UTF-8 (a lone surrogate as U+FFFD); the fragment is cut off after it.
fn data_url_bytes(url: &str) -> Option<Vec<u8>> {
    let trimmed = url.trim_matches(|c: char| c <= ' ');
    let cleaned: String = trimmed
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    let body = cleaned.get("data:".len()..)?;
    let body = body.split('#').next().unwrap_or("");
    let body = if cleaned.contains(['?', '#']) {
        body
    } else {
        body.trim_end_matches(' ')
    };
    let bytes = body.as_bytes();
    let comma = bytes.iter().position(|b| *b == b',')?;
    let media = bytes[..comma].trim_ascii();
    let decoded = percent_decode(&bytes[comma + 1..]);
    let lower = media.to_ascii_lowercase();
    let base64 = lower.strip_suffix(b"base64").is_some_and(|rest| {
        rest.iter()
            .rev()
            .find(|b| **b != b' ')
            .is_some_and(|b| *b == b';')
    });
    if !base64 {
        return Some(decoded);
    }
    let mut text: Vec<u8> = decoded
        .into_iter()
        .filter(|b| !matches!(b, b'\t' | b'\n' | 0x0c | b'\r' | b' '))
        .collect();
    if text.len().is_multiple_of(4) {
        for _ in 0..2 {
            if text.last() == Some(&b'=') {
                text.pop();
            }
        }
    }
    if text.len() % 4 == 1
        || !text
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'+' || *b == b'/')
    {
        return None;
    }
    let units: Vec<u16> = text.iter().map(|b| u16::from(*b)).collect();
    pen::images::decode_base64(&units).ok()
}

/// `loadPenFile(url, input, opened)`.
fn load_pen_file(url: &str, host: &Host, opened: &[(String, Opened<'_>)]) -> Option<Vec<u8>> {
    if pen::assets::parse_imported_image_url(url).is_some() {
        return read_imported_image(opened, url);
    }
    if !pen::assets::is_data_url(url) {
        return read_asset(host, &decode_asset_path(url));
    }
    data_url_bytes(url)
}

/// `warningList(kind, field, names)`.
fn warning_list(kind: &str, field: &str, names: &[String]) -> Vec<JsValue> {
    if names.is_empty() {
        return Vec::new();
    }
    let mut o = JsObject::new();
    o.insert("kind", s(kind));
    o.insert(
        field,
        JsValue::Array(names.iter().take(10).map(|n| s(n)).collect()),
    );
    vec![JsValue::Object(o)]
}

/// The adapter's `layout` option: every page, hidden ones included.
fn layout_authored_nodes(g: &mut Graph) -> R<()> {
    let roots: Vec<_> = g.get_pages(true);
    layout::layout_authored_nodes(g, &roots)
}

/// `penFormat.readDocument(input)` on `g`: the result's `warnings`.
pub fn read_document(g: &mut Graph, host: &Host) -> R<Vec<JsValue>> {
    let doc = parse_document(host)?;
    let mut read = ImportRead {
        unresolved: Unresolved::default(),
        opened: Vec::new(),
        loaded: Vec::new(),
    };
    let reading = vec![host.name.clone().unwrap_or_default()];
    let loaded = load_imports(&doc, host, &mut read, "", &reading)?;
    let imports_incomplete = read.unresolved.any();
    let used = pen::library::with_used_imports(&doc, &loaded.imports)?;
    let assets = pen::assets::pen_assets(&used);
    let mut images: Vec<(String, Vec<u8>)> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    for url in array_at(&assets, "images").unwrap_or(&[]) {
        let Some(url) = pen::read::js::text(url) else {
            continue;
        };
        match load_pen_file(&url, host, &loaded.opened) {
            Some(bytes) => {
                if !images.iter().any(|(u, _)| *u == url) {
                    images.push((url, bytes));
                }
            }
            None => {
                if !missing.contains(&url) {
                    missing.push(url);
                }
            }
        }
    }
    let options = ReadPenOptions {
        images,
        fonts: Vec::new(),
        imports: loaded.imports,
    };
    let warnings = pen::read::read_pen_laid_out(g, &doc, options, &mut layout_authored_nodes)?;
    let mut unknown_variables: Vec<String> = Vec::new();
    let mut unknown_nodes: Vec<String> = Vec::new();
    for (kind, value) in warnings {
        match kind.as_str() {
            "unknownVariable" => {
                // A variable of a library that opened without its own imports is covered by that
                // warning.
                if value.contains(':') && imports_incomplete {
                    continue;
                }
                if !unknown_variables.contains(&value) {
                    unknown_variables.push(value);
                }
            }
            _ => {
                if !unknown_nodes.contains(&value) {
                    unknown_nodes.push(value);
                }
            }
        }
    }
    let mut all = read.unresolved.warnings();
    all.extend(warning_list(
        "unknown-variable",
        "names",
        &unknown_variables,
    ));
    all.extend(warning_list("missing-image", "urls", &missing));
    all.extend(warning_list("unknown-node", "types", &unknown_nodes));
    Ok(all)
}

/// `openImport`: the name and bytes of the document a path names, if it opens.
pub type OpenImport<'a> = &'a mut dyn FnMut(&str) -> Option<(String, Vec<u8>)>;

/// The files the documents of a read name, each by the name of the document that names it and the
/// path as written there.
pub trait PenFiles {
    /// `readAsset`: a file beside `document`, such as an image.
    fn asset(&mut self, document: &str, path: &str) -> Option<Vec<u8>>;
    /// `openImport`: the name and bytes of a document `document` imports.
    fn import(&mut self, document: &str, path: &str) -> Option<(String, Vec<u8>)>;
}

/// [`PenFiles`] of a caller that does not ask which document names the file.
struct AnyDocument<'a>(&'a mut dyn FnMut(&str) -> Option<Vec<u8>>, OpenImport<'a>);

impl PenFiles for AnyDocument<'_> {
    fn asset(&mut self, _: &str, path: &str) -> Option<Vec<u8>> {
        (self.0)(path)
    }

    fn import(&mut self, _: &str, path: &str) -> Option<(String, Vec<u8>)> {
        (self.1)(path)
    }
}

/// The host `read_pen_document` builds: its files and imports asked ahead, to the depth
/// `MAX_IMPORT_DEPTH` allows.
fn fetch_host(
    name: Option<String>,
    text: &str,
    disk: &mut dyn PenFiles,
    reading: &[String],
    at: &str,
) -> Host {
    let document = name.clone().unwrap_or_default();
    let text = text.strip_prefix('\u{feff}').unwrap_or(text).to_owned();
    let mut host = Host {
        name,
        data: text,
        files: Some(Vec::new()),
        imports: Some(Vec::new()),
    };
    let Ok(doc) = parse_document(&host) else {
        return host;
    };
    let mut files: Vec<(String, Option<Vec<u8>>)> = Vec::new();
    let assets = pen::assets::pen_assets(&doc);
    for url in array_at(&assets, "images").unwrap_or(&[]) {
        let Some(url) = pen::read::js::text(url) else {
            continue;
        };
        if pen::assets::parse_imported_image_url(&url).is_some() || pen::assets::is_data_url(&url) {
            continue;
        }
        for path in [url.clone(), decode_asset_path(&url)] {
            if !files.iter().any(|(known, _)| *known == path) {
                let bytes = disk.asset(&document, &path);
                files.push((path, bytes));
            }
        }
    }
    let mut imports: Vec<(String, Option<Host>)> = Vec::new();
    for (_, path_value) in get(&doc, "imports").map(entries).unwrap_or_default() {
        let JsValue::String(units) = path_value else {
            continue;
        };
        let path = String::from_utf16_lossy(units);
        if reading.len() > MAX_IMPORT_DEPTH || imports.iter().any(|(known, _)| *known == path) {
            continue;
        }
        let shown = import_path(at, &path);
        let nested = disk.import(&document, &path).map(|(name, bytes)| {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let label = name.clone();
            if reading.contains(&label) {
                // Never read again: a cycle stops where `reading.has(name)` does.
                return Host {
                    name: Some(name),
                    data: text,
                    files: Some(Vec::new()),
                    imports: Some(Vec::new()),
                };
            }
            let mut chain = reading.to_vec();
            chain.push(label);
            fetch_host(Some(name), &text, disk, &chain, &shown)
        });
        imports.push((path, nested));
    }
    host.files = Some(files);
    host.imports = Some(imports);
    host
}

/// `penFormat.readDocument` on a graph the caller made, with the host's file access as functions:
/// `read_asset` gives a file beside the document, `open_import` the name and bytes of an imported
/// document by the path as written. Both are asked ahead for every image and import the documents
/// name, so a file a document does not use may be asked for. Returns the read's warnings. For ids
/// as the TS read draws them, make `g` with [`fresh_pen_graph`].
pub fn read_pen_document(
    g: &mut Graph,
    name: Option<String>,
    text: &str,
    read_asset: &mut dyn FnMut(&str) -> Option<Vec<u8>>,
    open_import: OpenImport<'_>,
) -> R<Vec<JsValue>> {
    read_pen_document_with(g, name, text, &mut AnyDocument(read_asset, open_import))
}

/// [`read_pen_document`] with files that differ by the document naming them: a library's images
/// and imports are relative to the library, not to the document that imports it.
pub fn read_pen_document_with(
    g: &mut Graph,
    name: Option<String>,
    text: &str,
    files: &mut dyn PenFiles,
) -> R<Vec<JsValue>> {
    let reading = vec![name.clone().unwrap_or_default()];
    let host = fetch_host(name, text, files, &reading, "");
    read_document(g, &host)
}

/// `new SceneGraph()` as `buildPenGraph` makes it: its ids (the root, the first page, and every
/// id the read mints later) come from the one process-wide counter of `generateId()`, so a read
/// draws them in the order the TS one does.
pub fn fresh_pen_graph() -> R<Graph> {
    let ids: scene_graph::scene::IdGen = std::rc::Rc::new(std::cell::RefCell::new(|_: &Graph| {
        pen::read::ids::generate_id()
    }));
    Graph::new(ids)
}

/// `penFormat.writeDocument(graph)`: the `ExportResult` as data.
pub fn write_document(g: &Graph) -> R<JsValue> {
    let written = pen::write::write_pen_document(g)?;
    let mut o = JsObject::new();
    o.insert("format", s("pen"));
    o.insert("mimeType", s("application/json"));
    o.insert("extension", s("pen"));
    o.insert("data", JsValue::String(written.text));
    o.insert("encoding", s("utf8"));
    if written.details.is_empty() {
        return Ok(JsValue::Object(o));
    }
    o.insert(
        "warnings",
        JsValue::Array(
            written
                .warnings
                .iter()
                .map(|w| JsValue::string(w))
                .collect(),
        ),
    );
    o.insert("warningDetails", JsValue::Array(written.details));
    Ok(JsValue::Object(o))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_graph_draws_two_ids_like_new_scene_graph() -> R<()> {
        pen::read::ids::reset(2);
        let first = fresh_pen_graph()?;
        let second = fresh_pen_graph()?;
        let page = |g: &Graph| g.get_pages(false).first().map(|id| id.0.clone());
        let id = |g: &Graph| page(g).map(|p| String::from_utf16_lossy(&p));
        let (Some(a), Some(b)) = (id(&first), id(&second)) else {
            return Err("a graph has no page".into());
        };
        let number = |text: &str| text.rsplit(':').next().and_then(|n| n.parse::<u32>().ok());
        assert_eq!(number(&b).zip(number(&a)).map(|(b, a)| b - a), Some(2));
        Ok(())
    }

    #[test]
    fn import_paths_resolve_against_the_importing_file() {
        assert_eq!(import_path("", "a.pen"), "a.pen");
        assert_eq!(import_path("lib/ui.pen", "../b.pen"), "b.pen");
        assert_eq!(import_path("lib/ui.pen", "c/d.pen"), "lib/c/d.pen");
        assert_eq!(import_path("lib/ui.pen", "/abs.pen"), "/abs.pen");
        assert_eq!(import_path("x.pen", "../../y.pen"), "../../y.pen");
    }

    #[test]
    fn asset_paths_keep_dot_segments_and_escape_separators() {
        assert_eq!(decode_asset_path("a%20b/c.png"), "a b/c.png");
        assert_eq!(decode_asset_path("a%2Fb.png"), "a%2Fb.png");
        assert_eq!(decode_asset_path("%2E%2E/x"), "%2E%2E/x");
        assert_eq!(decode_asset_path("bad%E0%A4%A.png"), "bad%E0%A4%A.png");
    }

    #[test]
    fn data_urls_decode_as_fetch_does() {
        assert_eq!(
            data_url_bytes("data:text/plain,a%20b"),
            Some(b"a b".to_vec())
        );
        assert_eq!(data_url_bytes("data:;base64,QUJD"), Some(b"ABC".to_vec()));
        assert_eq!(data_url_bytes("data:;base64,QU JD"), Some(b"ABC".to_vec()));
        assert_eq!(data_url_bytes("data:;base64,Q"), None);
        assert_eq!(data_url_bytes("data:nocomma"), None);
    }
}
