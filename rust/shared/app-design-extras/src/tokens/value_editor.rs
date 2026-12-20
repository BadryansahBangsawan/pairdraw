//! `src/app/editor/tokens/value-editor.ts`: a token's value as the field shows it and reads it
//! back. Formula parsing and formatting are the formula seam the panel supplies.

use scene_graph::scene::variables::model::{VarType, VarValue, Variable};
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use serde_json::{Map, Value, json};

use super::model::{parse_token_value_text, token_value_text};

/// What a formula seam's `parse` returns: the stored value and its resolved literal, plus the
/// exact key order the seam returned so `{...result, kind}` round-trips as JavaScript does.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedFormulaValue {
    pub value: Value,
    pub resolved: Value,
    pub entries: Vec<(String, Value)>,
}

impl ParsedFormulaValue {
    pub fn new(value: Value, resolved: Value) -> Self {
        Self {
            entries: vec![
                ("value".to_owned(), value.clone()),
                ("resolved".to_owned(), resolved.clone()),
            ],
            value,
            resolved,
        }
    }

    pub fn from_entries(entries: Vec<(String, Value)>) -> Self {
        let find = |key: &str| {
            entries
                .iter()
                .rev()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.clone())
                .unwrap_or(Value::Null)
        };
        let value = find("value");
        let resolved = find("resolved");
        Self {
            value,
            resolved,
            entries,
        }
    }
}

/// `TokenFormulaActions` (`model.ts`): the formula parser and printer the panel supplies.
pub trait TokenFormulaActions {
    /// `parse(modeId, source)`.
    fn parse(&self, mode_id: &str, source: &str) -> Result<ParsedFormulaValue, String>;
    /// `format(value)`.
    fn format(&self, value: &Value) -> String;
}

/// A value read from the editor field.
#[derive(Clone, Debug, PartialEq)]
pub struct TokenValueEdit {
    pub value: Value,
    pub resolved: Value,
    pub kind: &'static str,
    pub entries: Vec<(String, Value)>,
}

impl Serialize for TokenValueEdit {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = Map::new();
        for (key, value) in &self.entries {
            map.insert(key.clone(), value.clone());
        }
        map.insert("kind".to_owned(), Value::String(self.kind.to_owned()));
        let mut state = serializer.serialize_map(Some(map.len()))?;
        for (key, value) in &map {
            state.serialize_entry(key, value)?;
        }
        state.end()
    }
}

/// A stored `VariableValue` as the interface sees it (colors as `{r,g,b,a}`, an alias as
/// `{aliasId}`).
pub fn stored_value_json(value: &VarValue) -> Value {
    match value {
        VarValue::Undefined => Value::Null,
        VarValue::Num(number) => json!(number),
        VarValue::Str(units) => Value::String(String::from_utf16_lossy(&units.0)),
        VarValue::Bool(flag) => Value::Bool(*flag),
        VarValue::Color(color) => {
            json!({ "r": color.r, "g": color.g, "b": color.b, "a": color.a })
        }
        VarValue::Alias(id) => json!({ "aliasId": String::from_utf16_lossy(&id.0) }),
        VarValue::Formula { type_, node } => {
            let _ = node;
            json!({
                "expression": "FORMULA",
                "type": type_.as_str(),
                "value": Value::Null,
            })
        }
        VarValue::Compose { .. } => json!({ "expression": "COMPOSE_COLOR" }),
        VarValue::Unsupported { function, .. } => {
            json!({ "expression": "UNSUPPORTED", "function": String::from_utf16_lossy(&function.0) })
        }
    }
}

/// A value as the field shows it: a number in the token's unit, or formula source, where text is
/// quoted and a color is `#RRGGBB`, so that the field reads it back as the same value.
pub fn token_editor_text(
    variable: &Variable,
    mode_id: &str,
    formula: &dyn TokenFormulaActions,
) -> String {
    let value = variable.values_by_mode.get(mode_id);
    let is_object = matches!(
        value,
        Some(
            VarValue::Color(_)
                | VarValue::Alias(_)
                | VarValue::Formula { .. }
                | VarValue::Compose { .. }
                | VarValue::Unsupported { .. }
        )
    );
    if is_object || variable.type_ == VarType::String {
        let value = value.map_or(Value::Null, stored_value_json);
        formula.format(&value)
    } else {
        token_value_text(variable, value)
    }
}

/// Read the field: a plain number is typed in the token's unit, as the number field took it;
/// anything else is a formula, whose numbers are stored units.
pub fn parse_token_editor_text(
    variable: &Variable,
    mode_id: &str,
    source: &str,
    formula: &dyn TokenFormulaActions,
) -> Result<TokenValueEdit, String> {
    let text = source.trim();
    if let Some(literal) = parse_token_value_text(variable, text)
        && let VarValue::Num(number) = literal
    {
        let value = json!(number);
        return Ok(TokenValueEdit {
            value: value.clone(),
            resolved: value.clone(),
            kind: "literal",
            entries: vec![
                ("value".to_owned(), value.clone()),
                ("resolved".to_owned(), value),
            ],
        });
    }
    let result = formula.parse(mode_id, text)?;
    let raw_value = result
        .entries
        .iter()
        .rev()
        .find(|(key, _)| key == "value")
        .map(|(_, value)| value);
    let kind = match raw_value {
        Some(Value::Null) => {
            return Err("Cannot use 'in' operator to search for 'aliasId' in null".to_owned());
        }
        Some(Value::Object(map)) if map.contains_key("aliasId") => "reference",
        Some(Value::Object(map)) if map.contains_key("expression") => "formula",
        _ => "literal",
    };
    let value = raw_value.cloned().unwrap_or(Value::Null);
    let resolved = result
        .entries
        .iter()
        .rev()
        .find(|(key, _)| key == "resolved")
        .map(|(_, value)| value.clone())
        .unwrap_or(Value::Null);
    Ok(TokenValueEdit {
        value,
        resolved,
        kind,
        entries: result.entries,
    })
}
