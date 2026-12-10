//! `readDesignTokens` and `documentTokens` (`read.ts`), with the parts of pathe 2.0.3 and valibot
//! 1.5.0 they run.

use js_json::Json;
use js_value::{JsObject, JsValue, ops, units};

use super::{PAIRDRAW_EXTENSION, entries, is_str, iterate, path_name_units, spread};

type Text = Vec<u16>;

const SLASH: u16 = b'/' as u16;
const BACKSLASH: u16 = b'\\' as u16;
const DOT: u16 = b'.' as u16;

fn is_sep(u: Option<&u16>) -> bool {
    matches!(u, Some(&SLASH | &BACKSLASH))
}

fn is_alpha(u: Option<&u16>) -> bool {
    u.is_some_and(|u| u8::try_from(*u).is_ok_and(|b| b.is_ascii_alphabetic()))
}

fn is_drive_letter(p: &[u16]) -> bool {
    p.len() == 2 && is_alpha(p.first()) && p[1] == u16::from(b':')
}

/// pathe's `normalizeWindowsPath`.
fn normalize_windows(p: &[u16]) -> Text {
    let mut out: Text = p
        .iter()
        .map(|&u| if u == BACKSLASH { SLASH } else { u })
        .collect();
    if out.len() >= 3 && is_alpha(out.first()) && out[1] == u16::from(b':') && out[2] == SLASH {
        out[0] = u16::from(u8::try_from(out[0]).unwrap_or(0).to_ascii_uppercase());
    }
    out
}

/// pathe's `isAbsolute`.
pub(crate) fn is_absolute(p: &[u16]) -> bool {
    (is_sep(p.first()) && !is_sep(p.get(1)))
        || (is_sep(p.first()) && is_sep(p.get(1)) && p.get(2) != Some(&DOT))
        || (is_alpha(p.first()) && p.get(1) == Some(&u16::from(b':')) && is_sep(p.get(2)))
}

fn last_slash(s: &[u16]) -> Option<usize> {
    s.iter().rposition(|u| *u == SLASH)
}

/// pathe's `normalizeString`.
fn normalize_string(path: &[u16], allow_above_root: bool) -> Text {
    let mut res: Text = Vec::new();
    let mut last_segment_length = 0usize;
    let mut last_slash_at: isize = -1;
    let mut dots = 0i32;
    let mut ch: u16 = 0;
    let dotdot = units("..");
    for index in 0..=path.len() {
        if index < path.len() {
            ch = path[index];
        } else if ch == SLASH {
            break;
        } else {
            ch = SLASH;
        }
        let i = index as isize;
        if ch == SLASH {
            if last_slash_at == i - 1 || dots == 1 {
            } else if dots == 2 {
                let ends_dotdot = res.len() >= 2
                    && last_segment_length == 2
                    && res[res.len() - 1] == DOT
                    && res[res.len() - 2] == DOT;
                if !ends_dotdot {
                    if res.len() > 2 {
                        match last_slash(&res) {
                            None => {
                                res.clear();
                                last_segment_length = 0;
                            }
                            Some(at) => {
                                res.truncate(at);
                                let slash = last_slash(&res).map_or(-1, |s| s as isize);
                                last_segment_length = (res.len() as isize - 1 - slash) as usize;
                            }
                        }
                        last_slash_at = i;
                        dots = 0;
                        continue;
                    } else if !res.is_empty() {
                        res.clear();
                        last_segment_length = 0;
                        last_slash_at = i;
                        dots = 0;
                        continue;
                    }
                }
                if allow_above_root {
                    if !res.is_empty() {
                        res.push(SLASH);
                    }
                    res.extend_from_slice(&dotdot);
                    last_segment_length = 2;
                }
            } else {
                let from = (last_slash_at + 1) as usize;
                if !res.is_empty() {
                    res.push(SLASH);
                }
                res.extend_from_slice(&path[from..index]);
                last_segment_length = index - from;
            }
            last_slash_at = i;
            dots = 0;
        } else if ch == DOT && dots != -1 {
            dots += 1;
        } else {
            dots = -1;
        }
    }
    res
}

/// pathe's `normalize`.
pub(crate) fn normalize(path: &[u16]) -> Text {
    if path.is_empty() {
        return units(".");
    }
    let path = normalize_windows(path);
    let unc = is_sep(path.first()) && is_sep(path.get(1));
    let absolute = is_absolute(&path);
    let trailing = path.last() == Some(&SLASH);
    let mut res = normalize_string(&path, !absolute);
    if res.is_empty() {
        return units(match (absolute, trailing) {
            (true, _) => "/",
            (false, true) => "./",
            _ => ".",
        });
    }
    if trailing {
        res.push(SLASH);
    }
    if is_drive_letter(&res) {
        res.push(SLASH);
    }
    if unc {
        let prefix = if absolute { "//" } else { "//./" };
        return [units(prefix), res].concat();
    }
    if absolute && !is_absolute(&res) {
        return [vec![SLASH], res].concat();
    }
    res
}

/// pathe's `join` of two segments.
fn join(a: &[u16], b: &[u16]) -> Text {
    let mut path: Text = Vec::new();
    for seg in [a, b] {
        if seg.is_empty() {
            continue;
        }
        if path.is_empty() {
            path.extend_from_slice(seg);
            continue;
        }
        let trailing = path.last() == Some(&SLASH);
        let leading = seg.first() == Some(&SLASH);
        if trailing && leading {
            path.extend_from_slice(&seg[1..]);
        } else {
            if !trailing && !leading {
                path.push(SLASH);
            }
            path.extend_from_slice(seg);
        }
    }
    normalize(&path)
}

/// pathe's `dirname`.
fn dirname(p: &[u16]) -> Text {
    let mut q = normalize_windows(p);
    if q.last() == Some(&SLASH) {
        q.pop();
    }
    let mut segments: Vec<Text> = q.split(|u| *u == SLASH).map(<[u16]>::to_vec).collect();
    segments.pop();
    if segments.len() == 1 && is_drive_letter(&segments[0]) {
        segments[0].push(SLASH);
    }
    let joined = segments.join(&SLASH);
    if !joined.is_empty() {
        return joined;
    }
    units(if is_absolute(p) { "/" } else { "." })
}

/// pathe's `basename` without an extension.
fn basename(p: &[u16]) -> Text {
    normalize_windows(p)
        .split(|u| *u == SLASH)
        .rev()
        .find(|s| !s.is_empty())
        .map(<[u16]>::to_vec)
        .unwrap_or_default()
}

/// `a/b/c.tokens.json` is `c`: `.tokens.json`, `.tokens` or `.json` goes, in any case.
fn base_name(path: &[u16]) -> Text {
    let mut name = basename(path);
    let lower: String = String::from_utf16_lossy(&name).to_ascii_lowercase();
    for suffix in [".tokens.json", ".tokens", ".json"] {
        if lower.ends_with(suffix) && name.len() >= suffix.len() {
            name.truncate(name.len() - suffix.len());
            break;
        }
    }
    name
}

fn folder_of(path: &[u16]) -> Text {
    let folder = dirname(path);
    if folder == units(".") {
        Vec::new()
    } else {
        folder
    }
}

/// `normalize(path)` with every leading `../` and `/` removed.
fn picked_path(path: &[u16]) -> Text {
    let mut p = normalize(path);
    loop {
        if p.starts_with(&units("../")) {
            p.drain(..3);
        } else if p.first() == Some(&SLASH) {
            p.remove(0);
        } else {
            return p;
        }
    }
}

fn resolve_ref(from: &[u16], reference: &[u16]) -> Text {
    if reference.first() == Some(&SLASH) {
        picked_path(reference)
    } else {
        picked_path(&join(&folder_of(from), reference))
    }
}

/// A value `JSON.parse` returns.
fn from_json(json: &Json) -> JsValue {
    match json {
        Json::Null => JsValue::Null,
        Json::Bool(b) => JsValue::Bool(*b),
        Json::Num(n) => JsValue::Number(*n),
        Json::Str(s) => JsValue::String(s.clone()),
        Json::Arr(items) => JsValue::Array(items.iter().map(from_json).collect()),
        Json::Obj(entries) => {
            let mut object = JsObject::new();
            for (key, value) in entries {
                object.insert(key, from_json(value));
            }
            JsValue::Object(object)
        }
    }
}

/// `input && typeof input === 'object'`.
fn is_object(value: &JsValue) -> bool {
    !matches!(
        value,
        JsValue::Undefined
            | JsValue::Null
            | JsValue::Bool(_)
            | JsValue::Number(_)
            | JsValue::String(_)
            | JsValue::BigInt(_)
    )
}

/// valibot's `record(string(), unknown())`: a copy of the own enumerable keys but `__proto__`,
/// `prototype` and `constructor`.
fn record(value: &JsValue) -> Option<JsObject> {
    if !is_object(value) {
        return None;
    }
    let mut out = JsObject::new();
    for (key, item) in spread(value) {
        let skipped = ["__proto__", "prototype", "constructor"]
            .iter()
            .any(|k| units(k) == key);
        if !skipped {
            out.insert(&key, item);
        }
    }
    Some(out)
}

/// valibot's `record(string(), string())`.
fn string_record(value: &JsValue) -> Option<JsObject> {
    let copy = record(value)?;
    let strings = copy.iter().all(|(_, v)| matches!(v, JsValue::String(_)));
    strings.then_some(copy)
}

/// `key in input` for the keys these schemas name, none of which an object inherits.
fn has(value: &JsValue, key: &str) -> bool {
    match value {
        JsValue::Object(object) => object.contains_key(key),
        _ => false,
    }
}

fn own(value: &JsValue, key: &str) -> JsValue {
    match value {
        JsValue::Object(object) => object.get(key).cloned().unwrap_or(JsValue::Undefined),
        _ => JsValue::Undefined,
    }
}

/// An optional field of a valibot object: `Ok(None)` when absent, `Err` when of another type.
fn optional_string(value: &JsValue, key: &str) -> Result<Option<Text>, ()> {
    if !has(value, key) {
        return Ok(None);
    }
    match own(value, key) {
        JsValue::String(s) => Ok(Some(s)),
        _ => Err(()),
    }
}

fn optional_bool(value: &JsValue, key: &str) -> Result<Option<bool>, ()> {
    if !has(value, key) {
        return Ok(None);
    }
    match own(value, key) {
        JsValue::Bool(b) => Ok(Some(b)),
        _ => Err(()),
    }
}

fn text_value(text: &Option<Text>) -> JsValue {
    text.clone().map_or(JsValue::Undefined, JsValue::String)
}

fn extensions_of(node: &JsValue) -> JsValue {
    match own(node, "$extensions") {
        extensions @ JsValue::Object(_) => extensions,
        _ => JsValue::Object(JsObject::new()),
    }
}

/// What `modeExtensionSchema` reads from a file's extension.
#[derive(Default, Clone)]
struct Info {
    collection: Option<Text>,
    mode: Option<Text>,
    default: Option<bool>,
    condition: Option<Text>,
    mode_attribute: Option<Text>,
}

fn mode_info(parsed: &JsValue) -> Info {
    let ext = ops::get(&extensions_of(parsed), PAIRDRAW_EXTENSION).unwrap_or(JsValue::Undefined);
    if !is_object(&ext) {
        return Info::default();
    }
    let read = || -> Result<Info, ()> {
        Ok(Info {
            collection: optional_string(&ext, "collection")?,
            mode: optional_string(&ext, "mode")?,
            default: optional_bool(&ext, "default")?,
            condition: optional_string(&ext, "condition")?,
            mode_attribute: optional_string(&ext, "modeAttribute")?,
        })
    };
    read().unwrap_or_default()
}

/// A token as read.
#[derive(Clone)]
pub(crate) struct Token {
    path: Vec<Text>,
    name: Text,
    kind: Option<Text>,
    value: JsValue,
    description: Option<Text>,
    extensions: JsValue,
}

impl Token {
    pub(crate) fn to_js(&self) -> JsValue {
        let path = JsValue::Array(self.path.iter().cloned().map(JsValue::String).collect());
        JsValue::Object(JsObject::from_iter([
            ("path", path),
            ("name", JsValue::String(self.name.clone())),
            ("type", text_value(&self.kind)),
            ("value", self.value.clone()),
            ("description", text_value(&self.description)),
            ("extensions", self.extensions.clone()),
        ]))
    }

    fn key(&self) -> Text {
        self.path.join(&DOT)
    }
}

fn string_of(value: JsValue) -> Option<Text> {
    match value {
        JsValue::String(s) => Some(s),
        _ => None,
    }
}

fn visit(
    group: &JsValue,
    path: &[Text],
    inherited: Option<Text>,
    tokens: &mut Vec<Token>,
) -> Result<(), String> {
    let kind = string_of(ops::get(group, "$type")?).or(inherited);
    for (key, child) in entries(group)? {
        let dollar = key.first() == Some(&u16::from(b'$')) && key != units("$root");
        if dollar || !matches!(child, JsValue::Object(_)) {
            continue;
        }
        let at: Vec<Text> = [path, &[key]].concat();
        if !has(&child, "$value") {
            visit(&child, &at, kind.clone(), tokens)?;
            continue;
        }
        let extensions = extensions_of(&child);
        let own_ext = own(&extensions, PAIRDRAW_EXTENSION);
        let own_name = if is_object(&own_ext) {
            optional_string(&own_ext, "name").ok().flatten()
        } else {
            None
        };
        tokens.push(Token {
            name: own_name.unwrap_or_else(|| path_name_units(&at)),
            path: at,
            kind: string_of(own(&child, "$type")).or_else(|| kind.clone()),
            value: own(&child, "$value"),
            description: string_of(own(&child, "$description")),
            extensions,
        });
    }
    Ok(())
}

pub(crate) fn document_tokens(parsed: &JsValue) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    visit(parsed, &[], None, &mut tokens)?;
    Ok(tokens)
}

fn tokens_of(parsed: &JsValue) -> Vec<Token> {
    // Documents and sources are objects, which `Object.entries` takes.
    document_tokens(parsed).unwrap_or_default()
}

/// An insertion-ordered map with string keys, as `Map` keeps them.
struct Ordered<T>(Vec<(Text, T)>);

impl<T> Ordered<T> {
    fn new() -> Self {
        Self(Vec::new())
    }
    fn get(&self, key: &[u16]) -> Option<&T> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
    fn set(&mut self, key: Text, value: T) {
        match self.0.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = value,
            None => self.0.push((key, value)),
        }
    }
    fn into_values(self) -> Vec<T> {
        self.0.into_iter().map(|(_, v)| v).collect()
    }
}

struct Reader {
    documents: Ordered<JsValue>,
    used: Vec<Text>,
    issues: Vec<JsValue>,
}

impl Reader {
    fn use_path(&mut self, path: &[u16]) {
        if !self.used.iter().any(|p| p == path) {
            self.used.push(path.to_vec());
        }
    }
    fn is_used(&self, path: &[u16]) -> bool {
        self.used.iter().any(|p| p == path)
    }
}

fn issue(fields: Vec<(&str, JsValue)>) -> JsValue {
    JsValue::Object(JsObject::from_iter(fields))
}

#[derive(Clone)]
struct Mode {
    name: Text,
    tokens: Vec<Token>,
    is_default: bool,
    condition: Option<Text>,
}

struct Collection {
    name: Text,
    modes: Vec<Mode>,
    mode_attribute: Option<Text>,
}

impl Collection {
    fn to_js(&self) -> JsValue {
        let modes = self
            .modes
            .iter()
            .map(|m| {
                JsValue::Object(JsObject::from_iter([
                    ("name", JsValue::String(m.name.clone())),
                    (
                        "tokens",
                        JsValue::Array(m.tokens.iter().map(Token::to_js).collect()),
                    ),
                    ("isDefault", JsValue::Bool(m.is_default)),
                    ("condition", text_value(&m.condition)),
                ]))
            })
            .collect();
        JsValue::Object(JsObject::from_iter([
            ("name", JsValue::String(self.name.clone())),
            ("modes", JsValue::Array(modes)),
            ("modeAttribute", text_value(&self.mode_attribute)),
        ]))
    }
}

/// A resolver source: a `$ref`, or an inline document.
enum Source {
    Ref(Text),
    Inline(JsValue),
}

fn source(value: &JsValue) -> Option<Source> {
    if let JsValue::String(r) = own(value, "$ref") {
        return Some(Source::Ref(r));
    }
    record(value).map(|copy| Source::Inline(JsValue::Object(copy)))
}

fn sources(value: &JsValue) -> Option<Vec<Source>> {
    let JsValue::Array(items) = value else {
        return None;
    };
    items.iter().map(source).collect()
}

struct Modifier {
    contexts: Vec<(Text, Vec<Source>)>,
    default: Option<Text>,
}

struct Resolver {
    sets: Vec<(Text, Vec<Source>)>,
    modifiers: Vec<(Text, Modifier)>,
}

fn resolver(parsed: &JsValue) -> Option<Resolver> {
    if !matches!(own(parsed, "version"), JsValue::String(_)) {
        return None;
    }
    let mut out = Resolver {
        sets: Vec::new(),
        modifiers: Vec::new(),
    };
    if has(parsed, "sets") {
        for (name, set) in record(&own(parsed, "sets"))?.iter() {
            if !is_object(set) || !has(set, "sources") {
                return None;
            }
            out.sets
                .push((name.to_vec(), sources(&own(set, "sources"))?));
        }
    }
    if has(parsed, "modifiers") {
        for (name, modifier) in record(&own(parsed, "modifiers"))?.iter() {
            if !is_object(modifier) || !has(modifier, "contexts") {
                return None;
            }
            let mut contexts = Vec::new();
            for (context, list) in record(&own(modifier, "contexts"))?.iter() {
                contexts.push((context.to_vec(), sources(list)?));
            }
            let default = optional_string(modifier, "default").ok()?;
            out.modifiers
                .push((name.to_vec(), Modifier { contexts, default }));
        }
    }
    if !has(parsed, "resolutionOrder")
        || !matches!(own(parsed, "resolutionOrder"), JsValue::Array(_))
    {
        return None;
    }
    Some(out)
}

fn find_ref(reader: &Reader, from: &[u16], reference: &[u16]) -> Text {
    let path = resolve_ref(from, reference);
    if reader.documents.get(&path).is_some() {
        return path;
    }
    let name = basename(&path);
    let matches: Vec<&Text> = reader
        .documents
        .0
        .iter()
        .map(|(k, _)| k)
        .filter(|k| basename(k) == name)
        .collect();
    match matches.as_slice() {
        [only] => (*only).clone(),
        _ => path,
    }
}

fn source_tokens(reader: &mut Reader, from: &[u16], list: &[Source]) -> (Vec<Token>, Info) {
    let mut by_path: Ordered<Token> = Ordered::new();
    let mut info = Info::default();
    for item in list {
        let parsed = match item {
            Source::Ref(reference) => {
                let path = find_ref(reader, from, reference);
                let parsed = reader.documents.get(&path).cloned();
                if parsed.is_none() {
                    reader.issues.push(issue(vec![
                        ("kind", JsValue::string("missing-file")),
                        ("file", JsValue::String(path.clone())),
                        ("from", JsValue::String(from.to_vec())),
                    ]));
                }
                reader.use_path(&path);
                parsed
            }
            Source::Inline(document) => Some(document.clone()),
        };
        let Some(parsed) = parsed else { continue };
        if info.collection.as_ref().is_none_or(Vec::is_empty) {
            info = mode_info(&parsed);
        }
        for token in tokens_of(&parsed) {
            by_path.set(token.key(), token);
        }
    }
    (by_path.into_values(), info)
}

fn read_resolver(reader: &mut Reader, path: &[u16], parsed: &JsValue) -> Vec<Collection> {
    let Some(resolver) = resolver(parsed) else {
        reader.issues.push(issue(vec![
            ("kind", JsValue::string("invalid-file")),
            ("file", JsValue::String(path.to_vec())),
        ]));
        return Vec::new();
    };
    let mut collections = Vec::new();
    for (name, list) in &resolver.sets {
        let (tokens, info) = source_tokens(reader, path, list);
        collections.push(Collection {
            name: info.collection.clone().unwrap_or_else(|| name.clone()),
            modes: vec![Mode {
                name: info.mode.clone().unwrap_or_else(|| units("Mode 1")),
                tokens,
                is_default: true,
                condition: info.condition.clone(),
            }],
            mode_attribute: info.mode_attribute,
        });
    }
    for (name, modifier) in &resolver.modifiers {
        let default_name = modifier
            .default
            .clone()
            .or_else(|| modifier.contexts.first().map(|(c, _)| c.clone()));
        let modes: Vec<(Text, Vec<Token>, Info)> = modifier
            .contexts
            .iter()
            .map(|(context, list)| {
                let (tokens, info) = source_tokens(reader, path, list);
                (context.clone(), tokens, info)
            })
            .collect();
        let truthy = |t: &Option<Text>| t.as_ref().is_some_and(|t| !t.is_empty());
        let collection_name = modes
            .iter()
            .find(|(_, _, info)| truthy(&info.collection))
            .and_then(|(_, _, info)| info.collection.clone());
        let mode_attribute = modes
            .iter()
            .find(|(_, _, info)| truthy(&info.mode_attribute))
            .and_then(|(_, _, info)| info.mode_attribute.clone());
        collections.push(Collection {
            name: collection_name.unwrap_or_else(|| name.clone()),
            modes: modes
                .into_iter()
                .map(|(context, tokens, info)| Mode {
                    is_default: Some(&context) == default_name.as_ref(),
                    name: info.mode.unwrap_or(context),
                    tokens,
                    condition: info.condition,
                })
                .collect(),
            mode_attribute,
        });
    }
    collections
}

struct Theme {
    name: Text,
    group: Option<Text>,
    selected: JsObject,
}

fn themes(value: &JsValue) -> Option<Vec<Theme>> {
    let JsValue::Array(items) = value else {
        return None;
    };
    items
        .iter()
        .map(|item| {
            if !is_object(item) {
                return None;
            }
            let JsValue::String(name) = own(item, "name") else {
                return None;
            };
            let group = optional_string(item, "group").ok()?;
            let selected = if has(item, "selectedTokenSets") {
                string_record(&own(item, "selectedTokenSets"))?
            } else {
                JsObject::new()
            };
            Some(Theme {
                name,
                group,
                selected,
            })
        })
        .collect()
}

fn set_document(reader: &mut Reader, path: &[u16], parsed: &JsValue, name: &[u16]) -> JsValue {
    if base_name(path) != units("$themes") {
        return match parsed {
            JsValue::Object(object) => match object.get(name) {
                Some(document @ JsValue::Object(_)) => document.clone(),
                _ => JsValue::Object(JsObject::new()),
            },
            _ => JsValue::Object(JsObject::new()),
        };
    }
    let set_path = resolve_ref(path, &[name, &units(".json")].concat());
    reader.use_path(&set_path);
    reader
        .documents
        .get(&set_path)
        .cloned()
        .unwrap_or_else(|| JsValue::Object(JsObject::new()))
}

fn read_themes(
    reader: &mut Reader,
    path: &[u16],
    parsed: &JsValue,
    list: &[Theme],
) -> Vec<Collection> {
    let mut groups: Ordered<Vec<Mode>> = Ordered::new();
    let mut enabled: Vec<Text> = Vec::new();
    for theme in list {
        let sets: Vec<Text> = theme
            .selected
            .iter()
            .filter(|(_, state)| is_str(state, "enabled"))
            .map(|(name, _)| name.to_vec())
            .collect();
        for name in &sets {
            if !enabled.contains(name) {
                enabled.push(name.clone());
            }
        }
        let mut by_path: Ordered<Token> = Ordered::new();
        for name in &sets {
            let document = set_document(reader, path, parsed, name);
            for token in tokens_of(&document) {
                by_path.set(token.key(), token);
            }
        }
        let group = theme.group.clone().unwrap_or_else(|| units("Themes"));
        let mut modes = groups.get(&group).cloned().unwrap_or_default();
        let is_default = modes.is_empty();
        modes.push(Mode {
            name: theme.name.clone(),
            tokens: by_path.into_values(),
            is_default,
            condition: None,
        });
        groups.set(group, modes);
    }
    let mut referenced: Vec<Text> = Vec::new();
    for theme in list {
        for name in theme.selected.keys() {
            if !enabled.iter().any(|e| e == name) && !referenced.iter().any(|r| r == name) {
                referenced.push(name.to_vec());
            }
        }
    }
    let mut collections: Vec<Collection> = referenced
        .into_iter()
        .map(|name| {
            let document = set_document(reader, path, parsed, &name);
            Collection {
                name,
                modes: vec![Mode {
                    name: units("Mode 1"),
                    tokens: tokens_of(&document),
                    is_default: true,
                    condition: None,
                }],
                mode_attribute: None,
            }
        })
        .collect();
    for (name, modes) in groups.0 {
        collections.push(Collection {
            name,
            modes,
            mode_attribute: None,
        });
    }
    collections
}

fn read_mode_files(paths: &[Text], reader: &Reader) -> Vec<Collection> {
    let mut collections: Ordered<Collection> = Ordered::new();
    for path in paths {
        let Some(parsed) = reader.documents.get(path) else {
            continue;
        };
        let info = mode_info(parsed);
        let folder = folder_of(path);
        let key = if !folder.is_empty() {
            folder.clone()
        } else {
            info.collection.clone().unwrap_or_default()
        };
        let at = match collections.0.iter().position(|(k, _)| *k == key) {
            Some(at) => at,
            None => {
                let base = basename(&folder);
                let fallback = if base.is_empty() {
                    units("Tokens")
                } else {
                    base
                };
                collections.0.push((
                    key,
                    Collection {
                        name: info.collection.clone().unwrap_or(fallback),
                        modes: Vec::new(),
                        mode_attribute: None,
                    },
                ));
                collections.0.len() - 1
            }
        };
        let collection = &mut collections.0[at].1;
        if collection.mode_attribute.is_none() {
            collection.mode_attribute = info.mode_attribute.clone();
        }
        let is_default = info.default.unwrap_or(collection.modes.is_empty());
        collection.modes.push(Mode {
            name: info.mode.clone().unwrap_or_else(|| base_name(path)),
            tokens: tokens_of(parsed),
            is_default,
            condition: info.condition.clone(),
        });
    }
    collections.into_values()
}

const COMPOSITE_TYPES: [&str; 7] = [
    "typography",
    "shadow",
    "border",
    "gradient",
    "transition",
    "strokeStyle",
    "cubicBezier",
];

pub(crate) fn read_design_tokens(files: &JsValue) -> Result<JsValue, String> {
    let mut reader = Reader {
        documents: Ordered::new(),
        used: Vec::new(),
        issues: Vec::new(),
    };
    for file in iterate(files, "files")? {
        let text = ops::get(&file, "text")?;
        let document = match &text {
            JsValue::String(s) => js_json::parse(s).and_then(|json| record(&from_json(&json))),
            _ => None,
        };
        match document {
            Some(document) => {
                let JsValue::String(path) = ops::get(&file, "path")? else {
                    return Err("TypeError: path.replace is not a function".into());
                };
                reader
                    .documents
                    .set(picked_path(&path), JsValue::Object(document));
            }
            None => reader.issues.push(issue(vec![
                ("kind", JsValue::string("invalid-file")),
                ("file", ops::get(&file, "path")?),
            ])),
        }
    }
    let mut collections: Vec<Collection> = Vec::new();
    let documents: Vec<(Text, JsValue)> = reader.documents.0.clone();
    for (path, parsed) in &documents {
        if !(has(parsed, "resolutionOrder") && has(parsed, "version")) {
            continue;
        }
        reader.use_path(path);
        collections.extend(read_resolver(&mut reader, path, parsed));
    }
    for (path, parsed) in &documents {
        let list = if base_name(path) == units("$themes") {
            themes(parsed)
        } else {
            themes(&own(parsed, "$themes"))
        };
        let Some(list) = list.filter(|_| !reader.is_used(path)) else {
            continue;
        };
        reader.use_path(path);
        collections.extend(read_themes(&mut reader, path, parsed, &list));
    }
    let remaining: Vec<Text> = documents
        .iter()
        .map(|(p, _)| p.clone())
        .filter(|p| !reader.is_used(p))
        .collect();
    collections.extend(read_mode_files(&remaining, &reader));

    let mut composites: Ordered<Token> = Ordered::new();
    let mut kept = Vec::new();
    for mut collection in collections {
        for mode in &mut collection.modes {
            mode.tokens.retain(|token| {
                let kind = token.kind.clone().unwrap_or_default();
                let composite = COMPOSITE_TYPES.iter().any(|c| units(c) == kind);
                if composite {
                    composites.set(token.key(), token.clone());
                }
                !composite
            });
        }
        if collection.modes.iter().any(|m| !m.tokens.is_empty()) {
            kept.push(collection.to_js());
        }
    }
    let composites = composites.into_values().iter().map(Token::to_js).collect();
    Ok(JsValue::Object(JsObject::from_iter([
        ("collections", JsValue::Array(kept)),
        ("composites", JsValue::Array(composites)),
        ("issues", JsValue::Array(reader.issues)),
    ])))
}
