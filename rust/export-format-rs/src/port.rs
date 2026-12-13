//! The Rust port of `packages/scene-graph/src/export-format.ts`.

#![forbid(unsafe_code)]

const MIN_EXPORT_QUALITY: f64 = 1.0;
const MAX_EXPORT_QUALITY: f64 = 100.0;
const DEFAULT_EXPORT_QUALITY: f64 = 90.0;

/// JavaScript's `Math.round`: halves round up, toward positive infinity.
fn math_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `EXPORT_FORMAT_IDS`, in the order the list declares.
const EXPORT_FORMAT_IDS: [&str; 8] = ["png", "jpg", "webp", "svg", "pdf", "html", "pptx", "drawio"];

/// Port of `isExportFormatId` (`export-format.ts:19`): a strict string membership.
pub fn is_export_format_id(value: serde_json::Value) -> Result<bool, String> {
    Ok(match value {
        serde_json::Value::String(text) => EXPORT_FORMAT_IDS.contains(&text.as_str()),
        _ => false,
    })
}

/// Port of `clampExportQuality` (`packages/scene-graph/src/export-format.ts:32`).
pub fn clamp_export_quality(quality: f64) -> Result<f64, String> {
    if !quality.is_finite() {
        return Ok(DEFAULT_EXPORT_QUALITY);
    }
    Ok(math_round(quality).clamp(MIN_EXPORT_QUALITY, MAX_EXPORT_QUALITY))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qualities_round_into_bounds() {
        assert_eq!(clamp_export_quality(f64::NAN), Ok(90.0));
        assert_eq!(clamp_export_quality(-0.0), Ok(1.0));
        assert_eq!(clamp_export_quality(42.5), Ok(43.0));
        assert_eq!(clamp_export_quality(1e9), Ok(100.0));
    }
}
