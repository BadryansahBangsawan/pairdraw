//! Port of `packages/core/src/canvas/noise/{table,shader,tile}.ts`.

use serde_json::{Map, Value};

use crate::js_helpers::{
    is_nullish, js_imul, js_max, js_min, js_num_value, js_undefined, prop, prop_f64, value_to_f64,
};

/// Levels a noise effect's alpha takes, 0 to 16 sixteenths (`NOISE_LEVELS`).
pub const NOISE_LEVELS: usize = 16;

/// Cells on each side of a noise tile (`NOISE_TILE_CELLS`).
pub const NOISE_TILE_CELLS: usize = 1024;

/// What a level byte holds (`LEVEL_STEP`).
pub const LEVEL_STEP: u8 = 15;

/// `CELL_VALUE_STEP = 2 ** -32`.
pub const CELL_VALUE_STEP: f64 = 2.3283064365386963e-10;

const LEVEL_SHARES: [[f64; 16]; 21] = [
    [
        1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
    ],
    [
        0.9662, 0.994, 0.9991, 0.9999, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
    ],
    [
        0.9382, 0.9814, 0.9948, 0.9989, 0.9998, 0.9999, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
        1.0, 1.0,
    ],
    [
        0.9092, 0.9652, 0.9865, 0.9959, 0.9987, 0.9996, 0.9999, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
        1.0, 1.0,
    ],
    [
        0.8743, 0.9446, 0.9752, 0.9902, 0.9961, 0.9987, 0.9995, 0.9999, 1.0, 1.0, 1.0, 1.0, 1.0,
        1.0, 1.0, 1.0,
    ],
    [
        0.8302, 0.9196, 0.9601, 0.9811, 0.9919, 0.9965, 0.9987, 0.9996, 0.9999, 1.0, 1.0, 1.0, 1.0,
        1.0, 1.0, 1.0,
    ],
    [
        0.7797, 0.8868, 0.9386, 0.9682, 0.984, 0.9925, 0.9966, 0.9988, 0.9995, 0.9999, 1.0, 1.0,
        1.0, 1.0, 1.0, 1.0,
    ],
    [
        0.721, 0.8476, 0.9097, 0.9503, 0.9725, 0.9856, 0.9927, 0.9967, 0.9988, 0.9996, 0.9999, 1.0,
        1.0, 1.0, 1.0, 1.0,
    ],
    [
        0.656, 0.7984, 0.8746, 0.9255, 0.956, 0.9752, 0.9862, 0.9932, 0.997, 0.9987, 0.9997,
        0.9999, 1.0, 1.0, 1.0, 1.0,
    ],
    [
        0.5862, 0.7429, 0.8315, 0.8925, 0.9324, 0.9591, 0.9761, 0.9861, 0.9932, 0.9969, 0.9989,
        0.9997, 0.9999, 1.0, 1.0, 1.0,
    ],
    [
        0.5137, 0.6797, 0.7769, 0.8498, 0.9001, 0.9352, 0.961, 0.9756, 0.9862, 0.9932, 0.9973,
        0.9992, 0.9998, 1.0, 1.0, 1.0,
    ],
    [
        0.4375, 0.611, 0.716, 0.7998, 0.8601, 0.9045, 0.9381, 0.9601, 0.9751, 0.9862, 0.9934,
        0.9976, 0.9993, 0.9998, 1.0, 1.0,
    ],
    [
        0.3658, 0.5383, 0.649, 0.7411, 0.811, 0.8648, 0.9068, 0.9383, 0.9595, 0.9748, 0.9865,
        0.9938, 0.9979, 0.9994, 0.9999, 1.0,
    ],
    [
        0.2958, 0.4651, 0.5781, 0.6728, 0.7521, 0.8151, 0.8667, 0.9066, 0.9365, 0.9581, 0.9748,
        0.9873, 0.9948, 0.9984, 0.9997, 1.0,
    ],
    [
        0.2323, 0.392, 0.5021, 0.6009, 0.6872, 0.7571, 0.817, 0.8661, 0.9055, 0.935, 0.9583,
        0.9758, 0.9884, 0.9956, 0.9991, 0.9999,
    ],
    [
        0.1742, 0.3205, 0.4286, 0.5257, 0.614, 0.6912, 0.759, 0.8168, 0.8648, 0.9032, 0.9341,
        0.9584, 0.9772, 0.9903, 0.9972, 0.9997,
    ],
    [
        0.1252, 0.2539, 0.3552, 0.4494, 0.5371, 0.618, 0.6934, 0.7586, 0.8153, 0.8635, 0.9024,
        0.935, 0.9612, 0.9809, 0.9933, 0.999,
    ],
    [
        0.087, 0.1921, 0.2882, 0.3744, 0.4601, 0.541, 0.6183, 0.6924, 0.7556, 0.8132, 0.8616,
        0.903, 0.9373, 0.9656, 0.9862, 0.9974,
    ],
    [
        0.0572, 0.14, 0.2235, 0.3052, 0.3844, 0.463, 0.5412, 0.6179, 0.6903, 0.7536, 0.8115,
        0.8615, 0.907, 0.9452, 0.975, 0.9939,
    ],
    [
        0.036, 0.0981, 0.1676, 0.2397, 0.3136, 0.3878, 0.4624, 0.5414, 0.6173, 0.6872, 0.7538,
        0.8112, 0.8669, 0.9159, 0.9582, 0.9878,
    ],
    [
        0.0205, 0.0651, 0.1202, 0.1818, 0.2461, 0.3163, 0.3857, 0.4628, 0.5406, 0.6151, 0.6875,
        0.7535, 0.818, 0.8776, 0.9331, 0.9783,
    ],
];

const CONTRAST_BY_SIZE: [(f64, f64); 11] = [
    (0.25, 0.36),
    (0.5, 0.457),
    (0.75, 0.595),
    (1.0, 1.0),
    (1.5, 1.34),
    (2.0, 1.84),
    (3.0, 2.45),
    (4.0, 3.16),
    (6.0, 4.5),
    (8.0, 5.73),
    (16.0, 11.48),
];

/// `noiseLevelShares` (`noise/table.ts:80`).
pub fn noise_level_shares(density: f64) -> Result<Vec<f64>, String> {
    let clamped = js_min(js_max(density, 0.0), 1.0);
    let at = clamped * (LEVEL_SHARES.len() - 1) as f64;
    let below_f = at.floor();
    if below_f.is_nan() {
        return Err("TypeError: Cannot read properties of undefined (reading 'map')".to_owned());
    }
    let below = below_f as usize;
    let above = (below + 1).min(LEVEL_SHARES.len() - 1);
    let t = at - below_f;
    let row_below = &LEVEL_SHARES[below];
    let row_above = &LEVEL_SHARES[above];
    let mut out = Vec::with_capacity(16);
    for level in 0..16 {
        let share = row_below[level];
        out.push(share + (row_above[level] - share) * t);
    }
    Ok(out)
}

/// `noiseMeanLevel` (`noise/table.ts:89`).
pub fn noise_mean_level(shares: &[f64]) -> f64 {
    shares.iter().fold(0.0, |sum, &share| sum + (1.0 - share)) / (NOISE_LEVELS as f64)
}

/// `noiseContrast` (`noise/shader.ts:84`).
pub fn noise_contrast(size: f64) -> Result<f64, String> {
    let first = CONTRAST_BY_SIZE[0];
    let last = CONTRAST_BY_SIZE[CONTRAST_BY_SIZE.len() - 1];
    if size <= first.0 {
        return Ok(first.1);
    }
    if size >= last.0 {
        return Ok(0.7 * size + 0.3);
    }
    let Some(upper) = CONTRAST_BY_SIZE.iter().position(|&(at, _)| at >= size) else {
        return Err("TypeError: undefined is not iterable".to_owned());
    };
    let (s0, k0) = CONTRAST_BY_SIZE[upper - 1];
    let (s1, k1) = CONTRAST_BY_SIZE[upper];
    Ok(k0 + ((k1 - k0) * (size - s0)) / (s1 - s0))
}

/// `noiseCell` (`noise/shader.ts:100`).
pub fn noise_cell(size: f64) -> f64 {
    if size <= 1.0 { 1.0 } else { 0.4 * size + 0.45 }
}

/// `cellValue` (`noise/tile.ts:19`).
pub fn cell_value(x: f64, y: f64, seed: f64, salt: f64) -> f64 {
    let mut h = js_imul(x, 0x27d4_eb2d_u32 as i32 as f64)
        ^ js_imul(y, 0x1656_67b1_u32 as i32 as f64)
        ^ js_imul(seed + salt, 0x9e37_79b9_u32 as i32 as f64);
    h ^= ((h as u32) >> 16) as i32;
    h = h.wrapping_mul(0x7feb_352d_u32 as i32);
    h ^= ((h as u32) >> 15) as i32;
    h = h.wrapping_mul(0x846c_a68b_u32 as i32);
    h ^= ((h as u32) >> 16) as i32;
    f64::from(h as u32) * CELL_VALUE_STEP
}

/// `noiseTileInputs` (`noise/shader.ts:114`).
pub fn noise_tile_inputs_value(effect: &Value) -> Result<Value, String> {
    let grain = prop(effect, "noise")?.ok_or_else(|| {
        "TypeError: Cannot read properties of undefined (reading 'density')".to_owned()
    })?;
    let density = prop_f64(grain, "density")?;
    let shares = noise_level_shares(density)?;
    let seed = match prop(grain, "seed")? {
        Some(v) if !is_nullish(v) => v.clone(),
        _ => Value::from(0),
    };
    let noise_size = prop(grain, "noiseSize")?
        .ok_or_else(|| "TypeError: Cannot read properties of undefined (reading 'x')".to_owned())?;
    let nx = prop_f64(noise_size, "x")?;
    let ny = prop_f64(noise_size, "y")?;
    let blend = js_max(noise_cell(nx), noise_cell(ny)) > 1.0;

    let mut out = Map::new();
    out.insert(
        "shares".to_owned(),
        Value::Array(shares.into_iter().map(js_num_value).collect()),
    );
    out.insert("seed".to_owned(), seed);
    out.insert("blend".to_owned(), Value::Bool(blend));
    Ok(Value::Object(out))
}

fn noise_mode_value(noise_type: Option<&Value>) -> Value {
    match noise_type.and_then(Value::as_str) {
        Some("MONOTONE") => Value::from(0),
        Some("DUOTONE") => Value::from(1),
        Some("MULTITONE") => Value::from(2),
        _ => js_undefined(),
    }
}

fn color_channels(color: &Value) -> Result<Vec<Value>, String> {
    let r = prop(color, "r")?.cloned().unwrap_or_else(js_undefined);
    let g = prop(color, "g")?.cloned().unwrap_or_else(js_undefined);
    let b = prop(color, "b")?.cloned().unwrap_or_else(js_undefined);
    let a = prop(color, "a")?.cloned().unwrap_or_else(js_undefined);
    Ok(vec![r, g, b, a])
}

/// `noiseUniformValues` (`noise/shader.ts:127`).
pub fn noise_uniform_values_value(effect: &Value) -> Result<Value, String> {
    let grain = prop(effect, "noise")?.ok_or_else(|| {
        "TypeError: Cannot read properties of undefined (reading 'noiseSize')".to_owned()
    })?;
    let noise_size = prop(grain, "noiseSize")?
        .ok_or_else(|| "TypeError: Cannot read properties of undefined (reading 'x')".to_owned())?;
    let nx = prop_f64(noise_size, "x")?;
    let ny = prop_f64(noise_size, "y")?;
    let size = js_max(nx, ny);

    let primary_val = prop(effect, "color")?;
    let secondary_val = match prop(grain, "secondaryColor")? {
        Some(v) if !is_nullish(v) => Some(v),
        _ => primary_val,
    };

    let cell_x = noise_cell(nx);
    let cell_y = noise_cell(ny);
    let contrast = noise_contrast(size)?;
    let density = prop_f64(grain, "density")?;
    let center = noise_mean_level(&noise_level_shares(density)?);
    let mode = noise_mode_value(prop(grain, "noiseType")?);

    let primary_ref = primary_val
        .ok_or_else(|| "TypeError: Cannot read properties of undefined (reading 'r')".to_owned())?;
    let primary = color_channels(primary_ref)?;
    let secondary_ref = secondary_val
        .ok_or_else(|| "TypeError: Cannot read properties of undefined (reading 'r')".to_owned())?;
    let secondary = color_channels(secondary_ref)?;

    let opacity = match prop(grain, "opacity")? {
        Some(v) if !is_nullish(v) => v.clone(),
        _ => Value::from(1),
    };

    let _ = value_to_f64; // keep helper import used if needed
    let mut out = Map::new();
    out.insert(
        "cell".to_owned(),
        Value::Array(vec![js_num_value(cell_x), js_num_value(cell_y)]),
    );
    out.insert(
        "contrast".to_owned(),
        Value::Array(vec![js_num_value(contrast)]),
    );
    out.insert(
        "center".to_owned(),
        Value::Array(vec![js_num_value(center)]),
    );
    out.insert("mode".to_owned(), Value::Array(vec![mode]));
    out.insert("primary".to_owned(), Value::Array(primary));
    out.insert("secondary".to_owned(), Value::Array(secondary));
    out.insert("opacity".to_owned(), Value::Array(vec![opacity]));
    out.insert("snap".to_owned(), Value::Array(vec![Value::from(0)]));
    out.insert(
        "toOutputX".to_owned(),
        Value::Array(vec![Value::from(0), Value::from(0)]),
    );
    out.insert(
        "toOutputY".to_owned(),
        Value::Array(vec![Value::from(0), Value::from(0)]),
    );
    out.insert(
        "toOutputOrigin".to_owned(),
        Value::Array(vec![Value::from(0), Value::from(0)]),
    );
    out.insert(
        "fromOutputX".to_owned(),
        Value::Array(vec![Value::from(0), Value::from(0)]),
    );
    out.insert(
        "fromOutputY".to_owned(),
        Value::Array(vec![Value::from(0), Value::from(0)]),
    );
    out.insert(
        "fromOutputOrigin".to_owned(),
        Value::Array(vec![Value::from(0), Value::from(0)]),
    );
    Ok(Value::Object(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_and_cell() {
        assert_eq!(noise_contrast(0.1).ok(), Some(0.36));
        assert_eq!(noise_contrast(1.0).ok(), Some(1.0));
        assert_eq!(noise_contrast(20.0).ok(), Some(14.3));
        assert_eq!(noise_cell(0.5), 1.0);
        assert_eq!(noise_cell(1.0), 1.0);
        assert!((noise_cell(4.0) - 2.05).abs() < 1e-12);
    }

    #[test]
    fn cell_value_bounds() {
        let v = cell_value(42.0, 1023.0, 7.0, 1.0);
        assert!((0.0..1.0).contains(&v));
    }
}
