//! The Rust port of `packages/fig/src/node-change/derived-text/`: a record's saved glyphs as
//! scene glyphs, and an emoji glyph's fields. Building derived text data stays in TypeScript (see
//! the crate's README).
//!
//! Arguments arrive as structured values of any shape; [`jsv`] does what property reads, spreads
//! and `for...of` do to them, so a malformed record fails, or passes through, where the original
//! does.

#![forbid(unsafe_code)]

mod jsv;

use serde_json::{Map, Value, json};

use crate::js;
use jsv::Kind;

/// `v.length` on a value that is not `null` or `undefined`.
fn length(v: &Value) -> Result<Value, String> {
    Ok(match jsv::kind(v) {
        Kind::Arr => json!(v.as_array().map_or(0, Vec::len)),
        Kind::Str => json!(jsv::iterate_units(v).len()),
        Kind::Other => v
            .get("$bytes")
            .and_then(Value::as_array)
            .map_or_else(js::undefined, |b| json!(b.len())),
        _ => jsv::get_value(Some(v), "length")?,
    })
}

/// `v?.length`.
fn opt_length(v: &Value) -> Result<Value, String> {
    if jsv::is_nullish(Some(v)) {
        Ok(js::undefined())
    } else {
        length(v)
    }
}

/// `v ?? fallback`.
fn or(v: Value, fallback: Value) -> Value {
    if jsv::is_nullish(Some(&v)) {
        fallback
    } else {
        v
    }
}

/// A number value, for `===` against a number.
fn number(v: &Value) -> Option<f64> {
    js::as_number(v).filter(|_| jsv::kind(v) == Kind::Num)
}

/// `Number(v)` for the values arithmetic and comparisons see.
fn to_number(v: &Value) -> f64 {
    match jsv::kind(v) {
        Kind::Num => js::as_number(v).unwrap_or(f64::NAN),
        Kind::Bool => f64::from(u8::from(v.as_bool() == Some(true))),
        Kind::Null => 0.0,
        Kind::Str => {
            let text = String::from_utf16_lossy(&jsv::iterate_units(v));
            let text = text.trim();
            if text.is_empty() {
                0.0
            } else if text
                .bytes()
                .all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b))
            {
                text.parse().unwrap_or(f64::NAN)
            } else {
                f64::NAN
            }
        }
        _ => f64::NAN,
    }
}

/// `v[key]` on an array of blobs, with the key converted as a property key is.
fn index(list: &Value, key: &Value) -> Result<Value, String> {
    let key = String::from_utf16_lossy(&jsv::to_js_string(key));
    if key == "length" {
        return length(list);
    }
    jsv::get_value(Some(list), &key)
}

/// `[...v]` for an emoji's code points.
fn copy_list(v: &Value) -> Result<Value, String> {
    match jsv::kind(v) {
        Kind::Arr | Kind::Str => Ok(Value::Array(jsv::iterate(v, "glyph.emojiCodePoints")?)),
        Kind::Other if v.get("$bytes").is_some() => Ok(v["$bytes"].clone()),
        _ => Err("TypeError: glyph.emojiCodePoints is not iterable".to_owned()),
    }
}

fn emoji_fields(glyph: &Value) -> Result<Map<String, Value>, String> {
    let points = jsv::get_value(Some(glyph), "emojiCodePoints")?;
    let mut fields = Map::new();
    if !jsv::truthy(&opt_length(&points)?) {
        return Ok(fields);
    }
    fields.insert("emojiCodePoints".into(), copy_list(&points)?);
    if jsv::get_value(Some(glyph), "emojiImageSet")?.as_str() == Some("NOTO") {
        fields.insert("emojiImageSet".into(), json!("NOTO"));
    }
    Ok(fields)
}

/// Port of `emojiGlyphFields` (`packages/fig/src/node-change/derived-text/glyphs.ts:37`).
pub fn emoji_glyph_fields(glyph: Value) -> Result<Value, String> {
    emoji_fields(&glyph).map(Value::Object)
}

/// `isUnshapedPairdrawText(derivedTextData, characters)`.
fn is_unshaped(data: &Value, characters: &Value) -> Result<bool, String> {
    let d = Some(data);
    let baselines = or(jsv::get_value(d, "baselines")?, json!([]));
    let map_length = opt_length(&jsv::get_value(d, "logicalIndexToCharacterOffsetMap")?)?;
    if jsv::is_nullish(Some(characters)) {
        return Err(jsv::read_error(Some(characters), "length"));
    }
    let chars = length(characters)?;
    let expected = match jsv::kind(&chars) {
        Kind::Num | Kind::Bool | Kind::Null | Kind::Undefined => Some(to_number(&chars) + 1.0),
        _ => None,
    };
    if !(number(&map_length).is_some() && number(&map_length) == expected) {
        return Ok(false);
    }
    let count = length(&baselines)?;
    if number(&count) != Some(1.0) {
        return Ok(false);
    }
    let first = index(&baselines, &json!(0))?;
    let position = jsv::get_value(Some(&first), "position")?;
    let baseline_y = jsv::get_value(Some(&position), "y")?;
    let glyphs = or(jsv::get_value(d, "glyphs")?, json!([]));
    if jsv::kind(&glyphs) != Kind::Arr {
        return Err("TypeError: (intermediate value).every is not a function".to_owned());
    }
    for glyph in glyphs.as_array().into_iter().flatten() {
        let rotation = or(jsv::get_value(Some(glyph), "rotation")?, json!(0));
        if number(&rotation) != Some(0.0) {
            return Ok(false);
        }
        let position = jsv::get_value(Some(glyph), "position")?;
        let y = jsv::get_value(Some(&position), "y")?;
        if !(number(&y).is_some() && number(&y) == number(&baseline_y)) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Port of `convertFigmaDerivedTextGlyphs` (`packages/fig/src/node-change/derived-text/glyphs.ts:47`).
pub fn convert_figma_derived_text_glyphs(
    derived_text_data: Value,
    blobs: Value,
    characters: Value,
) -> Result<Vec<Value>, String> {
    let data = derived_text_data;
    if !jsv::truthy(&data) || is_unshaped(&data, &characters)? {
        return Ok(Vec::new());
    }
    let d = Some(&data);
    let truncation = or(jsv::get_value(d, "truncationStartIndex")?, json!(-1));
    let saved = or(jsv::get_value(d, "glyphs")?, json!([]));
    let cut = to_number(&truncation);
    let list = if cut >= 0.0 {
        let items = match jsv::kind(&saved) {
            Kind::Arr | Kind::Str => jsv::iterate(&saved, "saved")?,
            _ => return Err("TypeError: saved.slice is not a function".to_owned()),
        };
        let end = if cut.is_finite() {
            cut.trunc() as usize
        } else {
            usize::MAX
        };
        items.into_iter().take(end).collect()
    } else {
        jsv::iterate(&saved, "saved")?
    };
    let mut glyphs = Vec::new();
    for glyph in &list {
        let g = Some(glyph);
        let blob_index = jsv::get_value(g, "commandsBlob")?;
        let blob = if jsv::kind(&blob_index) == Kind::Undefined {
            js::undefined()
        } else {
            if jsv::is_nullish(Some(&blobs)) {
                return Err(jsv::read_error(Some(&blobs), "0"));
            }
            index(&blobs, &blob_index)?
        };
        if !jsv::truthy(&blob) {
            return Ok(Vec::new());
        }
        let advance =
            to_number(&jsv::get_value(g, "advance")?) * to_number(&jsv::get_value(g, "fontSize")?);
        let position = jsv::get_value(g, "position")?;
        let mut out = Map::new();
        out.insert("commandsBlob".into(), blob);
        out.insert("x".into(), jsv::get_value(Some(&position), "x")?);
        out.insert("y".into(), jsv::get_value(Some(&position), "y")?);
        out.insert("fontSize".into(), jsv::get_value(g, "fontSize")?);
        out.insert(
            "firstCharacter".into(),
            jsv::get_value(g, "firstCharacter")?,
        );
        out.insert("rotation".into(), jsv::get_value(g, "rotation")?);
        let advance = if advance.is_finite() {
            js::number(advance)
        } else {
            js::undefined()
        };
        out.insert("advance".into(), advance);
        out.extend(emoji_fields(glyph)?);
        glyphs.push(Value::Object(out));
    }
    Ok(glyphs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_emoji_fields() {
        let glyph = json!({ "emojiCodePoints": [128512], "emojiImageSet": "NOTO" });
        assert_eq!(
            emoji_glyph_fields(glyph),
            Ok(json!({ "emojiCodePoints": [128512], "emojiImageSet": "NOTO" }))
        );
        assert_eq!(
            emoji_glyph_fields(json!({ "emojiCodePoints": [] })),
            Ok(json!({}))
        );
        assert!(emoji_glyph_fields(Value::Null).is_err());
    }

    #[test]
    fn converts_glyphs_until_truncation() {
        let glyph = |x: f64| json!({ "commandsBlob": 0, "position": { "x": x, "y": 5 }, "fontSize": 10, "advance": 0.5 });
        let data = json!({ "glyphs": [glyph(0.0), glyph(1.0)], "truncationStartIndex": 1 });
        let out = convert_figma_derived_text_glyphs(data, json!([{ "$bytes": [1] }]), json!("ab"));
        assert_eq!(out.map(|g| g.len()), Ok(1));
        let missing = json!({ "glyphs": [glyph(0.0)] });
        assert_eq!(
            convert_figma_derived_text_glyphs(missing, json!([]), json!("a")),
            Ok(vec![])
        );
    }
}
