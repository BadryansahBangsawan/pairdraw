//! The Rust port of `packages/fig/src/node-change/style/runs.ts` (`importStyleRuns`,
//! `importHyperlink`) and `textRunVariableBindings` (`variable/bindings.ts`), with the pieces of
//! `text/values.ts`, `variable/expression.ts` and `style/refs.ts` they call.
//!
//! The originals are typed but run as plain JavaScript, so an argument of any shape reaches them;
//! the reads, truthiness, iteration and number conversion come from `fig-font`'s JS helpers.
//! Variable color aliases in fills resolve from a plain table, as `fig-paint` does.

#![forbid(unsafe_code)]

use emit::js;
use fig_font::{
    defined, iterate, marker, number_of, prop, strict_equals, to_js_string, to_number, truthy,
};
use serde_json::{Map, Value, json};

type Res<T> = Result<T, String>;

const TEXT_CASES: [&str; 4] = ["ORIGINAL", "UPPER", "LOWER", "TITLE"];

/// `TEXT_RUN_BINDING_FIELDS_INVERSE` (`variable/bindings.ts:145`): Kiwi field to text field.
const TEXT_RUN_BINDING_FIELDS: [(&str, &str); 7] = [
    ("FONT_FAMILY", "fontFamily"),
    ("FONT_STYLE", "fontStyle"),
    ("FONT_SIZE", "fontSize"),
    ("LETTER_SPACING", "letterSpacing"),
    ("LINE_HEIGHT", "lineHeight"),
    ("PARAGRAPH_SPACING", "paragraphSpacing"),
    ("PARAGRAPH_INDENT", "paragraphIndent"),
];

/// `SCALED_RUN_BINDING_FIELDS` (`packages/scene-graph/src/variables/units.ts:16`).
const SCALED_RUN_BINDING_FIELDS: [&str; 3] = ["fontSize", "letterSpacing", "lineHeight"];

const MAX_EXPRESSION_DEPTH: f64 = 64.0;

// ---- JavaScript values ----

/// `typeof v === 'object'` for a value that is not null: plain objects, arrays, typed arrays,
/// maps, sets and dates.
fn is_object(v: &Value) -> bool {
    match v {
        Value::Array(_) => true,
        Value::Object(o) => !matches!(
            marker(o),
            Some(("$num" | "$bigint" | "$utf16" | "$undefined", _))
        ),
        _ => false,
    }
}

/// `v?.[key]`: `undefined` on `null` and `undefined`.
fn opt_prop<'a>(v: Option<&'a Value>, key: &str) -> Res<Option<&'a Value>> {
    match v.and_then(defined) {
        None | Some(Value::Null) => Ok(None),
        some => prop(some, key),
    }
}

fn or_undefined(v: Option<&Value>) -> Value {
    v.cloned().unwrap_or_else(js::undefined)
}

/// `SameValueZero`, as `Map` keys compare.
fn same_value_zero(a: Option<&Value>, b: Option<&Value>) -> bool {
    let nan = |v: Option<&Value>| v.and_then(number_of).is_some_and(f64::is_nan);
    (nan(a) && nan(b)) || strict_equals(a, b)
}

/// `isEmptyObject(value)` for the plain objects this module builds.
fn is_empty_object(map: &Map<String, Value>) -> bool {
    map.is_empty()
}

/// `Boolean(v)` for a value that may be the `undefined` marker.
fn truthy_value(v: &Value) -> bool {
    truthy(defined(v))
}

/// `value ?? fallback`.
fn nullish_or(v: Option<&Value>, fallback: Value) -> Value {
    match v.and_then(defined) {
        None | Some(Value::Null) => fallback,
        Some(v) => v.clone(),
    }
}

// ---- style/refs.ts, style/runs.ts: references ----

/// `isUnsetGuid` then `guidToString` (`packages/kiwi/src/fig/guid.ts`): `None` for the all-ones GUID.
fn guid_id(guid: &Value) -> Res<Option<String>> {
    let unset = |key: &str| -> Res<bool> {
        Ok(prop(Some(guid), key)?.and_then(number_of) == Some(f64::from(u32::MAX)))
    };
    if unset("sessionID")? && unset("localID")? {
        return Ok(None);
    }
    fig_paint::guid_to_string(guid).map(Some)
}

/// `styleRefId` (`style/refs.ts:67`): the style a reference names, `None` for none and for the
/// unset GUID.
pub fn style_ref_id(value: Option<&Value>) -> Res<Option<String>> {
    let Some(value) = value.and_then(defined).filter(|v| truthy(Some(v))) else {
        return Ok(None);
    };
    let Value::Object(object) = value else {
        return Ok(None);
    };
    let fields = match marker(object) {
        None => object,
        Some(("$object", Value::Object(inner))) => inner,
        Some(_) => return Ok(None),
    };
    let Some(guid) = fields.get("guid").and_then(defined) else {
        return Ok(None);
    };
    if !truthy(Some(guid)) || !is_object(guid) {
        return Ok(None);
    }
    guid_id(guid)
}

/// `importHyperlink` (`style/runs.ts:24`): a link to a URL, or to a node by its GUID.
pub fn import_hyperlink(value: Option<&Value>) -> Res<Option<Value>> {
    let Some(link) = value
        .and_then(defined)
        .filter(|v| truthy(Some(v)) && is_object(v))
    else {
        return Ok(None);
    };
    if let Some(url) = prop(Some(link), "url")?
        .filter(|u| js::string_units(u).is_some_and(|units| !units.is_empty()))
    {
        return Ok(Some(json!({ "type": "URL", "value": url })));
    }
    let Some(guid) = prop(Some(link), "guid")?.filter(|g| truthy(Some(g))) else {
        return Ok(None);
    };
    Ok(guid_id(guid)?.map(|id| json!({ "type": "NODE", "value": id })))
}

// ---- text/values.ts ----

fn length(value: Value, unit: &str) -> Value {
    json!({ "value": value, "unit": unit })
}

/// Whether `lh` is Figma's auto line height: 100 percent (`isFigmaAutoLineHeight`).
fn is_auto_line_height(lh: &Value) -> Res<bool> {
    Ok(
        opt_prop(Some(lh), "units")?.and_then(Value::as_str) == Some("PERCENT")
            && opt_prop(Some(lh), "value")?.and_then(number_of) == Some(100.0),
    )
}

/// `convertLineHeight` (`text/values.ts:26`): null for auto.
fn convert_line_height(lh: &Value) -> Res<Value> {
    if !truthy(Some(lh)) || is_auto_line_height(lh)? {
        return Ok(Value::Null);
    }
    let value = || -> Value { or_undefined(prop(Some(lh), "value").ok().flatten()) };
    Ok(match opt_prop(Some(lh), "units")?.and_then(Value::as_str) {
        Some("PIXELS") => length(value(), "PIXELS"),
        Some("PERCENT") => length(value(), "PERCENT"),
        Some("RAW") => length(js::number(to_number(Some(&value()))? * 100.0), "PERCENT"),
        _ => Value::Null,
    })
}

/// `convertLetterSpacing` (`text/values.ts:35`).
fn convert_letter_spacing(ls: &Value) -> Res<Value> {
    if !truthy(Some(ls)) {
        return Ok(length(json!(0), "PERCENT"));
    }
    let value = or_undefined(prop(Some(ls), "value")?);
    let pixels = prop(Some(ls), "units")?.and_then(Value::as_str) == Some("PIXELS");
    Ok(length(value, if pixels { "PIXELS" } else { "PERCENT" }))
}

/// `mapTextDecoration` (`text/values.ts:4`).
fn map_text_decoration(d: &Value) -> &'static str {
    match d.as_str() {
        Some("UNDERLINE") => "UNDERLINE",
        Some("STRIKETHROUGH") => "STRIKETHROUGH",
        _ => "NONE",
    }
}

// ---- variable/bindings.ts, variable/expression.ts ----

/// A linear value: its multiplier and the alias it multiplies, if any.
struct Linear {
    multiplier: f64,
    reference: Option<Value>,
}

/// The `length` of the value `expressionArguments` holds, as `.length` reads it.
fn length_of(args: &Value) -> Res<Value> {
    Ok(match args {
        Value::Array(items) => json!(items.len()),
        Value::String(s) => json!(s.encode_utf16().count()),
        _ => match js::string_units(args) {
            Some(units) => json!(units.len()),
            None => or_undefined(prop(defined(args), "length")?),
        },
    })
}

fn function_name(expression: &Value) -> Res<String> {
    Ok(to_js_string(prop(Some(expression), "expressionFunction")?))
}

/// `linearVariableExpression` (`variable/expression.ts:14`).
fn linear(data: &Value, depth: f64) -> Res<Option<Linear>> {
    if depth > MAX_EXPRESSION_DEPTH {
        return Err("Variable expression exceeds maximum depth".into());
    }
    let value = opt_prop(Some(data), "value")?;
    let data_type = opt_prop(Some(data), "dataType")?;
    if data_type.and_then(Value::as_str) == Some("EXPRESSION")
        && !truthy(opt_prop(value, "expressionValue")?)
    {
        return Err("Missing variable expression value".into());
    }
    let Some(value) = value.filter(|v| truthy(Some(v))) else {
        return Ok(None);
    };
    if let Some(alias) = prop(Some(value), "alias")?.filter(|a| truthy(Some(a))) {
        return Ok(Some(Linear {
            multiplier: 1.0,
            reference: Some(alias.clone()),
        }));
    }
    let float = prop(Some(value), "floatValue")?;
    if let Some(n) = float.and_then(number_of).filter(|n| n.is_finite()) {
        return Ok(Some(Linear {
            multiplier: n,
            reference: None,
        }));
    }
    let Some(expression) = prop(Some(value), "expressionValue")?.filter(|e| truthy(Some(e))) else {
        return Ok(None);
    };
    let function = prop(Some(expression), "expressionFunction")?;
    if matches!(
        function.and_then(Value::as_str),
        Some("STRINGIFY" | "IS_TRUTHY")
    ) {
        return wrapped_variable(expression).map(Some);
    }
    let args = or_undefined(prop(Some(expression), "expressionArguments")?);
    let size = if matches!(args, Value::Null) || js::is_undefined(&args) {
        js::undefined()
    } else {
        length_of(&args)?
    };
    if function.and_then(Value::as_str) != Some("MULTIPLY") || !truthy_value(&size) {
        return Err(format!(
            "Unsupported variable expression {}",
            function_name(expression)?
        ));
    }
    let mut result = Linear {
        multiplier: 1.0,
        reference: None,
    };
    for argument in iterate(Some(&args), "factors")? {
        let term = linear(&argument, depth + 1.0)?;
        let Some(term) = term.filter(|t| !(result.reference.is_some() && t.reference.is_some()))
        else {
            return Err("Variable expression is not a constant multiplied by one alias".into());
        };
        result.multiplier *= term.multiplier;
        if term.reference.is_some() {
            result.reference = term.reference;
        }
    }
    if !result.multiplier.is_finite() {
        return Err("Variable expression has a non-finite multiplier".into());
    }
    Ok(Some(result))
}

/// `wrappedVariable` (`variable/expression.ts:41`).
fn wrapped_variable(expression: &Value) -> Res<Linear> {
    let args = nullish_or(prop(Some(expression), "expressionArguments")?, json!([]));
    let reference = if number_of(&length_of(&args)?) == Some(1.0) {
        let first = match &args {
            Value::Array(items) => items.first().cloned(),
            _ => js::string_units(&args)
                .filter(|units| !units.is_empty())
                .map(|units| js::utf16_string(&units[..1])),
        };
        let first = or_undefined(first.as_ref());
        let value = prop(defined(&first), "value")?;
        opt_prop(value, "alias")?.cloned()
    } else {
        None
    };
    match reference.filter(|r| truthy(Some(r))) {
        Some(reference) => Ok(Linear {
            multiplier: 1.0,
            reference: Some(reference),
        }),
        None => Err(format!(
            "Variable expression {} must wrap one alias",
            function_name(expression)?
        )),
    }
}

/// `[...(map?.entries ?? [])]`.
fn spread_entries(map: Option<&Value>) -> Res<Vec<Value>> {
    let Some(map) = map.and_then(defined).filter(|m| !m.is_null()) else {
        return Ok(Vec::new());
    };
    let has_entries_method = match map {
        Value::Array(_) => true,
        Value::Object(o) => matches!(marker(o), Some(("$map" | "$set" | "$bytes" | "$buffer", _))),
        _ => false,
    };
    if has_entries_method {
        return Err("TypeError: ((intermediate value) ?? []) is not iterable".into());
    }
    match prop(Some(map), "entries")? {
        None | Some(Value::Null) => Ok(Vec::new()),
        entries => iterate(entries, "((intermediate value) ?? [])"),
    }
}

/// `variableConsumptionEntries` (`variable/bindings.ts:82`): the entries of the legacy and the
/// parameter map, unkeyed first, then one per field, the last winning.
fn variable_consumption_entries(node: &Value) -> Res<Vec<Value>> {
    let n = Some(node);
    let parameters = prop(n, "parameterConsumptionMap")?;
    let mut all = spread_entries(prop(n, "variableConsumptionMap")?)?;
    all.extend(spread_entries(parameters)?);
    let mut unkeyed = Vec::new();
    let mut fields: Vec<(Value, Value)> = Vec::new();
    for entry in all {
        let field = or_undefined(prop(Some(&entry), "variableField")?);
        if !truthy_value(&field) {
            unkeyed.push(entry);
            continue;
        }
        match fields
            .iter_mut()
            .find(|(k, _)| same_value_zero(Some(k), Some(&field)))
        {
            Some(slot) => slot.1 = entry,
            None => fields.push((field, entry)),
        }
    }
    unkeyed.extend(fields.into_iter().map(|(_, entry)| entry));
    Ok(unkeyed)
}

/// `textRunVariableBindings` (`variable/bindings.ts:177`): `{ boundVariables,
/// variableBindingScales }` of a style override.
pub fn text_run_variable_bindings(override_: &Value) -> Res<Value> {
    let mut bound = Map::new();
    let mut scales = Map::new();
    for entry in variable_consumption_entries(override_)? {
        let kiwi = or_undefined(prop(Some(&entry), "variableField")?);
        if !truthy_value(&kiwi) {
            continue;
        }
        let key = to_js_string(Some(&kiwi));
        let Some((_, field)) = TEXT_RUN_BINDING_FIELDS.iter().find(|(k, _)| *k == key) else {
            continue;
        };
        let data = prop(Some(&entry), "variableData")?;
        let expression = match data {
            Some(data) => linear(data, 0.0)?,
            None => linear(&js::undefined(), 0.0)?,
        };
        let Some(reference) = expression.as_ref().and_then(|l| l.reference.as_ref()) else {
            continue;
        };
        let Some(guid) = opt_prop(Some(reference), "guid")?.filter(|g| truthy(Some(g))) else {
            continue;
        };
        bound.insert((*field).into(), json!(fig_paint::guid_to_string(guid)?));
        let function = opt_prop(
            opt_prop(opt_prop(data, "value")?, "expressionValue")?,
            "expressionFunction",
        )?;
        if function.and_then(Value::as_str) == Some("MULTIPLY")
            && SCALED_RUN_BINDING_FIELDS.contains(field)
            && let Some(expression) = &expression
        {
            scales.insert((*field).into(), js::number(expression.multiplier));
        }
    }
    Ok(json!({ "boundVariables": bound, "variableBindingScales": scales }))
}

// ---- style/runs.ts ----

type Style = Map<String, Value>;

/// `applyRangeReferences`: a range's case, link, styles and bindings.
fn apply_range_references(style: &mut Style, over: &Value, text: &Value) -> Res<()> {
    if let Some(case) = prop(Some(over), "textCase")?
        .filter(|c| c.as_str().is_some_and(|c| TEXT_CASES.contains(&c)))
    {
        style.insert("textCase".into(), case.clone());
    }
    if let Some(link) = import_hyperlink(prop(Some(over), "hyperlink")?)? {
        style.insert("hyperlink".into(), link);
    }
    for (key, field) in [
        ("textStyleId", "styleIdForText"),
        ("fillStyleId", "styleIdForFill"),
    ] {
        let Some(given) = prop(Some(over), field)? else {
            continue;
        };
        let id = style_ref_id(Some(given))?;
        if id != style_ref_id(prop(Some(text), field)?)? {
            style.insert(key.into(), id.map_or(Value::Null, Value::String));
        }
    }
    let bindings = text_run_variable_bindings(over)?;
    for key in ["boundVariables", "variableBindingScales"] {
        if let Some(Value::Object(found)) = bindings.get(key)
            && !is_empty_object(found)
        {
            style.insert(key.into(), Value::Object(found.clone()));
        }
    }
    Ok(())
}

fn apply_text_decoration(style: &mut Style, over: &Value, colors: &Value) -> Res<()> {
    if let Some(deco) = prop(Some(over), "textDecoration")?.filter(|d| truthy(Some(d))) {
        style.insert("textDecoration".into(), json!(map_text_decoration(deco)));
    }
    if let Some(value) = prop(Some(over), "textDecorationStyle")?.filter(|d| truthy(Some(d))) {
        style.insert("textDecorationStyle".into(), value.clone());
    }
    if let Some(thickness) =
        prop(Some(over), "textDecorationThickness")?.filter(|d| truthy(Some(d)))
    {
        let value = prop(Some(thickness), "value")?;
        style.insert(
            "textDecorationThickness".into(),
            nullish_or(value, Value::Null),
        );
    }
    if let Some(skip) = prop(Some(over), "textDecorationSkipInk")? {
        style.insert("textDecorationSkipInk".into(), skip.clone());
    }
    if let Some(offset) = prop(Some(over), "textUnderlineOffset")?.filter(|d| truthy(Some(d))) {
        let value = prop(Some(offset), "value")?;
        style.insert("textUnderlineOffset".into(), nullish_or(value, Value::Null));
    }
    if let Some(paints) = prop(Some(over), "textDecorationFillPaints")?.filter(|d| truthy(Some(d)))
    {
        let fills = fig_paint::convert_fills_with(paints.clone(), colors.clone())?;
        if !fills.is_empty() {
            style.insert("textDecorationFills".into(), Value::Array(fills));
        }
    }
    Ok(())
}

/// `convertStyleOverride`: one entry of the style override table as a character style.
fn convert_style_override(over: &Value, text: &Value, colors: &Value) -> Res<Style> {
    let mut style = Style::new();
    if let Some(font_name) = prop(Some(over), "fontName")?.filter(|f| truthy(Some(f))) {
        style.insert(
            "fontFamily".into(),
            or_undefined(prop(Some(font_name), "family")?),
        );
        let face = fig_font::saved_face(text.clone(), font_name.clone())?;
        style.insert("fontWeight".into(), or_undefined(face.get("fontWeight")));
        style.insert("italic".into(), or_undefined(face.get("italic")));
        let name = prop(Some(font_name), "style")?;
        style.insert(
            "fontStyle".into(),
            name.filter(|n| truthy(Some(n)))
                .cloned()
                .unwrap_or(Value::Null),
        );
    }
    if let Some(size) = prop(Some(over), "fontSize")? {
        style.insert("fontSize".into(), size.clone());
    }
    let variations = fig_font::convert_font_variations(over.clone())?;
    if !variations.is_empty() {
        style.insert("fontVariations".into(), Value::Array(variations));
    }
    // Figma detaches a range's optical size from its font size in the range's own override.
    if let Some(detach) = prop(Some(over), "detachOpticalSizeFromFontSize")? {
        style.insert(
            "opticalSizeFromFontSize".into(),
            json!(!truthy(Some(detach))),
        );
    }
    let features = fig_font::convert_font_features(over.clone())?;
    if !features.is_empty() {
        style.insert("fontFeatures".into(), Value::Array(features));
    }
    if let Some(spacing) = prop(Some(over), "letterSpacing")?.filter(|v| truthy(Some(v))) {
        style.insert("letterSpacing".into(), convert_letter_spacing(spacing)?);
    }
    if let Some(height) = prop(Some(over), "lineHeight")?.filter(|v| truthy(Some(v))) {
        style.insert("lineHeight".into(), convert_line_height(height)?);
    }
    apply_text_decoration(&mut style, over, colors)?;
    if let Some(paints) = prop(Some(over), "fillPaints")?.filter(|v| truthy(Some(v))) {
        let fills = fig_paint::convert_fills_with(paints.clone(), colors.clone())?;
        if !fills.is_empty() {
            style.insert("fills".into(), Value::Array(fills));
        }
    }
    apply_range_references(&mut style, over, text)?;
    Ok(style)
}

/// A `Map` keyed by style ID, in insertion order, comparing keys as `SameValueZero`.
#[derive(Default)]
struct StyleMap(Vec<(Value, Style)>);

impl StyleMap {
    fn position(&self, key: Option<&Value>) -> Option<usize> {
        self.0
            .iter()
            .position(|(k, _)| same_value_zero(Some(k), key))
    }

    fn set(&mut self, key: Value, style: Style) {
        match self.position(Some(&key)) {
            Some(at) => self.0[at].1 = style,
            None => self.0.push((key, style)),
        }
    }
}

fn build_style_map(table: &Value, nc: &Value, colors: &Value) -> Res<StyleMap> {
    let mut map = StyleMap::default();
    for over in iterate(Some(table), "table")? {
        let id = prop(defined(&over), "styleID")?;
        // Characters with style 0 have the text's own.
        let Some(id) = id.filter(|id| number_of(id) != Some(0.0)) else {
            continue;
        };
        let style = convert_style_override(&over, nc, colors)?;
        if !style.is_empty() {
            map.set(id.clone(), style);
        }
    }
    Ok(map)
}

/// The characters of `characters.length`, as `td?.characters.length ?? 0` reads it.
fn text_length(td: Option<&Value>) -> Res<usize> {
    let Some(td) = td.and_then(defined).filter(|t| !t.is_null()) else {
        return Ok(0);
    };
    let characters = prop(Some(td), "characters")?;
    let size = match characters {
        Some(Value::Array(items)) => json!(items.len()),
        Some(text) if js::string_units(text).is_some() => {
            json!(js::string_units(text).map_or(0, |units| units.len()))
        }
        other => or_undefined(prop(other, "length")?),
    };
    Ok(number_of(&nullish_or(Some(&size), json!(0)))
        .filter(|n| n.is_finite() && *n >= 0.0)
        .map_or(0, |n| n as usize))
}

/// The IDs `td?.characterStyleIDs ?? []` holds, one per character.
fn character_ids(td: Option<&Value>) -> Res<Vec<Value>> {
    match opt_prop(td, "characterStyleIDs")? {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => Ok(items.clone()),
        Some(text) if js::string_units(text).is_some() => iterate(Some(text), "ids"),
        // Anything else has no `length` and no indexes, so it holds no IDs.
        Some(_) => Ok(Vec::new()),
    }
}

/// `collectStyleRuns`: one run for each stretch of characters with the same ID that has a style.
fn collect_style_runs(ids: &[Value], map: &StyleMap) -> Vec<Value> {
    let mut runs = Vec::new();
    let mut current = ids.first();
    let mut start = 0;
    for i in 1..=ids.len() {
        if i == ids.len() || !strict_equals(ids.get(i), current) {
            if let Some(at) = map.position(current) {
                runs.push(json!({ "start": start, "length": i - start, "style": map.0[at].1 }));
            }
            if i < ids.len() {
                current = ids.get(i);
                start = i;
            }
        }
    }
    runs
}

/// `importStyleRuns` (`style/runs.ts:155`): the character style runs of a `.fig` text layer's
/// `NodeChange`. Variable color aliases in the fills resolve from the plain table `colors`.
pub fn import_style_runs(nc: &Value, colors: &Value) -> Res<Value> {
    let td = prop(defined(nc), "textData")?;
    let link = import_hyperlink(prop(defined(nc), "hyperlink")?)?;
    let length = text_length(td)?;
    let table = nullish_or(opt_prop(td, "styleOverrideTable")?, json!([]));
    let mut map = build_style_map(&table, nc, colors)?;
    let mut ids = character_ids(td)?;
    if let Some(link) = link {
        // A link the text keeps for itself goes on every character, apart from those that name
        // their own: the model keeps links on ranges only.
        for (_, style) in &mut map.0 {
            if !style.get("hyperlink").is_some_and(|h| !h.is_null()) {
                style.insert("hyperlink".into(), link.clone());
            }
        }
        map.set(json!(0), Style::from_iter([("hyperlink".to_owned(), link)]));
        ids = (0..length)
            .map(|at| nullish_or(ids.get(at), json!(0)))
            .collect();
    }
    if ids.is_empty() || map.0.is_empty() {
        return Ok(json!([]));
    }
    Ok(Value::Array(collect_style_runs(&ids, &map)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runs(nc: &Value) -> Value {
        import_style_runs(nc, &json!({})).unwrap_or_default()
    }

    #[test]
    fn reads_references_and_bindings() {
        let size = json!({ "variableField": "FONT_SIZE", "variableData": {
            "dataType": "ALIAS", "value": { "alias": { "guid": { "sessionID": 7, "localID": 1 } } } } });
        let nc = json!({ "type": "TEXT", "textData": {
            "characters": "Hello world",
            "characterStyleIDs": [1, 1, 1, 1, 1, 0, 2, 2],
            "styleOverrideTable": [
                { "styleID": 1, "textCase": "UPPER", "hyperlink": { "url": "https://example.com" },
                  "styleIdForText": { "guid": { "sessionID": 1, "localID": 20 } },
                  "parameterConsumptionMap": { "entries": [size] } },
                { "styleID": 2, "hyperlink": { "guid": { "sessionID": 3, "localID": 4 } },
                  "styleIdForFill": { "guid": { "sessionID": 4294967295u32, "localID": 4294967295u32 } },
                  "textCase": "SMALL_CAPS" } ] },
            "styleIdForFill": { "guid": { "sessionID": 1, "localID": 30 } } });
        assert_eq!(
            runs(&nc),
            json!([
                { "start": 0, "length": 5, "style": { "textCase": "UPPER",
                    "hyperlink": { "type": "URL", "value": "https://example.com" },
                    "textStyleId": "1:20", "boundVariables": { "fontSize": "7:1" } } },
                { "start": 6, "length": 2, "style": {
                    "hyperlink": { "type": "NODE", "value": "3:4" }, "fillStyleId": null } }
            ])
        );
    }

    #[test]
    fn gives_the_text_link_to_every_character() {
        let nc = json!({ "hyperlink": { "url": "https://a.b" }, "textData": {
            "characters": "Hello world", "characterStyleIDs": [1, 1],
            "styleOverrideTable": [{ "styleID": 1, "fontSize": 20 }] } });
        let link = json!({ "type": "URL", "value": "https://a.b" });
        assert_eq!(
            runs(&nc),
            json!([
                { "start": 0, "length": 2, "style": { "fontSize": 20, "hyperlink": link } },
                { "start": 2, "length": 9, "style": { "hyperlink": link } }
            ])
        );
    }

    #[test]
    fn scales_follow_a_multiply_binding() {
        let entry = json!({ "variableField": "LINE_HEIGHT", "variableData": { "dataType": "EXPRESSION",
            "value": { "expressionValue": { "expressionFunction": "MULTIPLY", "expressionArguments": [
                { "value": { "floatValue": 2 } },
                { "value": { "alias": { "guid": { "sessionID": 1, "localID": 2 } } } }] } } } });
        let out = text_run_variable_bindings(
            &json!({ "parameterConsumptionMap": { "entries": [entry] } }),
        );
        assert_eq!(
            out,
            Ok(json!({ "boundVariables": { "lineHeight": "1:2" },
                "variableBindingScales": { "lineHeight": 2 } }))
        );
    }

    #[test]
    fn refuses_what_the_original_throws_on() {
        assert!(import_style_runs(&json!(null), &json!({})).is_err());
        let nc = json!({ "textData": { "styleOverrideTable": [null] } });
        assert!(import_style_runs(&nc, &json!({})).is_err());
    }
}
