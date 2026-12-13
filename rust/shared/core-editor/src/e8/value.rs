//! The plain values the E8 driver passes in and out (`rust/parity/core-engine/e8.ts`): script
//! arguments as `decode` revives them, with `{"$node": id}` made a proxy, and results as
//! `encodeResult` writes them (proxies as `{"$node": id}`, object keys sorted by UTF-16 units).

use js_json::Json;
use scene_graph::types::{JsString, NodePatch, SceneNode, decode_node_patch, encode_node};
use sg_script::encode::{UNDEFINED, enc_num, enc_units};

use crate::R;

/// Which value with no object form an argument is.
#[derive(Clone, Debug)]
pub enum OtherKind {
    BigInt(String),
    Date(String),
    Set(Vec<V>),
    Map(Vec<(V, V)>),
    Other,
}

/// A JavaScript value as the driver sees it.
#[derive(Clone, Debug)]
pub enum V {
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    Str(Vec<u16>),
    Arr(Vec<V>),
    /// Own keys in JavaScript property order.
    Obj(Vec<(Vec<u16>, V)>),
    /// A layer proxy (`FigmaNodeProxy`).
    Node(JsString),
    /// `figma.mixed`.
    Mixed,
    /// A function value.
    Func,
    Bytes(Vec<u8>),
    /// A `Map`, `Set`, `BigInt` or `Date` argument.
    Other(OtherKind),
}

pub fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

pub fn s(text: &str) -> V {
    V::Str(units(text))
}

pub fn obj(fields: Vec<(&str, V)>) -> V {
    V::Obj(fields.into_iter().map(|(k, v)| (units(k), v)).collect())
}

impl V {
    /// `es-toolkit`'s `isEqual`: deep, with `NaN` equal to itself.
    pub fn same(&self, other: &V) -> bool {
        match (self, other) {
            (V::Undef, V::Undef) | (V::Null, V::Null) | (V::Mixed, V::Mixed) => true,
            (V::Bool(a), V::Bool(b)) => a == b,
            (V::Num(a), V::Num(b)) => a == b || (a.is_nan() && b.is_nan()),
            (V::Str(a), V::Str(b)) => a == b,
            (V::Node(a), V::Node(b)) => a == b,
            (V::Bytes(a), V::Bytes(b)) => a == b,
            (V::Arr(a), V::Arr(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.same(y)),
            (V::Obj(a), V::Obj(b)) => {
                a.len() == b.len()
                    && a.iter().all(|(k, x)| {
                        b.iter()
                            .find(|(kb, _)| kb == k)
                            .is_some_and(|(_, y)| x.same(y))
                    })
            }
            _ => false,
        }
    }

    /// The own property `key` of an object (`undefined` otherwise).
    pub fn get(&self, key: &str) -> V {
        match self {
            V::Obj(fields) => {
                let key = units(key);
                fields
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map_or(V::Undef, |(_, v)| v.clone())
            }
            V::Arr(items) => key
                .parse::<usize>()
                .ok()
                .filter(|i| i.to_string() == key)
                .and_then(|i| items.get(i).cloned())
                .unwrap_or(V::Undef),
            _ => V::Undef,
        }
    }

    pub fn as_str(&self) -> Option<JsString> {
        match self {
            V::Str(u) => Some(JsString(u.clone())),
            _ => None,
        }
    }

    /// JavaScript truthiness.
    pub fn truthy(&self) -> bool {
        match self {
            V::Undef | V::Null => false,
            V::Bool(b) => *b,
            V::Num(n) => *n != 0.0 && !n.is_nan(),
            V::Str(u) => !u.is_empty(),
            _ => true,
        }
    }

    /// `String(value)` for the values a setter message prints.
    pub fn js_string(&self) -> String {
        match self {
            V::Undef => "undefined".into(),
            V::Null => "null".into(),
            V::Bool(b) => b.to_string(),
            V::Num(n) => js_json::number_to_string(*n),
            V::Str(u) => String::from_utf16_lossy(u),
            V::Arr(items) => items
                .iter()
                .map(|v| match v {
                    V::Undef | V::Null => String::new(),
                    other => other.js_string(),
                })
                .collect::<Vec<_>>()
                .join(","),
            V::Mixed => "Symbol(mixed)".into(),
            V::Func => "function".into(),
            V::Bytes(b) => b.iter().map(u8::to_string).collect::<Vec<_>>().join(","),
            V::Other(OtherKind::BigInt(digits)) => digits.clone(),
            V::Obj(_) | V::Node(_) | V::Other(_) => "[object Object]".into(),
        }
    }

    /// `typeof value` as `received()` names it.
    pub fn type_name(&self) -> &'static str {
        match self {
            V::Undef => "undefined",
            V::Null => "object",
            V::Bool(_) => "boolean",
            V::Num(_) => "number",
            V::Str(_) => "string",
            V::Func => "function",
            V::Other(OtherKind::BigInt(_)) => "bigint",
            V::Mixed => "symbol",
            _ => "object",
        }
    }
}

fn marker<'a>(entries: &'a [(Vec<u16>, Json)], key: &str) -> Option<&'a Json> {
    match entries {
        [(k, v)] if *k == units(key) => Some(v),
        _ => None,
    }
}

/// `decode(value)` of `core/codec.ts`, then `revive` of `e8.ts` when `revive` is set.
pub fn decode(value: &Json, revive: bool) -> V {
    match value {
        Json::Null => V::Null,
        Json::Bool(b) => V::Bool(*b),
        Json::Num(n) => V::Num(*n),
        Json::Str(u) => V::Str(u.clone()),
        Json::Arr(items) => V::Arr(items.iter().map(|i| decode(i, revive)).collect()),
        Json::Obj(entries) => {
            if let Some(inner) = marker(entries, "$undefined")
                && *inner == Json::Bool(true)
            {
                return V::Undef;
            }
            if let Some(Json::Str(n)) = marker(entries, "$num") {
                match String::from_utf16_lossy(n).as_str() {
                    "NaN" => return V::Num(f64::NAN),
                    "Infinity" => return V::Num(f64::INFINITY),
                    "-Infinity" => return V::Num(f64::NEG_INFINITY),
                    "-0" => return V::Num(-0.0),
                    _ => {}
                }
            }
            for key in ["$bytes", "$buffer"] {
                if let Some(Json::Arr(items)) = marker(entries, key) {
                    let bytes: Option<Vec<u8>> = items
                        .iter()
                        .map(|i| match i {
                            Json::Num(n) if n.fract() == 0.0 && (0.0..=255.0).contains(n) =>
                            {
                                #[expect(
                                    clippy::cast_possible_truncation,
                                    clippy::cast_sign_loss,
                                    reason = "checked byte"
                                )]
                                Some(*n as u8)
                            }
                            _ => None,
                        })
                        .collect();
                    if let Some(bytes) = bytes {
                        // `revive` rebuilds every non-array object from its own keys: a byte
                        // array's are its indices (`e8.ts` `revive`, not `decode`).
                        if revive {
                            return V::Obj(
                                bytes
                                    .iter()
                                    .enumerate()
                                    .map(|(index, byte)| {
                                        (units(&index.to_string()), V::Num(*byte as f64))
                                    })
                                    .collect(),
                            );
                        }
                        return V::Bytes(bytes);
                    }
                }
            }
            if let Some(Json::Arr(items)) = marker(entries, "$utf16") {
                let unit_list: Option<Vec<u16>> = items
                    .iter()
                    .map(|i| match i {
                        Json::Num(n) if n.fract() == 0.0 && (0.0..=65535.0).contains(n) =>
                        {
                            #[expect(
                                clippy::cast_possible_truncation,
                                clippy::cast_sign_loss,
                                reason = "checked unit"
                            )]
                            Some(*n as u16)
                        }
                        _ => None,
                    })
                    .collect();
                if let Some(u) = unit_list {
                    return V::Str(u);
                }
            }
            if let Some(Json::Obj(inner)) = marker(entries, "$object") {
                return V::Obj(
                    inner
                        .iter()
                        .map(|(k, v)| (k.clone(), decode(v, revive)))
                        .collect(),
                );
            }
            if let Some(Json::Str(digits)) = marker(entries, "$bigint") {
                return V::Other(OtherKind::BigInt(String::from_utf16_lossy(digits)));
            }
            // `revive` (`e8.ts`) rebuilds every non-array object from its own enumerable keys:
            // a Set, a Map and a Date have none, so the API sees a plain empty object there.
            if let Some(Json::Str(text)) = marker(entries, "$date") {
                if revive {
                    return V::Obj(Vec::new());
                }
                return V::Other(OtherKind::Date(String::from_utf16_lossy(text)));
            }
            if let Some(Json::Arr(items)) = marker(entries, "$set") {
                if revive {
                    return V::Obj(Vec::new());
                }
                return V::Other(OtherKind::Set(
                    items.iter().map(|item| decode(item, revive)).collect(),
                ));
            }
            if let Some(Json::Obj(pairs)) = marker(entries, "$map") {
                if revive {
                    return V::Obj(Vec::new());
                }
                let mut entries = Vec::new();
                for (_, pair) in pairs {
                    if let Json::Arr(items) = pair
                        && let [key, value] = items.as_slice()
                    {
                        entries.push((decode(key, revive), decode(value, revive)));
                    }
                }
                return V::Other(OtherKind::Map(entries));
            }
            if revive && let Some(Json::Str(id)) = marker(entries, "$node") {
                return V::Node(JsString(id.clone()));
            }
            V::Obj(
                entries
                    .iter()
                    .map(|(k, v)| (k.clone(), decode(v, revive)))
                    .collect(),
            )
        }
    }
}

/// `encodeResult(api, value)` of `e8.ts`.
pub fn encode(value: &V) -> String {
    match value {
        V::Undef => UNDEFINED.into(),
        V::Null => "null".into(),
        V::Bool(b) => b.to_string(),
        V::Num(n) => enc_num(*n),
        V::Str(u) => enc_units(u),
        V::Arr(items) => format!(
            "[{}]",
            items.iter().map(encode).collect::<Vec<_>>().join(",")
        ),
        V::Obj(fields) => {
            let mut sorted: Vec<&(Vec<u16>, V)> = fields.iter().collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            let parts: Vec<String> = sorted
                .iter()
                .map(|(k, v)| format!("{}:{}", enc_units(k), encode(v)))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        V::Node(id) => format!("{{\"$node\":{}}}", enc_units(&id.0)),
        V::Mixed => r#"{"$mixed":true}"#.into(),
        V::Func => r#"{"$function":true}"#.into(),
        V::Bytes(b) => format!(
            "{{\"$bytes\":[{}]}}",
            b.iter().map(u8::to_string).collect::<Vec<_>>().join(",")
        ),
        V::Other(_) => "{}".into(),
    }
}

/// `value` as marker JSON text in its own key order, for the typed patch decoder.
pub fn marker_json(value: &V) -> String {
    match value {
        V::Undef => UNDEFINED.into(),
        V::Null | V::Other(_) | V::Mixed | V::Func | V::Node(_) => "null".into(),
        V::Bool(b) => b.to_string(),
        V::Num(n) => enc_num(*n),
        V::Str(u) => enc_units(u),
        V::Arr(items) => format!(
            "[{}]",
            items.iter().map(marker_json).collect::<Vec<_>>().join(",")
        ),
        V::Obj(fields) => {
            let parts: Vec<String> = fields
                .iter()
                .map(|(k, v)| format!("{}:{}", enc_units(k), marker_json(v)))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        V::Bytes(b) => format!(
            "{{\"$bytes\":[{}]}}",
            b.iter().map(u8::to_string).collect::<Vec<_>>().join(",")
        ),
    }
}

/// Every field of `node` as a plain object, as the TS node object holds them.
pub fn node_object(node: &SceneNode) -> V {
    let text: Vec<u16> = encode_node(node).encode_utf16().collect();
    js_json::parse(&text).map_or(V::Undef, |json| decode(&json, false))
}

/// The field `name` of `node` (`node[name]`).
pub fn node_field(node: &SceneNode, name: &str) -> V {
    node_object(node).get(name)
}

/// A patch object as the typed `NodePatch`; a value the node types reject fails the checker's way.
pub fn to_patch(fields: &V) -> R<NodePatch> {
    decode_node_patch(&marker_json(fields))
}

/// A typed patch as a plain object in its key order.
pub fn from_patch(patch: &NodePatch) -> V {
    let text: Vec<u16> = scene_graph::types::encode_node_patch(patch)
        .encode_utf16()
        .collect();
    js_json::parse(&text).map_or(V::Obj(Vec::new()), |json| decode(&json, false))
}

/// `Object.assign(into, from)`: existing keys keep their place, new ones go last.
pub fn assign(into: &mut Vec<(Vec<u16>, V)>, from: &V) {
    let V::Obj(fields) = from else { return };
    for (k, v) in fields {
        match into.iter_mut().find(|(key, _)| key == k) {
            Some(slot) => slot.1 = v.clone(),
            None => into.push((k.clone(), v.clone())),
        }
    }
}
