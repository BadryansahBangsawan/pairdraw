//! The Rust port of `packages/fig/src/node-change/variable/`: variable consumption entries,
//! linear variable expressions, and the check of a kept unsupported expression.
//!
//! Arguments arrive as structured values of any shape; [`jsv`] does what property reads,
//! spreads and `for...of` do to them, so a malformed record fails, or passes through, where the
//! original does. Lookup tables read own keys only.

mod figguid;
mod jsv;

use serde_json::{Map, Value, json};

use crate::js;
use figguid::guid_to_string;
use jsv::Kind;
use valibot::Schema;

const MAX_EXPRESSION_DEPTH: f64 = 64.0;

/// `VARIABLE_BINDING_FIELDS_INVERSE`: Kiwi field to scene graph field.
const BINDING_FIELDS: [(&str, &str); 34] = [
    ("CORNER_RADIUS", "cornerRadius"),
    ("RECTANGLE_TOP_LEFT_CORNER_RADIUS", "topLeftRadius"),
    ("RECTANGLE_TOP_RIGHT_CORNER_RADIUS", "topRightRadius"),
    ("RECTANGLE_BOTTOM_LEFT_CORNER_RADIUS", "bottomLeftRadius"),
    ("RECTANGLE_BOTTOM_RIGHT_CORNER_RADIUS", "bottomRightRadius"),
    ("STROKE_WEIGHT", "strokeWeight"),
    ("BORDER_TOP_WEIGHT", "borderTopWeight"),
    ("BORDER_BOTTOM_WEIGHT", "borderBottomWeight"),
    ("BORDER_LEFT_WEIGHT", "borderLeftWeight"),
    ("BORDER_RIGHT_WEIGHT", "borderRightWeight"),
    ("STACK_SPACING", "itemSpacing"),
    ("STACK_PADDING_LEFT", "paddingLeft"),
    ("STACK_PADDING_TOP", "paddingTop"),
    ("STACK_PADDING_RIGHT", "paddingRight"),
    ("STACK_PADDING_BOTTOM", "paddingBottom"),
    ("STACK_COUNTER_SPACING", "counterAxisSpacing"),
    ("GRID_ROW_GAP", "gridRowGap"),
    ("GRID_COLUMN_GAP", "gridColumnGap"),
    ("TEXT_DATA", "text"),
    ("VISIBLE", "visible"),
    ("OPACITY", "opacity"),
    ("WIDTH", "width"),
    ("HEIGHT", "height"),
    ("MIN_WIDTH", "minWidth"),
    ("MAX_WIDTH", "maxWidth"),
    ("MIN_HEIGHT", "minHeight"),
    ("MAX_HEIGHT", "maxHeight"),
    ("X_POSITION", "x"),
    ("Y_POSITION", "y"),
    ("ROTATION", "rotation"),
    ("FONT_SIZE", "fontSize"),
    ("LETTER_SPACING", "letterSpacing"),
    ("LINE_HEIGHT", "lineHeight"),
    ("FONT_FAMILY", "fontFamily"),
];

fn err(message: &str) -> String {
    message.to_owned()
}

/// `v?.[key]`: `undefined` on `null` and `undefined`.
fn opt_get(v: &Value, key: &str) -> Value {
    if jsv::is_nullish(Some(v)) {
        js::undefined()
    } else {
        jsv::get_value(Some(v), key).unwrap_or_else(|_| js::undefined())
    }
}

/// `a === b` for values read from different places (objects are never equal).
fn strictly_equal(a: &Value, b: &Value) -> bool {
    if let (Value::String(a), Value::String(b)) = (a, b) {
        return a == b;
    }
    match (jsv::kind(a), jsv::kind(b)) {
        (Kind::Num, Kind::Num) => js::as_number(a) == js::as_number(b),
        (Kind::Str, Kind::Str) => js::string_units(a) == js::string_units(b),
        (Kind::Bool, Kind::Bool) => a == b,
        (Kind::Undefined, Kind::Undefined) | (Kind::Null, Kind::Null) => true,
        _ => false,
    }
}

/// `[...(map?.entries ?? [])]`: arrays, maps, sets and typed arrays have an `entries` method,
/// which is not iterable.
fn spread_entries(map: Option<&Value>) -> Result<Vec<Value>, String> {
    let Some(map) = map.filter(|map| !jsv::is_nullish(Some(map))) else {
        return Ok(Vec::new());
    };
    let has_method = match jsv::kind(map) {
        Kind::Arr => true,
        Kind::Other => map.as_object().is_some_and(|o| {
            ["$map", "$set", "$bytes"]
                .iter()
                .any(|m| o.contains_key(*m))
        }),
        _ => false,
    };
    const NOT_ITERABLE: &str = "TypeError: ((intermediate value) ?? []) is not iterable";
    if has_method {
        return Err(NOT_ITERABLE.into());
    }
    let entries = jsv::get(Some(map), "entries").unwrap_or_default();
    let Some(entries) = entries.filter(|entries| !jsv::is_nullish(Some(entries))) else {
        return Ok(Vec::new());
    };
    jsv::iterate(entries, "entries").map_err(|_| NOT_ITERABLE.into())
}

/// Port of `referencesVariable` (`packages/fig/src/node-change/variable/bindings.ts:78`).
pub fn references_variable(data_type: Option<String>) -> Result<bool, String> {
    Ok(matches!(data_type.as_deref(), Some("ALIAS" | "EXPRESSION")))
}

/// Port of `variableConsumptionEntries` (`packages/fig/src/node-change/variable/bindings.ts:82`).
pub fn variable_consumption_entries(node: &Value) -> Result<Vec<Value>, String> {
    let n = Some(node);
    let parameters = jsv::get(n, "parameterConsumptionMap")?;
    let mut all = spread_entries(jsv::get(n, "variableConsumptionMap")?)?;
    all.extend(spread_entries(parameters)?);
    let mut unkeyed = Vec::new();
    let mut fields: Vec<(Value, Value)> = Vec::new();
    for entry in all {
        let field = jsv::get_value(Some(&entry), "variableField")?;
        if !jsv::truthy(&field) {
            unkeyed.push(entry);
            continue;
        }
        // A truthy key is never NaN, so Map's SameValueZero is `===` here.
        match fields.iter_mut().find(|(k, _)| strictly_equal(k, &field)) {
            Some(slot) => slot.1 = entry,
            None => fields.push((field, entry)),
        }
    }
    unkeyed.extend(fields.into_iter().map(|(_, entry)| entry));
    Ok(unkeyed)
}

/// Port of `mergeVariableConsumptionMaps` (`packages/fig/src/node-change/variable/bindings.ts:100`).
pub fn merge_variable_consumption_maps(base: &Value, patch: &Value) -> Result<Value, String> {
    let incoming = variable_consumption_entries(patch)?;
    if incoming.is_empty() {
        return Ok(json!({}));
    }
    let mut fields: Vec<Value> = Vec::new();
    let mut entries: Vec<Value> = Vec::new();
    for entry in variable_consumption_entries(base)?
        .into_iter()
        .chain(incoming)
    {
        let field = jsv::get_value(Some(&entry), "variableField")?;
        let index = if jsv::truthy(&field) {
            fields
                .iter()
                .position(|previous| strictly_equal(previous, &field))
        } else {
            None
        };
        match index {
            Some(i) => entries[i] = entry,
            None => {
                fields.push(field);
                entries.push(entry);
            }
        }
    }
    Ok(json!({ "parameterConsumptionMap": { "entries": entries } }))
}

/// A linear value: its multiplier and the alias it multiplies, if any.
struct Linear {
    multiplier: f64,
    reference: Option<Value>,
}

impl Linear {
    fn to_value(&self) -> Value {
        let mut out = Map::new();
        out.insert("multiplier".into(), js::number(self.multiplier));
        if let Some(reference) = &self.reference {
            out.insert("reference".into(), reference.clone());
        }
        Value::Object(out)
    }
}

/// `expression.expressionFunction` as `${}` prints it.
fn function_name(expression: &Value) -> Result<String, String> {
    let name = jsv::get_value(Some(expression), "expressionFunction")?;
    Ok(String::from_utf16_lossy(&jsv::to_js_string(&name)))
}

fn linear(data: &Value, depth: f64) -> Result<Option<Linear>, String> {
    if depth > MAX_EXPRESSION_DEPTH {
        return Err(err("Variable expression exceeds maximum depth"));
    }
    let value = opt_get(data, "value");
    let data_type = opt_get(data, "dataType");
    if data_type.as_str() == Some("EXPRESSION") && !jsv::truthy(&opt_get(&value, "expressionValue"))
    {
        return Err(err("Missing variable expression value"));
    }
    if !jsv::truthy(&value) {
        return Ok(None);
    }
    let v = Some(&value);
    let alias = jsv::get_value(v, "alias")?;
    if jsv::truthy(&alias) {
        return Ok(Some(Linear {
            multiplier: 1.0,
            reference: Some(alias),
        }));
    }
    let float = jsv::get_value(v, "floatValue")?;
    if let Some(n) = js::as_number(&float).filter(|n| n.is_finite())
        && jsv::kind(&float) == Kind::Num
    {
        return Ok(Some(Linear {
            multiplier: n,
            reference: None,
        }));
    }
    let expression = jsv::get_value(v, "expressionValue")?;
    if !jsv::truthy(&expression) {
        return Ok(None);
    }
    let e = Some(&expression);
    let function = jsv::get_value(e, "expressionFunction")?;
    if matches!(function.as_str(), Some("STRINGIFY" | "IS_TRUTHY")) {
        return wrapped_variable(&expression).map(Some);
    }
    let args = jsv::get_value(e, "expressionArguments")?;
    let length = match jsv::kind(&args) {
        Kind::Null | Kind::Undefined => js::undefined(),
        Kind::Arr => json!(args.as_array().map_or(0, Vec::len)),
        Kind::Str => json!(js::string_units(&args).map_or(0, |u| u.len())),
        _ => jsv::get_value(Some(&args), "length")?,
    };
    if function.as_str() != Some("MULTIPLY") || !jsv::truthy(&length) {
        return Err(format!(
            "Unsupported variable expression {}",
            function_name(&expression)?
        ));
    }
    let mut result = Linear {
        multiplier: 1.0,
        reference: None,
    };
    for argument in jsv::iterate(&args, "factors")? {
        let term = linear(&argument, depth + 1.0)?;
        let Some(term) = term.filter(|t| !(result.reference.is_some() && t.reference.is_some()))
        else {
            return Err(err(
                "Variable expression is not a constant multiplied by one alias",
            ));
        };
        result.multiplier *= term.multiplier;
        if term.reference.is_some() {
            result.reference = term.reference;
        }
    }
    if !result.multiplier.is_finite() {
        return Err(err("Variable expression has a non-finite multiplier"));
    }
    Ok(Some(result))
}

fn wrapped_variable(expression: &Value) -> Result<Linear, String> {
    let args = jsv::get_value(Some(expression), "expressionArguments")?;
    let args = if jsv::is_nullish(Some(&args)) {
        json!([])
    } else {
        args
    };
    let length = match jsv::kind(&args) {
        Kind::Arr => json!(args.as_array().map_or(0, Vec::len)),
        Kind::Str => json!(js::string_units(&args).map_or(0, |u| u.len())),
        _ => jsv::get_value(Some(&args), "length")?,
    };
    let reference = if js::as_number(&length) == Some(1.0) && jsv::kind(&length) == Kind::Num {
        let first = match jsv::kind(&args) {
            Kind::Str => js::utf16_string(&js::string_units(&args).unwrap_or_default()[..1]),
            _ => jsv::get_value(Some(&args), "0")?,
        };
        opt_get(&jsv::get_value(Some(&first), "value")?, "alias")
    } else {
        js::undefined()
    };
    if !jsv::truthy(&reference) {
        return Err(format!(
            "Variable expression {} must wrap one alias",
            function_name(expression)?
        ));
    }
    Ok(Linear {
        multiplier: 1.0,
        reference: Some(reference),
    })
}

/// Port of `linearVariableExpression` (`packages/fig/src/node-change/variable/expression.ts:14`).
pub fn linear_variable_expression(
    data: Option<Value>,
    depth: Option<f64>,
) -> Result<Option<Value>, String> {
    let data = data.unwrap_or_else(js::undefined);
    Ok(linear(&data, depth.unwrap_or(0.0))?.map(|l| l.to_value()))
}

/// Port of `resolveVariableConsumptionEntry` (`packages/fig/src/node-change/variable/bindings.ts:322`).
pub fn resolve_variable_consumption_entry(entry: Value) -> Result<Option<Value>, String> {
    let e = Some(&entry);
    let kiwi = jsv::get_value(e, "variableField")?;
    let field = if jsv::truthy(&kiwi) {
        let key = jsv::to_js_string(&kiwi);
        BINDING_FIELDS
            .iter()
            .find(|(k, _)| k.encode_utf16().eq(key.iter().copied()))
            .map(|(_, field)| *field)
    } else {
        None
    };
    let Some(field) = field else {
        return Ok(None);
    };
    let data = jsv::get_value(e, "variableData")?;
    let expression = linear(&data, 0.0)?;
    let reference = expression.as_ref().and_then(|l| l.reference.clone());
    if jsv::truthy(&opt_get(&opt_get(&data, "value"), "expressionValue")) && reference.is_none() {
        return Err(err("Variable expression must contain one alias"));
    }
    let guid = reference.map_or_else(js::undefined, |r| opt_get(&r, "guid"));
    if !jsv::truthy(&guid) {
        return Ok(None);
    }
    let multiplier = expression.map_or(f64::NAN, |l| l.multiplier);
    Ok(Some(json!({
        "field": field,
        "variableId": guid_to_string(&guid)?,
        "multiplier": js::number(multiplier),
    })))
}

// ---------------------------------------------------------------------------------------------
// `dataSchema` (`unsupported.ts`).

fn data_schema() -> Schema {
    use valibot::{
        array, boolean, integer, lazy, loose_object, min_value, number, optional, pipe, string,
    };
    let index = || pipe(number(), [integer().into(), min_value(0.0).into()]);
    let guid = move || loose_object([("sessionID", index()), ("localID", index())]);
    let reference = move || {
        let asset = loose_object([("key", string()), ("version", optional(string()))]);
        loose_object([("guid", optional(guid())), ("assetRef", optional(asset))])
    };
    lazy(move |_| {
        let data = || optional(data_schema());
        let list = || optional(array(data_schema()));
        let map_item = loose_object([
            ("key", optional(string())),
            ("guidKey", optional(guid())),
            ("value", data()),
        ]);
        let map = loose_object([("values", optional(array(map_item)))]);
        let font_style = loose_object([
            ("asString", data()),
            ("asFloat", data()),
            ("asVariations", data()),
        ]);
        let color = loose_object(["r", "g", "b", "a"].map(|channel| (channel, number())));
        let expression = loose_object([
            ("expressionFunction", string()),
            ("expressionArguments", list()),
        ]);
        let value = loose_object([
            ("alias", optional(reference())),
            ("mapValue", optional(map)),
            (
                "colorArrayValue",
                optional(loose_object([("colors", list())])),
            ),
            ("fontStyleValue", optional(font_style)),
            ("boolValue", optional(boolean())),
            ("floatValue", optional(number())),
            ("textValue", optional(string())),
            ("colorValue", optional(color)),
            ("expressionValue", optional(expression)),
        ]);
        loose_object([
            ("dataType", optional(string())),
            ("resolvedDataType", optional(string())),
            ("value", optional(value)),
        ])
    })
}

/// Port of `unsupportedExpressionData` (`packages/fig/src/node-change/variable/unsupported.ts:93`).
pub fn unsupported_expression_data(raw: Value) -> Result<Value, String> {
    let input = js_value::from_marker_json(&raw.to_string())?;
    let read = valibot::try_safe_parse(&data_schema(), input)?;
    if let Some(issue) = read.issues.as_ref().and_then(|issues| issues.first()) {
        return Err(err(&format!("ValiError: {}", issue.message)));
    }
    let parsed: Value = serde_json::from_str(&js_value::to_marker_json(&read.output))
        .map_err(|error| error.to_string())?;
    if parsed.get("dataType").and_then(Value::as_str) != Some("EXPRESSION")
        || !jsv::truthy(&opt_get(&opt_get(&parsed, "value"), "expressionValue"))
    {
        return Err(err("Invalid unsupported variable expression"));
    }
    Ok(parsed)
}

/// `VARIABLE_BINDING_FIELDS_INVERSE[kiwiField]`: the scene graph field a Kiwi field binds.
pub fn scene_field_for(kiwi_field: &str) -> Option<&'static str> {
    BINDING_FIELDS
        .iter()
        .find(|(k, _)| *k == kiwi_field)
        .map(|(_, field)| *field)
}
