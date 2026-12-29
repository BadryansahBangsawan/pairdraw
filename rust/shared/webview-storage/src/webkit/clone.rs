//! A record's value: JavaScriptCore's wire format of the structured clone algorithm
//! (`StructuredCloneTags.h`, `CloneDeserializerBase.h`), as far as the app stored it.
//!
//! A value is a graph: a page can store the same object twice, and the second time the format only
//! names the first. So it is read into nodes, of which a tree is made, within a budget: a few bytes
//! that name each other could otherwise stand for more than fits in memory.

use std::collections::HashMap;
use std::fs;
use std::ops::Range;
use std::path::PathBuf;

use super::bytes::{Reader, cut_short};
use crate::{Bytes, ReadError, Value};

/// Objects within objects. Far deeper than anything the app stored, and shallow enough for a stack.
const DEEPEST: usize = 256;
/// The newest version this was read from the source of.
const NEWEST: Version = (17, 0);

const TERMINATOR: u32 = 0xffff_ffff;
const STRING_POOL: u32 = 0xffff_fffe;
const NAMED_MEMBERS: u32 = 0xffff_fffd;
const LATIN1: u32 = 0x8000_0000;
/// The length of a view that is as long as its buffer happens to be.
const AUTO_LENGTH: u64 = u64::MAX;

const NON_MAP_PROPERTIES: u8 = 31;
const NON_SET_PROPERTIES: u8 = 32;

/// Major, minor.
type Version = (u32, u32);

/// The files beside the database that hold its blobs.
pub struct Blobs {
    pub folder: PathBuf,
    /// The file's name by the address a value gives.
    pub names: HashMap<String, String>,
}

pub fn read(data: &[u8], blobs: &Blobs) -> Result<Value, ReadError> {
    let mut reader = Reader::new(data);
    let version = reader.u32()?;
    let version = (version & 0x00ff_ffff, version >> 24);
    let attempt = |version| Graph::read(data, version);
    let graph = match version {
        // Two builds of WebKit wrote arrays in the way of the next version under this number.
        (12, 0) | (14, 0) => {
            let next = if version.0 == 12 { (12, 1) } else { (15, 0) };
            match attempt(version) {
                Ok(graph) if graph.complete => graph,
                first => match attempt(next) {
                    Ok(graph) if graph.complete => graph,
                    _ => first?,
                },
            }
        }
        // The app may have run with a WebKit newer than this. The parts it used have not changed
        // since the first versions, but only an exact fit shows that they still have not.
        (major, _) if major > NEWEST.0 => match attempt(NEWEST) {
            Ok(graph) if graph.complete => graph,
            _ => {
                return Err(ReadError::new(format!(
                    "the value is in version {major} of its format, which is not known"
                )));
            }
        },
        (0, _) => return Err(ReadError::new("the value has no version")),
        version => attempt(version)?,
    };
    let mut tree = Tree {
        graph: &graph,
        data,
        blobs,
        open: vec![false; graph.nodes.len()],
        budget: data.len().saturating_mul(8).saturating_add(64 << 20),
    };
    tree.value(graph.top, 0)
}

/// The number of a node.
type Id = usize;
/// The number of a string.
type Text = usize;

enum Node {
    Plain(Value),
    Text(Text),
    Array {
        length: u32,
        items: Vec<(u32, Id)>,
    },
    Object(Vec<(Text, Id)>),
    Map(Vec<(Id, Id)>),
    Set(Vec<Id>),
    Buffer(Range<usize>),
    View {
        buffer: Id,
        offset: u64,
        length: u64,
    },
    /// The size is not said for a `File`.
    Blob {
        url: Text,
        size: Option<u64>,
    },
}

struct Graph {
    nodes: Vec<Node>,
    texts: Vec<String>,
    top: Id,
    /// Whether nothing was left over.
    complete: bool,
}

impl Graph {
    fn read(data: &[u8], version: Version) -> Result<Self, ReadError> {
        let mut reader = Reader::new(data);
        reader.u32()?;
        let mut parser = Parser {
            reader,
            version,
            nodes: Vec::new(),
            texts: Vec::new(),
            objects: Vec::new(),
        };
        let top = parser.value(0)?;
        Ok(Self {
            top,
            complete: parser.reader.is_empty(),
            nodes: parser.nodes,
            texts: parser.texts,
        })
    }
}

struct Parser<'a> {
    reader: Reader<'a>,
    version: Version,
    nodes: Vec<Node>,
    /// Every string so far, which a later one can name.
    texts: Vec<String>,
    /// Every object so far, which a later value can name.
    objects: Vec<Id>,
}

impl Parser<'_> {
    fn node(&mut self, node: Node) -> Id {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    /// A node a later value can name.
    fn object(&mut self, node: Node) -> Id {
        let id = self.node(node);
        self.objects.push(id);
        id
    }

    fn replace(&mut self, id: Id, node: Node) {
        if let Some(place) = self.nodes.get_mut(id) {
            *place = node;
        }
    }

    fn value(&mut self, depth: usize) -> Result<Id, ReadError> {
        if depth > DEEPEST {
            return Err(ReadError::new("the value is nested too deep"));
        }
        let tag = self.reader.u8()?;
        let plain = match tag {
            1 => return self.array(depth),
            2 => {
                let id = self.object(Node::Object(Vec::new()));
                let members = self.members(depth)?;
                self.replace(id, Node::Object(members));
                return Ok(id);
            }
            3 => Value::Undefined,
            4 => Value::Null,
            5 => Value::Number(f64::from(self.reader.u32()?.cast_signed())),
            6 => Value::Number(0.0),
            7 => Value::Number(1.0),
            8 => Value::Bool(false),
            9 => Value::Bool(true),
            10 => Value::Number(self.reader.f64()?),
            11 => Value::Date(self.reader.f64()?),
            12 => {
                // The path it was picked from, which may be anything by now.
                self.text()?;
                let url = self.text()?;
                self.text()?;
                self.text()?;
                if self.version.0 > 6 {
                    self.reader.f64()?;
                }
                return Ok(self.node(Node::Blob { url, size: None }));
            }
            15 => {
                let url = self.text()?;
                self.text()?;
                let size = Some(self.reader.u64()?);
                if self.version.0 >= 11 {
                    self.reader.u64()?;
                }
                return Ok(self.node(Node::Blob { url, size }));
            }
            16 => {
                let text = self.text()?;
                return Ok(self.node(Node::Text(text)));
            }
            17 => Value::String(String::new()),
            19 => return self.named_object(),
            21 => {
                let length = self.size()?;
                let range = self.reader.range(length)?;
                return Ok(self.object(Node::Buffer(range)));
            }
            22 => return self.view(depth),
            24 => return Ok(self.object(Node::Plain(Value::Bool(true)))),
            25 => return Ok(self.object(Node::Plain(Value::Bool(false)))),
            26 => {
                let text = self.text()?;
                return Ok(self.object(Node::Text(text)));
            }
            27 => return Ok(self.object(Node::Plain(Value::String(String::new())))),
            28 => {
                let number = self.reader.f64()?;
                return Ok(self.object(Node::Plain(Value::Number(number))));
            }
            29 => {
                let id = self.object(Node::Set(Vec::new()));
                let mut items = Vec::new();
                while !self.ends(NON_SET_PROPERTIES) {
                    items.push(self.value(depth + 1)?);
                }
                self.members(depth)?;
                self.replace(id, Node::Set(items));
                return Ok(id);
            }
            30 => {
                let id = self.object(Node::Map(Vec::new()));
                let mut entries = Vec::new();
                while !self.ends(NON_MAP_PROPERTIES) {
                    entries.push((self.value(depth + 1)?, self.value(depth + 1)?));
                }
                self.members(depth)?;
                self.replace(id, Node::Map(entries));
                return Ok(id);
            }
            54 => {
                let length = self.reader.u64()?;
                self.reader.u64()?;
                let range = self.reader.range(length)?;
                return Ok(self.object(Node::Buffer(range)));
            }
            _ => {
                return Err(ReadError::new(format!(
                    "the value holds something of kind {tag}, which is not known"
                )));
            }
        };
        Ok(self.node(Node::Plain(plain)))
    }

    /// Whether a map's or set's entries end here. Then `tag` is skipped.
    fn ends(&mut self, tag: u8) -> bool {
        self.reader.peek() == Some(tag) && self.reader.u8().is_ok()
    }

    /// Lengths of binary data had 32 bits at first.
    fn size(&mut self) -> Result<u64, ReadError> {
        if self.version.0 < 10 {
            self.reader.u32().map(u64::from)
        } else {
            self.reader.u64()
        }
    }

    /// An array: its length and the items it has by their index, then members that have a name,
    /// which the app never set and are left out.
    fn array(&mut self, depth: usize) -> Result<Id, ReadError> {
        let length = self.reader.u32()?;
        let id = self.object(Node::Array {
            length,
            items: Vec::new(),
        });
        let mut items = Vec::new();
        let newer = self.version.0 >= 15 || self.version == (12, 1);
        loop {
            let mut index = self.reader.u32()?;
            if newer && index == TERMINATOR {
                index = self.reader.u32()?;
            }
            match index {
                TERMINATOR => break,
                NAMED_MEMBERS => {
                    self.members(depth)?;
                    break;
                }
                index if index < length => items.push((index, self.value(depth + 1)?)),
                _ => return Err(ReadError::new("an item is beyond its array")),
            }
        }
        self.replace(id, Node::Array { length, items });
        Ok(id)
    }

    fn members(&mut self, depth: usize) -> Result<Vec<(Text, Id)>, ReadError> {
        let mut members = Vec::new();
        while let Some(name) = self.text_or_end()? {
            members.push((name, self.value(depth + 1)?));
        }
        Ok(members)
    }

    fn view(&mut self, depth: usize) -> Result<Id, ReadError> {
        let size: u64 = match self.reader.u8()? {
            0..=3 => 1,
            4 | 5 | 12 => 2,
            6..=8 => 4,
            9..=11 => 8,
            kind => {
                return Err(ReadError::new(format!(
                    "an array of kind {kind} is not known"
                )));
            }
        };
        let offset = self.size()?;
        let length = self.size()?;
        if length != AUTO_LENGTH && !length.is_multiple_of(size) {
            return Err(ReadError::new("a typed array ends within an item"));
        }
        let buffer = self.value(depth + 1)?;
        Ok(self.object(Node::View {
            buffer,
            offset,
            length,
        }))
    }

    /// An object that was there before, by its number.
    fn named_object(&mut self) -> Result<Id, ReadError> {
        let number = self.number(self.objects.len())?;
        self.objects
            .get(number)
            .copied()
            .ok_or_else(|| ReadError::new("the value names an object it does not hold"))
    }

    /// A number in as many bytes as one below `count` needs.
    fn number(&mut self, count: usize) -> Result<usize, ReadError> {
        Ok(match count {
            0..=0xff => usize::from(self.reader.u8()?),
            0x100..=0xffff => usize::from(self.reader.u16()?),
            _ => self.reader.u32()? as usize,
        })
    }

    fn text(&mut self) -> Result<Text, ReadError> {
        self.text_or_end()?
            .ok_or_else(|| ReadError::new("a text is missing"))
    }

    /// A string, or none where a terminator stands in its place.
    fn text_or_end(&mut self) -> Result<Option<Text>, ReadError> {
        match self.reader.u32()? {
            TERMINATOR => Ok(None),
            STRING_POOL => {
                let number = self.number(self.texts.len())?;
                if number < self.texts.len() {
                    Ok(Some(number))
                } else {
                    Err(ReadError::new(
                        "the value names a text it does not hold".to_owned(),
                    ))
                }
            }
            length => {
                let text = self.reader.text(length & !LATIN1, length & LATIN1 != 0)?;
                self.texts.push(text);
                Ok(Some(self.texts.len() - 1))
            }
        }
    }
}

struct Tree<'a> {
    graph: &'a Graph,
    data: &'a [u8],
    blobs: &'a Blobs,
    /// The objects the current one is within.
    open: Vec<bool>,
    /// How many bytes the tree may still take.
    budget: usize,
}

impl Tree<'_> {
    fn spend(&mut self, bytes: usize) -> Result<(), ReadError> {
        self.budget = self
            .budget
            .checked_sub(bytes)
            .ok_or_else(|| ReadError::new("the value is too large when written out"))?;
        Ok(())
    }

    fn text(&mut self, text: Text) -> Result<String, ReadError> {
        let text = self.graph.texts.get(text).ok_or_else(cut_short)?;
        self.spend(text.len())?;
        Ok(text.clone())
    }

    fn value(&mut self, id: Id, depth: usize) -> Result<Value, ReadError> {
        self.spend(size_of::<Value>())?;
        if depth > DEEPEST {
            return Err(ReadError::new("the value is nested too deep"));
        }
        let graph = self.graph;
        let node = graph.nodes.get(id).ok_or_else(cut_short)?;
        self.set_open(id, true)?;
        let value = match node {
            Node::Plain(value) => value.clone(),
            Node::Text(text) => Value::String(self.text(*text)?),
            Node::Array { length, items } => {
                let length = *length as usize;
                self.spend(length.saturating_mul(size_of::<Value>()))?;
                let mut array = vec![Value::Undefined; length];
                for (index, item) in items {
                    let item = self.value(*item, depth + 1)?;
                    if let Some(place) = array.get_mut(*index as usize) {
                        *place = item;
                    }
                }
                Value::Array(array)
            }
            Node::Set(items) => Value::Array(
                items
                    .iter()
                    .map(|item| self.value(*item, depth + 1))
                    .collect::<Result<_, _>>()?,
            ),
            Node::Object(members) => Value::Object(
                members
                    .iter()
                    .map(|(name, member)| {
                        self.spend(size_of::<String>())?;
                        let name = self.text(*name)?;
                        self.value(*member, depth + 1).map(|value| (name, value))
                    })
                    .collect::<Result<_, _>>()?,
            ),
            Node::Map(entries) => Value::Map(
                entries
                    .iter()
                    .map(|(key, value)| {
                        let key = self.value(*key, depth + 1)?;
                        self.value(*value, depth + 1).map(|value| (key, value))
                    })
                    .collect::<Result<_, _>>()?,
            ),
            Node::Buffer(range) => self.inline(range.clone())?,
            Node::View {
                buffer,
                offset,
                length,
            } => {
                let range = graph.view(*buffer, *offset, *length)?;
                self.inline(range)?
            }
            Node::Blob { url, size } => self.blob(*url, *size)?,
        };
        self.set_open(id, false)?;
        Ok(value)
    }

    /// An object within itself has no tree. The app stores none.
    fn set_open(&mut self, id: Id, open: bool) -> Result<(), ReadError> {
        let state = self.open.get_mut(id).ok_or_else(cut_short)?;
        if open && *state {
            return Err(ReadError::new("an object is within itself"));
        }
        *state = open;
        Ok(())
    }

    fn inline(&mut self, range: Range<usize>) -> Result<Value, ReadError> {
        self.spend(range.len())?;
        let bytes = self.data.get(range).ok_or_else(cut_short)?;
        Ok(Value::Bytes(Bytes::Inline(bytes.to_vec())))
    }

    fn blob(&mut self, url: Text, size: Option<u64>) -> Result<Value, ReadError> {
        let missing = || ReadError::new("the file of a binary value is not known");
        let url = self.graph.texts.get(url).ok_or_else(missing)?;
        let name = self.blobs.names.get(url).ok_or_else(missing)?;
        // `<number>.blob`, beside the database. Nothing else, so that it cannot lead elsewhere.
        if !name
            .strip_suffix(".blob")
            .is_some_and(|number| number.bytes().all(|byte| byte.is_ascii_digit()))
        {
            return Err(ReadError::new(format!("{name} is not the name of a blob")));
        }
        let path = self.blobs.folder.join(name);
        let length = fs::metadata(&path)
            .map_err(|error| crate::sqlite::failed(&path, &error))?
            .len();
        match size {
            // Cut short, or not the blob that was stored: a document must not pass for whole.
            Some(size) if size != length => Err(ReadError::new(format!(
                "{} has {length} bytes instead of {size}",
                path.display()
            ))),
            _ => Ok(Value::Bytes(Bytes::File { path, length })),
        }
    }
}

impl Graph {
    /// The bytes of the input a typed array shows.
    fn view(&self, buffer: Id, offset: u64, length: u64) -> Result<Range<usize>, ReadError> {
        let outside = || ReadError::new("a typed array is outside its buffer");
        let Some(Node::Buffer(range)) = self.nodes.get(buffer) else {
            return Err(outside());
        };
        let start = usize::try_from(offset)
            .ok()
            .and_then(|offset| range.start.checked_add(offset))
            .filter(|start| *start <= range.end)
            .ok_or_else(outside)?;
        let end = match length {
            AUTO_LENGTH => range.end,
            length => usize::try_from(length)
                .ok()
                .and_then(|length| start.checked_add(length))
                .filter(|end| *end <= range.end)
                .ok_or_else(outside)?,
        };
        Ok(start..end)
    }
}

#[cfg(test)]
mod tests {
    //! What the WebKit at hand no longer writes, put together from its source.
    use super::*;

    fn read_parts(version: u32, parts: &[&[u8]]) -> Result<Value, ReadError> {
        let data = [&version.to_le_bytes()[..], &parts.concat()].concat();
        let blobs = Blobs {
            folder: PathBuf::new(),
            names: HashMap::new(),
        };
        read(&data, &blobs)
    }

    const ENDS: [u8; 4] = [0xff; 4];
    const NAMED: [u8; 4] = [0xfd, 0xff, 0xff, 0xff];

    /// The member `a` with `value`.
    fn member(value: &[u8]) -> Vec<u8> {
        [&[1, 0, 0, 0x80, b'a'], value].concat()
    }

    fn a(value: Value) -> Value {
        Value::Object(vec![("a".to_owned(), value)])
    }

    #[test]
    fn older_binary_data_has_short_lengths() {
        let buffer: &[u8] = &[21, 3, 0, 0, 0, 7, 8, 9];
        let view = [&[22, 2, 1, 0, 0, 0, 2, 0, 0, 0], buffer].concat();
        for (value, expected) in [(buffer, vec![7, 8, 9]), (&view, vec![8, 9])] {
            assert_eq!(
                read_parts(9, &[value]),
                Ok(Value::Bytes(Bytes::Inline(expected)))
            );
        }
    }

    #[test]
    fn arrays_end_in_two_ways() {
        let array = Value::Array(vec![Value::Null]);
        let start: &[u8] = &[1, 1, 0, 0, 0, 0, 0, 0, 0, 4];
        let older = [start, &ENDS].concat();
        let older_named = [start, &NAMED, &member(&[3]), &ENDS].concat();
        let newer = [start, &ENDS, &ENDS].concat();
        let newer_named = [start, &ENDS, &NAMED, &member(&[3]), &ENDS].concat();
        // Under 12.0 and 14.0 both are found.
        let both = [12, 14];
        let twelve_one = 1 << 24 | 12;
        for (versions, value) in [
            (&[6, 11, 13, 12, 14][..], [older, older_named]),
            (
                &[15, 16, 17, twelve_one, both[0], both[1]],
                [newer, newer_named],
            ),
        ] {
            for version in versions {
                for value in &value {
                    let object = [&[2], &member(value)[..], &ENDS].concat();
                    assert_eq!(
                        read_parts(*version, &[&object]),
                        Ok(a(array.clone())),
                        "version {version}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_newer_version_only_when_it_fits() {
        let object = [&[2], &member(&[8])[..], &ENDS].concat();
        assert_eq!(read_parts(99, &[&object]), Ok(a(Value::Bool(false))));
        assert!(read_parts(99, &[&object, &[0]]).is_err());
        assert!(read_parts(0, &[&object]).is_err());
    }

    #[test]
    fn few_bytes_for_very_much() {
        // An array of 4 billion items, of which there are none.
        assert!(read_parts(17, &[&[1], &[0xfe, 0xff, 0xff, 0xff], &ENDS, &ENDS]).is_err());
        // Text and binary data that say they are huge.
        assert!(read_parts(17, &[&[16, 0xfc, 0xff, 0xff, 0xff]]).is_err());
        assert!(read_parts(17, &[&[21], &[0xff; 8]]).is_err());
        // Each object holds the next, and then names it 200 times more.
        let mut data = Vec::new();
        let levels = 20;
        for level in 0..levels {
            data.push(2);
            data.extend(member(&[]));
            if level == levels - 1 {
                data.push(3);
            }
        }
        for level in (0..levels).rev() {
            if level < levels - 1 {
                for _ in 0..200 {
                    data.extend(member(&[19, level + 1]));
                }
            }
            data.extend(ENDS);
        }
        let error = read_parts(17, &[&data]).unwrap_err();
        assert!(error.why.contains("too large"), "{error}");
    }

    #[test]
    fn deep_nesting() {
        let nested = |depth: usize| {
            let mut data = member(&[2]).repeat(depth);
            data.extend(ENDS.repeat(depth + 1));
            read_parts(17, &[&[2], &data])
        };
        assert!(nested(200).is_ok());
        assert!(nested(300).is_err());
        assert!(nested(1_000_000).is_err());
        assert!(read_parts(17, &[&[30].repeat(1_000_000)]).is_err());
    }
}
