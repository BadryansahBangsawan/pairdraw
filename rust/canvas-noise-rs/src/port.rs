//! The Rust port of `packages/core/src/canvas/noise/`.

#![forbid(unsafe_code)]

/// Port of `noiseContrast` (`packages/core/src/canvas/noise/shader.ts:84`).
pub fn noise_contrast(size: f64) -> Result<f64, String> {
    canvas_pure::noise::noise_contrast(size)
}

/// Port of `noiseCell` (`packages/core/src/canvas/noise/shader.ts:100`).
pub fn noise_cell(size: f64) -> Result<f64, String> {
    Ok(canvas_pure::noise::noise_cell(size))
}

/// Port of `noiseTileInputs` (`packages/core/src/canvas/noise/shader.ts:114`).
pub fn noise_tile_inputs(effect: serde_json::Value) -> Result<serde_json::Value, String> {
    canvas_pure::noise::noise_tile_inputs_value(&effect)
}

/// Port of `noiseUniformValues` (`packages/core/src/canvas/noise/shader.ts:127`).
pub fn noise_uniform_values(effect: serde_json::Value) -> Result<serde_json::Value, String> {
    canvas_pure::noise::noise_uniform_values_value(&effect)
}

/// Port of `noiseLevelShares` (`packages/core/src/canvas/noise/table.ts:80`).
pub fn noise_level_shares(density: f64) -> Result<Vec<f64>, String> {
    canvas_pure::noise::noise_level_shares(density)
}

/// Port of `noiseMeanLevel` (`packages/core/src/canvas/noise/table.ts:89`).
pub fn noise_mean_level(shares: Vec<f64>) -> Result<f64, String> {
    Ok(canvas_pure::noise::noise_mean_level(&shares))
}

/// Port of `cellValue` (`packages/core/src/canvas/noise/tile.ts:19`).
pub fn cell_value(x: f64, y: f64, seed: f64, salt: f64) -> Result<f64, String> {
    Ok(canvas_pure::noise::cell_value(x, y, seed, salt))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_noise() {
        assert_eq!(noise_contrast(1.0).ok(), Some(1.0));
        assert_eq!(noise_cell(1.0).ok(), Some(1.0));
        assert_eq!(noise_level_shares(0.0).map(|v| v.len()).ok(), Some(16));
        assert_eq!(noise_mean_level(vec![1.0; 16]).ok(), Some(0.0));
        assert!(cell_value(0.0, 0.0, 0.0, 0.0).is_ok());
    }
}
