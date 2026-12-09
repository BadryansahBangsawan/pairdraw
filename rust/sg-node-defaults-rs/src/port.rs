//! The Rust port of `packages/scene-graph/src/node-defaults.ts`.

#![forbid(unsafe_code)]

use serde_json::json;

/// Port of `createDefaultSourceMetadata` (`packages/scene-graph/src/node-defaults.ts:13`).
pub fn create_default_source_metadata() -> Result<serde_json::Value, String> {
    Ok(json!({
        "format": null,
        "id": null,
        "orderKey": null,
        "editedFields": [],
        "fig": {
            "rawSize": null,
            "rawTransform": null,
            "rawNodeFields": {},
            "layout": null,
            "symbolOverrides": [],
            "componentPropAssignments": [],
            "derivedSymbolData": [],
            "derivedSymbolDataLayoutVersion": null,
            "uniformScaleFactor": null
        },
        "drawio": null
    }))
}

/// Port of `defaultNodeName` (`packages/scene-graph/src/node-defaults.ts:62`).
pub fn default_node_name(r#type: String) -> Result<String, String> {
    let words = r#type.to_lowercase().replace('_', " ");
    let mut chars = words.chars();
    let Some(first) = chars.next() else {
        return Ok(String::new());
    };
    // `charAt(0)` is one UTF-16 unit: half of an astral character stays as it is.
    if first.len_utf16() > 1 {
        return Ok(words);
    }
    Ok(first.to_uppercase().chain(chars).collect())
}

/// JS `String.prototype.trim`'s WhiteSpace and LineTerminator characters.
fn is_js_space(c: char) -> bool {
    matches!(
        c,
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

/// Port of `textLayerName` (`packages/scene-graph/src/node-defaults.ts:71`).
pub fn text_layer_name(r#type: String, text: String) -> Result<String, String> {
    let lines: Vec<&str> = text
        .split("\r\n")
        .flat_map(|part| part.split(['\r', '\n']))
        .map(|line| line.trim_matches(is_js_space))
        .filter(|line| !line.is_empty())
        .collect();
    let name = lines.join(" ");
    if name.is_empty() {
        default_node_name(r#type)
    } else {
        Ok(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_layers() {
        assert_eq!(
            default_node_name("BOOLEAN_OPERATION".into()).as_deref(),
            Ok("Boolean operation")
        );
        assert_eq!(
            text_layer_name("TEXT".into(), " a \r\n\r b\u{FEFF}".into()).as_deref(),
            Ok("a b")
        );
        assert_eq!(
            text_layer_name("TEXT".into(), " \n ".into()).as_deref(),
            Ok("Text")
        );
        assert!(create_default_source_metadata().is_ok());
    }
}
