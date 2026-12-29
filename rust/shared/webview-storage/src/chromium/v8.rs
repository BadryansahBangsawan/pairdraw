//! Values as V8's `ValueSerializer` writes them (`src/objects/value-serializer.cc`).

use super::cursor::Cursor;
use super::error;
use crate::{Bytes, ReadError, Value};

/// The newest format V8 has; it promises to read every older one.
const LATEST: u64 = 16;
/// Objects inside objects, far more than the app stored. Each takes about 1 KB of stack (5 KB without
/// optimization), and a thread on Windows has 1 MB.
const DEEPEST: usize = 300;
/// What a value may take in memory beyond the bytes it is written in. An object that appears in
/// several places is written once and becomes a copy in each of them, so a few bytes can stand for
/// very many.
const COPIES: usize = 256 << 20;

/// Reads the objects of the embedder, which V8 leaves to it.
pub type Host<'a> = &'a dyn Fn(&mut Cursor<'_>) -> Result<Value, ReadError>;

pub fn read(data: &[u8], host: Host<'_>) -> Result<Value, ReadError> {
    let mut input = Cursor::new(data);
    let mut version = 0;
    if input.peek() == Some(tag::VERSION) {
        input.byte()?;
        version = input.varint()?;
    }
    if version > LATEST {
        return error(format!("the value format V8 {version} is not supported"));
    }
    let mut reader = Reader {
        input,
        version,
        host,
        objects: Vec::new(),
        next: 0,
        depth: 0,
        left: data.len().saturating_mul(64).saturating_add(COPIES),
    };
    match reader.any()? {
        Parsed::Value(value) => Ok(value),
        Parsed::Buffer(bytes) => reader.bytes(bytes),
    }
}

mod tag {
    pub const VERSION: u8 = 0xff;
    pub const PADDING: u8 = 0;
    pub const VERIFY_OBJECT_COUNT: u8 = b'?';
    pub const HOLE: u8 = b'-';
    pub const UNDEFINED: u8 = b'_';
    pub const NULL: u8 = b'0';
    pub const TRUE: u8 = b'T';
    pub const FALSE: u8 = b'F';
    pub const INT32: u8 = b'I';
    pub const UINT32: u8 = b'U';
    pub const DOUBLE: u8 = b'N';
    pub const UTF8_STRING: u8 = b'S';
    pub const ONE_BYTE_STRING: u8 = b'"';
    pub const TWO_BYTE_STRING: u8 = b'c';
    pub const REFERENCE: u8 = b'^';
    pub const OBJECT: u8 = b'o';
    pub const OBJECT_END: u8 = b'{';
    pub const SPARSE_ARRAY: u8 = b'a';
    pub const SPARSE_ARRAY_END: u8 = b'@';
    pub const DENSE_ARRAY: u8 = b'A';
    pub const DENSE_ARRAY_END: u8 = b'$';
    pub const DATE: u8 = b'D';
    pub const TRUE_OBJECT: u8 = b'y';
    pub const FALSE_OBJECT: u8 = b'x';
    pub const NUMBER_OBJECT: u8 = b'n';
    pub const STRING_OBJECT: u8 = b's';
    pub const MAP: u8 = b';';
    pub const MAP_END: u8 = b':';
    pub const SET: u8 = b'\'';
    pub const SET_END: u8 = b',';
    pub const ARRAY_BUFFER: u8 = b'B';
    pub const IMMUTABLE_ARRAY_BUFFER: u8 = b'C';
    pub const RESIZABLE_ARRAY_BUFFER: u8 = b'~';
    pub const ARRAY_BUFFER_VIEW: u8 = b'V';
    pub const HOST_OBJECT: u8 = b'\\';
}

/// A value, or a buffer that a view behind it may show a part of.
enum Parsed<'a> {
    Value(Value),
    Buffer(&'a [u8]),
}

/// Where an object lies in the data, so that a later reference to it can be read from there.
#[derive(Clone, Copy)]
struct Object<'a> {
    input: Cursor<'a>,
    /// The number of the first object there. A view's is that of its buffer.
    first: usize,
    /// Whether this is the buffer itself, without the view that follows it.
    buffer: bool,
}

struct Reader<'a> {
    input: Cursor<'a>,
    version: u64,
    host: Host<'a>,
    objects: Vec<Object<'a>>,
    next: usize,
    depth: usize,
    left: usize,
}

impl<'a> Reader<'a> {
    fn value(&mut self) -> Result<Value, ReadError> {
        match self.any()? {
            Parsed::Value(value) => Ok(value),
            Parsed::Buffer(bytes) => self.bytes(bytes),
        }
    }

    /// The next value with the view of a buffer applied.
    fn any(&mut self) -> Result<Parsed<'a>, ReadError> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return error("a value is nested too deeply, or contains itself");
        }
        self.charge(size_of::<Value>())?;
        let start = (self.input, self.next);
        let mut parsed = self.single()?;
        if let Parsed::Buffer(buffer) = parsed
            && self.peek_tag() == Some(tag::ARRAY_BUFFER_VIEW)
        {
            self.tag()?;
            self.object(start, false);
            let shown = self.view(buffer)?;
            parsed = Parsed::Value(self.bytes(shown)?);
        }
        self.depth -= 1;
        Ok(parsed)
    }

    fn single(&mut self) -> Result<Parsed<'a>, ReadError> {
        let start = (self.input, self.next);
        let tag = self.tag()?;
        if matches!(
            tag,
            tag::ARRAY_BUFFER | tag::IMMUTABLE_ARRAY_BUFFER | tag::RESIZABLE_ARRAY_BUFFER
        ) {
            self.object(start, true);
            let length = self.input.length()?;
            if tag == tag::RESIZABLE_ARRAY_BUFFER {
                self.input.varint()?;
            }
            return Ok(Parsed::Buffer(self.input.take(length)?));
        }
        if tag == tag::REFERENCE {
            return self.reference();
        }
        self.plain(tag, start).map(Parsed::Value)
    }

    fn plain(&mut self, tag: u8, start: (Cursor<'a>, usize)) -> Result<Value, ReadError> {
        Ok(match tag {
            tag::VERIFY_OBJECT_COUNT => {
                self.input.varint()?;
                self.value()?
            }
            tag::UNDEFINED => Value::Undefined,
            tag::NULL => Value::Null,
            tag::TRUE => Value::Bool(true),
            tag::FALSE => Value::Bool(false),
            tag::INT32 | tag::UINT32 | tag::DOUBLE => Value::Number(self.number(tag)?),
            tag::UTF8_STRING | tag::ONE_BYTE_STRING | tag::TWO_BYTE_STRING => {
                Value::String(self.string(tag)?)
            }
            tag::DATE => {
                self.object(start, false);
                Value::Date(f64::from_le_bytes(self.input.array()?))
            }
            tag::TRUE_OBJECT | tag::FALSE_OBJECT => {
                self.object(start, false);
                Value::Bool(tag == tag::TRUE_OBJECT)
            }
            tag::NUMBER_OBJECT => {
                self.object(start, false);
                Value::Number(self.number(tag::DOUBLE)?)
            }
            tag::STRING_OBJECT => {
                self.object(start, false);
                let tag = self.tag()?;
                Value::String(self.string(tag)?)
            }
            tag::OBJECT => {
                self.object(start, false);
                Value::Object(self.properties(tag::OBJECT_END, 1)?)
            }
            tag::DENSE_ARRAY => {
                self.object(start, false);
                self.dense_array()?
            }
            tag::SPARSE_ARRAY => {
                self.object(start, false);
                self.sparse_array()?
            }
            tag::MAP => {
                self.object(start, false);
                self.map()?
            }
            tag::SET => {
                self.object(start, false);
                let items = self.until(tag::SET_END)?;
                self.count(items.len())?;
                Value::Array(items)
            }
            tag::HOST_OBJECT => {
                self.object(start, false);
                (self.host)(&mut self.input)?
            }
            other => {
                return error(format!(
                    "a value of the kind {:?} is not supported",
                    char::from(other)
                ));
            }
        })
    }

    /// Remembers the object that starts at `start` under the next number.
    fn object(&mut self, (input, first): (Cursor<'a>, usize), buffer: bool) {
        // An object that is read again through a reference is known already.
        if self.next == self.objects.len() {
            self.objects.push(Object {
                input,
                first,
                buffer,
            });
        }
        self.next += 1;
    }

    /// Reads the object a reference names once more, from where it lies.
    fn reference(&mut self) -> Result<Parsed<'a>, ReadError> {
        let number = self.input.length()?;
        let Some(object) = self.objects.get(number).copied() else {
            return error("a value refers to an object that is not there");
        };
        let after = (self.input, self.next);
        (self.input, self.next) = (object.input, object.first);
        self.depth += 1;
        let parsed = if object.buffer {
            self.single()
        } else {
            self.any()
        }?;
        self.depth -= 1;
        (self.input, self.next) = after;
        Ok(parsed)
    }

    fn number(&mut self, tag: u8) -> Result<f64, ReadError> {
        Ok(match tag {
            tag::INT32 => {
                let zigzag = self.input.varint()? as u32;
                f64::from((zigzag >> 1) as i32 ^ -((zigzag & 1) as i32))
            }
            tag::UINT32 => f64::from(self.input.varint()? as u32),
            _ => f64::from_le_bytes(self.input.array()?),
        })
    }

    fn string(&mut self, tag: u8) -> Result<String, ReadError> {
        let bytes = self.input.prefixed()?;
        self.charge(bytes.len())?;
        match tag {
            tag::ONE_BYTE_STRING => Ok(latin1(bytes)),
            tag::TWO_BYTE_STRING => utf16(bytes, u16::from_le_bytes),
            tag::UTF8_STRING => Ok(String::from_utf8_lossy(bytes).into_owned()),
            _ => error("a string is missing"),
        }
    }

    fn dense_array(&mut self) -> Result<Value, ReadError> {
        let length = self.input.length()?;
        // Every item takes a byte at least.
        if length > self.input.rest().len() {
            return error("an array is longer than its data");
        }
        let mut items = Vec::new();
        for _ in 0..length {
            items.push(if self.peek_tag() == Some(tag::HOLE) {
                self.tag()?;
                self.charge(size_of::<Value>())?;
                Value::Undefined
            } else {
                self.value()?
            });
        }
        // Named properties of an array, which `Value` has no place for and the app never set.
        self.properties(tag::DENSE_ARRAY_END, 2)?;
        Ok(Value::Array(items))
    }

    fn sparse_array(&mut self) -> Result<Value, ReadError> {
        let length = self.input.length()?;
        self.charge(length.saturating_mul(size_of::<Value>()))?;
        let mut items = vec![Value::Undefined; length];
        for (name, value) in self.properties(tag::SPARSE_ARRAY_END, 2)? {
            if let Some(item) = name
                .parse()
                .ok()
                .and_then(|index: usize| items.get_mut(index))
            {
                *item = value;
            }
        }
        Ok(Value::Array(items))
    }

    fn map(&mut self) -> Result<Value, ReadError> {
        let mut entries = Vec::new();
        while self.peek_tag() != Some(tag::MAP_END) {
            let key = self.value()?;
            entries.push((key, self.value()?));
        }
        self.tag()?;
        self.count(entries.len().saturating_mul(2))?;
        Ok(Value::Map(entries))
    }

    fn until(&mut self, end: u8) -> Result<Vec<Value>, ReadError> {
        let mut items = Vec::new();
        while self.peek_tag() != Some(end) {
            items.push(self.value()?);
        }
        self.tag()?;
        Ok(items)
    }

    /// Names and values up to `end`, behind which come `counts` numbers, how many there are first.
    fn properties(&mut self, end: u8, counts: usize) -> Result<Vec<(String, Value)>, ReadError> {
        let mut members = Vec::new();
        while self.peek_tag() != Some(end) {
            let name = match self.tag()? {
                tag @ (tag::INT32 | tag::UINT32 | tag::DOUBLE) => self.number(tag)?.to_string(),
                tag => self.string(tag)?,
            };
            members.push((name, self.value()?));
        }
        self.tag()?;
        self.count(members.len())?;
        for _ in 1..counts {
            self.input.varint()?;
        }
        Ok(members)
    }

    fn count(&mut self, there: usize) -> Result<(), ReadError> {
        if self.input.length()? == there {
            Ok(())
        } else {
            error("an object does not hold as much as it says")
        }
    }

    /// The part of `buffer` that a view shows.
    fn view(&mut self, buffer: &'a [u8]) -> Result<&'a [u8], ReadError> {
        self.input.byte()?;
        let offset = self.input.length()?;
        let length = self.input.length()?;
        if self.version >= 14 {
            self.input.varint()?;
        }
        let mut shown = Cursor::new(buffer);
        shown.take(offset)?;
        shown.take(length)
    }

    fn bytes(&mut self, bytes: &[u8]) -> Result<Value, ReadError> {
        self.charge(bytes.len())?;
        Ok(Value::Bytes(Bytes::Inline(bytes.to_vec())))
    }

    fn charge(&mut self, bytes: usize) -> Result<(), ReadError> {
        match self.left.checked_sub(bytes) {
            Some(left) => {
                self.left = left;
                Ok(())
            }
            None => error("a value is larger than its data allows"),
        }
    }

    fn peek_tag(&self) -> Option<u8> {
        let padded = self.input.rest().iter().copied();
        padded.into_iter().find(|tag| *tag != tag::PADDING)
    }

    fn tag(&mut self) -> Result<u8, ReadError> {
        loop {
            let tag = self.input.byte()?;
            if tag != tag::PADDING {
                return Ok(tag);
            }
        }
    }
}

pub fn latin1(bytes: &[u8]) -> String {
    bytes.iter().copied().map(char::from).collect()
}

/// Half a surrogate pair, which a page can store and a `String` cannot hold, becomes U+FFFD.
pub fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Result<String, ReadError> {
    let (units, []) = bytes.as_chunks::<2>() else {
        return error("a string ends within a character");
    };
    Ok(char::decode_utf16(units.iter().map(|bytes| unit(*bytes)))
        .map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::{DEEPEST, read};
    use crate::{Bytes, ReadError, Value};

    fn parse(data: &[u8]) -> Result<Value, ReadError> {
        read(data, &|_| Err(ReadError::new(String::new())))
    }

    #[test]
    fn a_value_that_contains_itself_is_an_error() {
        // `value = {a: value}`
        assert!(parse(b"\xff\x0fo\"\x01a^\x00{\x01").is_err());
        // `map.set(1, map)`
        assert!(parse(b"\xff\x0f;I\x02^\x00:\x02").is_err());
    }

    #[test]
    fn a_deep_value_is_read_or_refused_within_a_small_stack() {
        let nested = |depth: usize| {
            let mut data = b"\xff\x0f".to_vec();
            data.extend(b"A\x01".repeat(depth));
            data.push(b'0');
            data.extend(b"$\x00\x01".repeat(depth));
            data
        };
        assert!(parse(&nested(DEEPEST - 1)).is_ok());
        assert!(parse(&nested(DEEPEST)).is_err());
        assert!(parse(&nested(1_000_000)).is_err());
    }

    /// Thirty levels of `[inner, inner]` are 200 bytes, and 2^30 values.
    #[test]
    fn references_cannot_multiply_without_end() {
        let mut data = b"\xff\x0fA\x1e".to_vec();
        data.extend(b"A\x00$\x00\x00");
        for level in 1..30 {
            data.extend([b'A', 2, b'^', level, b'^', level, b'$', 0, 2]);
        }
        data.extend([b'$', 0, 30]);
        assert!(parse(&data).is_err());
        assert!(parse(b"\xff\x0fa\xff\xff\xff\xff\x0f@\x00\x00").is_err());
    }

    #[test]
    fn a_buffer_and_its_view_are_two_objects() {
        // `[view, buffer, view]`, the view showing the bytes 1 and 2 of three.
        let data = b"\xff\x0fA\x03B\x03\x01\x02\x03VB\x01\x02\x00^\x01^\x02$\x00\x03";
        let bytes = |bytes: &[u8]| Value::Bytes(Bytes::Inline(bytes.to_vec()));
        let expected = Value::Array(vec![bytes(&[2, 3]), bytes(&[1, 2, 3]), bytes(&[2, 3])]);
        assert_eq!(parse(data), Ok(expected));
    }

    #[test]
    fn a_newer_format_is_named() {
        assert!(parse(b"\xff\x110").unwrap_err().why.contains("V8 17"));
    }
}
