//! The Rust port of `penWriteWarningText` from `packages/pen/src/write.ts`: the English sentence
//! of each write warning. Fields are read and formatted as a template literal does.

#![forbid(unsafe_code)]

use js_value::{JsValue, ops};

fn text(value: &JsValue) -> Result<String, String> {
    Ok(String::from_utf16_lossy(&ops::to_js_string(value)?))
}

/// Port of `penWriteWarningText` (`packages/pen/src/write.ts:120`).
pub fn pen_write_warning_text(warning: serde_json::Value) -> Result<String, String> {
    let warning = js_value::from_marker_json(&warning.to_string())?;
    let kind = ops::get(&warning, "kind")?;
    let field = |key: &str| ops::get(&warning, key).and_then(|v| text(&v));
    let count = || field("count");
    let plural = |one: &'static str, many: &'static str| {
        let single = ops::strict_equals(&ops::get(&warning, "count")?, &JsValue::Number(1.0));
        Ok::<_, String>(if single { one } else { many })
    };
    let kind = match &kind {
        JsValue::String(units) => String::from_utf16_lossy(units),
        _ => String::new(),
    };
    Ok(match kind.as_str() {
        "merged-pages" => format!(
            "Pencil.dev files hold one page; {} pages were merged into “{}”.",
            field("pages")?,
            field("name")?
        ),
        "display-p3-colors" => "Colors are written as sRGB hex, the only form a Pencil.dev file holds; a Display P3 color outside sRGB comes out as the nearest sRGB color.".to_string(),
        "library-definitions" => format!(
            "Library components came from {} enabled {}, whose definitions Pencil.dev files do not hold; re-enable those libraries after reopening to restore them.",
            count()?,
            plural("library", "libraries")?
        ),
        "missing-image-fills" => format!(
            "Image fills with missing image data were left out ({}); Pencil.dev files cannot hold a paint without its image.",
            count()?
        ),
        "flattened-image-tiles" => format!(
            "Tiled image fills were written as filled images ({}); Pencil.dev files cannot hold tiling.",
            count()?
        ),
        "dropped-constraints" => format!(
            "Resize constraints were left out of {} {}; Pencil.dev files do not hold them.",
            count()?,
            plural("layer", "layers")?
        ),
        "dropped-effects" => format!(
            "Noise and texture effects were left out ({}); Pencil.dev files have no form for them.",
            count()?
        ),
        "dropped-filters" => format!(
            "Image adjustment filters were left out ({}); Pencil.dev files have no form for them.",
            count()?
        ),
        "dropped-scroll" => format!(
            "Scroll overflow was left out ({}); Pencil.dev files have no form for it.",
            count()?
        ),
        "dropped-font-features" => format!(
            "OpenType font features were left out ({}); Pencil.dev files have no form for them.",
            count()?
        ),
        "dropped-layout-grids" => format!(
            "Layout grids were left out ({} {}); Pencil.dev files have no form for them.",
            count()?,
            plural("frame", "frames")?
        ),
        "dropped-overrides" => format!(
            "Instance overrides a Pencil.dev file cannot name were left out ({}); the instance still links to its component.",
            count()?
        ),
        "flattened-swaps" => format!(
            "Instance swaps a Pencil.dev file cannot name were written as the layers they show ({}); they reopen detached from their components.",
            count()?
        ),
        _ => return Err(format!("Unhandled pen write warning: {}", text(&warning)?)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plural_follows_the_count() {
        let one =
            pen_write_warning_text(serde_json::json!({"kind": "dropped-constraints", "count": 1}));
        assert_eq!(
            one,
            Ok(
                "Resize constraints were left out of 1 layer; Pencil.dev files do not hold them."
                    .to_string()
            )
        );
        let pages = pen_write_warning_text(
            serde_json::json!({"kind": "merged-pages", "pages": 2, "name": "A"}),
        );
        assert_eq!(
            pages,
            Ok("Pencil.dev files hold one page; 2 pages were merged into “A”.".to_string())
        );
    }

    #[test]
    fn unknown_kind_fails() {
        let error = pen_write_warning_text(serde_json::json!({"kind": "x"}));
        assert_eq!(
            error,
            Err("Unhandled pen write warning: [object Object]".to_string())
        );
    }
}
