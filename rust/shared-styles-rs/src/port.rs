//! The Rust port of `packages/scene-graph/src/shared-styles.ts`.
//!
//! `STYLE_TYPES[kind]` reads a plain object, so a kind it does not list gives `undefined`; names
//! `Object.prototype` holds (`constructor`, `toString`, `__proto__`) give what the prototype holds.

#![forbid(unsafe_code)]

use serde_json::{Value, json};

use crate::js;

/// Port of `sharedStyleTypeForKind` (`packages/scene-graph/src/shared-styles.ts:89`).
pub fn shared_style_type_for_kind(kind: String) -> Result<Value, String> {
    Ok(match kind.as_str() {
        "fill" | "stroke" => json!("FILL"),
        "text" => json!("TEXT"),
        "effect" => json!("EFFECT"),
        "grid" => json!("GRID"),
        // `STYLE_TYPES[kind]` reads a plain object: a prototype member gives what it holds.
        "__proto__" => json!({}), // recorded-literal: Object.prototype for `__proto__`
        "constructor" => json!({ "$function": "Object" }), // recorded-literal: the Object function
        "toString" | "valueOf" | "hasOwnProperty" | "isPrototypeOf" | "propertyIsEnumerable" // recorded-literal: Object.prototype methods
        | "toLocaleString"
        | "__defineGetter__"
        | "__defineSetter__"
        | "__lookupGetter__"
        | "__lookupSetter__" => json!({ "$function": kind }),
        _ => js::undefined(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_map_to_style_types() {
        assert_eq!(
            shared_style_type_for_kind("stroke".into()),
            Ok(json!("FILL"))
        );
        assert_eq!(shared_style_type_for_kind("text".into()), Ok(json!("TEXT")));
        assert_eq!(
            shared_style_type_for_kind("FILL".into()),
            Ok(js::undefined())
        );
    }
}
