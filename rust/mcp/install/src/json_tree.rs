//! A JSON with comments parser that keeps where every value sits in the text, so an edit can
//! change one member and leave the rest of a person's config, comments and layout included,
//! exactly as it was. It accepts what MCP clients accept: `//` and `/* */` comments, trailing
//! commas, and a byte order mark.

use js_json::Json;

/// Deeper documents are refused rather than risk the stack.
const MAX_DEPTH: usize = 256;

#[derive(Clone, Debug, PartialEq)]
pub enum JsonScalar {
    Null,
    Bool(bool),
    Num(f64),
    Str(Vec<u16>),
}

impl JsonScalar {
    pub fn to_json(&self) -> Json {
        match self {
            JsonScalar::Null => Json::Null,
            JsonScalar::Bool(value) => Json::Bool(*value),
            JsonScalar::Num(value) => Json::Num(*value),
            JsonScalar::Str(value) => Json::Str(value.clone()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct JsonMember {
    pub key: Vec<u16>,
    /// Offset of the key's opening quote.
    pub key_start: usize,
    pub value: JsonNode,
}

#[derive(Clone, Debug, PartialEq)]
pub struct JsonNode {
    pub start: usize,
    pub end: usize,
    pub kind: JsonNodeKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum JsonNodeKind {
    Object(Vec<JsonMember>),
    Array(Vec<JsonNode>),
    Scalar(JsonScalar),
}

impl JsonNode {
    pub fn members(&self) -> Option<&[JsonMember]> {
        match &self.kind {
            JsonNodeKind::Object(members) => Some(members),
            _ => None,
        }
    }
}

fn basic_escape(unit: u16) -> Option<u16> {
    Some(match unit {
        0x22 => 0x22,
        0x5C => 0x5C,
        0x2F => 0x2F,
        0x62 => 0x08,
        0x66 => 0x0C,
        0x6E => 0x0A,
        0x72 => 0x0D,
        0x74 => 0x09,
        _ => return None,
    })
}

fn is_hex(unit: u16) -> bool {
    matches!(unit, 0x30..=0x39 | 0x41..=0x46 | 0x61..=0x66)
}

struct Parser<'a> {
    text: &'a [u16],
    position: usize,
}

impl<'a> Parser<'a> {
    fn new(text: &'a [u16]) -> Self {
        let position = usize::from(text.first() == Some(&0xFEFF));
        Self { text, position }
    }

    fn at(&self) -> Option<u16> {
        self.text.get(self.position).copied()
    }

    /// Skips whitespace and comments.
    fn skip(&mut self) -> Result<(), ()> {
        while self.position < self.text.len() {
            let unit = self.text[self.position];
            if matches!(unit, 0x20 | 0x09 | 0x0A | 0x0D) {
                self.position += 1;
            } else if self.text[self.position..].starts_with(&[0x2F, 0x2F]) {
                match self.text[self.position..].iter().position(|&u| u == 0x0A) {
                    Some(offset) => self.position += offset,
                    None => self.position = self.text.len(),
                }
            } else if self.text[self.position..].starts_with(&[0x2F, 0x2A]) {
                let end = self.text[self.position + 2..]
                    .windows(2)
                    .position(|w| w == [0x2A, 0x2F]);
                match end {
                    Some(offset) => self.position += 2 + offset + 2,
                    None => return Err(()),
                }
            } else {
                return Ok(());
            }
        }
        Ok(())
    }

    fn value(&mut self, depth: usize) -> Result<JsonNode, ()> {
        if depth > MAX_DEPTH {
            return Err(());
        }
        self.skip()?;
        let start = self.position;
        match self.at() {
            Some(0x7B) => self.object(depth),
            Some(0x5B) => self.array(depth),
            Some(unit) => {
                if unit == 0x22 {
                    let value = self.string()?;
                    Ok(JsonNode {
                        start,
                        end: self.position,
                        kind: JsonNodeKind::Scalar(JsonScalar::Str(value)),
                    })
                } else if starts_with_word(self.text, start, "true") {
                    self.position += 4;
                    Ok(JsonNode {
                        start,
                        end: self.position,
                        kind: JsonNodeKind::Scalar(JsonScalar::Bool(true)),
                    })
                } else if starts_with_word(self.text, start, "false") {
                    self.position += 5;
                    Ok(JsonNode {
                        start,
                        end: self.position,
                        kind: JsonNodeKind::Scalar(JsonScalar::Bool(false)),
                    })
                } else if starts_with_word(self.text, start, "null") {
                    self.position += 4;
                    Ok(JsonNode {
                        start,
                        end: self.position,
                        kind: JsonNodeKind::Scalar(JsonScalar::Null),
                    })
                } else {
                    let end = number_end(self.text, start).ok_or(())?;
                    let digits: String = self.text[start..end]
                        .iter()
                        .filter_map(|&u| char::from_u32(u32::from(u)))
                        .collect();
                    let value = digits.parse::<f64>().map_err(|_| ())?;
                    self.position = end;
                    Ok(JsonNode {
                        start,
                        end: self.position,
                        kind: JsonNodeKind::Scalar(JsonScalar::Num(value)),
                    })
                }
            }
            None => Err(()),
        }
    }

    fn string(&mut self) -> Result<Vec<u16>, ()> {
        let mut result = Vec::new();
        if self.at() != Some(0x22) {
            return Err(());
        }
        self.position += 1;
        while self.position < self.text.len() {
            let unit = self.text[self.position];
            if unit == 0x22 {
                self.position += 1;
                return Ok(result);
            }
            if unit == 0x0A || unit == 0x0D {
                return Err(());
            }
            if unit != 0x5C {
                result.push(unit);
                self.position += 1;
                continue;
            }
            let escape = self.text.get(self.position + 1).copied().ok_or(())?;
            if escape == 0x75 {
                let hex = self
                    .text
                    .get(self.position + 2..self.position + 6)
                    .ok_or(())?;
                if !hex.iter().all(|&u| is_hex(u)) {
                    return Err(());
                }
                let mut code: u16 = 0;
                for &u in hex {
                    let digit = char::from_u32(u32::from(u))
                        .and_then(|c| c.to_digit(16))
                        .ok_or(())?;
                    code = code * 16 + digit as u16;
                }
                result.push(code);
                self.position += 6;
            } else if let Some(mapped) = basic_escape(escape) {
                result.push(mapped);
                self.position += 2;
            } else {
                return Err(());
            }
        }
        Err(())
    }

    fn object(&mut self, depth: usize) -> Result<JsonNode, ()> {
        let start = self.position;
        let mut members = Vec::new();
        self.position += 1;
        loop {
            self.skip()?;
            if self.at() == Some(0x7D) {
                break;
            }
            if self.at() != Some(0x22) {
                return Err(());
            }
            let key_start = self.position;
            let key = self.string()?;
            self.skip()?;
            if self.at() != Some(0x3A) {
                return Err(());
            }
            self.position += 1;
            let value = self.value(depth + 1)?;
            members.push(JsonMember {
                key,
                key_start,
                value,
            });
            self.skip()?;
            if self.at() == Some(0x2C) {
                self.position += 1;
                continue;
            }
            if self.at() != Some(0x7D) {
                return Err(());
            }
        }
        self.position += 1;
        Ok(JsonNode {
            start,
            end: self.position,
            kind: JsonNodeKind::Object(members),
        })
    }

    fn array(&mut self, depth: usize) -> Result<JsonNode, ()> {
        let start = self.position;
        let mut items = Vec::new();
        self.position += 1;
        loop {
            self.skip()?;
            if self.at() == Some(0x5D) {
                break;
            }
            items.push(self.value(depth + 1)?);
            self.skip()?;
            if self.at() == Some(0x2C) {
                self.position += 1;
                continue;
            }
            if self.at() != Some(0x5D) {
                return Err(());
            }
        }
        self.position += 1;
        Ok(JsonNode {
            start,
            end: self.position,
            kind: JsonNodeKind::Array(items),
        })
    }
}

fn starts_with_word(text: &[u16], at: usize, word: &str) -> bool {
    let word: Vec<u16> = word.chars().map(|c| c as u16).collect();
    text.get(at..at + word.len()) == Some(word.as_slice())
}

/// The end of a JSON number starting at `start`, as `NUMBER_PATTERN` matches it.
fn number_end(text: &[u16], start: usize) -> Option<usize> {
    let digit = |index: usize| text.get(index).is_some_and(|&u| (0x30..=0x39).contains(&u));
    let mut at = start;
    if text.get(at) == Some(&0x2D) {
        at += 1;
    }
    match text.get(at) {
        Some(0x30) => at += 1,
        Some(0x31..=0x39) => {
            at += 1;
            while digit(at) {
                at += 1;
            }
        }
        _ => return None,
    }
    if text.get(at) == Some(&0x2E) {
        at += 1;
        if !digit(at) {
            return None;
        }
        while digit(at) {
            at += 1;
        }
    }
    if matches!(text.get(at), Some(0x65 | 0x45)) {
        at += 1;
        if matches!(text.get(at), Some(0x2B | 0x2D)) {
            at += 1;
        }
        if !digit(at) {
            return None;
        }
        while digit(at) {
            at += 1;
        }
    }
    Some(at)
}

/// The document's tree, or `None` when the text is not JSON with comments.
pub fn parse_json_tree(text: &[u16]) -> Option<JsonNode> {
    let mut parser = Parser::new(text);
    let root = parser.value(0).ok()?;
    parser.skip().ok()?;
    (parser.position == text.len()).then_some(root)
}

/// The plain value a tree describes; a repeated key keeps its last value, as `JSON.parse` does.
pub fn tree_value(node: &JsonNode) -> Json {
    match &node.kind {
        JsonNodeKind::Scalar(scalar) => scalar.to_json(),
        JsonNodeKind::Array(items) => Json::Arr(items.iter().map(tree_value).collect()),
        JsonNodeKind::Object(members) => {
            let mut entries = Vec::new();
            for member in members {
                js_json::set_key(&mut entries, member.key.clone(), tree_value(&member.value));
            }
            Json::Obj(entries)
        }
    }
}

/// The index of the member of `object` named `key`; the last one when it repeats.
pub fn find_member(object: &JsonNode, key: &[u16]) -> Option<usize> {
    let members = object.members()?;
    members
        .iter()
        .rposition(|member| member.key.as_slice() == key)
}
