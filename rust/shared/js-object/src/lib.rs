//! JavaScript runtime facts about plain objects, as V8 has them.
//!
//! A plain object (`{}` or an object literal) inherits from `Object.prototype`, so `obj[key]`
//! finds that prototype's own properties for keys the object does not hold. Ports that reproduce
//! such lookups ask this crate instead of spelling the names themselves.
//!
//! `tests/fixtures/object-prototype-names.json` is the output of
//! `node -e 'console.log(JSON.stringify(Object.getOwnPropertyNames(Object.prototype)))'`, and
//! `tests/fixtures/object-prototype-strings.json` holds `String(({})[key])` for each name;
//! `tests/fixtures.rs` checks this crate against both.

#![forbid(unsafe_code)]

/// The own property names of `Object.prototype`, in V8's order.
pub const OBJECT_PROTOTYPE_KEYS: [&str; 12] = [
    "constructor",
    "__defineGetter__",
    "__defineSetter__",
    "hasOwnProperty",
    "__lookupGetter__",
    "__lookupSetter__",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toString",
    "valueOf",
    "__proto__",
    "toLocaleString",
];

/// The key whose read on a plain object gives `Object.prototype` itself, not a function.
const PROTO: &str = "__proto__";

/// The key whose read gives the `Object` constructor.
const CONSTRUCTOR: &str = "constructor";

/// What a plain object inherits for a key from `Object.prototype`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inherited {
    /// A built-in function; `name` is its `name` property (`Object` for `constructor`).
    Function { name: &'static str },
    /// `Object.prototype` itself, which `__proto__` reads.
    ObjectPrototype,
}

impl Inherited {
    /// `String(value)` as V8 gives it.
    pub fn to_js_string(self) -> String {
        match self {
            Self::Function { name } => format!("function {name}() {{ [native code] }}"),
            Self::ObjectPrototype => "[object Object]".to_owned(),
        }
    }

    /// `typeof value`.
    pub fn type_of(self) -> &'static str {
        match self {
            Self::Function { .. } => "function",
            Self::ObjectPrototype => "object",
        }
    }
}

/// Whether `key` is an own property name of `Object.prototype`.
pub fn is_object_prototype_key(key: &str) -> bool {
    OBJECT_PROTOTYPE_KEYS.contains(&key)
}

/// `({})[key]`: what a plain object without own `key` reads, or `None` for `undefined`.
pub fn inherited(key: &str) -> Option<Inherited> {
    let name = *OBJECT_PROTOTYPE_KEYS.iter().find(|&&k| k == key)?;
    Some(match name {
        PROTO => Inherited::ObjectPrototype,
        CONSTRUCTOR => Inherited::Function { name: "Object" },
        _ => Inherited::Function { name },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookups() {
        assert_eq!(inherited("nope"), None);
        assert_eq!(inherited("__proto__"), Some(Inherited::ObjectPrototype));
        assert_eq!(
            inherited("valueOf").map(Inherited::to_js_string).as_deref(),
            Some("function valueOf() { [native code] }")
        );
        assert_eq!(
            inherited("constructor").map(Inherited::type_of),
            Some("function")
        );
        assert!(is_object_prototype_key("hasOwnProperty"));
        assert!(!is_object_prototype_key("prototype"));
    }
}
