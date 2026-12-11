//! `decodeVariableToken` (`packages/core/src/io/formats/design-tokens/decode.ts:237`): a read token
//! as a variable's type and value, with the token fields Pairdraw keeps in its own extension.

use js_value::{JsObject, JsValue, ops, units};
use valibot as v;

use crate::port::{
    PAIRDRAW_EXTENSION, decode_color_value, decode_font_family_value, decode_font_weight_value,
    is_str, reference, trim, variable_type_of_value,
};

/// `ROOT_FONT_SIZE_PX`.
const ROOT_FONT_SIZE_PX: f64 = 16.0;

const TOKEN_UNITS: [&str; 7] = ["none", "px", "rem", "%", "ms", "s", "deg"];
const VARIABLE_SCOPES: [&str; 23] = [
    "ALL_SCOPES",
    "TEXT_CONTENT",
    "CORNER_RADIUS",
    "WIDTH_HEIGHT",
    "GAP",
    "ALL_FILLS",
    "FRAME_FILL",
    "SHAPE_FILL",
    "TEXT_FILL",
    "STROKE",
    "STROKE_FLOAT",
    "EFFECT_FLOAT",
    "EFFECT_COLOR",
    "OPACITY",
    "FONT_STYLE",
    "FONT_FAMILY",
    "FONT_SIZE",
    "LINE_HEIGHT",
    "LETTER_SPACING",
    "PARAGRAPH_SPACING",
    "PARAGRAPH_INDENT",
    "FONT_VARIATIONS",
    "TRANSFORM",
];
const CODE_SYNTAX_PLATFORMS: [&str; 3] = ["WEB", "ANDROID", "iOS"];

/// Why a token does not become a variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    UnsupportedType,
    InvalidValue,
}

impl Failure {
    pub fn as_str(self) -> &'static str {
        match self {
            Failure::UnsupportedType => "unsupported-type",
            Failure::InvalidValue => "invalid-value",
        }
    }
}

/// `DecodedValue`: a literal, or an alias with the target Figma recorded.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Literal(JsValue),
    Alias {
        path: Vec<Vec<u16>>,
        collection: JsValue,
        name: JsValue,
    },
}

/// `DecodedVariable`; fields the token leaves out are `Undefined`.
#[derive(Clone, Debug, PartialEq)]
pub struct Decoded {
    /// A variable type, or `None` for an alias that takes its target's.
    pub type_: Option<&'static str>,
    pub value: Value,
    pub unit: JsValue,
    pub expression: JsValue,
    pub scopes: JsValue,
    pub code_syntax: JsValue,
    pub hidden_from_publishing: JsValue,
    pub description: JsValue,
    pub own: bool,
}

type Outcome = Result<Result<Decoded, Failure>, String>;

struct Literal {
    value: JsValue,
    unit: Option<&'static str>,
}

fn plain(value: JsValue) -> Literal {
    Literal { value, unit: None }
}

fn dimension_schema() -> v::Schema {
    v::object([
        ("value", v::number()),
        ("unit", v::picklist_str(["px", "rem"])),
    ])
}

fn duration_schema() -> v::Schema {
    v::object([
        ("value", v::number()),
        ("unit", v::picklist_str(["ms", "s"])),
    ])
}

fn static_unit(unit: &JsValue) -> Option<&'static str> {
    ["px", "rem", "ms", "s"]
        .into_iter()
        .find(|name| is_str(unit, name))
}

/// `decodeDimension(value)`: a length in canvas pixels and the unit it was written in.
fn decode_dimension(value: &JsValue) -> Result<Option<Literal>, String> {
    let parsed = v::safe_parse(&dimension_schema(), value.clone());
    if parsed.success {
        let number = ops::get(&parsed.output, "value")?;
        let unit = static_unit(&ops::get(&parsed.output, "unit")?);
        let JsValue::Number(number) = number else {
            return Ok(None);
        };
        let px = if unit == Some("rem") {
            number * ROOT_FONT_SIZE_PX
        } else {
            number
        };
        return Ok(Some(Literal {
            value: JsValue::Number(px),
            unit,
        }));
    }
    let JsValue::String(text) = value else {
        return Ok(None);
    };
    let Some(px) = sg_css::parse_css_number(Some(String::from_utf16_lossy(text)))? else {
        return Ok(None);
    };
    let rem = trim(text).ends_with(&units("rem"));
    Ok(Some(Literal {
        value: JsValue::Number(px),
        unit: Some(if rem { "rem" } else { "px" }),
    }))
}

/// `Number(x.toPrecision(12))`: `x` to twelve significant digits, ties going up.
fn to_precision12(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    // The exact decimal expansion of a double has at most 767 significant digits.
    let exact = format!("{:.800e}", x.abs());
    let (mantissa, exponent) = exact.split_once('e').unwrap_or((&exact, "0"));
    let mut digits: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).collect();
    let mut exponent: i32 = exponent.parse().unwrap_or(0);
    let round_up = digits.get(12).is_some_and(|d| *d >= b'5');
    digits.truncate(12);
    if round_up {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, b'1');
                digits.truncate(12);
                exponent += 1;
                break;
            }
            i -= 1;
            if digits[i] == b'9' {
                digits[i] = b'0';
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let text = String::from_utf8_lossy(&digits).into_owned();
    let parsed: f64 = format!("{}.{}e{exponent}", &text[..1], &text[1..])
        .parse()
        .unwrap_or(f64::NAN);
    if x < 0.0 { -parsed } else { parsed }
}

fn is_figma_boolean(token: &JsValue) -> Result<bool, String> {
    let extensions = ops::get(token, "extensions")?;
    Ok(is_str(&ops::get(&extensions, "com.figma.type")?, "boolean"))
}

/// A `number` token's value, or a boolean Figma writes as a number or as `true`/`false`.
fn decode_number(token: &JsValue) -> Result<Option<Literal>, String> {
    let value = ops::get(token, "value")?;
    if is_figma_boolean(token)? {
        return Ok(match &value {
            JsValue::Bool(b) => Some(plain(JsValue::Bool(*b))),
            JsValue::Number(n) if *n == 0.0 || *n == 1.0 => Some(plain(JsValue::Bool(*n == 1.0))),
            _ => None,
        });
    }
    Ok(match value {
        JsValue::Number(n) if n.is_finite() => Some(plain(JsValue::Number(n))),
        _ => None,
    })
}

/// `valueInUnit(literal, unit)`: a duration goes back into the unit its variable keeps.
fn value_in_unit(literal: &Literal, unit: &JsValue) -> JsValue {
    let JsValue::Number(value) = literal.value else {
        return literal.value.clone();
    };
    match (literal.unit, unit) {
        (Some("s"), unit) if is_str(unit, "ms") => JsValue::Number(to_precision12(value * 1000.0)),
        (Some("ms"), unit) if is_str(unit, "s") => JsValue::Number(to_precision12(value / 1000.0)),
        _ => literal.value.clone(),
    }
}

fn decode_literal(token: &JsValue, profile: &JsValue) -> Result<Option<Literal>, String> {
    let value = ops::get(token, "value")?;
    let kind = ops::get(token, "type")?;
    let name = match &kind {
        JsValue::String(s) => String::from_utf16_lossy(s),
        _ => return Ok(None),
    };
    Ok(match name.as_str() {
        "color" => match decode_color_value(value, profile)? {
            JsValue::Null => None,
            color => Some(plain(color)),
        },
        "dimension" => decode_dimension(&value)?,
        "duration" => {
            let parsed = v::safe_parse(&duration_schema(), value);
            if parsed.success {
                Some(Literal {
                    value: ops::get(&parsed.output, "value")?,
                    unit: static_unit(&ops::get(&parsed.output, "unit")?),
                })
            } else {
                None
            }
        }
        "fontWeight" => decode_font_weight_value(&value).map(|w| plain(JsValue::Number(w))),
        "fontFamily" => decode_font_family_value(&value).map(|f| plain(JsValue::String(f))),
        "boolean" => match value {
            JsValue::Bool(b) => Some(plain(JsValue::Bool(b))),
            _ => None,
        },
        "number" => decode_number(token)?,
        "string" => match value {
            JsValue::String(s) => Some(plain(JsValue::String(s))),
            _ => None,
        },
        _ => None,
    })
}

fn string_array(items: &[&str]) -> JsValue {
    JsValue::Array(items.iter().map(|s| JsValue::string(s)).collect())
}

/// Scopes a token type implies when the token does not list its own.
fn implied_scopes(token: &JsValue) -> Result<JsValue, String> {
    let kind = ops::get(token, "type")?;
    Ok(if is_str(&kind, "fontFamily") {
        string_array(&["FONT_FAMILY"])
    } else if is_str(&kind, "fontWeight") {
        string_array(&["FONT_STYLE"])
    } else {
        JsValue::Undefined
    })
}

fn own_fields_schema() -> v::Schema {
    v::object([
        ("unit", v::optional(v::picklist_str(TOKEN_UNITS))),
        ("expression", v::optional(v::string())),
        (
            "scopes",
            v::optional(v::array(v::picklist_str(VARIABLE_SCOPES))),
        ),
        (
            "codeSyntax",
            v::optional(v::record(
                v::picklist_str(CODE_SYNTAX_PLATFORMS),
                v::string(),
            )),
        ),
        ("hiddenFromPublishing", v::optional(v::boolean())),
    ])
}

fn figma_alias_schema() -> v::Schema {
    v::object([
        ("targetVariableName", v::optional(v::string())),
        ("targetVariableSetName", v::optional(v::string())),
    ])
}

/// A token as a variable value and Pairdraw's own token fields.
pub fn decode_variable_token(token: &JsValue, profile: &JsValue) -> Outcome {
    let type_ = variable_type_of_value(token)?;
    if type_ == Some("unsupported-type") {
        return Ok(Err(Failure::UnsupportedType));
    }
    let extensions = ops::get(token, "extensions")?;
    let own = v::safe_parse(
        &own_fields_schema(),
        ops::get(&extensions, PAIRDRAW_EXTENSION)?,
    );
    let fields = if own.success {
        own.output
    } else {
        JsValue::Object(JsObject::new())
    };
    let token_value = ops::get(token, "value")?;
    let mut unit = ops::get(&fields, "unit")?;
    let value = if let Some(path) = reference(&token_value) {
        let figma = v::safe_parse(
            &figma_alias_schema(),
            ops::get(&extensions, "com.figma.aliasData")?,
        );
        let (collection, name) = if figma.success {
            (
                ops::get(&figma.output, "targetVariableSetName")?,
                ops::get(&figma.output, "targetVariableName")?,
            )
        } else {
            (JsValue::Undefined, JsValue::Undefined)
        };
        Value::Alias {
            path,
            collection,
            name,
        }
    } else {
        let Some(literal) = decode_literal(token, profile)? else {
            return Ok(Err(Failure::InvalidValue));
        };
        if ops::nullish(&unit) {
            unit = match literal.unit {
                Some("px") | None => JsValue::Undefined,
                Some(other) => JsValue::string(other),
            };
        }
        Value::Literal(value_in_unit(&literal, &unit))
    };
    let scopes = match ops::get(&fields, "scopes")? {
        scopes if ops::nullish(&scopes) => implied_scopes(token)?,
        scopes => scopes,
    };
    Ok(Ok(Decoded {
        type_,
        value,
        unit: if type_ == Some("FLOAT") {
            unit
        } else {
            JsValue::Undefined
        },
        expression: ops::get(&fields, "expression")?,
        scopes,
        code_syntax: ops::get(&fields, "codeSyntax")?,
        hidden_from_publishing: ops::get(&fields, "hiddenFromPublishing")?,
        description: ops::get(token, "description")?,
        own: own.success,
    }))
}

/// `DecodedVariable` as the JavaScript object the original returns, its keys in its order.
pub fn decoded_to_js(decoded: &Decoded) -> JsValue {
    let mut out = JsObject::new();
    out.insert(
        "type",
        decoded.type_.map_or(JsValue::Undefined, JsValue::string),
    );
    let mut value = JsObject::new();
    match &decoded.value {
        Value::Literal(literal) => {
            value.insert("kind", JsValue::string("literal"));
            value.insert("value", literal.clone());
        }
        Value::Alias {
            path,
            collection,
            name,
        } => {
            value.insert("kind", JsValue::string("alias"));
            value.insert(
                "path",
                JsValue::Array(path.iter().map(|p| JsValue::String(p.clone())).collect()),
            );
            value.insert("collection", collection.clone());
            value.insert("name", name.clone());
        }
    }
    out.insert("value", JsValue::Object(value));
    out.insert("unit", decoded.unit.clone());
    out.insert("expression", decoded.expression.clone());
    out.insert("scopes", decoded.scopes.clone());
    out.insert("codeSyntax", decoded.code_syntax.clone());
    out.insert(
        "hiddenFromPublishing",
        decoded.hidden_from_publishing.clone(),
    );
    out.insert("description", decoded.description.clone());
    out.insert("own", JsValue::Bool(decoded.own));
    JsValue::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precision_twelve() {
        assert_eq!(to_precision12(0.1 * 1000.0), 100.0);
        assert_eq!(to_precision12(0.3 * 1000.0), 300.0);
        assert_eq!(to_precision12(1.23456789012345), 1.23456789012);
        assert_eq!(to_precision12(9.999999999999e5), 1e6);
        assert_eq!(to_precision12(9.9999999999949e5), 999999.999999);
        assert_eq!(to_precision12(-2.5e-7), -2.5e-7);
        assert_eq!(to_precision12(999999999999.5), 1e12);
    }
}
