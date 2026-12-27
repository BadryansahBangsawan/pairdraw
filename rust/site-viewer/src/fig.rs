//! A `.fig` read page by page. A tab has little memory and a design system holds millions of
//! values, so every record is first read as its head alone; for the page to show, only its own
//! records and the ones they name are read whole and handed to the app's reader.

use std::collections::{HashMap, HashSet};

use fig_kiwi::archive::find_canvas_data;
use fig_kiwi::canvas::{Canvas, decode_canvas};
use fig_kiwi::zip::{ArchiveLimits, DEFAULT_ARCHIVE_LIMITS, read_verified_archive};
use fig_session::{Archive, Populate, Session};
use js_value::JsValue;
use kiwi::{Compiled, Decoded, HeaderValue};
use scene_graph::scene::Graph;
use scene_graph::types::{Field, JsString};
use serde_json::{Map, Number, Value};

/// What an archive may unpack to; more is a bomb or no work for a tab.
const LIMITS: ArchiveLimits = ArchiveLimits {
    max_entry_bytes: 400.0 * 1024.0 * 1024.0,
    max_total_bytes: 600.0 * 1024.0 * 1024.0,
    ..DEFAULT_ARCHIVE_LIMITS
};

/// Fields that do not change the picture of a page. The first names other pages, which would come
/// along for nothing.
const UNSEEN: [&str; 3] = ["prototypeInteractions", "pluginRelaunchData", "editInfo"];

/// The fields by which a record names what it draws: a component, a slot's content, a style.
const NAMING: [&str; 10] = [
    "symbolID",
    "overriddenSymbolID",
    "guidValue",
    "symbolIdValue",
    "slotContentIdValue",
    "styleIdForFill",
    "styleIdForStrokeFill",
    "styleIdForText",
    "styleIdForEffect",
    "styleIdForGrid",
];

type Guid = (u32, u32);

struct Head {
    /// Its place among the canvas's records.
    at: usize,
    parent: Option<Guid>,
    kind: String,
}

pub struct FigFile {
    canvas: Canvas,
    images: Vec<(String, Vec<u8>)>,
    heads: HashMap<Guid, Head>,
    children: HashMap<Guid, Vec<Guid>>,
    /// The records other files may name by their published key: styles and components.
    keys: HashMap<String, Guid>,
    /// The records every page needs: the document, the pages and the variables.
    shared: HashSet<Guid>,
    /// The pages by id and name, in their order.
    pub pages: Vec<(String, String)>,
}

fn field<'a>(value: &'a Decoded, name: &str) -> Option<&'a Decoded> {
    let Decoded::Object { entries, .. } = value else {
        return None;
    };
    entries
        .iter()
        .find(|(key, _)| key.iter().copied().eq(name.encode_utf16()))
        .map(|(_, value)| value)
}

fn string(value: Option<&Decoded>) -> Option<String> {
    match value {
        Some(Decoded::Leaf(JsValue::String(units))) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

fn number(value: Option<&Decoded>) -> Option<f64> {
    match value {
        Some(Decoded::Leaf(JsValue::Number(n))) => Some(*n),
        _ => None,
    }
}

fn guid(value: Option<&Decoded>) -> Option<Guid> {
    let value = value?;
    Some((
        number(field(value, "sessionID"))? as u32,
        number(field(value, "localID"))? as u32,
    ))
}

fn guid_of(id: &str) -> Option<Guid> {
    let (session, local) = id.split_once(':')?;
    Some((session.parse().ok()?, local.parse().ok()?))
}

/// What a whole record names.
#[derive(Default)]
struct Named {
    guids: Vec<Guid>,
    keys: Vec<String>,
    /// The blobs it draws with, and whether the bytes themselves must be there to be read.
    blobs: Vec<(usize, bool)>,
    images: HashSet<String>,
}

/// An outline in few bytes that stands for blob `index` while the app's reader copies and scales
/// the layers: it keeps each byte of an outline as a value of its own. The first point takes the
/// scale, the second carries the number. Real outlines do not end in three closes.
fn stand_in(index: usize) -> [u8; STAND_IN] {
    let mut out = [0; STAND_IN];
    let parts = [
        1.0,
        1.0,
        (index >> 12) as f32 + 1.0,
        (index & 0xfff) as f32 + 1.0,
    ];
    for (at, part) in [1, 5, 10, 14].into_iter().zip(parts) {
        out[at..at + 4].copy_from_slice(&f32::to_le_bytes(part));
    }
    (out[0], out[9]) = (1, 1);
    out
}

const STAND_IN: usize = 21;

/// Scales every point of an outline. `None` when it ends inside a point.
fn scale(outline: &mut [u8], sx: f32, sy: f32) -> Option<()> {
    let mut at = 0;
    while let Some(points) = outline
        .get(at)
        .and_then(|command| [0, 1, 1, 2, 3].get(usize::from(*command)))
    {
        at += 1;
        for pair in outline.get_mut(at..at + points * 8)?.as_chunks_mut::<8>().0 {
            for (number, scale) in pair.as_chunks_mut::<4>().0.iter_mut().zip([sx, sy]) {
                let scaled =
                    f32::from_le_bytes([number[0], number[1], number[2], number[3]]) * scale;
                number.copy_from_slice(&scaled.to_le_bytes());
            }
        }
        at += points * 8;
    }
    Some(())
}

/// The outline `held` stands for, at the scale it was given. `None` when it stands for none.
fn outline_of(held: &[u8], blobs: &[Vec<u8>]) -> Option<Vec<u8>> {
    if held.len() != STAND_IN || (held[0], held[9], &held[18..]) != (1, 1, &[0, 0, 0]) {
        return None;
    }
    let point =
        |at: usize| f32::from_le_bytes([held[at], held[at + 1], held[at + 2], held[at + 3]]);
    let (sx, sy) = (point(1), point(5));
    let part = |at: usize, scale: f32| (point(at) / scale).round() as usize;
    let index = part(10, sx).checked_sub(1)? << 12 | part(14, sy).checked_sub(1)?;
    let mut out = blobs.get(index)?.clone();
    if (sx, sy) == (1.0, 1.0) {
        return Some(out);
    }
    scale(&mut out, sx, sy)?;
    Some(out)
}

/// Puts the outlines back where [`stand_in`] stood.
fn restore(graph: &mut Graph, blobs: &[Vec<u8>]) {
    let ids: Vec<JsString> = graph
        .nodes()
        .filter_map(|node| node.id.value().cloned())
        .collect();
    let put = |held: &mut Vec<u8>| {
        if let Some(outline) = outline_of(held, blobs) {
            *held = outline;
        }
    };
    for id in ids {
        let Some(node) = graph.node_mut(&id) else {
            continue;
        };
        for paths in [&mut node.fill_geometry, &mut node.stroke_geometry] {
            if let Field::Value(paths) = paths {
                paths
                    .iter_mut()
                    .for_each(|path| put(&mut path.commands_blob));
            }
        }
        if let Field::Value(Some(glyphs)) = &mut node.derived_text_glyphs {
            glyphs
                .iter_mut()
                .for_each(|glyph| put(&mut glyph.commands_blob));
        }
    }
}

fn marked(key: &str, value: Value) -> Value {
    Value::Object(Map::from_iter([(key.to_owned(), value)]))
}

fn bytes(data: &[u8]) -> Value {
    marked(
        "$bytes",
        Value::Array(data.iter().map(|b| Value::from(*b)).collect()),
    )
}

/// A leaf in the marker form of the app's reader.
fn leaf(value: &JsValue) -> Value {
    match value {
        JsValue::Bool(b) => Value::Bool(*b),
        JsValue::Number(n) if *n == 0.0 && n.is_sign_negative() => marked("$num", "-0".into()),
        JsValue::Number(n) if n.fract() == 0.0 && n.abs() < 9e15 => {
            if *n < 0.0 {
                Value::from(*n as i64)
            } else {
                Value::from(*n as u64)
            }
        }
        JsValue::Number(n) => Number::from_f64(*n).map_or_else(
            || {
                marked(
                    "$num",
                    if n.is_nan() {
                        "NaN"
                    } else if *n > 0.0 {
                        "Infinity"
                    } else {
                        "-Infinity"
                    }
                    .into(),
                )
            },
            Value::Number,
        ),
        JsValue::String(units) => Value::String(String::from_utf16_lossy(units)),
        JsValue::Bytes(data) | JsValue::Buffer(data) => bytes(data),
        JsValue::BigInt(digits) => marked("$bigint", digits.as_str().into()),
        JsValue::Null => Value::Null,
        _ => marked("$undefined", Value::Bool(true)),
    }
}

/// A decoded value in the marker form of the app's reader; what it names goes to `named`. `under` is
/// the field it stands in.
fn written(value: Decoded, under: &str, named: &mut Named) -> Value {
    match value {
        Decoded::Leaf(value) => {
            if let JsValue::Number(n) = value
                && under.ends_with("Blob")
            {
                named.blobs.push((n as usize, under != "commandsBlob"));
            }
            leaf(&value)
        }
        Decoded::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| written(item, under, named))
                .collect(),
        ),
        Decoded::Object { .. } => {
            if NAMING.contains(&under) {
                named.guids.extend(guid(Some(&value)));
                named.keys.extend(string(field(&value, "key")));
            }
            if let Some(Decoded::Leaf(JsValue::Bytes(hash))) = field(&value, "hash") {
                named
                    .images
                    .insert(hash.iter().map(|b| format!("{b:02x}")).collect());
            }
            let Decoded::Object { entries, .. } = value else {
                return Value::Null;
            };
            let mut out = Map::with_capacity(entries.len());
            for (key, value) in entries {
                let key = String::from_utf16_lossy(&key);
                if UNSEEN.contains(&key.as_str()) {
                    continue;
                }
                // A reference stands in a wrapper: `styleIdForFill: { assetRef: { key } }`.
                let wraps = matches!(key.as_str(), "guid" | "assetRef");
                let value = written(value, if wraps { under } else { &key }, named);
                out.insert(key, value);
            }
            Value::Object(out)
        }
    }
}

impl FigFile {
    pub fn read(file: &[u8]) -> Result<Self, String> {
        let headers = ["guid", "parentIndex", "type", "phase", "key"]
            .map(|name| name.encode_utf16().collect());
        let headers = vec![(
            "NodeChange".encode_utf16().collect(),
            HeaderValue::Names(headers.to_vec()),
        )];
        // A canvas may stand alone, without the archive around it.
        let (mut canvas, images) = if file.starts_with(b"fig-") {
            (decode_canvas(file, Some(&headers))?, Vec::new())
        } else {
            let entries = read_verified_archive(file, &LIMITS)?;
            let data = find_canvas_data(&entries).ok_or("there is no canvas in it")?;
            let canvas = decode_canvas(data, Some(&headers))?;
            let images = entries.into_iter().filter_map(|(name, data)| {
                Some((
                    name.strip_prefix("images/")
                        .filter(|hash| !hash.is_empty())?
                        .to_owned(),
                    data,
                ))
            });
            (canvas, images.collect())
        };
        let records = std::mem::take(&mut canvas.node_changes);
        let mut found = Self {
            images,
            heads: HashMap::with_capacity(records.len()),
            children: HashMap::new(),
            keys: HashMap::new(),
            shared: HashSet::new(),
            pages: Vec::new(),
            canvas,
        };
        for (at, record) in records.iter().enumerate() {
            let Some(id) = guid(field(record, "guid")) else {
                continue;
            };
            if string(field(record, "phase")).as_deref() == Some("REMOVED") {
                continue;
            }
            let kind = string(field(record, "type")).unwrap_or_default();
            let parent = field(record, "parentIndex").and_then(|p| guid(field(p, "guid")));
            if matches!(
                kind.as_str(),
                "DOCUMENT" | "CANVAS" | "VARIABLE" | "VARIABLE_SET"
            ) {
                found.shared.insert(id);
            }
            if let Some(key) = string(field(record, "key")).filter(|key| !key.is_empty()) {
                found.keys.insert(key, id);
            }
            if let Some(parent) = parent {
                found.children.entry(parent).or_default().push(id);
            }
            if found.heads.insert(id, Head { at, parent, kind }).is_some() {
                return Err("two of its layers have the same id".to_owned());
            }
        }
        found.canvas.node_changes = records;
        let session = found.session(&[])?;
        let shown = session.pages.iter().filter(|page| !page.internal_only);
        found.pages = shown
            .map(|page| (page.id.clone(), page.name.clone()))
            .collect();
        Ok(found)
    }

    /// The ids of the records in `from`, of everything in them, and of all those name in turn,
    /// with the records read whole.
    fn records(&self, from: &[Guid]) -> Result<(Vec<(usize, Value)>, Named), String> {
        let compiled = Compiled::new(&self.canvas.schema, None)?;
        let mut all = Named::default();
        let mut out = Vec::new();
        let mut taken: HashSet<Guid> = HashSet::new();
        let mut opened: HashSet<Guid> = HashSet::new();
        // A record, and whether what it holds comes along.
        let mut left: Vec<(Guid, bool)> = self.shared.iter().map(|id| (*id, false)).collect();
        left.extend(from.iter().map(|id| (*id, true)));
        while let Some((id, whole)) = left.pop() {
            let Some(head) = self.heads.get(&id) else {
                continue;
            };
            if whole && opened.insert(id) {
                left.extend(
                    self.children
                        .get(&id)
                        .into_iter()
                        .flatten()
                        .map(|child| (*child, true)),
                );
            }
            if !taken.insert(id) {
                continue;
            }
            // Every variable is here already.
            let names = !self.shared.contains(&id);
            left.extend(head.parent.map(|parent| (parent, false)));
            let mut named = Named::default();
            for record in
                compiled.wholes(&self.canvas.node_changes[head.at], &self.canvas.data_raw)?
            {
                out.push((head.at, written(record, "", &mut named)));
            }
            if !names {
                continue;
            }
            // Text on a path is set along the outline itself.
            let read = head.kind == "TEXT_PATH";
            all.blobs.extend(
                named
                    .blobs
                    .iter()
                    .map(|(at, needed)| (*at, *needed || read)),
            );
            all.images.extend(named.images);
            let named = named.guids.into_iter().chain(
                named
                    .keys
                    .iter()
                    .filter_map(|key| self.keys.get(key).copied()),
            );
            for other in named {
                let kind = self.heads.get(&other).map_or("", |head| head.kind.as_str());
                left.push((other, !matches!(kind, "CANVAS" | "DOCUMENT")));
            }
        }
        out.sort_by_key(|(at, _)| *at);
        Ok((out, all))
    }

    fn session(&self, pages: &[Guid]) -> Result<Session, String> {
        let (records, named) = self.records(pages)?;
        let mut blobs = vec![Value::Null; self.canvas.blobs.len()];
        for (at, needed) in named.blobs {
            let Some((slot, blob)) = blobs.get_mut(at).zip(self.canvas.blobs.get(at)) else {
                continue;
            };
            if needed || blob.len() <= STAND_IN {
                *slot = bytes(blob);
            } else if slot.is_null() {
                *slot = bytes(&stand_in(at));
            }
        }
        let images = self
            .images
            .iter()
            .filter(|(hash, _)| named.images.contains(hash))
            .cloned()
            .collect();
        let archive = Archive {
            records: records
                .into_iter()
                .map(|(_, record)| record)
                .collect::<Vec<_>>()
                .into(),
            blobs: Value::Array(blobs).into(),
            images,
            fig_kiwi_version: f64::from(self.canvas.fig_kiwi_version),
            fig_schema_deflated: Vec::new(),
            kind: self.canvas.kind.name().to_owned(),
        };
        Session::open(archive, Populate::None)
    }

    /// The layers of a page, and the page's id among them.
    pub fn page(&self, id: &str) -> Result<(Graph, JsString), String> {
        let page = guid_of(id)
            .filter(|_| self.pages.iter().any(|(page, _)| page == id))
            .ok_or("no such page")?;
        let mut session = self.session(&[page])?;
        session.load_page(id)?;
        let shown = session.graph_page_id(id).ok_or("no such page")?;
        let mut graph = session.graph;
        restore(&mut graph, &self.canvas.blobs);
        Ok((graph, shown))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stand_in_brings_back_its_outline_at_the_scale_it_took() {
        let line = |points: [f32; 4]| {
            let mut out = vec![1];
            out.extend(points[..2].iter().flat_map(|n| n.to_le_bytes()));
            out.push(2);
            out.extend(points[2..].iter().flat_map(|n| n.to_le_bytes()));
            out
        };
        let mut blobs = vec![Vec::new(); 70_000];
        blobs[69_999] = line([10.0, 20.0, 30.0, 40.0]);
        let mut held = stand_in(69_999).to_vec();
        assert_eq!(outline_of(&held, &blobs).as_ref(), Some(&blobs[69_999]));
        for (at, scale) in [(1, 0.3_f32), (5, 1.7), (10, 0.3), (14, 1.7)] {
            let n =
                f32::from_le_bytes([held[at], held[at + 1], held[at + 2], held[at + 3]]) * scale;
            held[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        assert_eq!(
            outline_of(&held, &blobs),
            Some(line([10.0 * 0.3, 20.0 * 1.7, 30.0 * 0.3, 40.0 * 1.7]))
        );
        assert_eq!(outline_of(&blobs[69_999], &blobs), None);
    }

    /// Every page read by itself holds the layers the app's reader makes of the whole file.
    #[test]
    fn a_page_read_alone_is_the_page_of_the_whole_file() {
        for name in [
            "slots",
            "component-pages",
            "design-system",
            "ref4-variants",
            "variable-override-precedence",
            "circle-text",
            "gold-preview",
        ] {
            let path = format!(
                "{}/../parity/fixtures/{name}.fig",
                env!("CARGO_MANIFEST_DIR")
            );
            let file = FigFile::read(&std::fs::read(path).expect("a fixture")).expect("opens");
            for (page, _) in &file.pages {
                let mut whole = whole(&file);
                whole.load_page(page).expect("loads");
                let id = whole.graph_page_id(page).expect("the page");
                let expected = layers(&whole.graph, &id);
                let (graph, id) = file.page(page).expect("loads alone");
                let found = layers(&graph, &id);
                assert_eq!(found.len(), expected.len(), "{name} {page}");
                for ((found, drawn), (expected, outlines)) in found.iter().zip(&expected) {
                    assert_eq!(drawn.len(), outlines.len(), "{name} {page}");
                    // A scaled point may differ in its last bit: one factor is rounded once more.
                    let close = drawn
                        .iter()
                        .zip(outlines)
                        .all(|(a, b)| (a - b).abs() <= b.abs() * 1e-6);
                    assert!(close, "{name} {page}: an outline moved");
                    let same = found
                        .bytes()
                        .zip(expected.bytes())
                        .take_while(|(a, b)| a == b)
                        .count();
                    let near = |text: &str| {
                        text.get(same.saturating_sub(120)..(same + 120).min(text.len()))
                            .map(str::to_owned)
                    };
                    assert!(
                        found == expected,
                        "{name} {page}: {:?} is not {:?}",
                        near(found),
                        near(expected)
                    );
                }
            }
        }
    }

    /// The whole canvas as the app opens it: every record, every blob as it stands in the file.
    fn whole(file: &FigFile) -> Session {
        let compiled = Compiled::new(&file.canvas.schema, None).expect("a schema");
        let records = file.canvas.node_changes.iter().flat_map(|head| {
            let whole = compiled
                .wholes(head, &file.canvas.data_raw)
                .expect("a record");
            whole
                .into_iter()
                .map(|record| written(record, "", &mut Named::default()))
                .collect::<Vec<_>>()
        });
        let archive = Archive {
            records: records.collect::<Vec<_>>().into(),
            blobs: file.canvas.blobs.clone().into(),
            images: file.images.clone(),
            fig_kiwi_version: f64::from(file.canvas.fig_kiwi_version),
            fig_schema_deflated: Vec::new(),
            kind: file.canvas.kind.name().to_owned(),
        };
        Session::open(archive, Populate::None).expect("opens")
    }

    /// The layers under a page in their order, without the ids each graph counts for itself, and the
    /// numbers of their outlines.
    fn layers(graph: &Graph, page: &JsString) -> Vec<(String, Vec<f32>)> {
        let mut out = Vec::new();
        let mut left = vec![page.clone()];
        while let Some(id) = left.pop() {
            let mut node = graph.node(&id).expect("a layer").clone();
            let children = node.child_ids.value().cloned().unwrap_or_default();
            left.extend(children.iter().rev().cloned());
            (node.id, node.parent_id, node.child_ids, node.component_id) = Default::default();
            // The records as they came, which only the app's writer of `.fig` reads.
            node.source = Field::default();
            let mut numbers = Vec::new();
            let mut take = |outline: &mut Vec<u8>| {
                let mut at = 0;
                while let Some(command) = outline.get(at) {
                    let points = [0, 1, 1, 2, 3][usize::from(*command)];
                    numbers.push(f32::from(*command));
                    numbers.extend(
                        outline[at + 1..][..points * 8]
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .map(|n| f32::from_le_bytes([n[0], n[1], n[2], n[3]])),
                    );
                    at += 1 + points * 8;
                }
                outline.clear();
            };
            for paths in [&mut node.fill_geometry, &mut node.stroke_geometry] {
                if let Field::Value(paths) = paths {
                    paths
                        .iter_mut()
                        .for_each(|path| take(&mut path.commands_blob));
                }
            }
            if let Field::Value(Some(glyphs)) = &mut node.derived_text_glyphs {
                glyphs
                    .iter_mut()
                    .for_each(|glyph| take(&mut glyph.commands_blob));
            }
            out.push((format!("{node:?}"), numbers));
        }
        out
    }

    /// A zip whose one entry claims to unpack to more than a tab holds is refused by its claim.
    #[test]
    fn a_bomb_is_refused_before_it_is_unpacked() {
        let size = 500 * 1024 * 1024_u32;
        let fields = |numbers: &[(usize, u32)]| -> Vec<u8> {
            numbers
                .iter()
                .flat_map(|(width, n)| n.to_le_bytes()[..*width].to_vec())
                .collect()
        };
        let (name, packed) = (b"canvas.fig", [3, 0]);
        let shared = [
            (2, 20),
            (2, 0),
            (2, 8),
            (4, 0),
            (4, 0),
            (4, 2),
            (4, size),
            (2, 10),
            (2, 0),
        ];
        let mut zip = fields(&[(4, 0x0403_4b50)]);
        zip.extend(fields(&shared));
        zip.extend_from_slice(name);
        zip.extend_from_slice(&packed);
        let start = zip.len() as u32;
        zip.extend(fields(&[(4, 0x0201_4b50), (2, 20)]));
        zip.extend(fields(&shared));
        zip.extend(fields(&[(2, 0), (2, 0), (2, 0), (4, 0), (4, 0)]));
        zip.extend_from_slice(name);
        let length = zip.len() as u32 - start;
        zip.extend(fields(&[
            (4, 0x0605_4b50),
            (2, 0),
            (2, 0),
            (2, 1),
            (2, 1),
            (4, length),
            (4, start),
            (2, 0),
        ]));
        let error = FigFile::read(&zip).err().expect("refused");
        assert!(error.contains("419430400"), "{error}");
    }

    #[test]
    fn a_component_that_holds_itself_ends() {
        let id: Guid = (1, 2);
        let head = Head {
            at: 0,
            parent: Some(id),
            kind: "SYMBOL".to_owned(),
        };
        let mut file = FigFile::read(
            &std::fs::read(format!(
                "{}/../parity/fixtures/slots.fig",
                env!("CARGO_MANIFEST_DIR")
            ))
            .expect("a fixture"),
        )
        .expect("opens");
        file.heads.insert(id, head);
        file.children.insert(id, vec![id]);
        assert!(file.records(&[id]).is_ok());
    }
}
