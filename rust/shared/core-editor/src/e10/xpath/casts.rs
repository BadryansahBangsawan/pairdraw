//! `cast as`, the `xs:` constructors and the lexical form of every atomic type this model can
//! produce.

use super::Failure;
use super::ast::QName;
use super::datetime::{Duration, parse_duration, parse_like};
use super::parser::prefix_ns;
use super::value::{AKind, AValue, Atomic};

pub(crate) fn known_type(local: &str) -> bool {
    matches!(
        local,
        "string"
            | "boolean"
            | "decimal"
            | "float"
            | "double"
            | "integer"
            | "anyURI"
            | "QName"
            | "untypedAtomic"
            | "date"
            | "dateTime"
            | "dateTimeStamp"
            | "time"
            | "duration"
            | "dayTimeDuration"
            | "yearMonthDuration"
            | "gYear"
            | "gYearMonth"
            | "gMonth"
            | "gMonthDay"
            | "gDay"
            | "hexBinary"
            | "base64Binary"
            | "normalizedString"
            | "token"
            | "language"
            | "Name"
            | "NCName"
            | "NMTOKEN"
            | "NMTOKENS"
            | "ID"
            | "IDREF"
            | "IDREFS"
            | "ENTITY"
            | "ENTITIES"
            | "byte"
            | "short"
            | "int"
            | "long"
            | "positiveInteger"
            | "negativeInteger"
            | "nonPositiveInteger"
            | "nonNegativeInteger"
            | "unsignedByte"
            | "unsignedShort"
            | "unsignedInt"
            | "unsignedLong"
    )
}

fn unsupported(_from: &Atomic, to: &str) -> Failure {
    Failure::Query(format!(
        "XPTY0004: Casting not supported from given type to {to} or any of its derived types."
    ))
}

fn atom_string(atom: &Atomic) -> String {
    atom.string_value()
}

fn cast_to_string(atom: &Atomic) -> Atomic {
    Atomic::string(AKind::String, atom_string(atom))
}

fn lexical_target(atom: &Atomic) -> Option<&str> {
    match &atom.value {
        AValue::Str(text) => Some(text),
        _ => None,
    }
}

pub(crate) fn cast(atom: &Atomic, target: &str) -> Result<Atomic, Failure> {
    if target == "anyAtomicType" || target == "anySimpleType" || target == "NOTATION" {
        return Err(Failure::Query(
            "XPST0080: Casting to xs:anyAtomicType, xs:anySimpleType or xs:NOTATION is not permitted."
                .to_owned(),
        ));
    }
    if !known_type(target) {
        return Err(Failure::Query(format!(
            "XPST0051: The type \"xs:{target}\" could not be found"
        )));
    }
    let text = || -> String { atom_string(atom) };
    let fail = || super::value::cast_failure(&text(), &format!("xs:{target}"));
    match target {
        "string" => Ok(cast_to_string(atom)),
        "untypedAtomic" => Ok(Atomic::untyped(text())),
        "anyURI" => match atom.kind {
            AKind::String | AKind::Untyped | AKind::AnyUri => Ok(Atomic::string(AKind::AnyUri, text())),
            _ => Err(unsupported(atom, "xs:anyURI")),
        },
        "boolean" => match &atom.value {
            AValue::Bool(value) => Ok(Atomic::boolean(*value)),
            AValue::Num(value) => Ok(Atomic::boolean(*value != 0.0 && !value.is_nan())),
            AValue::Str(text) => Atomic::cast_boolean(text)
                .map(Atomic::boolean)
                .ok_or_else(fail),
            _ => Err(unsupported(atom, "xs:boolean")),
        },
        "integer" | "byte" | "short" | "int" | "long" | "positiveInteger" | "negativeInteger"
        | "nonPositiveInteger" | "nonNegativeInteger" | "unsignedByte" | "unsignedShort"
        | "unsignedInt" | "unsignedLong" => {
            let value = match &atom.value {
                AValue::Num(n) => {
                    if n.is_nan() || n.is_infinite() {
                        return Err(Failure::Query(format!(
                            "FOCA0002: can not cast {} to xs:integer",
                            if n.is_nan() { "NaN".to_owned() } else if *n > 0.0 { "Infinity".to_owned() } else { "-Infinity".to_owned() }
                        )));
                    }
                    if n.abs() > 9_007_199_254_740_992.0 {
                        return Err(Failure::Query(format!(
                            "FOAR0002: can not cast {} to xs:integer, it is out of bounds for JavaScript numbers.",
                            emit::js::number_to_string(n.trunc())
                        )));
                    }
                    n.trunc()
                }
                AValue::Bool(value) => f64::from(u8::from(*value)),
                AValue::Str(text) => Atomic::cast_integer(text).ok_or_else(fail)?,
                _ => return Err(unsupported(atom, "xs:integer")),
            };
            let (low, high) = bounds(target);
            if value < low || value > high {
                return Err(fail());
            }
            Ok(Atomic::number(AKind::Integer, value))
        }
        "decimal" => {
            let value = match &atom.value {
                AValue::Num(n) => {
                    if n.is_nan() || n.is_infinite() {
                        return Err(fail());
                    }
                    *n
                }
                AValue::Bool(v) => f64::from(u8::from(*v)),
                AValue::Str(text) => {
                    if text.trim().is_empty() {
                        return Err(fail());
                    }
                    text.trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|n| n.is_finite())
                        .ok_or_else(fail)?
                }
                _ => return Err(unsupported(atom, "xs:decimal")),
            };
            Ok(Atomic::number(AKind::Decimal, value))
        }
        "double" | "float" => {
            let kind = if target == "double" { AKind::Double } else { AKind::Float };
            let value = match &atom.value {
                AValue::Num(n) => *n,
                AValue::Bool(v) => f64::from(u8::from(*v)),
                AValue::Str(text) => lexical_double(text).ok_or_else(fail)?,
                _ => return Err(unsupported(atom, "xs:double")),
            };
            Ok(Atomic::number(kind, if kind == AKind::Float { value as f32 as f64 } else { value }))
        }
        "QName" => match &atom.value {
            AValue::Name(name) => Ok(Atomic::qname(name.clone())),
            AValue::Str(text) => resolve_qname(text).ok_or_else(|| {
                Failure::Query(format!(
                    "FONS0004: The value {text} can not be cast to a QName. Did you mean to use fn:QName?"
                ))
            }),
            _ => Err(Failure::Query(
                "XPTY0004: The provided QName is not a string-like value.".to_owned(),
            )),
        },
        "date" | "dateTime" | "dateTimeStamp" | "time" | "duration" | "dayTimeDuration"
        | "yearMonthDuration" | "gYear" | "gYearMonth" | "gMonth" | "gMonthDay" | "gDay" => {
            cast_temporal(atom, target).ok_or_else(fail)
        }
        "hexBinary" | "base64Binary" => cast_binary(atom, target).ok_or_else(fail),
        _ => {
            // Derived string types.
            let lexical = text();
            if !string_pattern(&lexical, target) {
                return Err(fail());
            }
            let kind = string_kind(target);
            Ok(Atomic::string(kind, lexical))
        }
    }
}

fn lexical_double(text: &str) -> Option<f64> {
    let trimmed = text.trim_matches([' ', '\t', '\n', '\r']);
    match trimmed {
        "INF" | "+INF" => return Some(f64::INFINITY),
        "-INF" => return Some(f64::NEG_INFINITY),
        "NaN" => return Some(f64::NAN),
        _ => {}
    }
    // fontoxpath's cast accepts `1e` (parseFloat reads the mantissa).
    let lower = trimmed.to_ascii_lowercase();
    let body = lower.strip_prefix(['+', '-']).unwrap_or(&lower);
    let (mantissa, exponent) = match body.split_once('e') {
        Some((m, e)) => (m, Some(e)),
        None => (body, None),
    };
    let mantissa_ok = mantissa.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && mantissa.bytes().any(|b| b.is_ascii_digit())
        && mantissa.matches('.').count() <= 1;
    if !mantissa_ok {
        return None;
    }
    if let Some(exp) = exponent
        && !exp.is_empty()
        && !exp
            .strip_prefix(['+', '-'])
            .unwrap_or(exp)
            .bytes()
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    trimmed.parse::<f64>().ok()
}

fn bounds(target: &str) -> (f64, f64) {
    match target {
        "byte" => (-128.0, 127.0),
        "short" => (i16::MIN as f64, i16::MAX as f64),
        "int" => (i32::MIN as f64, i32::MAX as f64),
        "long" => (-9_223_372_036_854_775_808.0, 9_223_372_036_854_775_807.0),
        "positiveInteger" => (1.0, f64::INFINITY),
        "negativeInteger" => (f64::NEG_INFINITY, -1.0),
        "nonPositiveInteger" => (f64::NEG_INFINITY, 0.0),
        "nonNegativeInteger" => (0.0, f64::INFINITY),
        "unsignedByte" => (0.0, 255.0),
        "unsignedShort" => (0.0, 65535.0),
        "unsignedInt" => (0.0, 4_294_967_295.0),
        "unsignedLong" => (0.0, 18_446_744_073_709_551_615.0),
        _ => (f64::NEG_INFINITY, f64::INFINITY),
    }
}

fn string_kind(target: &str) -> AKind {
    match target {
        "normalizedString" => AKind::NormalizedString,
        "token" => AKind::Token,
        "language" => AKind::Language,
        "Name" => AKind::Name,
        "NCName" => AKind::NcName,
        "NMTOKEN" | "NMTOKENS" => AKind::NmToken,
        "ID" => AKind::Id,
        "IDREF" | "IDREFS" => AKind::Idref,
        "ENTITY" | "ENTITIES" => AKind::Entity,
        _ => AKind::String,
    }
}

fn string_pattern(text: &str, target: &str) -> bool {
    let ncname = || {
        let mut chars = text.chars();
        chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
            && chars.all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'))
    };
    match target {
        "normalizedString" => !text.contains(['\t', '\n', '\r']),
        "token" => text.split_whitespace().count() > 0 || text.is_empty(),
        "language" => {
            let mut parts = text.split('-');
            parts.next().is_some_and(|p| {
                (1..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphabetic())
            }) && parts
                .all(|p| (1..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric()))
        }
        "Name" => {
            let mut chars = text.chars();
            chars
                .next()
                .is_some_and(|c| c.is_alphabetic() || c == '_' || c == ':')
                && chars.all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ':'))
        }
        "NCName" | "ID" | "IDREF" | "ENTITY" => ncname(),
        "NMTOKEN" => {
            !text.is_empty()
                && text
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ':'))
        }
        _ => true,
    }
}

fn resolve_qname(text: &str) -> Option<Atomic> {
    let trimmed = text.trim();
    let (prefix, local) = match trimmed.split_once(':') {
        Some((prefix, local)) => (Some(prefix), local),
        None => (None, trimmed),
    };
    let ns = match prefix {
        // fontoxpath's cast resolver knows the predefined prefixes except `err`.
        Some("err") => return None,
        Some(prefix) => Some(prefix_ns(prefix)?.to_owned()),
        None => None,
    };
    if local.is_empty() {
        return None;
    }
    Some(Atomic::qname(QName {
        ns,
        prefix: prefix.unwrap_or("").to_owned(),
        local: local.to_owned(),
    }))
}

pub(crate) fn qname_constructor(uri: &str, local: &str) -> Result<Atomic, Failure> {
    if local.is_empty() {
        return Err(Failure::Query(
            "FOCA0002: The local name of a QName can not be empty.".to_owned(),
        ));
    }
    Ok(Atomic::qname(QName {
        ns: if uri.is_empty() {
            None
        } else {
            Some(uri.to_owned())
        },
        prefix: String::new(),
        local: local.to_owned(),
    }))
}

fn cast_temporal(atom: &Atomic, target: &str) -> Option<Atomic> {
    let kind = match target {
        "date" => AKind::Date,
        "dateTime" => AKind::DateTime,
        "dateTimeStamp" => AKind::DateTimeStamp,
        "time" => AKind::Time,
        "duration" => AKind::Duration,
        "dayTimeDuration" => AKind::DayTimeDuration,
        "yearMonthDuration" => AKind::YearMonthDuration,
        "gYear" => AKind::GYear,
        "gYearMonth" => AKind::GYearMonth,
        "gMonth" => AKind::GMonth,
        "gMonthDay" => AKind::GMonthDay,
        "gDay" => AKind::GDay,
        _ => return None,
    };
    if let AValue::Time(value) = &atom.value {
        let converted = match (atom.kind, kind) {
            (AKind::DateTime, AKind::Date) | (AKind::DateTimeStamp, AKind::Date) => {
                Some(super::datetime::DateTime {
                    hour: 0,
                    minute: 0,
                    second: 0.0,
                    ..value.clone()
                })
            }
            (AKind::DateTime, AKind::Time) | (AKind::DateTimeStamp, AKind::Time) => {
                Some(super::datetime::DateTime { ..value.clone() })
            }
            (AKind::Date, AKind::DateTime) | (AKind::Date, AKind::DateTimeStamp) => {
                Some(value.clone())
            }
            _ => None,
        };
        return converted.map(|value| Atomic::datetime(kind, value));
    }
    if let AValue::Duration(value) = &atom.value {
        return Some(match kind {
            AKind::Duration => Atomic::duration(AKind::Duration, value.clone()),
            AKind::DayTimeDuration => Atomic::duration(
                AKind::DayTimeDuration,
                Duration {
                    months: 0,
                    seconds: value.seconds,
                },
            ),
            AKind::YearMonthDuration => Atomic::duration(
                AKind::YearMonthDuration,
                Duration {
                    months: value.months,
                    seconds: 0.0,
                },
            ),
            _ => return None,
        });
    }
    let text = lexical_target(atom)?;
    if kind.is_duration_like_public() {
        parse_duration(text).map(|duration| Atomic::duration(kind, duration))
    } else {
        parse_like(kind, text).map(|value| Atomic::datetime(kind, value))
    }
}

trait DurationLike {
    fn is_duration_like_public(&self) -> bool;
}

impl DurationLike for AKind {
    fn is_duration_like_public(&self) -> bool {
        self.is_duration_like()
    }
}

fn cast_binary(atom: &Atomic, target: &str) -> Option<Atomic> {
    let text = lexical_target(atom)?;
    let kind = if target == "hexBinary" {
        AKind::HexBinary
    } else {
        AKind::Base64Binary
    };
    if kind == AKind::HexBinary {
        let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        if !compact.len().is_multiple_of(2) || !compact.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let mut bytes = Vec::new();
        let chars: Vec<char> = compact.chars().collect();
        for pair in chars.chunks(2) {
            let hex: String = pair.iter().collect();
            bytes.push(u8::from_str_radix(&hex, 16).ok()?);
        }
        return Some(Atomic {
            kind,
            value: AValue::Bytes(bytes),
        });
    }
    decode_base64(text).map(|bytes| Atomic {
        kind,
        value: AValue::Bytes(bytes),
    })
}

fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if !compact.len().is_multiple_of(4) {
        return None;
    }
    let mut bytes = Vec::new();
    for chunk in compact.as_bytes().chunks(4) {
        let mut values = [0_u32; 4];
        for (index, byte) in chunk.iter().enumerate() {
            values[index] = match byte {
                b'A'..=b'Z' => (*byte - b'A') as u32,
                b'a'..=b'z' => (*byte - b'a' + 26) as u32,
                b'0'..=b'9' => (*byte - b'0' + 52) as u32,
                b'+' => 62,
                b'/' => 63,
                b'=' => 0,
                _ => return None,
            };
        }
        bytes.push(((values[0] << 2) | (values[1] >> 4)) as u8);
        if chunk[2] != b'=' {
            bytes.push((((values[1] & 15) << 4) | (values[2] >> 2)) as u8);
        }
        if chunk[3] != b'=' {
            bytes.push((((values[2] & 3) << 6) | values[3]) as u8);
        }
    }
    Some(bytes)
}
