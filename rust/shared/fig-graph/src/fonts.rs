//! Font entry naming (`packages/fig/src/fonts.ts:48`) and record symbol-data accessors
//! (`packages/fig/src/instance-overrides/types.ts:24,33`).

use js_value::{JsObject, JsValue};

/// `fontFileExtension(data)` (`packages/fig/src/fonts.ts:26`).
pub fn font_file_extension(data: &[u8]) -> Option<&'static str> {
    if data.len() < 4 {
        return None;
    }
    let sig = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
    match sig {
        0x0001_0000 | 0x7472_7565 => Some("ttf"),
        0x4f54_544f => Some("otf"),
        0x774f_4646 => Some("woff"),
        0x774f_4632 => Some("woff2"),
        _ => None,
    }
}

/// Input entry for [`fig_font_entries`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontInput {
    pub family: String,
    pub style: String,
    pub data: Vec<u8>,
}

/// Output entry of [`fig_font_entries`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FigFontEntry {
    pub name: String,
    pub data: Vec<u8>,
    pub family: String,
    pub style: String,
}

/// `figFontEntries(fonts)` (`packages/fig/src/fonts.ts:48`).
pub fn fig_font_entries(fonts: &[FontInput]) -> Vec<FigFontEntry> {
    fonts
        .iter()
        .enumerate()
        .filter_map(|(index, font)| {
            let ext = font_file_extension(&font.data)?;
            Some(FigFontEntry {
                name: format!("fonts/{index}.{ext}"),
                data: font.data.clone(),
                family: font.family.clone(),
                style: font.style.clone(),
            })
        })
        .collect()
}

/// `symbolDataOf(record)` (`packages/fig/src/instance-overrides/types.ts:24`).
pub fn symbol_data_of(record: &JsObject) -> Option<&JsValue> {
    record.get("symbolData")
}

/// `derivedSymbolDataOf(record)` (`packages/fig/src/instance-overrides/types.ts:33`).
pub fn derived_symbol_data_of(record: &JsObject) -> Vec<JsValue> {
    match record.get("derivedSymbolData") {
        Some(JsValue::Array(items)) => items.clone(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_entries_keep_index_and_skip_unknown() {
        let out = fig_font_entries(&[
            FontInput {
                family: "Inter".into(),
                style: "Regular".into(),
                data: vec![0x00, 0x01, 0x00, 0x00, 0x11],
            },
            FontInput {
                family: "Bad".into(),
                style: "Regular".into(),
                data: vec![1, 2, 3],
            },
            FontInput {
                family: "Mono".into(),
                style: "Bold".into(),
                data: b"wOF2\x00".to_vec(),
            },
        ]);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].name, "fonts/0.ttf");
        assert_eq!(out[1].name, "fonts/2.woff2");
    }

    #[test]
    fn symbol_accessors_read_fields() {
        let mut rec = JsObject::new();
        assert!(symbol_data_of(&rec).is_none());
        assert!(derived_symbol_data_of(&rec).is_empty());
        rec.insert("symbolData", JsValue::Object(JsObject::new()));
        rec.insert(
            "derivedSymbolData",
            JsValue::Array(vec![JsValue::Number(1.0)]),
        );
        assert!(symbol_data_of(&rec).is_some());
        assert_eq!(derived_symbol_data_of(&rec).len(), 1);
    }
}
