//! The function library fontoxpath registers in the namespaces `query_nodes` reaches.

use std::cmp::Ordering;
use std::rc::Rc;

use super::Failure;
use super::ast::{ItemType, Occur, QName, SeqType};
use super::casts;
use super::datetime::{DateTime, Duration, days_from_civil, parse_duration};
use super::eval::{Eval, Focus};
use super::parser::{ARRAY_NS, FN_NS, MAP_NS, MATH_NS, XS_NS, prefix_ns};
use super::signatures::{ARITIES, REGISTRY};
use super::tree::Node;
use super::value::{
    AKind, AValue, ArrayValue, Atomic, FnValue, Item, MapValue, NativeFunction, atomize,
    atomize_all, ebv, numeric_of, same_key,
};

const FONTOXPATH_NS: &str = "http://fontoxml.com/fontoxpath";
const ERR_NS: &str = "http://www.w3.org/2005/xqt-errors";

// ---------------------------------------------------------------- registration

fn arities_of(ns: &str, local: &str) -> Option<&'static [u8]> {
    ARITIES
        .iter()
        .find(|(found_ns, found_local, _)| *found_ns == ns && *found_local == local)
        .map(|(_, _, arities)| *arities)
}

pub(crate) fn registered(name: &QName, arity: usize) -> bool {
    let Some(ns) = &name.ns else { return false };
    if ns == XS_NS {
        return arity == 1 && casts::known_type(&name.local);
    }
    if name.local == "concat" && ns == FN_NS && arity >= 2 {
        return true;
    }
    arities_of(ns, &name.local).is_some_and(|arities| arities.contains(&(arity as u8)))
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0_usize; b.len() + 1];
    for i in 1..=a.len() {
        current[0] = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            current[j] = (previous[j] + 1)
                .min(current[j - 1] + 1)
                .min(previous[j - 1] + cost);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

pub(crate) fn unknown_function(name: &QName, arity: usize) -> Failure {
    let local = name.local.as_str();
    let mut order: Vec<(&str, &str)> = Vec::new();
    for sig in REGISTRY {
        if !order
            .iter()
            .any(|(ns, found)| *ns == sig.ns && *found == sig.local)
        {
            order.push((sig.ns, sig.local));
        }
    }
    let mut scored: Vec<(usize, usize, &str, &str)> = order
        .iter()
        .enumerate()
        .map(|(index, (ns, found))| (levenshtein(local, found), index, *ns, *found))
        .collect();
    scored.sort_by_key(|(distance, _, _, _)| *distance);
    let limit = local.chars().count() as f64 / 2.0;
    let mut chosen: Vec<(&str, &str)> = Vec::new();
    for (distance, _, ns, found) in scored.iter().take(5) {
        if (*distance as f64) < limit {
            chosen.push((*ns, *found));
        }
    }
    let mut signatures: Vec<String> = Vec::new();
    for (ns, found) in chosen {
        for sig in REGISTRY
            .iter()
            .filter(|sig| sig.ns == ns && sig.local == found)
        {
            signatures.push(format!("Q{{{}}}{} ({})", sig.ns, sig.local, sig.args));
            if signatures.len() == 5 {
                break;
            }
        }
        if signatures.len() == 5 {
            break;
        }
    }
    let suggestion = if signatures.is_empty() {
        "No similar functions found.".to_owned()
    } else {
        let count = signatures.len();
        let mut text = String::from("Did you mean ");
        for (index, signature) in signatures.iter().enumerate() {
            if index > 0 {
                text.push_str(if index + 1 == count { " or " } else { ", " });
            }
            text.push('"');
            text.push_str(signature);
            text.push('"');
        }
        text.push('?');
        text
    };
    let function = match &name.ns {
        Some(ns) => format!("Q{{{ns}}}{local}"),
        None => local.to_owned(),
    };
    Failure::Query(format!(
        "XPST0017: Function {function} with arity of {arity} not registered. {suggestion}"
    ))
}

// ---------------------------------------------------------------- argument conversion

enum Need {
    Optional,
    One,
}

fn multiplicity(ty: &str, function: &str, need: &Need, got: &str) -> Failure {
    let expected = match need {
        Need::Optional => "\"?\", but got \"+\"".to_owned(),
        Need::One => "exactly one".to_owned(),
    };
    Failure::Query(format!(
        "XPTY0004: Multiplicity of function argument of type {ty} for {function} is incorrect. Expected {expected}{}.",
        if matches!(need, Need::Optional) {
            format!(", but got \"{got}\"")
        } else {
            String::new()
        }
    ))
}

fn optional_one<'a>(
    args: &'a [Vec<Item>],
    index: usize,
    ty: &str,
    function: &str,
    need: &Need,
) -> Result<Option<&'a [Item]>, Failure> {
    let value = args.get(index).map_or(&[][..], Vec::as_slice);
    match value.len() {
        0 if matches!(need, Need::Optional) => Ok(None),
        0 => Err(multiplicity(ty, function, need, "?")),
        1 => Ok(Some(value)),
        _ => Err(multiplicity(ty, function, need, "+")),
    }
}

fn conversion_error(atom: &Atomic, ty: &str, function: &str) -> Failure {
    Failure::Query(format!(
        "XPTY0004 Unable to cast argument of type {} to type {ty} while calling {function}",
        atom.kind_name()
    ))
}

fn atomic_arg(
    eval: &mut Eval<'_, '_>,
    args: &[Vec<Item>],
    index: usize,
    ty: &str,
    function: &str,
    need: &Need,
) -> Result<Option<Atomic>, Failure> {
    let Some(value) = optional_one(args, index, ty, function, need)? else {
        return Ok(None);
    };
    Ok(Some(atomize(&value[0], eval.tree)?))
}

fn string_arg(
    eval: &mut Eval<'_, '_>,
    args: &[Vec<Item>],
    index: usize,
    function: &str,
    need: &Need,
) -> Result<Option<String>, Failure> {
    let ty = if matches!(need, Need::Optional) {
        "xs:string?"
    } else {
        "xs:string"
    };
    let Some(atom) = atomic_arg(eval, args, index, ty, function, need)? else {
        return Ok(None);
    };
    Ok(Some(match &atom.value {
        AValue::Str(text) => text.clone(),
        _ if atom.kind.is_string_like() => atom.string_value(),
        _ => return Err(conversion_error(&atom, ty, function)),
    }))
}

/// The declared parameter is `xs:string?` for most functions: an empty argument is "".
fn required_string(
    eval: &mut Eval<'_, '_>,
    args: &[Vec<Item>],
    index: usize,
    function: &str,
) -> Result<String, Failure> {
    string_arg(eval, args, index, function, &Need::Optional).map(|found| found.unwrap_or_default())
}

/// A parameter declared `xs:string`, where an empty or repeated argument is a multiplicity error.
fn exact_string(
    eval: &mut Eval<'_, '_>,
    args: &[Vec<Item>],
    index: usize,
    function: &str,
) -> Result<String, Failure> {
    string_arg(eval, args, index, function, &Need::One).map(|found| found.unwrap_or_default())
}

fn optional_string(
    eval: &mut Eval<'_, '_>,
    args: &[Vec<Item>],
    index: usize,
    function: &str,
) -> Result<Option<String>, Failure> {
    string_arg(eval, args, index, function, &Need::Optional)
}

fn numeric_arg(
    eval: &mut Eval<'_, '_>,
    args: &[Vec<Item>],
    index: usize,
    function: &str,
) -> Result<Option<f64>, Failure> {
    let Some(atom) = atomic_arg(eval, args, index, "xs:numeric?", function, &Need::Optional)?
    else {
        return Ok(None);
    };
    if atom.kind.is_numeric() {
        return Ok(atom.as_number());
    }
    if atom.kind == AKind::Untyped {
        let text = atom.string_value();
        return Atomic::cast_double(&text)
            .map(Some)
            .ok_or_else(|| super::value::cast_failure(&text, "xs:double"));
    }
    Err(conversion_error(&atom, "xs:numeric?", function))
}

fn integer_arg_required(
    eval: &mut Eval<'_, '_>,
    args: &[Vec<Item>],
    index: usize,
    function: &str,
) -> Result<f64, Failure> {
    let Some(atom) = atomic_arg(eval, args, index, "xs:integer", function, &Need::One)? else {
        return Err(multiplicity("xs:integer", function, &Need::One, "?"));
    };
    match atom.as_number() {
        Some(number) if atom.kind == AKind::Integer => Ok(number),
        Some(number) if atom.kind == AKind::Decimal && number.fract() == 0.0 => Ok(number),
        _ => Err(conversion_error(&atom, "xs:integer", function)),
    }
}

fn node_arg<'a>(
    eval: &mut Eval<'_, '_>,
    args: &'a [Vec<Item>],
    index: usize,
    function: &str,
    need: &Need,
) -> Result<Option<&'a Node>, Failure> {
    let ty = if matches!(need, Need::Optional) {
        "node()?"
    } else {
        "node()"
    };
    let Some(value) = optional_one(args, index, ty, function, need)? else {
        return Ok(None);
    };
    match &value[0] {
        Item::Node(node) => Ok(Some(node)),
        item => Err(conversion_error(
            &super::value::atomize(item, eval.tree)?,
            ty,
            function,
        )),
    }
}

fn sequence_arg(args: &[Vec<Item>], index: usize) -> &[Item] {
    args.get(index).map_or(&[][..], Vec::as_slice)
}

fn string_sequence(
    eval: &mut Eval<'_, '_>,
    items: &[Item],
    function: &str,
) -> Result<Vec<String>, Failure> {
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let atom = atomize(item, eval.tree)?;
        out.push(match &atom.value {
            AValue::Str(text) => text.clone(),
            _ if atom.kind.is_string_like() => atom.string_value(),
            _ => return Err(conversion_error(&atom, "xs:string", function)),
        });
    }
    Ok(out)
}

pub(crate) fn call(
    eval: &mut Eval<'_, '_>,
    name: &QName,
    args: &[Vec<Item>],
    focus: &Focus,
) -> Result<Vec<Item>, Failure> {
    let Some(ns) = &name.ns else {
        return Err(unknown_function(name, args.len()));
    };
    if !registered(name, args.len()) {
        return Err(unknown_function(name, args.len()));
    }
    let local = name.local.as_str();
    match ns.as_str() {
        FN_NS => fn_call(eval, local, args, focus),
        MATH_NS => math_call(local, args, eval),
        MAP_NS => map_call(eval, local, args),
        ARRAY_NS => array_call(eval, local, args),
        FONTOXPATH_NS => fontoxpath_call(eval, local, args),
        _ if ns == XS_NS => {
            if args.len() != 1 {
                return Err(unknown_function(name, args.len()));
            }
            let atom = atomic_arg(eval, args, 0, "xs:anyAtomicType?", local, &Need::One)?;
            match atom {
                Some(atom) => Ok(vec![Item::Atom(casts::cast(&atom, local)?)]),
                None => Ok(Vec::new()),
            }
        }
        _ => Err(unknown_function(name, args.len())),
    }
}

fn atom_vec(atom: Atomic) -> Vec<Item> {
    vec![Item::Atom(atom)]
}

fn number_vec(kind: AKind, value: f64) -> Vec<Item> {
    atom_vec(Atomic::number(kind, value))
}

fn bool_vec(value: bool) -> Vec<Item> {
    atom_vec(Atomic::boolean(value))
}

fn string_vec(value: impl Into<String>) -> Vec<Item> {
    atom_vec(Atomic::string(AKind::String, value))
}

fn fn_call(
    eval: &mut Eval<'_, '_>,
    name: &str,
    args: &[Vec<Item>],
    focus: &Focus,
) -> Result<Vec<Item>, Failure> {
    Ok(match name {
        "true" => bool_vec(true),
        "false" => bool_vec(false),
        "not" => {
            let value = sequence_arg(args, 0);
            bool_vec(!ebv(value)?)
        }
        "boolean" => bool_vec(ebv(sequence_arg(args, 0))?),
        "exists" => bool_vec(!sequence_arg(args, 0).is_empty()),
        "empty" => bool_vec(sequence_arg(args, 0).is_empty()),
        "count" => number_vec(AKind::Integer, sequence_arg(args, 0).len() as f64),
        "position" => number_vec(AKind::Integer, focus.position as f64),
        "last" => number_vec(AKind::Integer, focus.size as f64),
        "string" if args.is_empty() => match &focus.item {
            Some(item) => string_vec(item.string_value(eval.tree)?),
            None => string_vec(String::new()),
        },
        "number" if args.is_empty() => {
            let number = match &focus.item {
                Some(item) => atomize(item, eval.tree)
                    .ok()
                    .and_then(|atom| numeric_of(&atom).ok())
                    .unwrap_or(f64::NAN),
                None => f64::NAN,
            };
            number_vec(AKind::Double, number)
        }
        "data" if args.is_empty() => match &focus.item {
            Some(item) => vec![Item::Atom(atomize(item, eval.tree)?)],
            None => Vec::new(),
        },
        "string-length" if args.is_empty() => match &focus.item {
            Some(item) => number_vec(
                AKind::Integer,
                item.string_value(eval.tree)?.chars().count() as f64,
            ),
            None => number_vec(AKind::Integer, 0.0),
        },
        "normalize-space" if args.is_empty() => match &focus.item {
            Some(item) => {
                let text = item.string_value(eval.tree)?;
                string_vec(
                    text.split([' ', '\t', '\n', '\r'])
                        .filter(|part| !part.is_empty())
                        .collect::<Vec<_>>()
                        .join(" "),
                )
            }
            None => string_vec(String::new()),
        },
        "string" => match optional_one(args, 0, "item()?", name, &Need::Optional)? {
            None => string_vec(String::new()),
            Some(value) => {
                let mut text = String::new();
                for item in value {
                    text.push_str(&item.string_value(eval.tree)?);
                }
                string_vec(text)
            }
        },
        "number" => {
            let value = sequence_arg(args, 0);
            let number = match value {
                [] => f64::NAN,
                [item] => match atomize(item, eval.tree) {
                    Ok(atom) => match &atom.value {
                        AValue::Num(n) => *n,
                        AValue::Bool(b) => f64::from(u8::from(*b)),
                        AValue::Str(text) => Atomic::cast_double(text).unwrap_or(f64::NAN),
                        _ => f64::NAN,
                    },
                    Err(_) => f64::NAN,
                },
                _ => f64::NAN,
            };
            number_vec(AKind::Double, number)
        }
        "data" => {
            let value = match optional_one(args, 0, "item()*", name, &Need::Optional)? {
                None => Vec::new(),
                Some(items) => items.to_vec(),
            };
            let mut out = Vec::new();
            for item in value {
                out.push(Item::Atom(atomize(&item, eval.tree)?));
            }
            out
        }
        "concat" => {
            let mut text = String::new();
            for index in 0..args.len() {
                let atom = atomic_arg(
                    eval,
                    args,
                    index,
                    "xs:anyAtomicType?",
                    name,
                    &Need::Optional,
                )?;
                if let Some(atom) = atom {
                    match &atom.value {
                        AValue::Str(value) => text.push_str(value),
                        _ => text.push_str(&atom.string_value()),
                    }
                }
            }
            string_vec(text)
        }
        "string-length" => {
            let text = optional_string(eval, args, 0, name)?.unwrap_or_default();
            number_vec(AKind::Integer, text.chars().count() as f64)
        }
        "normalize-space" => {
            let text = optional_string(eval, args, 0, name)?.unwrap_or_default();
            string_vec(
                text.split([' ', '\t', '\n', '\r'])
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        }
        "upper-case" => {
            let text = required_string(eval, args, 0, name)?;
            string_vec(text.to_uppercase())
        }
        "lower-case" => {
            let text = required_string(eval, args, 0, name)?;
            string_vec(text.to_lowercase())
        }
        "contains" | "starts-with" | "ends-with" => {
            let a = optional_string(eval, args, 0, name)?.unwrap_or_default();
            let b = optional_string(eval, args, 1, name)?.unwrap_or_default();
            bool_vec(match name {
                "contains" => a.contains(&b),
                "starts-with" => a.starts_with(&b),
                _ => a.ends_with(&b),
            })
        }
        "substring-before" | "substring-after" => {
            let a = optional_string(eval, args, 0, name)?.unwrap_or_default();
            let b = optional_string(eval, args, 1, name)?.unwrap_or_default();
            let found = if b.is_empty() {
                Some(if name == "substring-before" {
                    0
                } else {
                    a.len()
                })
            } else {
                a.find(&b).map(|at| {
                    if name == "substring-before" {
                        at
                    } else {
                        at + b.len()
                    }
                })
            };
            string_vec(found.map_or_else(String::new, |at| a[at..].to_owned()))
        }
        "substring" => {
            let text = optional_string(eval, args, 0, name)?.unwrap_or_default();
            let start = numeric_arg(eval, args, 1, name)?.unwrap_or(f64::NAN);
            let length = match args.get(2) {
                Some(_) => numeric_arg(eval, args, 2, name)?.unwrap_or(f64::NAN),
                None => f64::INFINITY,
            };
            let start = round_half_up(start);
            let end = start + round_half_up(length);
            let chars: Vec<char> = text.chars().collect();
            let kept: String = chars
                .iter()
                .enumerate()
                .filter(|(index, _)| {
                    let position = (*index + 1) as f64;
                    position >= start && position < end
                })
                .map(|(_, c)| *c)
                .collect();
            string_vec(kept)
        }
        "string-join" => {
            let items = sequence_arg(args, 0);
            let parts = string_sequence(eval, items, name)?;
            let separator = if args.len() > 1 {
                exact_string(eval, args, 1, name)?
            } else {
                String::new()
            };
            string_vec(parts.join(&separator))
        }
        "compare" => {
            let a = optional_string(eval, args, 0, name)?;
            let b = optional_string(eval, args, 1, name)?;
            if args.len() > 2 {
                collation(args, 2)?;
            }
            match (a, b) {
                (Some(a), Some(b)) => number_vec(
                    AKind::Integer,
                    match a.cmp(&b) {
                        Ordering::Less => -1.0,
                        Ordering::Equal => 0.0,
                        Ordering::Greater => 1.0,
                    },
                ),
                _ => Vec::new(),
            }
        }
        "codepoint-equal" => {
            let a = optional_string(eval, args, 0, name)?;
            let b = optional_string(eval, args, 1, name)?;
            match (a, b) {
                (Some(a), Some(b)) => bool_vec(a == b),
                _ => Vec::new(),
            }
        }
        "translate" => {
            let text = optional_string(eval, args, 0, name)?.unwrap_or_default();
            let map = required_string(eval, args, 1, name)?;
            let to = required_string(eval, args, 2, name)?;
            let mut out = String::new();
            for c in text.chars() {
                match map.chars().position(|m| m == c) {
                    Some(index) => {
                        if let Some(replacement) = to.chars().nth(index) {
                            out.push(replacement);
                        }
                    }
                    None => out.push(c),
                }
            }
            string_vec(out)
        }
        "encode-for-uri" => {
            let text = optional_string(eval, args, 0, name)?.unwrap_or_default();
            string_vec(encode_uri(&text, true))
        }
        "iri-to-uri" => {
            let text = optional_string(eval, args, 0, name)?.unwrap_or_default();
            string_vec(encode_uri(&text, false))
        }
        "string-to-codepoints" => {
            let text = optional_string(eval, args, 0, name)?.unwrap_or_default();
            text.chars()
                .map(|c| Item::Atom(Atomic::number(AKind::Integer, c as u32 as f64)))
                .collect()
        }
        "codepoints-to-string" => {
            let values = sequence_arg(args, 0);
            let mut out = String::new();
            for item in values {
                let atom = atomize(item, eval.tree)?;
                let Some(number) = atom.as_number() else {
                    return Err(conversion_error(&atom, "xs:integer", name));
                };
                if number.fract() != 0.0 || number < 0.0 || number > 0x10FFFF as f64 {
                    return Err(Failure::Query("FOCH0001".to_owned()));
                }
                let code = number as u32;
                let allowed =
                    code == 0x9 || code == 0xA || code == 0xD || (0x20..=0x10FFFF).contains(&code);
                match char::from_u32(code) {
                    Some(c) if allowed && !(0xD800..=0xDFFF).contains(&code) => out.push(c),
                    _ => return Err(Failure::Query("FOCH0001".to_owned())),
                }
            }
            string_vec(out)
        }
        "matches" | "replace" | "tokenize" => regex_function(eval, name, args)?,
        "head" => sequence_arg(args, 0)
            .first()
            .cloned()
            .map_or_else(Vec::new, |item| vec![item]),
        "tail" => sequence_arg(args, 0).iter().skip(1).cloned().collect(),
        "reverse" => {
            let mut value = sequence_arg(args, 0).to_vec();
            value.reverse();
            value
        }
        "remove" => {
            let value = sequence_arg(args, 0);
            let position = integer_arg_required(eval, args, 1, name)? as usize;
            value
                .iter()
                .enumerate()
                .filter(|(index, _)| index + 1 != position)
                .map(|(_, item)| item.clone())
                .collect()
        }
        "insert-before" => {
            let value = sequence_arg(args, 0);
            let position = integer_arg_required(eval, args, 1, name)?;
            let mut out = Vec::new();
            let mut inserted = false;
            for (index, item) in value.iter().enumerate() {
                if !inserted && index + 1 >= position as usize {
                    out.extend(sequence_arg(args, 2).iter().cloned());
                    inserted = true;
                }
                out.push(item.clone());
            }
            if !inserted {
                out.extend(sequence_arg(args, 2).iter().cloned());
            }
            out
        }
        "subsequence" => {
            let value = sequence_arg(args, 0);
            let start = round_half_up(numeric_arg(eval, args, 1, name)?.unwrap_or(f64::NAN));
            let end = if args.len() > 2 {
                start + round_half_up(numeric_arg(eval, args, 2, name)?.unwrap_or(f64::NAN))
            } else {
                f64::INFINITY
            };
            value
                .iter()
                .enumerate()
                .filter(|(index, _)| {
                    let position = (*index + 1) as f64;
                    position >= start && position < end
                })
                .map(|(_, item)| item.clone())
                .collect()
        }
        "index-of" => {
            let value = sequence_arg(args, 0);
            let Some(needle) = atomic_arg(eval, args, 1, "xs:anyAtomicType", name, &Need::One)?
            else {
                return Err(multiplicity("xs:anyAtomicType", name, &Need::One, "?"));
            };
            if args.len() > 2 {
                collation(args, 2)?;
            }
            let mut out = Vec::new();
            for (index, item) in value.iter().enumerate() {
                let atom = atomize(item, eval.tree)?;
                if let Ok(Some(Ordering::Equal)) = super::value::compare_atoms(&atom, &needle) {
                    out.push(Item::Atom(Atomic::number(
                        AKind::Integer,
                        (index + 1) as f64,
                    )));
                }
            }
            out
        }
        "distinct-values" => {
            if args.len() > 1 {
                collation(args, 1)?;
            }
            let value = sequence_arg(args, 0);
            let mut seen: Vec<Atomic> = Vec::new();
            let mut out = Vec::new();
            for item in value {
                let atom = atomize(item, eval.tree)?;
                if !seen.iter().any(|existing| same_key(existing, &atom)) {
                    seen.push(atom.clone());
                    out.push(Item::Atom(atom));
                }
            }
            out
        }
        "deep-equal" => {
            let equal = deep_equal(eval, sequence_arg(args, 0), sequence_arg(args, 1))?;
            bool_vec(equal)
        }
        "unordered" => sequence_arg(args, 0).to_vec(),
        "zero-or-one" => {
            let value = sequence_arg(args, 0);
            if value.len() > 1 {
                return Err(Failure::Query(
                    "FORG0003: The argument passed to fn:zero-or-one contained more than one item."
                        .to_owned(),
                ));
            }
            value.to_vec()
        }
        "one-or-more" => {
            let value = sequence_arg(args, 0);
            if value.is_empty() {
                return Err(Failure::Query(
                    "FORG0004: The argument passed to fn:one-or-more was empty.".to_owned(),
                ));
            }
            value.to_vec()
        }
        "exactly-one" => {
            let value = sequence_arg(args, 0);
            if value.len() != 1 {
                return Err(Failure::Query(
                    "FORG0005: The argument passed to fn:exactly-one is empty or contained more than one item."
                        .to_owned(),
                ));
            }
            value.to_vec()
        }
        "sum" | "avg" | "min" | "max" => aggregate(eval, name, args)?,
        "abs" | "floor" | "ceiling" | "round" | "round-half-to-even" => {
            let value = numeric_arg(eval, args, 0, name)?;
            let Some(value) = value else {
                return Ok(Vec::new());
            };
            let result = match name {
                "abs" => value.abs(),
                "floor" => value.floor(),
                "ceiling" => value.ceil(),
                "round" => {
                    if args.len() > 1 {
                        let precision = integer_arg_required(eval, args, 1, name)?;
                        round_to(value, precision)
                    } else {
                        xpath_round(value)
                    }
                }
                _ => {
                    let precision = if args.len() > 1 {
                        integer_arg_required(eval, args, 1, name)?
                    } else {
                        0.0
                    };
                    round_half_to_even(value, precision)
                }
            };
            number_vec(numeric_kind_of(value), result)
        }
        "error" => {
            let code = if args.is_empty() {
                None
            } else {
                atomic_arg(eval, args, 0, "xs:QName?", name, &Need::Optional)?
            };
            let description = if args.len() > 1 {
                optional_string(eval, args, 1, name)?
            } else {
                None
            };
            let code = match code {
                Some(atom) => match &atom.value {
                    AValue::Name(qname) => qname.local.clone(),
                    _ => return Err(conversion_error(&atom, "xs:QName?", name)),
                },
                None => "FOER0000".to_owned(),
            };
            let _ = ERR_NS;
            return Err(Failure::Query(match description {
                Some(text) if !text.is_empty() => format!("{code}: {text}"),
                _ => code,
            }));
        }
        "trace" => {
            // fontoxpath builds one message per call: a line per item whose string value is not
            // empty, then the label without a newline, printed by `console.log`.
            let value = sequence_arg(args, 0).to_vec();
            let label = optional_string(eval, args, 1, name)?.unwrap_or_default();
            let mut message = String::new();
            for item in &value {
                // `atomize(...).map(string).first()`: an array traces its first member's value.
                let atoms = atomize_all(std::slice::from_ref(item), eval.tree)?;
                let text = atoms.first().map_or_else(String::new, Atomic::string_value);
                if !text.is_empty() {
                    message.push_str(&format!(
                        "{{type: {}, value: {text}}}\n",
                        trace_item_type(item)
                    ));
                }
            }
            if args.len() > 1 {
                message.push_str(&label);
            }
            super::push_trace(&message);
            value
        }
        "serialize" => {
            return Err(Failure::Query(
                "serialize() called but no xmlSerializer set in execution parameters.".to_owned(),
            ));
        }
        "parse-json" => parse_json(eval, args)?,
        "format-integer" => format_integer(eval, args)?,
        "name" | "local-name" | "namespace-uri" | "node-name" => {
            let node = node_arg(eval, args, 0, name, &Need::Optional)?;
            let node = match node {
                Some(node) => Some(node.clone()),
                None if args.is_empty() => match &focus.item {
                    Some(Item::Node(node)) => Some(node.clone()),
                    _ => None,
                },
                None => None,
            };
            let Some(node) = node else {
                return Ok(match name {
                    "namespace-uri" => return Err(multiplicity("node()", name, &Need::One, "?")),
                    "node-name" => Vec::new(),
                    _ => string_vec(String::new()),
                });
            };
            match name {
                "name" | "local-name" => string_vec(if name == "name" {
                    eval.tree.name_of(&node)
                } else {
                    eval.tree.local_name_of(&node)
                }),
                "namespace-uri" => string_vec(String::new()),
                _ => match &node {
                    Node::Doc => Vec::new(),
                    Node::Element(id) => atom_vec(Atomic::qname(QName {
                        ns: None,
                        prefix: String::new(),
                        local: eval.tree.kind(id),
                    })),
                    Node::Attribute(id, index) => {
                        let local = eval
                            .tree
                            .attributes(id)
                            .get(*index)
                            .map(|(name, _)| (*name).to_owned())
                            .unwrap_or_default();
                        atom_vec(Atomic::qname(QName {
                            ns: None,
                            prefix: String::new(),
                            local,
                        }))
                    }
                },
            }
        }
        "root" => {
            let node = if args.is_empty() {
                match &focus.item {
                    Some(Item::Node(node)) => Some(node.clone()),
                    _ => None,
                }
            } else {
                node_arg(eval, args, 0, name, &Need::Optional)?.cloned()
            };
            match node {
                Some(node) => vec![Item::Node(eval.tree.root(&node))],
                None => Vec::new(),
            }
        }
        "path" => path_function(eval, args, focus)?,
        "has-children" => {
            let node = if args.is_empty() {
                match &focus.item {
                    Some(Item::Node(node)) => Some(node.clone()),
                    _ => None,
                }
            } else {
                node_arg(eval, args, 0, name, &Need::Optional)?.cloned()
            };
            bool_vec(node.is_some_and(|node| eval.tree.has_children(&node)))
        }
        "generate-id" => {
            let node = if args.is_empty() {
                match &focus.item {
                    Some(Item::Node(node)) => Some(node.clone()),
                    _ => None,
                }
            } else {
                node_arg(eval, args, 0, name, &Need::Optional)?.cloned()
            };
            string_vec(node.map_or_else(String::new, |node| eval.generate_id(&node)))
        }
        "lang" => {
            let _ = required_string(eval, args, 0, name)?;
            if args.len() > 1 {
                let _ = node_arg(eval, args, 1, name, &Need::Optional)?;
            }
            bool_vec(false)
        }
        "id" | "idref" => {
            let value = sequence_arg(args, 0);
            for item in value {
                let atom = atomize(item, eval.tree)?;
                if !atom.kind.is_string_like() {
                    return Err(conversion_error(&atom, "xs:string*", name));
                }
            }
            Vec::new()
        }
        "innermost" => {
            let value = sequence_arg(args, 0);
            let nodes = node_set(value)?;
            let mut out = Vec::new();
            for node in nodes {
                let mut has = false;
                for other in node_set(value)? {
                    if other != node && is_descendant(eval.tree, &other, &node) {
                        has = true;
                        break;
                    }
                }
                if !has {
                    out.push(Item::Node(node));
                }
            }
            out
        }
        "outermost" => {
            let value = sequence_arg(args, 0);
            let nodes = node_set(value)?;
            let mut out = Vec::new();
            for node in nodes {
                let mut has = false;
                for other in node_set(value)? {
                    if other != node && is_descendant(eval.tree, &node, &other) {
                        has = true;
                        break;
                    }
                }
                if !has {
                    out.push(Item::Node(node));
                }
            }
            out
        }
        "function-lookup" => {
            let Some(atom) = atomic_arg(eval, args, 0, "xs:QName", name, &Need::One)? else {
                return Err(multiplicity("xs:QName", name, &Need::One, "?"));
            };
            let AValue::Name(qname) = &atom.value else {
                return Err(conversion_error(&atom, "xs:QName", name));
            };
            let arity = integer_arg_required(eval, args, 1, name)?;
            let candidate = QName {
                ns: qname.ns.clone(),
                prefix: String::new(),
                local: qname.local.clone(),
            };
            if registered(&candidate, arity as usize) {
                vec![Item::Func(Rc::new(FnValue::Named {
                    name: candidate,
                    arity: arity as usize,
                }))]
            } else {
                Vec::new()
            }
        }
        "function-name" | "function-arity" => {
            let Some(value) = optional_one(args, 0, "function(*)", name, &Need::One)? else {
                return Err(multiplicity("function(*)", name, &Need::One, "?"));
            };
            let Item::Func(func) = &value[0] else {
                let atom = atomize(&value[0], eval.tree)?;
                return Err(conversion_error(&atom, "function(*)", name));
            };
            match name {
                "function-arity" => number_vec(AKind::Integer, func.arity() as f64),
                _ => match func.as_ref() {
                    FnValue::Named { name, .. } => atom_vec(Atomic::qname(name.clone())),
                    FnValue::Inline { .. } | FnValue::Native { .. } => Vec::new(),
                },
            }
        }
        "for-each" | "filter" | "fold-left" => higher_order(eval, name, args)?,
        "QName" => {
            let uri = optional_string(eval, args, 0, name)?.unwrap_or_default();
            let local = required_string(eval, args, 1, name)?;
            atom_vec(casts::qname_constructor(&uri, &local)?)
        }
        "local-name-from-QName" | "namespace-uri-from-QName" | "prefix-from-QName" => {
            let Some(atom) = atomic_arg(eval, args, 0, "xs:QName?", name, &Need::Optional)? else {
                return Ok(Vec::new());
            };
            let AValue::Name(qname) = &atom.value else {
                return Err(conversion_error(&atom, "xs:QName?", name));
            };
            match name {
                "local-name-from-QName" => string_vec(qname.local.clone()),
                "namespace-uri-from-QName" => string_vec(qname.ns.clone().unwrap_or_default()),
                _ if qname.prefix.is_empty() => Vec::new(),
                _ => string_vec(qname.prefix.clone()),
            }
        }
        "current-date" => atom_vec(Atomic::datetime(AKind::Date, eval.now.clone())),
        "current-time" => atom_vec(Atomic::datetime(AKind::Time, eval.now.clone())),
        "current-dateTime" => atom_vec(Atomic::datetime(AKind::DateTime, eval.now.clone())),
        "implicit-timezone" => atom_vec(Atomic::duration(
            AKind::DayTimeDuration,
            Duration {
                months: 0,
                seconds: 0.0,
            },
        )),
        "dateTime" => date_time(eval, args)?,
        "year-from-date"
        | "month-from-date"
        | "day-from-date"
        | "year-from-dateTime"
        | "month-from-dateTime"
        | "day-from-dateTime"
        | "hours-from-dateTime"
        | "minutes-from-dateTime"
        | "seconds-from-dateTime"
        | "hours-from-duration"
        | "minutes-from-duration"
        | "seconds-from-duration"
        | "years-from-duration"
        | "months-from-duration"
        | "days-from-duration"
        | "timezone-from-date"
        | "timezone-from-dateTime"
        | "timezone-from-time"
        | "hours-from-time"
        | "minutes-from-time"
        | "seconds-from-time" => date_part(eval, name, args)?,
        "random-number-generator" => random_number_generator(eval, args)?,
        _ => return Err(unknown_function(&QName::in_ns(FN_NS, name), args.len())),
    })
}

fn collation(args: &[Vec<Item>], index: usize) -> Result<(), Failure> {
    let value = args.get(index).map_or(&[][..], Vec::as_slice);
    if value.is_empty() {
        return Ok(());
    }
    Err(Failure::Query(
        "FOCH0002: No collations are supported".to_owned(),
    ))
}

fn round_half_up(value: f64) -> f64 {
    (value + 0.5).floor()
}

fn round_to(value: f64, precision: f64) -> f64 {
    let factor = 10_f64.powi(precision as i32);
    xpath_round(value * factor) / factor
}

fn xpath_round(value: f64) -> f64 {
    if value.is_nan() || value.is_infinite() {
        return value;
    }
    (value + 0.5).floor()
}

fn round_half_to_even(value: f64, precision: f64) -> f64 {
    if !value.is_finite() {
        return value;
    }
    let factor = 10_f64.powi(precision as i32);
    let scaled = value * factor;
    let floor = scaled.floor();
    let fraction = scaled - floor;
    let rounded = if (fraction - 0.5).abs() < 1e-9 {
        if (floor as i64) % 2 == 0 {
            floor
        } else {
            floor + 1.0
        }
    } else {
        scaled.round()
    };
    rounded / factor
}

fn numeric_kind_of(value: f64) -> AKind {
    if value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
        AKind::Integer
    } else {
        AKind::Double
    }
}

fn encode_uri(text: &str, encode_reserved: bool) -> String {
    let mut out = String::new();
    for byte in text.as_bytes() {
        let c = *byte as char;
        let unreserved = c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~');
        let reserved = matches!(
            c,
            '!' | '*'
                | '\''
                | '('
                | ')'
                | ';'
                | '/'
                | '?'
                | ':'
                | '@'
                | '&'
                | '='
                | '+'
                | '$'
                | ','
                | '#'
                | '['
                | ']'
        );
        if unreserved || (!encode_reserved && reserved) {
            out.push(c);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn regex_function(
    eval: &mut Eval<'_, '_>,
    name: &str,
    args: &[Vec<Item>],
) -> Result<Vec<Item>, Failure> {
    match name {
        "matches" => {
            let input = optional_string(eval, args, 0, name)?.unwrap_or_default();
            let pattern = required_string(eval, args, 1, name)?;
            // fontoxpath registers `matches` at arity 2 only and compiles the pattern with
            // xspattern's XPath language.
            let matched = super::xpattern::matches(&pattern, &input)
                .map_err(|message| Failure::Query(format!("FORX0002: {message}")))?;
            Ok(bool_vec(matched))
        }
        "replace" => {
            let input = optional_string(eval, args, 0, name)?.unwrap_or_default();
            let pattern = required_string(eval, args, 1, name)?;
            let replacement = required_string(eval, args, 2, name)?;
            if args.len() > 3 {
                return Err(Failure::Query(
                    "Not implemented: Using flags in replace is not supported".to_owned(),
                ));
            }
            if replacement.contains("$0") {
                return Err(Failure::Query(
                    "Using $0 in fn:replace to replace substrings with full matches is not supported."
                        .to_owned(),
                ));
            }
            let template = replacement_template(&replacement)?;
            let regex = js_regex(&pattern)?;
            reject_zero_length(&regex, &pattern)?;
            let text: Vec<u16> = input.encode_utf16().collect();
            let replaced = replace_every(&regex, &text, &template, &pattern);
            Ok(string_vec(String::from_utf16_lossy(&replaced)))
        }
        _ => {
            let (input, pattern) = if args.len() == 1 {
                let raw = optional_string(eval, args, 0, name)?.unwrap_or_default();
                (normalize_space(&raw), " ".to_owned())
            } else {
                (
                    optional_string(eval, args, 0, name)?.unwrap_or_default(),
                    required_string(eval, args, 1, name)?,
                )
            };
            if args.len() > 2 {
                return Err(Failure::Query(
                    "Not implemented: Using flags in tokenize is not supported".to_owned(),
                ));
            }
            if input.is_empty() {
                return Ok(Vec::new());
            }
            let regex = js_regex(&pattern)?;
            reject_zero_length(&regex, &pattern)?;
            let text: Vec<u16> = input.encode_utf16().collect();
            let mut tokens: Vec<Item> = Vec::new();
            let mut last = 0;
            let mut position = 0;
            while position <= text.len() {
                let Some(found) = regex.find_from_ucs2(&text, position).next() else {
                    break;
                };
                let (start, end) = (found.start(), found.end());
                tokens.extend(string_vec(String::from_utf16_lossy(&text[last..start])));
                last = end;
                position = if end == start { end + 1 } else { end };
            }
            tokens.extend(string_vec(String::from_utf16_lossy(&text[last..])));
            Ok(tokens)
        }
    }
}

/// JavaScript's `\s` as `String.prototype.trim` and `/\s+/g` read it.
fn is_js_space(character: char) -> bool {
    matches!(
        character,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// `tokenize` at arity 1: `trim()` then `replace(/\s+/g, " ")`.
fn normalize_space(text: &str) -> String {
    let trimmed = text.trim_matches(is_js_space);
    let mut out = String::with_capacity(trimmed.len());
    let mut in_space = false;
    for character in trimmed.chars() {
        if is_js_space(character) {
            if !in_space {
                out.push(' ');
                in_space = true;
            }
        } else {
            in_space = false;
            out.push(character);
        }
    }
    out
}

/// `new RegExp(pattern, "g")`, with V8's message where `regress` rejects the pattern.
fn js_regex(pattern: &str) -> Result<regress::Regex, Failure> {
    regress::Regex::new(pattern).map_err(|error| {
        Failure::Query(format!(
            "FORX0002: SyntaxError: Invalid regular expression: /{pattern}/g: {}",
            v8_reason(pattern, &error.text)
        ))
    })
}

/// `ge()`'s `if (b.test(""))`: a pattern that matches the empty string is refused.
fn reject_zero_length(regex: &regress::Regex, pattern: &str) -> Result<(), Failure> {
    if regex.find_from_ucs2(&[], 0).next().is_some() {
        return Err(Failure::Query(format!(
            "FORX0003: the pattern {pattern} matches the zero length string"
        )));
    }
    Ok(())
}

/// V8's reason for a pattern `regress` rejects, so `fn:replace`/`fn:tokenize` word their
/// `FORX0002` like the original.
fn v8_reason(pattern: &str, message: &str) -> String {
    match message {
        "Unbalanced bracket" => "Unterminated character class".to_owned(),
        "Invalid atom character" => "Nothing to repeat".to_owned(),
        "Incomplete escape" => "\\ at end of pattern".to_owned(),
        "Invalid braced quantifier" => "Nothing to repeat".to_owned(),
        "Range values reversed, start char code is greater than end char code." => {
            "Range out of order in character class".to_owned()
        }
        "Invalid quantifier" => "numbers out of order in {} quantifier".to_owned(),
        "Invalid token at named capture group identifier" => "Invalid group".to_owned(),
        "Unbalanced parenthesis" => parenthesis_reason(pattern).to_owned(),
        other if other.starts_with("Backreference to invalid named capture group") => {
            "Invalid named capture referenced".to_owned()
        }
        other => other.to_owned(),
    }
}

/// Why V8 says a pattern has an unbalanced parenthesis: a stray `)`, a malformed `(?` group, a
/// missing capture group name, or a group left open.
fn parenthesis_reason(pattern: &str) -> &'static str {
    let chars: Vec<char> = pattern.chars().collect();
    let mut escaped = false;
    let mut in_class = false;
    let mut depth = 0_i64;
    let mut index = 0;
    while index < chars.len() {
        let character = chars[index];
        if escaped {
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if in_class {
            if character == ']' {
                in_class = false;
            }
        } else if character == '[' {
            in_class = true;
        } else if character == ')' {
            if depth == 0 {
                return "Unmatched ')'";
            }
            depth -= 1;
        } else if character == '(' {
            depth += 1;
            if chars.get(index + 1) == Some(&'?') {
                match chars.get(index + 2) {
                    Some(':') | Some('=') | Some('!') => {}
                    Some('<') => {
                        let mut next = index + 3;
                        let mut named = false;
                        while let Some(character) = chars.get(next) {
                            if *character == '>' {
                                break;
                            }
                            if !character.is_alphanumeric()
                                && *character != '_'
                                && *character != '$'
                            {
                                named = false;
                                break;
                            }
                            named = true;
                            next += 1;
                        }
                        if !named {
                            return "Invalid capture group name";
                        }
                    }
                    _ => return "Invalid group",
                }
            }
        }
        index += 1;
    }
    "Unterminated group"
}

/// `fn:replace`'s replacement conversion: `\$` becomes `$$`, `\\` becomes `\`, and `$$` is
/// refused; the result is the template `String.prototype.replace` reads.
fn replacement_template(replacement: &str) -> Result<Vec<u16>, Failure> {
    let chars: Vec<char> = replacement.chars().collect();
    let mut out = String::with_capacity(replacement.len());
    let mut index = 0;
    while index < chars.len() {
        let character = chars[index];
        if character == '$' && chars.get(index + 1) == Some(&'$') {
            return Err(Failure::Query(
                "FORX0004: invalid replacement: \"$$\"".to_owned(),
            ));
        }
        if character == '\\' {
            match chars.get(index + 1) {
                Some('$') => {
                    out.push_str("$$");
                    index += 2;
                    continue;
                }
                Some('\\') => {
                    out.push('\\');
                    index += 2;
                    continue;
                }
                _ => {}
            }
        }
        out.push(character);
        index += 1;
    }
    Ok(out.encode_utf16().collect())
}

/// `String.prototype.replace` with a global regex.
fn replace_every(
    regex: &regress::Regex,
    text: &[u16],
    template: &[u16],
    pattern: &str,
) -> Vec<u16> {
    let named = has_named_captures(pattern);
    let mut out = Vec::with_capacity(text.len());
    let mut last = 0;
    let mut position = 0;
    while position <= text.len() {
        let Some(found) = regex.find_from_ucs2(text, position).next() else {
            break;
        };
        let (start, end) = (found.start(), found.end());
        out.extend_from_slice(&text[last..start]);
        out.extend_from_slice(&substitution(&found, text, template, named));
        last = end;
        if end == start {
            if end >= text.len() {
                position = text.len() + 1;
            } else {
                out.push(text[end]);
                last = end + 1;
                position = end + 1;
            }
        } else {
            position = end;
        }
    }
    out.extend_from_slice(&text[last..]);
    out
}

/// Whether the pattern has a named capture group (`(?<name>`), which makes `$<name>` a
/// substitution; lookbehind `(?<=` and `(?<!` do not count.
fn has_named_captures(pattern: &str) -> bool {
    let chars: Vec<char> = pattern.chars().collect();
    let mut escaped = false;
    let mut in_class = false;
    let mut index = 0;
    while index < chars.len() {
        let character = chars[index];
        if escaped {
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if in_class {
            if character == ']' {
                in_class = false;
            }
        } else if character == '[' {
            in_class = true;
        } else if character == '('
            && chars.get(index + 1) == Some(&'?')
            && chars.get(index + 2) == Some(&'<')
        {
            match chars.get(index + 3) {
                Some('=') | Some('!') | None => {}
                Some(_) => return true,
            }
        }
        index += 1;
    }
    false
}

/// `GetSubstitution` (ECMA-262 22.1.3.19.1) for a string replacement.
fn substitution(found: &regress::Match, text: &[u16], template: &[u16], named: bool) -> Vec<u16> {
    let mut out = Vec::new();
    let mut index = 0;
    while index < template.len() {
        if template[index] != u16::from(b'$') || index + 1 >= template.len() {
            out.push(template[index]);
            index += 1;
            continue;
        }
        match u8::try_from(template[index + 1]).unwrap_or(b'?') {
            b'$' => {
                out.push(u16::from(b'$'));
                index += 2;
            }
            b'&' => {
                out.extend_from_slice(&text[found.start()..found.end()]);
                index += 2;
            }
            b'`' => {
                out.extend_from_slice(&text[..found.start()]);
                index += 2;
            }
            b'\'' => {
                out.extend_from_slice(&text[found.end()..]);
                index += 2;
            }
            b'0'..=b'9' => {
                let first = usize::from(template[index + 1] - u16::from(b'0'));
                let mut group = first;
                let mut digits = 1;
                if let Some(two) = template
                    .get(index + 2)
                    .and_then(|unit| u8::try_from(*unit).ok())
                    .filter(u8::is_ascii_digit)
                    .map(|unit| first * 10 + usize::from(unit - b'0'))
                    .filter(|two| (1..=found.captures.len()).contains(two))
                {
                    group = two;
                    digits = 2;
                }
                if (1..=found.captures.len()).contains(&group) {
                    if let Some(range) = found.group(group) {
                        out.extend_from_slice(&text[range]);
                    }
                    index += 1 + digits;
                } else {
                    out.push(u16::from(b'$'));
                    index += 1;
                }
            }
            b'<' if named => {
                let close = template[index + 2..]
                    .iter()
                    .position(|unit| *unit == u16::from(b'>'))
                    .map(|at| index + 2 + at);
                match close {
                    Some(end) => {
                        let name = String::from_utf16_lossy(&template[index + 2..end]);
                        if let Some(range) = found.named_group(&name) {
                            out.extend_from_slice(&text[range]);
                        }
                        index = end + 1;
                    }
                    None => {
                        out.push(u16::from(b'$'));
                        index += 1;
                    }
                }
            }
            _ => {
                out.push(u16::from(b'$'));
                index += 1;
            }
        }
    }
    out
}

fn aggregate(
    eval: &mut Eval<'_, '_>,
    name: &str,
    args: &[Vec<Item>],
) -> Result<Vec<Item>, Failure> {
    let value = sequence_arg(args, 0);
    if value.is_empty() {
        return Ok(match name {
            "sum" => match args.get(1) {
                Some(zero) => zero.clone(),
                None => number_vec(AKind::Integer, 0.0),
            },
            _ => Vec::new(),
        });
    }
    let atoms = value
        .iter()
        .map(|item| atomize(item, eval.tree))
        .collect::<Result<Vec<_>, _>>()?;
    for atom in &atoms {
        if !(atom.kind.is_numeric()
            || atom.kind == AKind::Untyped
            || atom.kind.is_string_like()
            || atom.kind == AKind::Boolean)
        {
            return Err(Failure::Query(
                "FORG0006: Incompatible types to be converted to a common type".to_owned(),
            ));
        }
    }
    if name == "sum"
        && atoms
            .iter()
            .all(|atom| atom.kind == AKind::String || atom.kind == AKind::Untyped)
        && atoms.iter().any(|atom| atom.kind == AKind::String)
    {
        return Err(Failure::Query(
            "FORG0006: items passed to fn:sum are not all numeric.".to_owned(),
        ));
    }
    let mut kind = AKind::Integer;
    let mut numbers = Vec::with_capacity(atoms.len());
    for atom in &atoms {
        let number = numeric_of(atom).map_err(|_| {
            Failure::Query(
                "FORG0006: Incompatible types to be converted to a common type".to_owned(),
            )
        })?;
        if atom.kind == AKind::Double || atom.kind == AKind::Untyped {
            kind = AKind::Double;
        } else if atom.kind == AKind::Float && kind != AKind::Double {
            kind = AKind::Float;
        } else if atom.kind == AKind::Decimal && !matches!(kind, AKind::Double | AKind::Float) {
            kind = AKind::Decimal;
        }
        numbers.push(number);
    }
    Ok(match name {
        "sum" => number_vec(kind, numbers.iter().sum()),
        "avg" => number_vec(
            if kind == AKind::Integer {
                AKind::Decimal
            } else {
                kind
            },
            numbers.iter().sum::<f64>() / numbers.len() as f64,
        ),
        "min" | "max" => {
            let mut best = numbers[0];
            for number in &numbers[1..] {
                if (name == "min" && number < &best) || (name == "max" && number > &best) {
                    best = *number;
                }
            }
            number_vec(kind, best)
        }
        _ => Vec::new(),
    })
}

fn deep_equal(eval: &mut Eval<'_, '_>, a: &[Item], b: &[Item]) -> Result<bool, Failure> {
    if a.len() != b.len() {
        return Ok(false);
    }
    for (x, y) in a.iter().zip(b) {
        if !deep_equal_item(eval, x, y)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn deep_equal_item(eval: &mut Eval<'_, '_>, a: &Item, b: &Item) -> Result<bool, Failure> {
    Ok(match (a, b) {
        (Item::Node(x), Item::Node(y)) => x == y,
        (Item::Atom(x), Item::Atom(y)) => same_key(x, y),
        (Item::Map(x), Item::Map(y)) => {
            if x.entries.len() != y.entries.len() {
                false
            } else {
                let mut equal = true;
                for (key, value) in &x.entries {
                    match y.entries.iter().find(|(other, _)| same_key(other, key)) {
                        Some((_, other)) => {
                            if !deep_equal(eval, value, other)? {
                                equal = false;
                                break;
                            }
                        }
                        None => {
                            equal = false;
                            break;
                        }
                    }
                }
                equal
            }
        }
        (Item::Array(x), Item::Array(y)) => {
            if x.members.len() != y.members.len() {
                false
            } else {
                let mut equal = true;
                for (left, right) in x.members.iter().zip(&y.members) {
                    if !deep_equal(eval, left, right)? {
                        equal = false;
                        break;
                    }
                }
                equal
            }
        }
        _ => false,
    })
}

fn node_set(items: &[Item]) -> Result<Vec<Node>, Failure> {
    let mut nodes = Vec::new();
    for item in items {
        match item {
            Item::Node(node) => nodes.push(node.clone()),
            _ => {
                return Err(Failure::Query(
                    "XPTY0004: The argument is not a sequence of nodes.".to_owned(),
                ));
            }
        }
    }
    Ok(nodes)
}

fn is_descendant(tree: &super::tree::Tree<'_>, candidate: &Node, ancestor: &Node) -> bool {
    let mut current = tree.parent(candidate);
    while let Some(node) = current {
        if &node == ancestor {
            return true;
        }
        current = tree.parent(&node);
    }
    false
}

fn path_function(
    eval: &mut Eval<'_, '_>,
    args: &[Vec<Item>],
    focus: &Focus,
) -> Result<Vec<Item>, Failure> {
    let node = if args.is_empty() {
        match &focus.item {
            Some(Item::Node(node)) => Some(node.clone()),
            _ => None,
        }
    } else {
        node_arg(eval, args, 0, "path", &Need::Optional)?.cloned()
    };
    let Some(node) = node else {
        return Ok(Vec::new());
    };
    if matches!(node, Node::Doc) {
        return Ok(string_vec("/"));
    }
    let mut segments: Vec<String> = Vec::new();
    let mut current = Some(node);
    while let Some(node) = current {
        match &node {
            Node::Doc => break,
            Node::Element(id) => {
                let name = eval.tree.kind(id);
                let parent = eval.tree.parent(&node);
                let index = match &parent {
                    Some(parent) => eval
                        .tree
                        .children(parent)
                        .iter()
                        .filter(|sibling| match sibling {
                            Node::Element(other) => eval.tree.kind(other) == name,
                            _ => false,
                        })
                        .position(|sibling| sibling == &node)
                        .map_or(1, |at| at + 1),
                    None => 1,
                };
                segments.push(format!("/Q{{}}{name}[{index}]"));
            }
            Node::Attribute(_, _) => {
                let name = eval.tree.local_name_of(&node);
                segments.push(format!("/@Q{{}}{name}"));
            }
        }
        current = eval.tree.parent(&node);
    }
    segments.reverse();
    Ok(string_vec(segments.concat()))
}

fn date_time(eval: &mut Eval<'_, '_>, args: &[Vec<Item>]) -> Result<Vec<Item>, Failure> {
    let date = atomic_arg(eval, args, 0, "xs:date?", "dateTime", &Need::Optional)?;
    let time = atomic_arg(eval, args, 1, "xs:time?", "dateTime", &Need::Optional)?;
    match (date, time) {
        (Some(date), Some(time)) => {
            let (AValue::Time(date), AValue::Time(time)) = (&date.value, &time.value) else {
                return Err(Failure::Query(
                    "XPTY0004: dateTime expects an xs:date and an xs:time".to_owned(),
                ));
            };
            if date.offset.is_some() && time.offset.is_some() && date.offset != time.offset {
                return Err(Failure::Query(
                    "FODT0003: The timezones of the date and time are not the same.".to_owned(),
                ));
            }
            let offset = date.offset.or(time.offset);
            Ok(atom_vec(Atomic::datetime(
                AKind::DateTime,
                DateTime {
                    year: date.year,
                    month: date.month,
                    day: date.day,
                    hour: time.hour,
                    minute: time.minute,
                    second: time.second,
                    offset,
                },
            )))
        }
        _ => Ok(Vec::new()),
    }
}

fn date_part(
    eval: &mut Eval<'_, '_>,
    name: &str,
    args: &[Vec<Item>],
) -> Result<Vec<Item>, Failure> {
    let Some(atom) = atomic_arg(eval, args, 0, "xs:anyAtomicType?", name, &Need::Optional)? else {
        return Ok(Vec::new());
    };
    match &atom.value {
        AValue::Time(value) => Ok(match name {
            "year-from-date" | "year-from-dateTime" => {
                number_vec(AKind::Integer, value.year as f64)
            }
            "month-from-date" | "month-from-dateTime" => {
                number_vec(AKind::Integer, value.month as f64)
            }
            "day-from-date" | "day-from-dateTime" => number_vec(AKind::Integer, value.day as f64),
            "hours-from-dateTime" | "hours-from-time" => {
                number_vec(AKind::Integer, value.hour as f64)
            }
            "minutes-from-dateTime" | "minutes-from-time" => {
                number_vec(AKind::Integer, value.minute as f64)
            }
            "seconds-from-dateTime" | "seconds-from-time" => {
                number_vec(AKind::Decimal, value.second)
            }
            "timezone-from-date" | "timezone-from-dateTime" | "timezone-from-time" => {
                match value.offset {
                    Some(offset) => atom_vec(Atomic::duration(
                        AKind::DayTimeDuration,
                        Duration {
                            months: 0,
                            seconds: offset as f64 * 60.0,
                        },
                    )),
                    None => Vec::new(),
                }
            }
            _ => Vec::new(),
        }),
        AValue::Duration(value) => Ok(match name {
            "years-from-duration" => number_vec(AKind::Integer, (value.months / 12) as f64),
            "months-from-duration" => number_vec(AKind::Integer, (value.months % 12) as f64),
            "days-from-duration" => number_vec(AKind::Integer, (value.seconds / 86_400.0).trunc()),
            "hours-from-duration" => number_vec(AKind::Integer, (value.seconds / 3600.0).trunc()),
            "minutes-from-duration" => {
                number_vec(AKind::Integer, ((value.seconds % 3600.0) / 60.0).trunc())
            }
            "seconds-from-duration" => number_vec(AKind::Decimal, value.seconds % 60.0),
            _ => Vec::new(),
        }),
        _ => Err(conversion_error(&atom, "xs:anyAtomicType", name)),
    }
}

fn random_number_generator(
    eval: &mut Eval<'_, '_>,
    args: &[Vec<Item>],
) -> Result<Vec<Item>, Failure> {
    // `fontoxpath`: a 32-bit seed, from the argument's string hash or, without one, from the
    // execution context's random seed.
    let seed = if args.is_empty() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos() as u64);
        (nanos % 4_294_967_296) as f64
    } else {
        let atom = atomic_arg(
            eval,
            args,
            0,
            "xs:anyAtomicType?",
            "random-number-generator",
            &Need::Optional,
        )?
        .map(|atom| atom.string_value())
        .unwrap_or_default();
        let mut hash = 5381_f64;
        for unit in atom.encode_utf16() {
            hash = (33.0 * hash + f64::from(unit)) % 9_007_199_254_740_991.0;
        }
        hash
    };
    Ok(rng_map(rng_step(seed).0))
}

/// `hc()`: the next state and its value in `[0, 1)`.
fn rng_step(seed: f64) -> (f64, f64) {
    let state = (29421.0 * seed) % 4_294_967_296.0;
    (state.floor(), state / 4_294_967_296.0)
}

/// The map `random-number-generator` answers: `number`, `next()` and `permute($seq)`.
fn rng_map(seed: f64) -> Vec<Item> {
    let next = FnValue::Native {
        arity: 0,
        function: NativeFunction(Rc::new(move |_eval, _args| Ok(rng_map(rng_step(seed).0)))),
    };
    let permute = FnValue::Native {
        arity: 1,
        function: NativeFunction(Rc::new(move |_eval, args| Ok(rng_permute(seed, args)))),
    };
    let entries = vec![
        (
            Atomic::string(AKind::String, "number"),
            number_vec(AKind::Double, rng_step(seed).1),
        ),
        (
            Atomic::string(AKind::String, "next"),
            vec![Item::Func(Rc::new(next))],
        ),
        (
            Atomic::string(AKind::String, "permute"),
            vec![Item::Func(Rc::new(permute))],
        ),
    ];
    vec![Item::Map(Rc::new(MapValue { entries }))]
}

/// `permute`: Fisher-Yates from the end, each step seeded from the state.
fn rng_permute(seed: f64, args: &[Vec<Item>]) -> Vec<Item> {
    let mut items = args.first().map_or_else(Vec::new, Clone::clone);
    let mut state = seed;
    if !items.is_empty() {
        let mut n = items.len() - 1;
        while n > 1 {
            state = rng_step(state).0;
            let target = (state % n as f64) as usize;
            items.swap(target, n);
            n -= 1;
        }
    }
    items
}

fn format_integer(eval: &mut Eval<'_, '_>, args: &[Vec<Item>]) -> Result<Vec<Item>, Failure> {
    let value = integer_arg_required(eval, args, 0, "format-integer")?;
    let picture = required_string(eval, args, 1, "format-integer")?;
    Ok(string_vec(format_picture(value, &picture)))
}

/// fontoxpath keeps a fixed map of picture strings; a picture it does not know formats the
/// integer with `Number.prototype.toString`.
fn format_picture(value: f64, picture: &str) -> String {
    match picture {
        "A" => alphabetic(value, false),
        "a" => alphabetic(value, true),
        "I" => roman(value, false),
        "i" => roman(value, true),
        "lowerGreek" | "α" => greek(value, 945, &[962]),
        "upperGreek" | "Α" => greek(value, 913, &[930]),
        "arabicAbjadi" => abjadi(value),
        "arabicAbjadNumeral" => abjad_numeral(value),
        "arabicAlifBaTa" => alif_ba_ta(value),
        "hebrewAlefBet" => hebrew_alef_bet(value),
        "hebrewNumeral" => hebrew_numeral(value),
        "arabicIndicNumeral" | "١" | "٢" | "٣" | "٤" | "٥" | "٦" | "٧" | "٨" | "٩" => {
            intl_digits(value, ARABIC_INDIC, "\u{061C}-")
        }
        "persianNumeral" | "۱" | "۲" | "۳" | "۴" | "۵" | "۶" | "۷" | "۸" | "۹" => {
            intl_digits(value, PERSIAN, "\u{200E}-\u{200E}")
        }
        _ => emit::js::number_to_string(value),
    }
}

const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const ROMAN: &[(u32, &str)] = &[
    (1000, "M"),
    (900, "CM"),
    (500, "D"),
    (400, "CD"),
    (100, "C"),
    (90, "XC"),
    (50, "L"),
    (40, "XL"),
    (10, "X"),
    (9, "IX"),
    (5, "V"),
    (4, "IV"),
    (1, "I"),
];
const ARABIC_ABJADI: [char; 28] = [
    'أ', 'ب', 'ج', 'د', 'ه', 'و', 'ز', 'ح', 'ط', 'ي', 'ك', 'ل', 'م', 'ن', 'س', 'ع', 'ف', 'ص', 'ق',
    'ر', 'ش', 'ت', 'ث', 'خ', 'ذ', 'ض', 'ظ', 'غ',
];
const ARABIC_ABJAD_NUMERAL: &[(u32, &str)] = &[
    (1000, "غ"),
    (900, "ظ"),
    (800, "ض"),
    (700, "ذ"),
    (600, "خ"),
    (500, "ث"),
    (400, "ت"),
    (300, "ش"),
    (200, "ر"),
    (100, "ق"),
    (90, "ص"),
    (80, "ف"),
    (70, "ع"),
    (60, "س"),
    (50, "ن"),
    (40, "م"),
    (30, "ل"),
    (20, "ك"),
    (10, "ي"),
    (9, "ط"),
    (8, "ح"),
    (7, "ز"),
    (6, "و"),
    (5, "ه"),
    (4, "د"),
    (3, "ج"),
    (2, "ب"),
    (1, "أ"),
];
const HEBREW_ALEF_BET: [u32; 22] = [
    1488, 1489, 1490, 1491, 1492, 1493, 1494, 1495, 1496, 1497, 1499, 1500, 1502, 1504, 1505, 1506,
    1508, 1510, 1511, 1512, 1513, 1514,
];
const ARABIC_ALIF_BA_TA: [u32; 28] = [
    1575, 1576, 1578, 1579, 1580, 1581, 1582, 1583, 1584, 1585, 1586, 1587, 1588, 1589, 1590, 1591,
    1592, 1593, 1594, 1601, 1602, 1603, 1604, 1605, 1606, 1607, 1608, 1610,
];
const HEBREW_NUMERAL: &[(u32, &str)] = &[
    (400, "ת"),
    (300, "ש"),
    (200, "ר"),
    (100, "ק"),
    (90, "צ"),
    (80, "פ"),
    (70, "ע"),
    (60, "ס"),
    (50, "נ"),
    (40, "מ"),
    (30, "ל"),
    (20, "כ"),
    (10, "י"),
    (9, "ט"),
    (8, "ח"),
    (7, "ז"),
    (6, "ו"),
    (5, "ה"),
    (4, "ד"),
    (3, "ג"),
    (2, "ב"),
    (1, "א"),
];
const ARABIC_INDIC: [char; 10] = ['٠', '١', '٢', '٣', '٤', '٥', '٦', '٧', '٨', '٩'];
const PERSIAN: [char; 10] = ['۰', '۱', '۲', '۳', '۴', '۵', '۶', '۷', '۸', '۹'];

fn alphabetic(value: f64, lower: bool) -> String {
    let negative = value < 0.0;
    let mut rest = value.abs();
    if rest == 0.0 {
        return "-".to_owned();
    }
    let mut out = String::new();
    while rest > 0.0 {
        let letter = ((rest - 1.0) % 26.0) as usize;
        out.insert(0, ALPHABET[letter] as char);
        rest = ((rest - letter as f64) / 26.0).trunc();
    }
    if lower {
        out = out.to_lowercase();
    }
    if negative {
        out.insert(0, '-');
    }
    out
}

fn roman(value: f64, lower: bool) -> String {
    let negative = value < 0.0;
    let mut rest = value.abs();
    if rest == 0.0 {
        return "-".to_owned();
    }
    let mut out = String::new();
    for (amount, glyph) in ROMAN {
        let count = (rest / f64::from(*amount)).floor();
        rest -= count * f64::from(*amount);
        for _ in 0..count as usize {
            out.push_str(glyph);
        }
    }
    if lower {
        out = out.to_lowercase();
    }
    if negative {
        out.insert(0, '-');
    }
    out
}

fn greek(value: f64, start: u32, excluded: &[u32]) -> String {
    let negative = value < 0.0;
    let mut rest = value.abs();
    if rest == 0.0 {
        return "-".to_owned();
    }
    let count = 25.0 - excluded.len() as f64;
    let mut out = String::new();
    while rest > 0.0 {
        let mut codepoint = start + ((rest - 1.0) % count) as u32;
        for skipped in excluded {
            if codepoint >= *skipped {
                codepoint += 1;
            }
        }
        out.insert(0, char::from_u32(codepoint).unwrap_or('\u{FFFD}'));
        rest = ((rest - 1.0) / count).floor();
    }
    if negative {
        out.insert(0, '-');
    }
    out
}

fn abjadi(value: f64) -> String {
    let negative = value < 0.0;
    let rest = value.abs();
    if rest == 0.0 {
        return "-".to_owned();
    }
    let length = ARABIC_ABJADI.len() as f64;
    let repeats = ((rest - 1.0) / length).floor() as usize + 1;
    let letter = ARABIC_ABJADI[((rest - 1.0) % length) as usize];
    let mut out = vec![letter.to_string(); repeats].join("\u{200C}");
    if negative {
        out.insert(0, '-');
    }
    out
}

fn abjad_numeral(value: f64) -> String {
    let negative = value < 0.0;
    let mut rest = value.abs();
    if rest == 0.0 {
        return "-".to_owned();
    }
    let mut parts: Vec<&str> = Vec::new();
    let mut thousands = (rest / 1000.0).floor();
    rest -= 1000.0 * thousands;
    if thousands == 1.0 {
        parts.push(ARABIC_ABJAD_NUMERAL[0].1);
    } else if thousands > 1.0 {
        for (amount, glyph) in ARABIC_ABJAD_NUMERAL {
            while thousands >= f64::from(*amount) {
                parts.push(glyph);
                thousands -= f64::from(*amount);
            }
        }
        parts.push(ARABIC_ABJAD_NUMERAL[0].1);
    }
    for (amount, glyph) in ARABIC_ABJAD_NUMERAL {
        while rest >= f64::from(*amount) {
            rest -= f64::from(*amount);
            parts.push(glyph);
        }
    }
    let mut out = parts.join("");
    if negative {
        out.insert(0, '-');
    }
    out
}

fn alif_ba_ta(value: f64) -> String {
    let negative = value < 0.0;
    let rest = value.abs();
    if rest == 0.0 {
        return "-".to_owned();
    }
    let length = ARABIC_ALIF_BA_TA.len() as f64;
    let repeats = ((rest - 1.0) / length).floor() as usize + 1;
    let letter =
        char::from_u32(ARABIC_ALIF_BA_TA[((rest - 1.0) % length) as usize]).unwrap_or('\u{FFFD}');
    let mut out = vec![letter.to_string(); repeats].join("\u{200C}");
    if negative {
        out.insert(0, '-');
    }
    out
}

fn hebrew_alef_bet(value: f64) -> String {
    let negative = value < 0.0;
    let rest = value.abs();
    if rest == 0.0 {
        return "-".to_owned();
    }
    let length = HEBREW_ALEF_BET.len() as f64;
    let repeats = ((rest - 1.0) / length).floor() as usize;
    let mut out = "ת".repeat(repeats);
    out.push(
        char::from_u32(HEBREW_ALEF_BET[((rest - 1.0) % length) as usize]).unwrap_or('\u{FFFD}'),
    );
    if negative {
        out.insert(0, '-');
    }
    out
}

fn hebrew_numeral(value: f64) -> String {
    let negative = value < 0.0;
    let mut rest = value.abs();
    if rest == 0.0 {
        return "-".to_owned();
    }
    let mut parts: Vec<&str> = Vec::new();
    let hundreds = (rest / 400.0).floor();
    rest -= 400.0 * hundreds;
    parts.extend(std::iter::repeat_n("ת", hundreds as usize));
    for (amount, glyph) in HEBREW_NUMERAL {
        while rest >= f64::from(*amount) {
            rest -= f64::from(*amount);
            parts.push(glyph);
        }
    }
    let count = parts.len();
    let tail: String = parts[count.saturating_sub(2)..].concat();
    if tail == "יה" && count >= 2 {
        parts.truncate(count - 2);
        parts.push("ט");
        parts.push("ו");
    } else if tail == "יו" && count >= 2 {
        parts.truncate(count - 2);
        parts.push("ט");
        parts.push("ז");
    }
    let mut out = parts.join("");
    if negative {
        out.insert(0, '-');
    }
    out
}

/// `Intl.NumberFormat([], { numberingSystem, useGrouping: false }).format(value)`.
fn intl_digits(value: f64, digits: [char; 10], negative_prefix: &str) -> String {
    let mut out = String::new();
    if value.is_sign_negative() {
        out.push_str(negative_prefix);
    }
    let text = format!("{:.0}", value.abs());
    for character in text.chars() {
        match character.to_digit(10) {
            Some(digit) => out.push(digits[digit as usize]),
            None => out.push(character),
        }
    }
    out
}

fn parse_json(eval: &mut Eval<'_, '_>, args: &[Vec<Item>]) -> Result<Vec<Item>, Failure> {
    let text = optional_string(eval, args, 0, "parse-json")?.unwrap_or_default();
    let units: Vec<u16> = text.encode_utf16().collect();
    let Some(json) = js_json::parse(&units) else {
        return Err(Failure::Query(
            "FOJS0001: parsed JSON string contains illegal JSON.".to_owned(),
        ));
    };
    Ok(json_to_items(&json))
}

fn json_to_items(json: &js_json::Json) -> Vec<Item> {
    match json {
        js_json::Json::Null => Vec::new(),
        js_json::Json::Bool(value) => bool_vec(*value),
        js_json::Json::Num(value) => number_vec(AKind::Double, *value),
        js_json::Json::Str(units) => string_vec(String::from_utf16_lossy(units)),
        js_json::Json::Arr(values) => vec![Item::Array(Rc::new(ArrayValue {
            members: values.iter().map(json_to_items).collect(),
        }))],
        js_json::Json::Obj(entries) => vec![Item::Map(Rc::new(MapValue {
            entries: entries
                .iter()
                .map(|(key, value)| {
                    (
                        Atomic::string(AKind::String, String::from_utf16_lossy(key)),
                        json_to_items(value),
                    )
                })
                .collect(),
        }))],
    }
}

fn higher_order(
    eval: &mut Eval<'_, '_>,
    name: &str,
    args: &[Vec<Item>],
) -> Result<Vec<Item>, Failure> {
    let function = function_arg(eval, args, if name == "fold-left" { 2 } else { 1 }, name)?;
    let value = sequence_arg(args, 0);
    match name {
        "for-each" => {
            let mut out = Vec::new();
            for item in value {
                out.extend(eval.invoke(&function, &[vec![item.clone()]], &Vec::new())?);
            }
            Ok(out)
        }
        "filter" => {
            let mut out = Vec::new();
            for item in value {
                let result = eval.invoke(&function, &[vec![item.clone()]], &Vec::new())?;
                if ebv(&result)? {
                    out.push(item.clone());
                }
            }
            Ok(out)
        }
        _ => {
            let mut accumulator = sequence_arg(args, 1).to_vec();
            for item in value {
                accumulator =
                    eval.invoke(&function, &[accumulator, vec![item.clone()]], &Vec::new())?;
            }
            Ok(accumulator)
        }
    }
}

fn trace_type(atom: &Atomic) -> String {
    match atom.kind {
        AKind::Untyped => "xs:untypedAtomic".to_owned(),
        AKind::Integer => "xs:integer".to_owned(),
        kind => kind.name().to_owned(),
    }
}

/// The `Da[n.type]` name `fn:trace` prints for an item.
fn trace_item_type(item: &Item) -> String {
    match item {
        Item::Node(Node::Doc) => "document-node()".to_owned(),
        Item::Node(Node::Element(_)) => "element()".to_owned(),
        Item::Node(Node::Attribute(_, _)) => "attribute()".to_owned(),
        Item::Atom(atom) => trace_type(atom),
        Item::Map(_) => "map(*)".to_owned(),
        Item::Array(_) => "array(*)".to_owned(),
        Item::Func(_) => "function(*)".to_owned(),
    }
}

fn function_arg(
    eval: &mut Eval<'_, '_>,
    args: &[Vec<Item>],
    index: usize,
    name: &str,
) -> Result<Rc<FnValue>, Failure> {
    let Some(value) = optional_one(args, index, "function(*)", name, &Need::One)? else {
        return Err(multiplicity("function(*)", name, &Need::One, "?"));
    };
    match &value[0] {
        Item::Func(func) => Ok(func.clone()),
        item => Err(conversion_error(
            &atomize(item, eval.tree)?,
            "function(*)",
            name,
        )),
    }
}

// ---------------------------------------------------------------- math

fn math_call(
    name: &str,
    args: &[Vec<Item>],
    eval: &mut Eval<'_, '_>,
) -> Result<Vec<Item>, Failure> {
    let one = |eval: &mut Eval<'_, '_>| numeric_arg(eval, args, 0, name);
    Ok(match name {
        "pi" => number_vec(AKind::Double, std::f64::consts::PI),
        "atan2" => {
            let y = numeric_arg(eval, args, 0, name)?.unwrap_or(f64::NAN);
            let x = numeric_arg(eval, args, 1, name)?.unwrap_or(f64::NAN);
            number_vec(AKind::Double, y.atan2(x))
        }
        "pow" => {
            let x = numeric_arg(eval, args, 0, name)?.unwrap_or(f64::NAN);
            let y = numeric_arg(eval, args, 1, name)?.unwrap_or(f64::NAN);
            number_vec(AKind::Double, x.powf(y))
        }
        _ => {
            let Some(value) = one(eval)? else {
                return Ok(match name {
                    "exp" | "exp10" | "log" | "log10" | "sqrt" => {
                        number_vec(AKind::Double, f64::NAN)
                    }
                    _ => Vec::new(),
                });
            };
            number_vec(
                AKind::Double,
                match name {
                    "acos" => value.acos(),
                    "asin" => value.asin(),
                    "atan" => value.atan(),
                    "cos" => value.cos(),
                    "exp" => value.exp(),
                    "exp10" => 10_f64.powf(value),
                    "log" => value.ln(),
                    "log10" => value.log10(),
                    "sin" => value.sin(),
                    "sqrt" => value.sqrt(),
                    "tan" => value.tan(),
                    _ => f64::NAN,
                },
            )
        }
    })
}

// ---------------------------------------------------------------- maps

fn map_value(
    eval: &mut Eval<'_, '_>,
    args: &[Vec<Item>],
    index: usize,
    function: &str,
) -> Result<Rc<MapValue>, Failure> {
    let Some(value) = optional_one(args, index, "map(*)", function, &Need::One)? else {
        return Err(multiplicity("map(*)", function, &Need::One, "?"));
    };
    match &value[0] {
        Item::Map(map) => Ok(map.clone()),
        item => Err(conversion_error(
            &atomize(item, eval.tree)?,
            "map(*)",
            function,
        )),
    }
}

fn map_key(
    eval: &mut Eval<'_, '_>,
    args: &[Vec<Item>],
    index: usize,
    function: &str,
) -> Result<Atomic, Failure> {
    let Some(value) = optional_one(args, index, "xs:anyAtomicType", function, &Need::One)? else {
        return Err(multiplicity("xs:anyAtomicType", function, &Need::One, "?"));
    };
    atomize(&value[0], eval.tree)
}

fn map_call(eval: &mut Eval<'_, '_>, name: &str, args: &[Vec<Item>]) -> Result<Vec<Item>, Failure> {
    Ok(match name {
        "size" => number_vec(
            AKind::Integer,
            map_value(eval, args, 0, name)?.entries.len() as f64,
        ),
        "keys" => map_value(eval, args, 0, name)?
            .entries
            .iter()
            .map(|(key, _)| Item::Atom(key.clone()))
            .collect(),
        "contains" => {
            let map = map_value(eval, args, 0, name)?;
            let key = map_key(eval, args, 1, name)?;
            bool_vec(
                map.entries
                    .iter()
                    .any(|(existing, _)| same_key(existing, &key)),
            )
        }
        "get" => {
            let map = map_value(eval, args, 0, name)?;
            let key = map_key(eval, args, 1, name)?;
            map.entries
                .iter()
                .find(|(existing, _)| same_key(existing, &key))
                .map_or_else(Vec::new, |(_, value)| value.clone())
        }
        "put" => {
            let map = map_value(eval, args, 0, name)?;
            let key = map_key(eval, args, 1, name)?;
            let value = sequence_arg(args, 2).to_vec();
            let mut entries = map.entries.clone();
            match entries
                .iter_mut()
                .find(|(existing, _)| same_key(existing, &key))
            {
                Some((_, slot)) => *slot = value,
                None => entries.push((key, value)),
            }
            vec![Item::Map(Rc::new(MapValue { entries }))]
        }
        "remove" => {
            let map = map_value(eval, args, 0, name)?;
            let keys: Vec<Atomic> = sequence_arg(args, 1)
                .iter()
                .map(|item| atomize(item, eval.tree))
                .collect::<Result<_, _>>()?;
            let entries = map
                .entries
                .iter()
                .filter(|(existing, _)| !keys.iter().any(|key| same_key(existing, key)))
                .cloned()
                .collect();
            vec![Item::Map(Rc::new(MapValue { entries }))]
        }
        "entry" => {
            let key = map_key(eval, args, 0, name)?;
            let value = sequence_arg(args, 1).to_vec();
            vec![Item::Map(Rc::new(MapValue {
                entries: vec![(key, value)],
            }))]
        }
        "merge" => {
            let mut entries: Vec<(Atomic, Vec<Item>)> = Vec::new();
            for item in sequence_arg(args, 0) {
                let Item::Map(map) = item else {
                    return Err(conversion_error(&atomize(item, eval.tree)?, "map(*)", name));
                };
                let use_last = args.len() > 1 && duplicates_use_last(eval, args)?;
                for (key, value) in &map.entries {
                    match entries
                        .iter_mut()
                        .find(|(existing, _)| same_key(existing, key))
                    {
                        Some((_, slot)) => {
                            if use_last {
                                *slot = value.clone();
                            }
                        }
                        None => entries.push((key.clone(), value.clone())),
                    }
                }
            }
            vec![Item::Map(Rc::new(MapValue { entries }))]
        }
        "for-each" => {
            let map = map_value(eval, args, 0, name)?;
            let function = function_arg(eval, args, 1, name)?;
            let mut out = Vec::new();
            for (key, value) in &map.entries {
                out.extend(eval.invoke(
                    &function,
                    &[vec![Item::Atom(key.clone())], value.clone()],
                    &Vec::new(),
                )?);
            }
            out
        }
        _ => return Err(unknown_function(&QName::in_ns(MAP_NS, name), args.len())),
    })
}

fn duplicates_use_last(eval: &mut Eval<'_, '_>, args: &[Vec<Item>]) -> Result<bool, Failure> {
    let options = map_value(eval, args, 1, "merge")?;
    let key = Atomic::string(AKind::String, "duplicates");
    for (existing, value) in &options.entries {
        if same_key(existing, &key) {
            let text = match value.as_slice() {
                [Item::Atom(atom)] => atom.string_value(),
                _ => return Ok(false),
            };
            return Ok(text == "use-last" || text == "use-any");
        }
    }
    Ok(false)
}

// ---------------------------------------------------------------- arrays

fn array_value(
    eval: &mut Eval<'_, '_>,
    args: &[Vec<Item>],
    index: usize,
    function: &str,
) -> Result<Rc<ArrayValue>, Failure> {
    let Some(value) = optional_one(args, index, "array(*)", function, &Need::One)? else {
        return Err(multiplicity("array(*)", function, &Need::One, "?"));
    };
    match &value[0] {
        Item::Array(array) => Ok(array.clone()),
        item => Err(conversion_error(
            &atomize(item, eval.tree)?,
            "array(*)",
            function,
        )),
    }
}

fn array_position(
    eval: &mut Eval<'_, '_>,
    args: &[Vec<Item>],
    index: usize,
    size: usize,
    function: &str,
) -> Result<usize, Failure> {
    let Some(atom) = atomic_arg(eval, args, index, "xs:integer", function, &Need::One)? else {
        return Err(multiplicity("xs:integer", function, &Need::One, "?"));
    };
    let Some(number) = atom.as_number() else {
        return Err(conversion_error(&atom, "xs:integer", function));
    };
    if number.fract() != 0.0 || atom.kind != AKind::Integer {
        return Err(conversion_error(&atom, "xs:integer", function));
    }
    if number < 1.0 || number > size as f64 {
        return Err(Failure::Query(
            "FOAY0001: array position out of bounds.".to_owned(),
        ));
    }
    Ok(number as usize)
}

fn array_call(
    eval: &mut Eval<'_, '_>,
    name: &str,
    args: &[Vec<Item>],
) -> Result<Vec<Item>, Failure> {
    let make = |members: Vec<Vec<Item>>| vec![Item::Array(Rc::new(ArrayValue { members }))];
    Ok(match name {
        "size" => number_vec(
            AKind::Integer,
            array_value(eval, args, 0, name)?.members.len() as f64,
        ),
        "get" => {
            let array = array_value(eval, args, 0, name)?;
            let position = array_position(eval, args, 1, array.members.len(), name)?;
            array.members[position - 1].clone()
        }
        "put" => {
            let array = array_value(eval, args, 0, name)?;
            let position = array_position(eval, args, 1, array.members.len(), name)?;
            let mut members = array.members.clone();
            members[position - 1] = sequence_arg(args, 2).to_vec();
            make(members)
        }
        "append" => {
            let array = array_value(eval, args, 0, name)?;
            let mut members = array.members.clone();
            members.push(sequence_arg(args, 1).to_vec());
            make(members)
        }
        "head" => array_value(eval, args, 0, name)?
            .members
            .first()
            .cloned()
            .unwrap_or_default(),
        "tail" => {
            let array = array_value(eval, args, 0, name)?;
            make(array.members.iter().skip(1).cloned().collect())
        }
        "reverse" => {
            let array = array_value(eval, args, 0, name)?;
            make(array.members.iter().rev().cloned().collect())
        }
        "join" => {
            let mut members = Vec::new();
            for item in sequence_arg(args, 0) {
                let Item::Array(array) = item else {
                    return Err(conversion_error(
                        &atomize(item, eval.tree)?,
                        "array(*)",
                        name,
                    ));
                };
                members.extend(array.members.iter().cloned());
            }
            make(members)
        }
        "flatten" => {
            let mut out = Vec::new();
            fn flatten(items: &[Item], out: &mut Vec<Item>) {
                for item in items {
                    match item {
                        Item::Array(array) => {
                            for member in &array.members {
                                flatten(member, out);
                            }
                        }
                        other => out.push(other.clone()),
                    }
                }
            }
            flatten(sequence_arg(args, 0), &mut out);
            out
        }
        "subarray" => {
            let array = array_value(eval, args, 0, name)?;
            let start = integer_arg_required(eval, args, 1, name)?;
            let length = if args.len() > 2 {
                integer_arg_required(eval, args, 2, name)?
            } else {
                array.members.len() as f64 - start + 1.0
            };
            if args.len() == 2 {
                return Err(Failure::Query(
                    "FOAY0001: subarray start + length out of bounds.".to_owned(),
                ));
            }
            if start < 1.0 || start as usize > array.members.len() {
                return Err(Failure::Query(
                    "FOAY0001: subarray start out of bounds.".to_owned(),
                ));
            }
            if start + length > array.members.len() as f64 + 1.0 || length < 0.0 {
                return Err(Failure::Query(
                    "FOAY0001: subarray start + length out of bounds.".to_owned(),
                ));
            }
            let end = (start as usize - 1 + length as usize).min(array.members.len());
            make(array.members[start as usize - 1..end].to_vec())
        }
        "remove" => {
            let array = array_value(eval, args, 0, name)?;
            let positions: Vec<usize> = sequence_arg(args, 1)
                .iter()
                .map(|item| match item {
                    Item::Atom(atom) => atom.as_number().map(|n| n as usize).unwrap_or(0),
                    _ => 0,
                })
                .collect();
            make(
                array
                    .members
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| !positions.contains(&(index + 1)))
                    .map(|(_, member)| member.clone())
                    .collect(),
            )
        }
        "insert-before" => {
            let array = array_value(eval, args, 0, name)?;
            let position = integer_arg_required(eval, args, 1, name)?;
            let mut members = array.members.clone();
            let at = ((position as isize - 1).clamp(0, members.len() as isize)) as usize;
            members.insert(at, sequence_arg(args, 2).to_vec());
            make(members)
        }
        "for-each" | "filter" | "fold-left" | "fold-right" | "for-each-pair" => {
            let array = array_value(eval, args, 0, name)?;
            let function_index = if matches!(name, "fold-left" | "fold-right" | "for-each-pair") {
                2
            } else {
                1
            };
            let function = function_arg(eval, args, function_index, name)?;
            match name {
                "for-each" => {
                    let mut members = Vec::new();
                    for member in &array.members {
                        members.push(eval.invoke(
                            &function,
                            std::slice::from_ref(member),
                            &Vec::new(),
                        )?);
                    }
                    make(members)
                }
                "filter" => {
                    let mut kept = Vec::new();
                    for member in &array.members {
                        let result =
                            eval.invoke(&function, std::slice::from_ref(member), &Vec::new())?;
                        if ebv(&result)? {
                            kept.push(member.clone());
                        }
                    }
                    make(kept)
                }
                "fold-left" => {
                    let mut accumulator = sequence_arg(args, 1).to_vec();
                    for member in &array.members {
                        accumulator =
                            eval.invoke(&function, &[accumulator, member.clone()], &Vec::new())?;
                    }
                    accumulator
                }
                "fold-right" => {
                    let mut accumulator = sequence_arg(args, 1).to_vec();
                    for member in array.members.iter().rev() {
                        accumulator =
                            eval.invoke(&function, &[member.clone(), accumulator], &Vec::new())?;
                    }
                    accumulator
                }
                _ => {
                    let other = function_arg(eval, args, 2, name)?;
                    let second = array_value(eval, args, 1, name)?;
                    let mut members = Vec::new();
                    for (left, right) in array.members.iter().zip(&second.members) {
                        members.push(eval.invoke(
                            &other,
                            &[left.clone(), right.clone()],
                            &Vec::new(),
                        )?);
                    }
                    make(members)
                }
            }
        }
        "sort" => {
            let array = array_value(eval, args, 0, name)?;
            let mut members = array.members.clone();
            let mut error = None;
            members.sort_by(|a, b| {
                let key = |member: &Vec<Item>| member.first().cloned();
                let left = key(a);
                let right = key(b);
                match (left, right) {
                    (Some(left), Some(right)) => {
                        let atom = |item: &Item| atomize(item, eval.tree).ok();
                        match (atom(&left), atom(&right)) {
                            (Some(a), Some(b)) => super::value::compare_atoms(&a, &b)
                                .ok()
                                .flatten()
                                .unwrap_or(Ordering::Equal),
                            _ => {
                                error = Some(Failure::Query(
                                    "XPTY0004: The array member is not comparable.".to_owned(),
                                ));
                                Ordering::Equal
                            }
                        }
                    }
                    _ => Ordering::Equal,
                }
            });
            if let Some(failure) = error {
                return Err(failure);
            }
            make(members)
        }
        _ => return Err(unknown_function(&QName::in_ns(ARRAY_NS, name), args.len())),
    })
}

// ---------------------------------------------------------------- fontoxpath

fn fontoxpath_call(
    eval: &mut Eval<'_, '_>,
    name: &str,
    args: &[Vec<Item>],
) -> Result<Vec<Item>, Failure> {
    match name {
        "version" => Ok(string_vec("3.34.0")),
        "evaluate" => {
            let source = required_string(eval, args, 0, "evaluate")?;
            let _options = args.get(1);
            // Same mapping as the entry point: fontoxpath words a parse failure as its caret
            // text (relative to the inner expression), never an internal marker.
            // `fontoxpath:evaluate` parses its source as XQuery 3.1 (fontoxpath's `evaluate`
            // passes `isXQuery`), so `switch` is a construct here where the entry point refuses it.
            let parsed = super::parser::parse_xquery(&source).map_err(|failure| match failure {
                Failure::Syntax => super::evaluate_syntax_failure(&source),
                other => other,
            })?;
            let focus = Focus::new(None, 1, 1);
            eval.eval(&parsed, &focus, &Vec::new())
        }
        _ => Err(unknown_function(
            &QName::in_ns(FONTOXPATH_NS, name),
            args.len(),
        )),
    }
}

#[allow(dead_code)]
fn check_unit_kinds() {
    let _ = (
        XS_NS,
        prefix_ns("xs"),
        days_from_civil(1970, 1, 1),
        parse_duration("PT0S"),
    );
    let _ = (
        Occur::One,
        ItemType::AnyItem,
        SeqType {
            item: ItemType::AnyItem,
            occurs: Occur::One,
        },
    );
}

#[cfg(test)]
mod format_pictures {
    use super::format_picture;

    #[test]
    fn matches_fontoxpath_numbering_families() {
        let cases = [
            (0.0, "A", "-"),
            (1.0, "A", "A"),
            (27.0, "A", "AA"),
            (2024.0, "A", "BYV"),
            (-5.0, "a", "-e"),
            (2024.0, "I", "MMXXIV"),
            (0.0, "I", "-"),
            (1994.0, "lowerGreek", "γλβ"),
            (-5.0, "lowerGreek", "-ε"),
            (1994.0, "upperGreek", "ΓΛΒ"),
            (28.0, "arabicAbjadi", "غ"),
            (1234.0, "arabicAbjadNumeral", "غرلد"),
            (400.0, "hebrewNumeral", "ת"),
            (15.0, "hebrewNumeral", "טו"),
            (16.0, "hebrewNumeral", "טז"),
            (123.0, "arabicIndicNumeral", "١٢٣"),
            (-12.0, "arabicIndicNumeral", "\u{061C}-١٢"),
            (456.0, "persianNumeral", "۴۵۶"),
            // A picture fontoxpath does not know formats with Number.prototype.toString.
            (1234.0, "0000", "1234"),
            (7.0, "0", "7"),
            (0.0, "1", "0"),
        ];
        for (value, picture, expected) in cases {
            assert_eq!(
                format_picture(value, picture),
                expected,
                "{picture} {value}"
            );
        }
    }
}

#[cfg(test)]
mod rng {
    use super::*;

    fn seed_of(text: &str) -> f64 {
        let mut hash = 5381_f64;
        for unit in text.encode_utf16() {
            hash = (33.0 * hash + f64::from(unit)) % 9_007_199_254_740_991.0;
        }
        hash
    }

    fn number_text(seed: f64) -> String {
        emit::js::number_to_string(super::rng_step(seed).1)
    }

    fn permute_text(seed: f64, count: usize) -> String {
        let items: Vec<Item> = (1..=count)
            .map(|value| Item::Atom(Atomic::number(AKind::Integer, value as f64)))
            .collect();
        super::rng_permute(seed, &[items])
            .iter()
            .map(|item| match item {
                Item::Atom(atom) => match &atom.value {
                    AValue::Num(value) => emit::js::number_to_string(*value),
                    _ => "?".to_owned(),
                },
                _ => "?".to_owned(),
            })
            .collect::<Vec<_>>()
            .join(",")
    }

    #[test]
    fn matches_fontoxpath() {
        let seed = super::rng_step(seed_of("42")).0;
        assert_eq!(number_text(seed), "0.9636773846577853");
        assert_eq!(number_text(super::rng_step(seed).0), "0.35233401670120656");
        assert_eq!(
            number_text(super::rng_step(super::rng_step(seed).0).0),
            "0.01910536619834602"
        );
        assert_eq!(permute_text(seed, 5), "1,3,5,2,4");
        assert_eq!(
            permute_text(super::rng_step(seed_of("abc")).0, 7),
            "1,3,6,7,4,5,2"
        );
        assert_eq!(
            number_text(super::rng_step(seed_of("4.5")).0),
            "0.879923022352159"
        );
    }
}
