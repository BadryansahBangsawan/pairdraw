//! JS number spelling the exports share.

/// `Number(value.toFixed(digits))`.
pub fn fixed(value: f64, digits: usize) -> f64 {
    let text: Vec<u16> = svgpath::to_fixed(value, digits).encode_utf16().collect();
    js_value::ops::string_to_number(&text)
}

/// `String(number)`.
pub fn text(value: f64) -> String {
    js_json::number_to_string(value)
}

/// `${Number(value.toFixed(3))}px`.
pub fn length(value: f64) -> String {
    format!("{}px", text(fixed(value, 3)))
}

/// `${Number((value * 100).toFixed(4))}%`.
pub fn percent(value: f64) -> String {
    format!("{}%", text(fixed(value * 100.0, 4)))
}
