//! XPath values: atomic values, maps, arrays, function items and the conversions the evaluator
//! and the function library share.

use std::cmp::Ordering;
use std::rc::Rc;

use super::Failure;
use super::ast::{Expr, ItemType, NodeTest, Occur, Param, QName, SeqType};
use super::datetime::{DateTime, Duration};
use super::tree::{Node, Tree};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AKind {
    Untyped,
    String,
    AnyUri,
    Boolean,
    Integer,
    Decimal,
    Double,
    Float,
    QName,
    Date,
    Time,
    DateTime,
    DateTimeStamp,
    GYear,
    GYearMonth,
    GMonth,
    GMonthDay,
    GDay,
    Duration,
    DayTimeDuration,
    YearMonthDuration,
    HexBinary,
    Base64Binary,
    NormalizedString,
    Token,
    Language,
    Name,
    NcName,
    NmToken,
    Id,
    Idref,
    Entity,
}

impl AKind {
    pub fn name(self) -> &'static str {
        match self {
            AKind::Untyped => "xs:untypedAtomic",
            AKind::String => "xs:string",
            AKind::AnyUri => "xs:anyURI",
            AKind::Boolean => "xs:boolean",
            AKind::Integer => "xs:integer",
            AKind::Decimal => "xs:decimal",
            AKind::Double => "xs:double",
            AKind::Float => "xs:float",
            AKind::QName => "xs:QName",
            AKind::Date => "xs:date",
            AKind::Time => "xs:time",
            AKind::DateTime => "xs:dateTime",
            AKind::DateTimeStamp => "xs:dateTimeStamp",
            AKind::GYear => "xs:gYear",
            AKind::GYearMonth => "xs:gYearMonth",
            AKind::GMonth => "xs:gMonth",
            AKind::GMonthDay => "xs:gMonthDay",
            AKind::GDay => "xs:gDay",
            AKind::Duration => "xs:duration",
            AKind::DayTimeDuration => "xs:dayTimeDuration",
            AKind::YearMonthDuration => "xs:yearMonthDuration",
            AKind::HexBinary => "xs:hexBinary",
            AKind::Base64Binary => "xs:base64Binary",
            AKind::NormalizedString => "xs:normalizedString",
            AKind::Token => "xs:token",
            AKind::Language => "xs:language",
            AKind::Name => "xs:Name",
            AKind::NcName => "xs:NCName",
            AKind::NmToken => "xs:NMTOKEN",
            AKind::Id => "xs:ID",
            AKind::Idref => "xs:IDREF",
            AKind::Entity => "xs:ENTITY",
        }
    }

    pub fn is_numeric(self) -> bool {
        matches!(
            self,
            AKind::Integer | AKind::Decimal | AKind::Double | AKind::Float
        )
    }

    pub fn is_string_like(self) -> bool {
        matches!(
            self,
            AKind::Untyped
                | AKind::String
                | AKind::AnyUri
                | AKind::NormalizedString
                | AKind::Token
                | AKind::Language
                | AKind::Name
                | AKind::NcName
                | AKind::NmToken
                | AKind::Id
                | AKind::Idref
                | AKind::Entity
        )
    }

    pub fn is_date_like(self) -> bool {
        matches!(
            self,
            AKind::Date
                | AKind::Time
                | AKind::DateTime
                | AKind::DateTimeStamp
                | AKind::GYear
                | AKind::GYearMonth
                | AKind::GMonth
                | AKind::GMonthDay
                | AKind::GDay
        )
    }

    pub fn is_duration_like(self) -> bool {
        matches!(
            self,
            AKind::Duration | AKind::DayTimeDuration | AKind::YearMonthDuration
        )
    }
}

#[derive(Clone, Debug)]
pub(crate) enum AValue {
    Str(String),
    Num(f64),
    Bool(bool),
    Name(QName),
    Time(DateTime),
    Duration(Duration),
    Bytes(Vec<u8>),
}

#[derive(Clone, Debug)]
pub(crate) struct Atomic {
    pub kind: AKind,
    pub value: AValue,
}

impl PartialEq for Atomic {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
            && match (&self.value, &other.value) {
                (AValue::Str(a), AValue::Str(b)) => a == b,
                (AValue::Num(a), AValue::Num(b)) => (a.is_nan() && b.is_nan()) || a == b,
                (AValue::Bool(a), AValue::Bool(b)) => a == b,
                (AValue::Name(a), AValue::Name(b)) => a == b,
                (AValue::Time(a), AValue::Time(b)) => a == b,
                (AValue::Duration(a), AValue::Duration(b)) => a == b,
                (AValue::Bytes(a), AValue::Bytes(b)) => a == b,
                _ => false,
            }
    }
}

impl Atomic {
    pub fn string(kind: AKind, text: impl Into<String>) -> Self {
        Atomic {
            kind,
            value: AValue::Str(text.into()),
        }
    }

    pub fn untyped(text: impl Into<String>) -> Self {
        Atomic::string(AKind::Untyped, text)
    }

    pub fn number(kind: AKind, value: f64) -> Self {
        Atomic {
            kind,
            value: AValue::Num(value),
        }
    }

    pub fn boolean(value: bool) -> Self {
        Atomic {
            kind: AKind::Boolean,
            value: AValue::Bool(value),
        }
    }

    pub fn qname(name: QName) -> Self {
        Atomic {
            kind: AKind::QName,
            value: AValue::Name(name),
        }
    }

    pub fn datetime(kind: AKind, value: DateTime) -> Self {
        Atomic {
            kind,
            value: AValue::Time(value),
        }
    }

    pub fn duration(kind: AKind, value: Duration) -> Self {
        Atomic {
            kind,
            value: AValue::Duration(value),
        }
    }

    pub fn kind_name(&self) -> &'static str {
        self.kind.name()
    }

    pub fn as_str(&self) -> Option<&str> {
        match &self.value {
            AValue::Str(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_number(&self) -> Option<f64> {
        match self.value {
            AValue::Num(n) => Some(n),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self.value {
            AValue::Bool(b) => Some(b),
            _ => None,
        }
    }

    /// The lexical form the string functions see (`xs:string` of the value).
    pub fn string_value(&self) -> String {
        match &self.value {
            AValue::Str(text) => text.clone(),
            AValue::Num(n) => match self.kind {
                AKind::Double | AKind::Float => {
                    if n.is_nan() {
                        "NaN".to_owned()
                    } else if *n == f64::INFINITY {
                        "INF".to_owned()
                    } else if *n == f64::NEG_INFINITY {
                        "-INF".to_owned()
                    } else {
                        emit::js::number_to_string(*n)
                    }
                }
                _ => emit::js::number_to_string(*n),
            },
            AValue::Bool(b) => b.to_string(),
            AValue::Name(name) => match name.prefix.is_empty() {
                true => name.local.clone(),
                false => format!("{}:{}", name.prefix, name.local),
            },
            AValue::Time(value) => match self.kind {
                AKind::Date => value.date_lexical(),
                AKind::Time => value.time_lexical(),
                AKind::DateTime | AKind::DateTimeStamp => value.lexical(),
                _ => value.lexical(),
            },
            AValue::Duration(value) => value.lexical(self.kind),
            AValue::Bytes(bytes) => match self.kind {
                AKind::HexBinary => bytes.iter().map(|b| format!("{b:02X}")).collect(),
                _ => base64_encode(bytes),
            },
        }
    }

    /// `xs:double` of an untyped value, as a cast does.
    pub fn cast_double(text: &str) -> Option<f64> {
        let trimmed = text.trim_matches([' ', '\t', '\n', '\r']);
        match trimmed {
            "INF" | "+INF" => return Some(f64::INFINITY),
            "-INF" => return Some(f64::NEG_INFINITY),
            "NaN" => return Some(f64::NAN),
            _ => {}
        }
        let body = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
        let (mantissa, exponent) = match body.find(['e', 'E']) {
            Some(at) => (&body[..at], Some(&body[at + 1..])),
            None => (body, None),
        };
        let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        let mantissa_ok = match mantissa.split_once('.') {
            Some((whole, fraction)) => {
                (digits(whole) || whole.is_empty())
                    && (digits(fraction) || fraction.is_empty())
                    && !(whole.is_empty() && fraction.is_empty())
            }
            None => digits(mantissa),
        };
        let exponent_ok = exponent.is_none_or(|e| digits(e.strip_prefix(['+', '-']).unwrap_or(e)));
        if mantissa_ok && exponent_ok {
            trimmed.parse().ok()
        } else {
            None
        }
    }

    /// `xs:boolean` of a lexical value.
    pub fn cast_boolean(text: &str) -> Option<bool> {
        match text.trim_matches([' ', '\t', '\n', '\r']) {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        }
    }

    /// `xs:integer` of a lexical value: an optional sign and digits only.
    pub fn cast_integer(text: &str) -> Option<f64> {
        let trimmed = text.trim_matches([' ', '\t', '\n', '\r']);
        let body = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
        if body.is_empty() || !body.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        trimmed.parse::<f64>().ok().filter(|n| n.is_finite())
    }
}

fn base64_encode(bytes: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        out.push(T[(b[0] >> 2) as usize] as char);
        out.push(T[(((b[0] & 3) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            T[(((b[1] & 15) << 2) | (b[2] >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[(b[2] & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[derive(Clone, Debug)]
pub(crate) struct MapValue {
    pub entries: Vec<(Atomic, Vec<Item>)>,
}

#[derive(Clone, Debug)]
pub(crate) struct ArrayValue {
    pub members: Vec<Vec<Item>>,
}

pub(crate) type Env = Vec<(String, Vec<Item>)>;

/// A built-in closure with captured state (the `random-number-generator` map's functions).
pub(crate) type NativeBody = dyn for<'t, 'g> Fn(
    &mut super::eval::Eval<'t, 'g>,
    &[Vec<Item>],
) -> Result<Vec<Item>, super::Failure>;

#[derive(Clone)]
pub(crate) struct NativeFunction(pub Rc<NativeBody>);

impl std::fmt::Debug for NativeFunction {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("NativeFunction")
    }
}

#[derive(Clone, Debug)]
pub(crate) enum FnValue {
    Named {
        name: QName,
        arity: usize,
    },
    Inline {
        params: Vec<Param>,
        arity: usize,
        body: Rc<Expr>,
        env: Env,
    },
    Native {
        arity: usize,
        function: NativeFunction,
    },
}

impl FnValue {
    pub fn arity(&self) -> usize {
        match self {
            FnValue::Named { arity, .. }
            | FnValue::Inline { arity, .. }
            | FnValue::Native { arity, .. } => *arity,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Item {
    Node(Node),
    Atom(Atomic),
    Map(Rc<MapValue>),
    Array(Rc<ArrayValue>),
    Func(Rc<FnValue>),
}

impl Item {
    pub fn string_value(&self, tree: &Tree<'_>) -> Result<String, Failure> {
        match self {
            Item::Node(node) => Ok(tree.string_value(node)),
            Item::Atom(atom) => Ok(atom.string_value()),
            Item::Map(_) | Item::Array(_) | Item::Func(_) => Err(atomization_error_of(self)),
        }
    }
}

/// The atomization error for an item, with its type name as fontoxpath words it.
fn atomization_error_of(item: &Item) -> Failure {
    let label = match item {
        Item::Map(_) => "map(*)",
        Item::Array(_) => "array(*)",
        _ => "function(*)",
    };
    Failure::Query(format!(
        "FOTY0013: Atomization is not supported for {label}."
    ))
}

/// Atomizes an item; elements and the document have an empty string value (no text nodes).
pub(crate) fn atomize(item: &Item, tree: &Tree<'_>) -> Result<Atomic, Failure> {
    Ok(match item {
        Item::Atom(atom) => atom.clone(),
        Item::Node(Node::Doc) | Item::Node(Node::Element(_)) => Atomic::untyped(""),
        Item::Node(Node::Attribute(id, index)) => Atomic::untyped(
            tree.attributes(id)
                .get(*index)
                .map(|(_, text)| text.clone())
                .unwrap_or_default(),
        ),
        Item::Array(_) | Item::Map(_) | Item::Func(_) => return Err(atomization_error_of(item)),
    })
}

pub(crate) fn atomize_all(items: &[Item], tree: &Tree<'_>) -> Result<Vec<Atomic>, Failure> {
    let mut out = Vec::new();
    for item in items {
        match item {
            // Atomization of an array is the atomization of its members, concatenated.
            Item::Array(array) => {
                for member in &array.members {
                    out.extend(atomize_all(member, tree)?);
                }
            }
            other => out.push(atomize(other, tree)?),
        }
    }
    Ok(out)
}

/// Effective boolean value.
pub(crate) fn ebv(items: &[Item]) -> Result<bool, Failure> {
    match items {
        [] => Ok(false),
        [Item::Node(_), ..] => Ok(true),
        [Item::Atom(atom)] => match &atom.value {
            AValue::Bool(value) => Ok(*value),
            AValue::Str(text) => Ok(!text.is_empty()),
            AValue::Num(value) => Ok(*value != 0.0 && !value.is_nan()),
            _ => Err(Failure::Query(format!(
                "FORG0006: Cannot determine the effective boolean value of a value with the type {}",
                atom.kind_name()
            ))),
        },
        _ => Err(Failure::Query(
            "FORG0006: Cannot determine the effective boolean value of a sequence with a length higher than one."
                .to_owned(),
        )),
    }
}

/// Numeric promotion order: integer < decimal < float < double.
pub(crate) fn promote(a: &Atomic, b: &Atomic) -> (f64, f64, AKind) {
    let kind = match (a.kind, b.kind) {
        (AKind::Double, _) | (_, AKind::Double) => AKind::Double,
        (AKind::Float, _) | (_, AKind::Float) => AKind::Float,
        (AKind::Decimal, _) | (_, AKind::Decimal) => AKind::Decimal,
        _ => AKind::Integer,
    };
    (
        a.as_number().unwrap_or(f64::NAN),
        b.as_number().unwrap_or(f64::NAN),
        kind,
    )
}

/// The numeric value of an atomic for arithmetic, casting untyped values and rejecting the rest.
pub(crate) fn numeric_of(atom: &Atomic) -> Result<f64, Failure> {
    match &atom.value {
        AValue::Num(n) => Ok(*n),
        AValue::Str(text) if atom.kind == AKind::Untyped => {
            Atomic::cast_double(text).ok_or_else(|| cast_failure(text, "xs:double"))
        }
        AValue::Bool(value) => Ok(f64::from(u8::from(*value))),
        AValue::Str(text) => Err(cast_failure(text, "xs:double")),
        _ => Err(Failure::Query(format!(
            "XPTY0004: castOp not available for {}",
            atom.kind_name()
        ))),
    }
}

pub(crate) fn cast_failure(text: &str, ty: &str) -> Failure {
    Failure::Query(format!(
        "FORG0001: Cannot cast {text} to {ty}, pattern validation failed."
    ))
}

/// Compares two atomics after the untyped/string/numeric promotion XPath uses. `None` means
/// unordered (NaN).
pub(crate) fn compare_atoms(left: &Atomic, right: &Atomic) -> Result<Option<Ordering>, Failure> {
    // An untyped value takes the type of the other operand.
    if left.kind == AKind::Untyped && right.kind != AKind::Untyped {
        return compare_after_untyped(left, right, true);
    }
    if right.kind == AKind::Untyped && left.kind != AKind::Untyped {
        return compare_after_untyped(right, left, false);
    }
    if left.kind.is_numeric() && right.kind.is_numeric() {
        let (a, b, _) = promote(left, right);
        return Ok(a.partial_cmp(&b));
    }
    if left.kind.is_string_like() && right.kind.is_string_like() {
        return Ok(Some(left.string_value().cmp(&right.string_value())));
    }
    if left.kind.is_date_like() && right.kind.is_date_like() {
        let (AValue::Time(a), AValue::Time(b)) = (&left.value, &right.value) else {
            return Ok(None);
        };
        return Ok(a.compare(b));
    }
    if left.kind.is_duration_like() && right.kind.is_duration_like() {
        let (AValue::Duration(a), AValue::Duration(b)) = (&left.value, &right.value) else {
            return Ok(None);
        };
        if left.kind == AKind::Duration || right.kind == AKind::Duration {
            return Err(Failure::Query(
                "XPTY0004: divOp not available for types xs:duration and xs:duration".to_owned(),
            ));
        }
        return Ok(a.compare(b, left.kind, right.kind));
    }
    if left.kind == AKind::Boolean && right.kind == AKind::Boolean {
        return Ok(Some(left.as_bool().cmp(&right.as_bool())));
    }
    Err(Failure::Query(format!(
        "XPTY0004: eqOp not available for {} and {}",
        left.kind_name(),
        right.kind_name()
    )))
}

fn compare_after_untyped(
    untyped: &Atomic,
    other: &Atomic,
    untyped_left: bool,
) -> Result<Option<Ordering>, Failure> {
    let text = untyped.string_value();
    let ordering = |left: f64, right: f64| left.partial_cmp(&right);
    match &other.value {
        AValue::Num(_) => {
            let cast =
                Atomic::cast_double(&text).ok_or_else(|| cast_failure(&text, "xs:double"))?;
            let value = other.as_number().unwrap_or(f64::NAN);
            Ok(if untyped_left {
                ordering(cast, value)
            } else {
                ordering(value, cast)
            })
        }
        AValue::Bool(value) => {
            let cast =
                Atomic::cast_boolean(&text).ok_or_else(|| cast_failure(&text, "xs:boolean"))?;
            Ok(Some(if untyped_left {
                cast.cmp(value)
            } else {
                value.cmp(&cast)
            }))
        }
        AValue::Time(_) => {
            let cast = super::datetime::parse_like(other.kind, &text)
                .ok_or_else(|| cast_failure(&text, other.kind_name()))?;
            let AValue::Time(t) = &other.value else {
                return Ok(None);
            };
            Ok(if untyped_left {
                cast.compare(t)
            } else {
                t.compare(&cast)
            })
        }
        _ => {
            let (a, b) = if untyped_left {
                (text, other.string_value())
            } else {
                (other.string_value(), text)
            };
            Ok(Some(a.cmp(&b)))
        }
    }
}

/// Equality for map keys and `distinct-values`: numeric kinds compare by value.
pub(crate) fn same_key(a: &Atomic, b: &Atomic) -> bool {
    if a.kind.is_numeric() && b.kind.is_numeric() {
        let (x, y, _) = promote(a, b);
        return (x.is_nan() && y.is_nan()) || x == y;
    }
    if a.kind.is_string_like() && b.kind.is_string_like() {
        return a.string_value() == b.string_value();
    }
    if a.kind == AKind::Boolean && b.kind == AKind::Boolean {
        return a.as_bool() == b.as_bool();
    }
    if let (AValue::Time(x), AValue::Time(y)) = (&a.value, &b.value) {
        return x.compare(y) == Some(Ordering::Equal);
    }
    if let (AValue::Duration(x), AValue::Duration(y)) = (&a.value, &b.value) {
        return x.seconds == y.seconds && x.months == y.months;
    }
    match (&a.value, &b.value) {
        (AValue::Name(x), AValue::Name(y)) => x.ns == y.ns && x.local == y.local,
        _ => false,
    }
}

/// `instance of` for an atomic value against an xs type local name.
pub(crate) fn atomic_instance(atom: &Atomic, ty: &str) -> bool {
    if ty == "anyAtomicType" {
        return true;
    }
    if ty == "numeric" {
        return atom.kind.is_numeric();
    }
    let kind = atom.kind;
    match ty {
        "string" => kind.is_string_like() && kind != AKind::Untyped,
        "untypedAtomic" => kind == AKind::Untyped,
        "anyURI" => kind == AKind::AnyUri,
        "boolean" => kind == AKind::Boolean,
        "double" => kind == AKind::Double,
        "float" => kind == AKind::Float,
        "decimal" => matches!(kind, AKind::Decimal | AKind::Integer),
        "integer" => kind == AKind::Integer,
        "date" => kind == AKind::Date,
        "time" => kind == AKind::Time,
        "dateTime" => matches!(kind, AKind::DateTime | AKind::DateTimeStamp),
        "dateTimeStamp" => kind == AKind::DateTimeStamp,
        "gYear" => kind == AKind::GYear,
        "gYearMonth" => kind == AKind::GYearMonth,
        "gMonth" => kind == AKind::GMonth,
        "gMonthDay" => kind == AKind::GMonthDay,
        "gDay" => kind == AKind::GDay,
        "duration" => kind.is_duration_like(),
        "dayTimeDuration" => kind == AKind::DayTimeDuration,
        "yearMonthDuration" => kind == AKind::YearMonthDuration,
        "hexBinary" => kind == AKind::HexBinary,
        "base64Binary" => kind == AKind::Base64Binary,
        "QName" => kind == AKind::QName,
        "normalizedString" => matches!(kind, AKind::NormalizedString),
        "token" | "NMTOKEN" | "NMTOKENS" | "Name" | "NCName" | "ID" | "IDREF" | "IDREFS"
        | "ENTITY" | "ENTITIES" | "language" => string_derived_matches(atom, ty),
        "short" => integer_bound(atom, i16::MIN as f64, i16::MAX as f64),
        "int" => integer_bound(atom, i32::MIN as f64, i32::MAX as f64),
        "long" => integer_bound(
            atom,
            -9_223_372_036_854_775_808.0,
            9_223_372_036_854_775_807.0,
        ),
        "byte" => integer_bound(atom, -128.0, 127.0),
        "nonNegativeInteger" => integer_bound(atom, 0.0, f64::INFINITY),
        "positiveInteger" => integer_bound(atom, 1.0, f64::INFINITY),
        "nonPositiveInteger" => integer_bound(atom, f64::NEG_INFINITY, 0.0),
        "negativeInteger" => integer_bound(atom, f64::NEG_INFINITY, -1.0),
        "unsignedByte" => integer_bound(atom, 0.0, 255.0),
        "unsignedShort" => integer_bound(atom, 0.0, 65535.0),
        "unsignedInt" => integer_bound(atom, 0.0, 4_294_967_295.0),
        "unsignedLong" => integer_bound(atom, 0.0, 18_446_744_073_709_551_615.0),
        _ => false,
    }
}

fn integer_bound(atom: &Atomic, low: f64, high: f64) -> bool {
    atom.kind == AKind::Integer && atom.as_number().is_some_and(|n| n >= low && n <= high)
}

fn string_derived_matches(atom: &Atomic, ty: &str) -> bool {
    let Some(text) = atom.as_str() else {
        return false;
    };
    match ty {
        "token" | "normalizedString" => !text.is_empty(),
        "NMTOKEN" => text
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ':')),
        "Name" => {
            let mut chars = text.chars();
            chars
                .next()
                .is_some_and(|c| c.is_alphabetic() || c == '_' || c == ':')
                && chars.all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ':'))
        }
        "NCName" => {
            let mut chars = text.chars();
            chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
                && chars.all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'))
        }
        "language" => {
            let mut parts = text.split('-');
            parts.next().is_some_and(|p| {
                !p.is_empty() && p.len() <= 8 && p.chars().all(|c| c.is_ascii_alphabetic())
            }) && parts.all(|p| {
                !p.is_empty() && p.len() <= 8 && p.chars().all(|c| c.is_ascii_alphanumeric())
            })
        }
        _ => !text.is_empty(),
    }
}

/// Checks a sequence against a sequence type (for `instance of`).
pub(crate) fn sequence_instance(items: &[Item], ty: &SeqType, tree: &Tree<'_>) -> bool {
    let count_ok = match ty.occurs {
        Occur::One => items.len() == 1,
        Occur::Optional => items.len() <= 1,
        Occur::ZeroOrMore => true,
        Occur::OneOrMore => !items.is_empty(),
    };
    if !count_ok {
        return false;
    }
    items.iter().all(|item| item_instance(item, &ty.item, tree))
}

fn item_instance(item: &Item, ty: &ItemType, tree: &Tree<'_>) -> bool {
    match ty {
        ItemType::AnyItem => true,
        ItemType::Atomic(name) => match item {
            Item::Atom(atom) => atomic_instance(atom, name),
            _ => false,
        },
        ItemType::Map => matches!(item, Item::Map(_)),
        ItemType::Array => matches!(item, Item::Array(_)),
        ItemType::Function(arity) => match item {
            Item::Func(func) => arity.is_none_or(|wanted| func.arity() == wanted),
            _ => false,
        },
        ItemType::Node(test) => match item {
            Item::Node(node) => node_test_matches(test, node, tree),
            _ => false,
        },
    }
}

pub(crate) fn node_test_matches(test: &NodeTest, node: &Node, tree: &Tree<'_>) -> bool {
    let name_matches = |wanted: &Option<String>, found: &str, ns: &Option<String>, any_ns: bool| {
        if !any_ns && ns.is_some() {
            return false;
        }
        wanted.as_deref().is_none_or(|local| local == found)
    };
    match test {
        NodeTest::AnyKind => true,
        NodeTest::AnyName => matches!(node, Node::Element(_) | Node::Attribute(..)),
        NodeTest::Name(name) => match node {
            Node::Element(id) => name_matches(&name.local, &tree.kind(id), &name.ns, name.any_ns),
            Node::Attribute(id, index) => {
                let found = tree
                    .attributes(id)
                    .get(*index)
                    .map(|(local, _)| *local)
                    .unwrap_or("");
                name_matches(&name.local, found, &name.ns, name.any_ns)
            }
            Node::Doc => false,
        },
        NodeTest::Document => matches!(node, Node::Doc),
        NodeTest::Element(inner) => match node {
            Node::Element(id) => inner.as_ref().is_none_or(|name| {
                name_matches(&name.local, &tree.kind(id), &name.ns, name.any_ns)
            }),
            _ => false,
        },
        NodeTest::Attribute(inner) => match node {
            Node::Attribute(id, index) => inner.as_ref().is_none_or(|name| {
                let found = tree
                    .attributes(id)
                    .get(*index)
                    .map(|(local, _)| *local)
                    .unwrap_or("");
                name_matches(&name.local, found, &name.ns, name.any_ns)
            }),
            _ => false,
        },
        NodeTest::Text | NodeTest::Comment | NodeTest::ProcessingInstruction => false,
        NodeTest::SchemaElement | NodeTest::SchemaAttribute => false,
    }
}
