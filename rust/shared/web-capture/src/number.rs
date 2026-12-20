//! JS number printing, shared by the modules that format CSS lengths.

use js_json::number_to_string as js_number_to_string;

/// `String(x)` of a number (`1e+21`, `1e-7`, `0` for `-0`).
pub fn number_to_string(x: f64) -> String {
    js_number_to_string(x)
}
