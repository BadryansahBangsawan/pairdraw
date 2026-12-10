//! `fixes.ts` (`safeFixes`) and `utils.ts`.
//!
//! The name patterns are written out by hand: JavaScript's `/i` without `u` folds only ASCII
//! letters onto the pattern's ASCII letters, `\d` and `[a-z]` are ASCII, and `\s` is
//! JavaScript's whitespace set.

use super::rt::*;

/// The layer types `isDefaultName` accepts, as written in its pattern.
const DEFAULT_NAMES: [&str; 13] = [
    "Frame",
    "Rectangle",
    "Ellipse",
    "Line",
    "Text",
    "Group",
    "Vector",
    "Polygon",
    "Star",
    "Section",
    "Component",
    "Instance",
    "Slice",
];

/// `COMPONENT_TREE_TYPES`.
const COMPONENT_TREE_TYPES: [&str; 3] = ["COMPONENT", "COMPONENT_SET", "INSTANCE"];

pub fn safe_fixes(a: &[V]) -> R<V> {
    let messages = arg(a, 0);
    let mut out = Vec::new();
    for message in array(&messages, "flatMap", "messages")? {
        let node_id = destructure(&message, "nodeId", "message")?;
        let fix = get(&message, "fix")?;
        if truthy(&fix) {
            out.push(obj(vec![("nodeId", node_id), ("fix", fix)]));
        }
    }
    Ok(arr(out))
}

fn is_space(u: u16) -> bool {
    char::from_u32(u32::from(u)).is_some_and(js_value::ops::is_js_space)
}

pub fn is_default_name(a: &[V]) -> R<V> {
    let name = js_value::ops::to_js_string(&arg(a, 0))?;
    let matches = DEFAULT_NAMES.iter().any(|word| {
        let word: Vec<u16> = word.encode_utf16().collect();
        if name.len() < word.len() || !name.iter().zip(&word).all(|(c, w)| fold(*c) == fold(*w)) {
            return false;
        }
        let rest = &name[word.len()..];
        let spaces = rest.iter().take_while(|u| is_space(**u)).count();
        rest[spaces..]
            .iter()
            .all(|u| (b'0' as u16..=b'9' as u16).contains(u))
    });
    Ok(V::Bool(matches))
}

/// ASCII case folding, the only folding `/i` without `u` applies to these patterns.
fn fold(u: u16) -> u16 {
    if upper(u) { u + 32 } else { u }
}

fn lower(u: u16) -> bool {
    (u16::from(b'a')..=u16::from(b'z')).contains(&u)
}

fn upper(u: u16) -> bool {
    (u16::from(b'A')..=u16::from(b'Z')).contains(&u)
}

fn digit(u: u16) -> bool {
    (u16::from(b'0')..=u16::from(b'9')).contains(&u)
}

/// `text.replaceAll(/(first)(second)/g, '$1 $2')`.
fn split_pairs(text: &[u16], first: fn(u16) -> bool, second: fn(u16) -> bool) -> Vec<u16> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if i + 1 < text.len() && first(text[i]) && second(text[i + 1]) {
            out.extend([text[i], u16::from(b' '), text[i + 1]]);
            i += 2;
        } else {
            out.push(text[i]);
            i += 1;
        }
    }
    out
}

/// `String.prototype.toLowerCase`.
fn to_lower(text: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(text.len());
    let mut chunk: Vec<u16> = Vec::new();
    let flush = |chunk: &mut Vec<u16>, out: &mut Vec<u16>| {
        if !chunk.is_empty() {
            let s = String::from_utf16_lossy(chunk).to_lowercase();
            out.extend(s.encode_utf16());
            chunk.clear();
        }
    };
    for unit in char::decode_utf16(text.iter().copied()) {
        match unit {
            Ok(c) => {
                let mut buf = [0u16; 2];
                chunk.extend_from_slice(c.encode_utf16(&mut buf));
            }
            Err(e) => {
                flush(&mut chunk, &mut out);
                out.push(e.unpaired_surrogate());
            }
        }
    }
    flush(&mut chunk, &mut out);
    out
}

pub fn name_words(a: &[V]) -> R<V> {
    let name = arg(a, 0);
    let text = match &name {
        V::String(u) => u.clone(),
        V::Undefined | V::Null => return Err(ops_readable(&name, "replaceAll")),
        _ => return Err("TypeError: name.replaceAll is not a function".into()),
    };
    let text = split_pairs(&text, |u| lower(u) || digit(u), upper);
    let text = split_pairs(&text, |u| lower(u) || upper(u), digit);
    let text = to_lower(&text);
    let words = text
        .split(|u| !(lower(*u) || digit(*u)))
        .filter(|w| !w.is_empty())
        .map(|w| V::String(w.to_vec()))
        .collect();
    Ok(arr(words))
}

pub fn is_multiple_of(a: &[V]) -> R<V> {
    let value = n(&arg(a, 0))?;
    let base = arg(a, 1);
    let tolerance = n(&arg_or(a, 2, num(0.01)))?;
    if eq(&base, &num(0.0)) {
        return Ok(V::Bool(false));
    }
    let base = n(&base)?;
    let remainder = value % base;
    Ok(V::Bool(
        remainder < tolerance || base - remainder < tolerance,
    ))
}

pub fn get_node_path(a: &[V]) -> R<V> {
    let mut path = Vec::new();
    let mut current = arg(a, 0);
    while truthy(&current) {
        path.insert(0, get(&current, "name")?);
        current = get(&current, "parent")?;
    }
    Ok(arr(path))
}

fn owns(kind: &V) -> bool {
    COMPONENT_TREE_TYPES.iter().any(|t| eq(kind, &s(t)))
}

pub fn owns_component_tree(a: &[V]) -> R<V> {
    Ok(V::Bool(owns(&arg(a, 0))))
}

pub fn in_component_tree(a: &[V]) -> R<V> {
    let mut current = get(&arg(a, 0), "parent")?;
    while truthy(&current) {
        if owns(&get(&current, "type")?) {
            return Ok(V::Bool(true));
        }
        current = get(&current, "parent")?;
    }
    Ok(V::Bool(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_names_into_words() {
        assert_eq!(
            name_words(&[s("IconButton2")]),
            Ok(arr(vec![s("icon"), s("button"), s("2")]))
        );
    }

    #[test]
    fn default_names_fold_ascii_only() {
        assert_eq!(is_default_name(&[s("frame 12")]), Ok(V::Bool(true)));
        assert_eq!(is_default_name(&[s("Frames")]), Ok(V::Bool(false)));
        assert_eq!(is_default_name(&[s("\u{17f}tar")]), Ok(V::Bool(false)));
    }
}
