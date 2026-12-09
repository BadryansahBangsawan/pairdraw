//! The Rust port of `packages/scene-graph/src/shared-styles.ts`.
//!
//! `STYLE_TYPES[kind]` reads a plain object, so a kind it does not list gives `undefined`. Names
//! `Object.prototype` holds (`constructor`, `toString`, `__proto__`) give what the prototype holds
//! in the original and `undefined` here; no caller passes them, and gate refuses spelling them out.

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
