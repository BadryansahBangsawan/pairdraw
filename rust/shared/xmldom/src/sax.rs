//! `lib/sax.js` `parse` with the `DOMHandler` of `lib/dom-parser.js`, for `text/xml`. Indices are
//! byte offsets into the normalized source; every delimiter the parser looks for is ASCII, so
//! they cut where xmldom's UTF-16 offsets cut.

use std::collections::HashMap;
use std::rc::Rc;

use crate::grammar as g;
use crate::{
    Attr, Document, Element, Level, NAMESPACE_XML, NAMESPACE_XMLNS, NodeId, NodeKind, ParseError,
    is_js_space,
};

type Res<T> = Result<T, ParseError>;
/// A namespace scope: prefix to URI, with `''` and `null` both stored as `None`.
type NsMap = HashMap<String, Option<Vec<u16>>>;

fn error(message: impl Into<String>) -> ParseError {
    ParseError {
        level: Level::Error,
        message: message.into(),
    }
}
fn fatal(message: impl Into<String>) -> ParseError {
    ParseError {
        level: Level::FatalError,
        message: message.into(),
    }
}
/// A plain `Error` thrown inside the parse loop, which it reports as an error.
fn thrown(message: impl std::fmt::Display) -> ParseError {
    error(format!("element parse error: Error: {message}"))
}
/// A `DOMException` raised while building the DOM.
fn dom_exception(name: &str, message: impl std::fmt::Display) -> ParseError {
    fatal(format!("Error constructing the DOM: {name}: {message}"))
}
fn type_error(message: &str) -> ParseError {
    error(format!("element parse error: TypeError: {message}"))
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn is_s(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// `ToInt32`.
fn to_int32(n: f64) -> i32 {
    if !n.is_finite() {
        return 0;
    }
    let m = n.trunc().rem_euclid(4_294_967_296.0);
    (if m >= 2_147_483_648.0 {
        m - 4_294_967_296.0
    } else {
        m
    }) as i32
}

/// `fixedFromCharCode(parseInt(digits, radix))`.
fn char_ref(digits: &str, radix: u32) -> Vec<u16> {
    let code = u128::from_str_radix(digits, radix).map_or(f64::INFINITY, |n| n as f64);
    let uint16 = |n: i64| n.rem_euclid(65_536) as u16;
    if code > 65_535.0 {
        let c = to_int32(code - 65_536.0);
        vec![
            uint16(0xd800 + i64::from(c >> 10)),
            uint16(0xdc00 + i64::from(c & 0x3ff)),
        ]
    } else {
        vec![code as u16]
    }
}

/// `entityReplacer` for one match of `ENTITY_REG`.
fn entity(a: &str) -> Res<Vec<u16>> {
    if !a.ends_with(';') {
        return Err(error("EntityRef: expecting ;"));
    }
    if !g::REFERENCE_EXACT.is_match(a) {
        return Err(error(format!(
            "entity not matching Reference production: {a}"
        )));
    }
    let k = &a[1..a.len() - 1];
    let named = match k {
        "amp" => "&",
        "apos" => "'",
        "gt" => ">",
        "lt" => "<",
        "quot" => "\"",
        _ => match k.strip_prefix("#x") {
            Some(hex) => return Ok(char_ref(hex, 16)),
            None => match k.strip_prefix('#') {
                Some(dec) => return Ok(char_ref(dec, 10)),
                None => return Err(error(format!("entity not found:{a}"))),
            },
        },
    };
    Ok(utf16(named))
}

/// `text.replace(ENTITY_REG, entityReplacer)`, where `ENTITY_REG` is `/&#?\w+;?/g`.
fn replace_entities(text: &str) -> Res<Vec<u16>> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(text.len());
    let (mut done, mut i) = (0, 0);
    while let Some(found) = text[i..].find('&') {
        let at = i + found;
        let word = |j: usize| bytes.get(j).copied().is_some_and(is_word);
        let first = if bytes.get(at + 1) == Some(&b'#') && word(at + 2) {
            at + 2
        } else if word(at + 1) {
            at + 1
        } else {
            i = at + 1;
            continue;
        };
        let mut end = first;
        while word(end) {
            end += 1;
        }
        if bytes.get(end) == Some(&b';') {
            end += 1;
        }
        out.extend(text[done..at].encode_utf16());
        out.extend(entity(&text[at..end])?);
        done = end;
        i = end;
    }
    out.extend(text[done..].encode_utf16());
    Ok(out)
}

/// `validateAndExtract(namespace, qualifiedName)`: the prefix and local name.
fn validate_and_extract(namespace: Option<&[u16]>, qname: &str) -> Res<(Option<String>, String)> {
    if !g::QNAME_EXACT.is_match(qname) {
        let message = format!("invalid character in qualified name \"{qname}\"");
        return Err(dom_exception("InvalidCharacterError", message));
    }
    let mut parts = qname.split(':');
    let (prefix, local) = match (parts.next(), parts.next()) {
        (Some(p), Some(l)) => (Some(p.to_string()), l.to_string()),
        _ => (None, qname.to_string()),
    };
    let is = |uri: &str| namespace.is_some_and(|n| n.iter().copied().eq(uri.encode_utf16()));
    let p = prefix.as_deref();
    let message = if p.is_some() && namespace.is_none() {
        "prefix is non-null and namespace is null"
    } else if p == Some("xml") && !is(NAMESPACE_XML) {
        "prefix is \"xml\" and namespace is not the XML namespace"
    } else if (p == Some("xmlns") || qname == "xmlns") && !is(NAMESPACE_XMLNS) {
        "either qualifiedName or prefix is \"xmlns\" and namespace is not the XMLNS namespace"
    } else if is(NAMESPACE_XMLNS) && p != Some("xmlns") && qname != "xmlns" {
        "namespace is the XMLNS namespace and neither qualifiedName nor prefix is \"xmlns\""
    } else {
        return Ok((prefix, local));
    };
    Err(dom_exception("NamespaceError", message))
}

/// `ElementAttributes`: what the start tag declared.
#[derive(Default)]
struct StartTag {
    tag_name: String,
    attrs: Vec<(String, Vec<u16>)>,
    closed: bool,
}

impl StartTag {
    fn set_tag_name(&mut self, name: &str) -> Res<()> {
        if !g::QNAME_EXACT.is_match(name) {
            return Err(thrown(format!("invalid tagName:{name}")));
        }
        self.tag_name = name.to_string();
        Ok(())
    }

    /// `addAttribute` then `addValue`.
    fn add(&mut self, qname: &str, value: &str) -> Res<()> {
        if self.attrs.iter().any(|(n, _)| n == qname) {
            return Err(fatal(format!("Attribute {qname} redefined")));
        }
        if value.contains('<') {
            return Err(fatal("Unescaped '<' not allowed in attributes values"));
        }
        let spaced = value.replace(['\t', '\n', '\r'], " ");
        let value = replace_entities(&spaced)?;
        if !g::QNAME_EXACT.is_match(qname) {
            return Err(thrown(format!("invalid attribute:{qname}")));
        }
        self.attrs.push((qname.to_string(), value));
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Tag,
    Attr,
    AttrSpace,
    Eq,
    AttrNoQuotValue,
    AttrEnd,
    TagSpace,
    TagClose,
}

/// `parseElementStartPart`: the tag and the index of its `>`.
fn parse_start_tag(src: &str, tag_start: usize) -> Res<(StartTag, usize)> {
    use State::*;
    let mut el = StartTag::default();
    let mut attr_name = String::new();
    let mut start = tag_start + 1;
    let mut p = start;
    let mut s = Tag;
    loop {
        let Some(mut c) = src[p..].chars().next() else {
            return Err(error("unexpected end of input"));
        };
        if s == Tag && c == '<' {
            return Err(thrown(format!(
                "unexpected < in tag name: {}",
                &src[start..p]
            )));
        }
        match c {
            '=' => match s {
                Attr => {
                    attr_name = src[start..p].to_string();
                    s = Eq;
                }
                AttrSpace => s = Eq,
                _ => return Err(thrown("attribute equal must after attrName")),
            },
            '\'' | '"' => match s {
                Eq | Attr => {
                    if s == Attr {
                        attr_name = src[start..p].to_string();
                    }
                    start = p + 1;
                    let Some(close) = src[start..].find(c) else {
                        return Err(thrown(format!("attribute value no end '{c}' match")));
                    };
                    p = start + close;
                    el.add(&attr_name, &src[start..p])?;
                    s = AttrEnd;
                }
                AttrNoQuotValue => {
                    el.add(&attr_name, &src[start..p])?;
                    start = p + 1;
                    s = AttrEnd;
                }
                _ => return Err(thrown("attribute value must after \"=\"")),
            },
            '/' => match s {
                Tag | AttrEnd | TagSpace | TagClose => {
                    if s == Tag {
                        el.set_tag_name(&src[start..p])?;
                    }
                    s = TagClose;
                    el.closed = true;
                }
                AttrNoQuotValue | Attr => {}
                AttrSpace => el.closed = true,
                Eq => return Err(thrown("attribute invalid close char('/')")),
            },
            '>' => {
                match s {
                    Tag => el.set_tag_name(&src[start..p])?,
                    AttrEnd | TagSpace | TagClose => {}
                    AttrNoQuotValue | Attr | AttrSpace => {
                        let mut value = src[start..p].to_string();
                        if s != AttrSpace && value.ends_with('/') {
                            el.closed = true;
                            value.pop();
                        }
                        if s == AttrSpace {
                            value.clone_from(&attr_name);
                        }
                        if s == AttrNoQuotValue {
                            el.add(&attr_name, &value)?;
                        } else {
                            el.add(&value, &value)?;
                        }
                    }
                    Eq => return Err(fatal("AttValue: ' or \" expected")),
                }
                return Ok((el, p));
            }
            _ => {
                if c == '\u{80}' {
                    c = ' ';
                }
                if c <= ' ' {
                    match s {
                        Tag => {
                            el.set_tag_name(&src[start..p])?;
                            s = TagSpace;
                        }
                        Attr => {
                            attr_name = src[start..p].to_string();
                            s = AttrSpace;
                        }
                        AttrNoQuotValue => {
                            el.add(&attr_name, &src[start..p])?;
                            s = TagSpace;
                        }
                        AttrEnd => s = TagSpace,
                        _ => {}
                    }
                } else {
                    match s {
                        AttrSpace => {
                            el.add(&attr_name, &attr_name.clone())?;
                            start = p;
                            s = Attr;
                        }
                        AttrEnd | TagSpace => {
                            s = Attr;
                            start = p;
                        }
                        Eq => {
                            s = AttrNoQuotValue;
                            start = p;
                        }
                        TagClose => {
                            return Err(thrown(
                                "elements closed character '/' and '>' must be connected to",
                            ));
                        }
                        _ => {}
                    }
                }
            }
        }
        p += src[p..].chars().next().map_or(1, char::len_utf8);
    }
}

/// `parseUtils`: a cursor over the source.
struct Cursor<'a> {
    src: &'a str,
    index: usize,
}

impl Cursor<'_> {
    fn rest(&self) -> &str {
        &self.src[self.index..]
    }
    fn char(&self, n: usize) -> Option<u8> {
        self.src.as_bytes().get(self.index + n).copied()
    }
    /// `skipBlanks`: how many blanks it skipped, or -1 at the end of the source.
    fn skip_blanks(&mut self) -> i64 {
        let mut blanks = 0;
        while let Some(c) = self.rest().chars().next() {
            if !is_s(c) {
                return blanks;
            }
            blanks += 1;
            self.index += 1;
        }
        -1
    }
    /// `getMatch`: the match of an anchored regex at the cursor, which it then skips.
    fn get_match(&mut self, re: &regex::Regex) -> Option<String> {
        let found = re.find(self.rest())?.as_str().to_string();
        self.index += found.len();
        Some(found)
    }
    /// `parsePI` inside the internal subset.
    fn parse_pi(&mut self) -> Res<String> {
        let Some(m) = g::PI.captures(self.rest()) else {
            let at = self.index;
            return Err(fatal(format!(
                "processing instruction is not well-formed at position {at}"
            )));
        };
        if m.get(1).is_some_and(|t| t.as_str().to_lowercase() == "xml") {
            let at = self.index;
            return Err(fatal(format!(
                "xml declaration is only allowed at the start of the document, but found at position {at}"
            )));
        }
        let whole = m.get(0).map_or(String::new(), |w| w.as_str().to_string());
        self.index += whole.len();
        Ok(whole)
    }
    /// `parseDoctypeInternalSubset`, which only checks the declarations.
    fn internal_subset(&mut self) -> Res<()> {
        if self.char(0) != Some(b'[') {
            return Ok(());
        }
        self.index += 1;
        while self.index < self.src.len() {
            self.skip_blanks();
            if self.char(0) == Some(b']') {
                self.index += 1;
                return Ok(());
            }
            let current = match (self.char(0), self.char(1), self.char(2), self.char(3)) {
                (Some(b'<'), Some(b'!'), Some(b'E'), Some(b'L')) => {
                    self.get_match(&g::ELEMENT_DECL)
                }
                (Some(b'<'), Some(b'!'), Some(b'E'), Some(b'N')) => self.get_match(&g::ENTITY_DECL),
                (Some(b'<'), Some(b'!'), Some(b'A'), _) => self.get_match(&g::ATTLIST_DECL),
                (Some(b'<'), Some(b'!'), Some(b'N'), _) => self.get_match(&g::NOTATION_DECL),
                (Some(b'<'), Some(b'!'), Some(b'-'), _) => self.get_match(&g::COMMENT),
                (Some(b'<'), Some(b'!'), _, _) => None,
                (Some(b'<'), Some(b'?'), _, _) => Some(self.parse_pi()?),
                (Some(b'%'), _, _, _) => self.get_match(&g::PE_REFERENCE),
                _ => return Err(fatal("Error detected in Markup declaration")),
            };
            if current.is_none() {
                let at = self.index;
                return Err(fatal(format!("Error in internal subset at position {at}")));
            }
        }
        Err(fatal(
            "doctype internal subset is not well-formed, missing ]",
        ))
    }
}

/// The parser and its `DOMHandler`.
struct Parser<'a> {
    src: &'a str,
    doc: Document,
    /// `currentElement`: `None` before the first element and after the document closes.
    current: Option<NodeId>,
    unclosed: Vec<String>,
    /// `parseStack`: the namespace scope of each open element, over the default scope.
    stack: Vec<Rc<NsMap>>,
    start: usize,
}

impl Parser<'_> {
    fn parent(&self) -> NodeId {
        self.current.unwrap_or(Document::ROOT)
    }

    fn insert(&mut self, parent: NodeId, kind: NodeKind) -> Res<NodeId> {
        self.doc
            .append(parent, kind)
            .map_err(|m| dom_exception("HierarchyRequestError", m))
    }

    /// `characters`.
    fn characters(&mut self, chars: Vec<u16>, cdata: bool) -> Res<()> {
        if chars.is_empty() {
            return Ok(());
        }
        let blank = char::decode_utf16(chars.iter().copied()).all(|c| c.is_ok_and(is_js_space));
        let kind = if cdata {
            NodeKind::CData(chars)
        } else {
            NodeKind::Text(chars)
        };
        match self.current {
            Some(current) => {
                self.insert(current, kind)?;
            }
            None if blank => {
                self.insert(Document::ROOT, kind)?;
            }
            None => {}
        }
        Ok(())
    }

    /// `appendText`.
    fn append_text(&mut self, end: usize) -> Res<()> {
        if end > self.start {
            let text = replace_entities(&self.src[self.start..end])?;
            self.characters(text, false)?;
            self.start = end;
        }
        Ok(())
    }

    /// `endElement`.
    fn end_element(&mut self) -> Res<()> {
        let Some(current) = self.current else {
            return Err(type_error(
                "Cannot read properties of null (reading 'parentNode')",
            ));
        };
        self.current = self.doc.node(current).and_then(|n| n.parent);
        Ok(())
    }

    /// The end tag at `tag_start`; the index after it.
    fn end_tag(&mut self, tag_start: usize) -> Res<usize> {
        let end = self.src[tag_start + 2..]
            .find('>')
            .map(|e| tag_start + 2 + e);
        let raw = &self.src[tag_start + 2..end.unwrap_or(self.src.len())];
        if raw.is_empty() {
            return Err(fatal("end tag name missing"));
        }
        let captures = end.and_then(|_| g::END_TAG_NAME.captures(raw));
        let Some(name) = captures.and_then(|c| c.get(1)).map(|m| m.as_str()) else {
            let lines = g::END_TAG_LEADING.is_match(raw) && g::END_TAG_NAME_LINES.is_match(raw);
            if end.is_some() && lines {
                return Err(error(format!(
                    "end tag name is followed by a line break and trailing content: \"{raw}\""
                )));
            }
            return Err(fatal(format!(
                "end tag name contains invalid characters: \"{raw}\""
            )));
        };
        if self.current.is_none() && self.doc.document_element().is_none() {
            return Err(fatal("missing root element"));
        }
        let current_tag = match (self.unclosed.last(), self.current) {
            (Some(tag), _) => tag.clone(),
            (None, None) => {
                return Err(type_error(
                    "Cannot read properties of null (reading 'tagName')",
                ));
            }
            (None, Some(_)) => self
                .doc
                .document_element()
                .and_then(|e| self.doc.element(e))
                .map_or(String::new(), |e| e.tag_name.clone()),
        };
        if current_tag != name {
            return Err(fatal(format!(
                "Opening and ending tag mismatch: \"{current_tag}\" != \"{raw}\""
            )));
        }
        if self.stack.pop().is_none() {
            return Err(type_error(
                "Cannot read properties of undefined (reading 'localNSMap')",
            ));
        }
        self.unclosed.pop();
        self.end_element()?;
        Ok(end.map_or(self.src.len(), |e| e + 1))
    }

    /// `parseProcessingInstruction`.
    fn processing_instruction(&mut self, start: usize) -> Res<usize> {
        let Some(m) = g::PI.captures(&self.src[start..]) else {
            return Err(fatal(format!(
                "Invalid processing instruction starting at position {start}"
            )));
        };
        let target = m.get(1).map_or("", |t| t.as_str()).to_string();
        let length = m.get(0).map_or(0, |w| w.len());
        if target.to_lowercase() == "xml" {
            if start > 0 {
                return Err(fatal(format!(
                    "processing instruction at position {start} is an xml declaration which is only at the start of the document"
                )));
            }
            if !g::XML_DECL.is_match(&self.src[start..]) {
                return Err(fatal("xml declaration is not well-formed"));
            }
        }
        let parent = self.parent();
        self.insert(parent, NodeKind::ProcessingInstruction(target))?;
        Ok(start + length)
    }

    /// `parseDoctypeCommentOrCData`.
    fn markup(&mut self, start: usize) -> Res<usize> {
        let mut p = Cursor {
            src: self.src,
            index: start,
        };
        match p.char(2) {
            Some(b'-') => {
                let Some(comment) = p.get_match(&g::COMMENT) else {
                    return Err(fatal(format!(
                        "comment is not well-formed at position {}",
                        p.index
                    )));
                };
                let parent = self.parent();
                let text = utf16(&comment[4..comment.len() - 3]);
                self.insert(parent, NodeKind::Comment(text))?;
                Ok(p.index)
            }
            Some(b'[') => {
                let Some(cdata) = p.get_match(&g::CDSECT) else {
                    return Err(fatal(format!("Invalid CDATA starting at position {start}")));
                };
                if self.current.is_none() {
                    return Err(fatal("CDATA outside of element"));
                }
                self.characters(utf16(&cdata[9..cdata.len() - 3]), true)?;
                Ok(p.index)
            }
            Some(b'D') => {
                if self.doc.document_element().is_some() {
                    return Err(fatal(format!(
                        "Doctype not allowed inside or after documentElement at position {}",
                        p.index
                    )));
                }
                if !p.rest().starts_with("<!DOCTYPE") {
                    return Err(fatal(format!("Expected <!DOCTYPE at position {}", p.index)));
                }
                p.index += "<!DOCTYPE".len();
                if p.skip_blanks() < 1 {
                    return Err(fatal(format!(
                        "Expected whitespace after <!DOCTYPE at position {}",
                        p.index
                    )));
                }
                let Some(name) = p.get_match(&g::NAME) else {
                    return Err(fatal(format!(
                        "doctype name missing or contains unexpected characters at position {}",
                        p.index
                    )));
                };
                p.skip_blanks();
                let external = p.rest().starts_with("PUBLIC") || p.rest().starts_with("SYSTEM");
                if external && p.get_match(&g::EXTERNAL_ID).is_none() {
                    return Err(fatal(format!(
                        "doctype external id is not well-formed at position {}",
                        p.index
                    )));
                }
                p.skip_blanks();
                p.internal_subset()?;
                p.skip_blanks();
                if p.char(0) != Some(b'>') {
                    return Err(fatal(format!(
                        "doctype not terminated with > at position {}",
                        p.index
                    )));
                }
                let parent = self.parent();
                self.insert(parent, NodeKind::DocumentType(name))?;
                Ok(p.index + 1)
            }
            _ => Err(fatal(format!(
                "Not well-formed XML starting with \"<!\" at position {start}"
            ))),
        }
    }

    /// A start tag (`default:` branch); the index after it.
    fn start_tag(&mut self, tag_start: usize) -> Res<usize> {
        let Some(scope) = self.stack.last().cloned() else {
            return Err(type_error(
                "Cannot read properties of undefined (reading 'currentNSMap')",
            ));
        };
        let (el, end) = parse_start_tag(self.src, tag_start)?;
        if !el.closed {
            self.unclosed.push(el.tag_name.clone());
        }
        if let Some(scope) = self.append_element(el, scope)? {
            self.stack.push(scope);
        }
        Ok(end + 1)
    }

    /// `appendElement` and `DOMHandler.startElement`: the new scope when the element stays open.
    fn append_element(&mut self, el: StartTag, scope: Rc<NsMap>) -> Res<Option<Rc<NsMap>>> {
        let mut scope = scope;
        let mut uris: Vec<Option<Vec<u16>>> = vec![None; el.attrs.len()];
        for (i, (qname, value)) in el.attrs.iter().enumerate().rev() {
            let ns_prefix = match qname.split_once(':') {
                Some((prefix, local)) if !prefix.is_empty() => (prefix == "xmlns").then_some(local),
                _ => (qname == "xmlns").then_some(""),
            };
            if let Some(ns_prefix) = ns_prefix {
                let uri = (!value.is_empty()).then(|| value.clone());
                Rc::make_mut(&mut scope).insert(ns_prefix.to_string(), uri);
                uris[i] = Some(utf16(NAMESPACE_XMLNS));
            }
        }
        let lookup = |prefix: &str| scope.get(prefix).cloned().flatten();
        for (i, (qname, _)) in el.attrs.iter().enumerate().rev() {
            let prefix = qname.split_once(':').map(|(p, _)| p);
            if let Some(prefix) = prefix.filter(|p| !p.is_empty() && *p != "xmlns") {
                uris[i] = lookup(prefix);
            }
        }
        let prefix = el
            .tag_name
            .split_once(':')
            .filter(|(p, _)| !p.is_empty())
            .map(|(p, _)| p);
        let ns = lookup(prefix.unwrap_or(""));
        let (prefix, local_name) = validate_and_extract(ns.as_deref(), &el.tag_name)?;
        let element = Element {
            tag_name: el.tag_name.clone(),
            prefix,
            local_name,
            namespace: ns,
            attributes: Vec::new(),
        };
        let parent = self.parent();
        let id = self.insert(parent, NodeKind::Element(element))?;
        self.current = Some(id);
        for ((qname, value), uri) in el.attrs.into_iter().zip(uris) {
            let (_, local_name) = validate_and_extract(uri.as_deref(), &qname)?;
            let attr = Attr {
                name: qname,
                namespace: uri,
                local_name,
                value,
            };
            if let Some(NodeKind::Element(e)) = self.doc.nodes.get_mut(id).map(|n| &mut n.kind) {
                let same =
                    |a: &Attr| a.namespace == attr.namespace && a.local_name == attr.local_name;
                match e.attributes.iter_mut().find(|a| same(a)) {
                    Some(old) => *old = attr,
                    None => e.attributes.push(attr),
                }
            }
        }
        if el.closed {
            self.end_element()?;
            return Ok(None);
        }
        Ok(Some(scope))
    }

    fn run(&mut self) -> Res<()> {
        loop {
            let Some(found) = self.src[self.start..].find('<') else {
                if !self.unclosed.is_empty() {
                    return Err(fatal(format!(
                        "unclosed xml tag(s): {}",
                        self.unclosed.join(", ")
                    )));
                }
                let rest = &self.src[self.start..];
                if !rest.chars().all(is_js_space) {
                    if self.doc.document_element().is_some() {
                        return Err(error("Extra content at the end of the document"));
                    }
                    self.insert(Document::ROOT, NodeKind::Text(utf16(rest)))?;
                }
                return Ok(());
            };
            let tag_start = self.start + found;
            if tag_start > self.start {
                let outside = self.src[self.start..tag_start].replace(is_s, "");
                if self.unclosed.is_empty() && !outside.is_empty() {
                    return Err(error(format!(
                        "Unexpected content outside root element: '{outside}'"
                    )));
                }
                self.append_text(tag_start)?;
            }
            let end = match self.src.as_bytes().get(tag_start + 1) {
                Some(b'/') => self.end_tag(tag_start)?,
                Some(b'?') => self.processing_instruction(tag_start)?,
                Some(b'!') => self.markup(tag_start)?,
                _ => self.start_tag(tag_start)?,
            };
            if end > self.start {
                self.start = end;
            } else {
                self.append_text(tag_start.max(self.start) + 1)?;
            }
        }
    }
}

/// `XMLReader.parse`, then the `missing root element` check of `parseFromString`.
pub fn parse(src: &str) -> Res<Document> {
    let mut defaults = NsMap::new();
    defaults.insert(String::new(), None);
    defaults.insert("xml".into(), Some(utf16(NAMESPACE_XML)));
    let mut parser = Parser {
        src,
        doc: Document::new(),
        current: None,
        unclosed: Vec::new(),
        stack: vec![Rc::new(defaults)],
        start: 0,
    };
    parser.run()?;
    if parser.doc.document_element().is_none() {
        return Err(fatal("missing root element"));
    }
    Ok(parser.doc)
}
