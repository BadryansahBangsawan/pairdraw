//! `css/read.ts`: a stylesheet's custom properties as collections and modes, ready for
//! `planTokenImport`.

#![forbid(unsafe_code)]

use std::collections::HashMap;

use indexmap::IndexMap;
use serde_json::{Map, Value, json};

use core_token_stylesheet::token_slug;
use design_tokens::port::{PAIRDRAW_EXTENSION, color_token_value, token_path, trim_number};
use dom_css_tokens::{
    Attribute, Label, Scope, mode_condition_key, mode_condition_name, read_custom_properties,
    value_tokens,
};
use scene_graph::scene::Graph;
use scene_graph::scene::variables::model::{Collection, VarType, VarValue, Variable};
use scene_graph::types::Field;

use crate::known::{KnownTokens, known_tokens};
use crate::names::{
    collection_rest, css_name_code_syntax, css_name_variable_name, is_library_collection, js_text,
    rest, text, variable_unit,
};
use crate::values::{CssTokenValue, names_font, read_css_token_value, token_number_in_unit};

/// What `readCSSDesignTokens` reads a stylesheet against.
pub struct ReadOptions {
    pub file: String,
    pub profile: String,
    /// `resolveExpression`, as a table keyed `css|unit`.
    pub resolve: HashMap<String, f64>,
}

fn undefined() -> Value {
    json!({ "$undefined": true })
}

fn optional(value: Option<String>) -> Value {
    value.map_or_else(undefined, Value::String)
}

fn rest_value(variable: &Variable, key: &str) -> Option<Value> {
    let value = rest(variable, key)?;
    serde_json::from_str(&js_value::to_marker_json(value)).ok()
}

fn scope_argument(scope: &Scope) -> Option<Attribute> {
    scope.attribute.clone()
}

type TokenFields = (Value, Value, Option<String>, Option<String>);

struct ModeDraft {
    name: String,
    key: Option<String>,
    condition: Option<String>,
    values: IndexMap<String, String>,
}

struct Group {
    name: String,
    existing: Option<Collection>,
    mode_attribute: Option<String>,
    modes: Vec<ModeDraft>,
}

struct Reader<'a> {
    graph: &'a Graph,
    known: KnownTokens,
    file: String,
    profile: String,
    resolve: &'a HashMap<String, f64>,
    groups: Vec<Group>,
    group_index: IndexMap<String, usize>,
    base: IndexMap<String, String>,
    owners: IndexMap<String, usize>,
    issues: Vec<Value>,
}

/// `data-theme` reads as the collection `Theme`.
fn attribute_collection_name(attribute: &str) -> String {
    let lower = attribute.to_lowercase();
    let stripped = if lower.starts_with("data-") {
        &attribute[5..]
    } else {
        attribute
    };
    let mut chars = stripped.chars();
    let Some(first) = chars.next() else {
        return attribute.to_string();
    };
    let name = format!("{}{}", first.to_uppercase(), chars.as_str());
    if name.is_empty() {
        attribute.to_string()
    } else {
        name
    }
}

/// `.dark` and `@media (prefers-color-scheme: dark)` are `dark`; other conditions as written.
fn condition_mode_name(key: &str) -> String {
    if let Some(name) = mode_condition_name(key, None) {
        return name;
    }
    strip_at_rule(key)
}

fn strip_at_rule(key: &str) -> String {
    let mut chars = key.chars();
    if chars.next() != Some('@') {
        return key.to_string();
    }
    let rest = chars.as_str();
    let end = rest
        .find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'))
        .unwrap_or(rest.len());
    if end == 0 {
        return key.to_string();
    }
    let after = &rest[end..];
    let trimmed = after.trim_start_matches(is_js_space);
    if trimmed.len() == after.len() {
        return key.to_string();
    }
    trimmed.to_string()
}

fn is_js_space(ch: char) -> bool {
    u32::from(ch) <= 0xffff
        && matches!(
            ch as u16,
            0x0009 | 0x000a | 0x000b | 0x000c | 0x000d | 0x0020 | 0x00a0 | 0x1680 | 0x2000
                ..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff
        )
}

fn default_attribute(name: &str) -> String {
    let slug = token_slug(name).unwrap_or_default();
    format!(
        "data-{}",
        if slug.is_empty() { "mode".into() } else { slug }
    )
}

fn mode_condition(condition: &Field<scene_graph::types::JsString>) -> Option<String> {
    match condition {
        Field::Value(condition) => Some(text(condition)),
        _ => None,
    }
}

fn number_token(stored: f64, unit: &str) -> (Value, Value, Option<String>) {
    match unit {
        "px" | "rem" => (
            json!("dimension"),
            json!({
                "value": trim_number(token_number_in_unit(stored, unit)).unwrap_or(f64::NAN),
                "unit": unit
            }),
            Some(unit.into()),
        ),
        "ms" | "s" => (
            json!("duration"),
            json!({
                "value": trim_number(stored).unwrap_or(f64::NAN),
                "unit": unit
            }),
            Some(unit.into()),
        ),
        _ => (
            json!("number"),
            json!(trim_number(stored).unwrap_or(f64::NAN)),
            None,
        ),
    }
}

fn unit_for(existing: &Variable, unit: Option<&str>) -> Option<String> {
    if existing.type_ != VarType::Float {
        return None;
    }
    let current = rest(existing, "unit").and_then(js_text);
    match unit {
        None => current,
        Some(unit) if Some(unit) == current.as_deref() => current,
        Some(unit) => Some(unit.to_string()),
    }
}

fn strip_spaces(text: &str) -> String {
    text.chars()
        .filter(|ch| !is_js_space(*ch))
        .collect::<String>()
}

impl<'a> Reader<'a> {
    fn group(&mut self, name: &str) -> usize {
        if let Some(index) = self.group_index.get(name) {
            return *index;
        }
        let existing = self
            .graph
            .vars()
            .collections()
            .values()
            .find(|collection| {
                !collection.is_deleted()
                    && text(&collection.name) == name
                    && !is_library_collection(collection)
            })
            .cloned();
        let default_name = existing
            .as_ref()
            .and_then(|collection| {
                collection
                    .modes
                    .iter()
                    .find(|mode| mode.mode_id == collection.default_mode_id)
            })
            .map(|mode| text(&mode.name))
            .unwrap_or_else(|| "Default".into());
        let mode_attribute = existing
            .as_ref()
            .and_then(|collection| collection_rest(collection, "modeAttribute"))
            .and_then(js_text);
        let index = self.groups.len();
        self.groups.push(Group {
            name: name.into(),
            existing,
            mode_attribute,
            modes: vec![ModeDraft {
                name: default_name,
                key: None,
                condition: None,
                values: IndexMap::new(),
            }],
        });
        self.group_index.insert(name.into(), index);
        index
    }

    fn add_mode(
        &mut self,
        group: usize,
        name: &str,
        key: &str,
        condition: Option<String>,
    ) -> usize {
        if let Some(index) = self.groups[group]
            .modes
            .iter()
            .position(|mode| mode.key.as_deref() == Some(key))
        {
            return index;
        }
        let mut unique = name.to_string();
        let mut n = 2;
        while self.groups[group]
            .modes
            .iter()
            .any(|mode| mode.name == unique)
        {
            unique = format!("{name} {n}");
            n += 1;
        }
        self.groups[group].modes.push(ModeDraft {
            name: unique,
            key: Some(key.into()),
            condition,
            values: IndexMap::new(),
        });
        self.groups[group].modes.len() - 1
    }

    /// The collection and mode a scope's condition belongs to.
    fn place_mode(&mut self, scope: &Scope, key: &str) -> (usize, usize) {
        let matched = self.known.by_condition.get(key).map(|known| {
            (
                text(&known.collection.name),
                text(&known.mode.name),
                mode_condition(&known.mode.condition),
            )
        });
        if let Some((collection, mode, condition)) = matched {
            let group = self.group(&collection);
            let index = self.add_mode(group, &mode, key, condition);
            return (group, index);
        }
        let label: Option<&Label> = scope.label.as_ref();
        let attribute = scope_argument(scope);
        let group_name = label
            .map(|label| label.collection.clone())
            .unwrap_or_else(|| {
                attribute.as_ref().map_or_else(
                    || "Theme".into(),
                    |attribute| attribute_collection_name(&attribute.name),
                )
            });
        let group = self.group(&group_name);
        let name = label
            .map(|label| label.mode.clone())
            .or_else(|| attribute.as_ref().map(|attribute| attribute.value.clone()))
            .unwrap_or_else(|| condition_mode_name(key));
        if let Some(attribute) = &attribute
            && self.groups[group].existing.is_none()
            && self.groups[group].mode_attribute.is_none()
        {
            self.groups[group].mode_attribute = Some(attribute.name.clone());
        }
        let mode_attribute = self.groups[group]
            .mode_attribute
            .clone()
            .unwrap_or_else(|| default_attribute(&self.groups[group].name));
        let slug = token_slug(&name).unwrap_or_default();
        let implied = format!("[{mode_attribute}=\"{slug}\"]");
        let condition = if mode_condition_key(&implied) == key {
            None
        } else {
            Some(key.to_string())
        };
        let index = self.add_mode(group, &name, key, condition);
        (group, index)
    }

    fn read(&mut self, sheet: &dom_css_tokens::Sheet) {
        for scope in &sheet.scopes {
            if scope.condition.is_some() {
                continue;
            }
            for declaration in &scope.declarations {
                self.base
                    .insert(declaration.name.clone(), declaration.value.clone());
            }
        }
        let mut names: Vec<String> = self.base.keys().cloned().collect();
        for scope in &sheet.scopes {
            let Some(condition) = scope.condition.clone() else {
                continue;
            };
            let (group, mode) = self.place_mode(scope, &condition);
            for declaration in &scope.declarations {
                self.groups[group].modes[mode]
                    .values
                    .insert(declaration.name.clone(), declaration.value.clone());
                names.push(declaration.name.clone());
            }
        }
        let mut unique: Vec<String> = Vec::new();
        for name in names {
            if !unique.contains(&name) {
                unique.push(name);
            }
        }
        self.assign_owners(&unique);
        self.report_foreign_overrides();
    }

    fn assign_owners(&mut self, names: &[String]) {
        let mut unowned: Vec<String> = Vec::new();
        for name in names {
            if let Some(known) = self.known.by_css_name.get(name) {
                if known.library {
                    continue;
                }
                let group = self.group(&text(&known.collection.name));
                self.owners.insert(name.clone(), group);
            } else {
                unowned.push(name.clone());
            }
        }
        for group in 0..self.groups.len() {
            for mode in 1..self.groups[group].modes.len() {
                let names: Vec<String> = self.groups[group].modes[mode]
                    .values
                    .keys()
                    .cloned()
                    .collect();
                for name in names {
                    if unowned.contains(&name) && !self.owners.contains_key(&name) {
                        self.owners.insert(name, group);
                    }
                }
            }
        }
        let rest: Vec<String> = unowned
            .into_iter()
            .filter(|name| !self.owners.contains_key(name))
            .collect();
        if rest.is_empty() {
            return;
        }
        let with_modes: Vec<usize> = (0..self.groups.len())
            .filter(|group| self.groups[*group].modes.len() > 1)
            .collect();
        let fallback = if with_modes.len() == 1 {
            with_modes[0]
        } else {
            self.group("Tokens")
        };
        for name in rest {
            self.owners.insert(name, fallback);
        }
    }

    fn report_foreign_overrides(&mut self) {
        let mut issues = Vec::new();
        for (group, draft) in self.groups.iter().enumerate() {
            for mode in draft.modes.iter().skip(1) {
                for (name, value) in &mode.values {
                    let Some(owner) = self.owners.get(name).copied() else {
                        continue;
                    };
                    if owner == group {
                        continue;
                    }
                    let base = self
                        .base
                        .get(name)
                        .map_or(String::new(), |base| base.clone());
                    if strip_spaces(value) == strip_spaces(&base) {
                        continue;
                    }
                    issues.push(json!({
                        "kind": "foreign-css-override",
                        "file": self.file,
                        "rule": mode.key.clone().unwrap_or_else(|| ":root".into()),
                        "property": format!("--{name}"),
                        "collection": self.groups[owner].name,
                    }));
                }
            }
        }
        self.issues.extend(issues);
    }

    fn existing_variable(&self, name: &str, group: usize) -> Option<Variable> {
        let known = self.known.by_css_name.get(name)?;
        if known.library {
            return None;
        }
        let existing = self.groups[group].existing.as_ref()?;
        (existing.id == known.collection.id).then(|| known.variable.clone())
    }

    fn token_name(&self, name: &str, group: usize) -> String {
        self.existing_variable(name, group).map_or_else(
            || css_name_variable_name(name),
            |variable| text(&variable.name),
        )
    }

    fn alias(&self, target: &str) -> (Value, Option<Value>) {
        let group = self.owners.get(target).copied();
        let known = self.known.by_css_name.get(target);
        let target_name = match group {
            Some(group) => Some(self.token_name(target, group)),
            None => known.map(|known| text(&known.variable.name)),
        };
        let set_name = match group {
            Some(group) => Some(self.groups[group].name.clone()),
            None => known.map(|known| text(&known.collection.name)),
        };
        match (target_name, set_name) {
            (Some(target_name), Some(set_name)) => {
                let path = token_path(target_name.clone())
                    .unwrap_or_default()
                    .join(".");
                (
                    json!({ "type": undefined(), "value": format!("{{{path}}}") }),
                    Some(json!({
                        "targetVariableName": target_name,
                        "targetVariableSetName": set_name
                    })),
                )
            }
            _ => (
                json!({ "type": undefined(), "value": format!("{{{target}}}") }),
                None,
            ),
        }
    }

    fn referenced_unit(
        &self,
        css: &str,
        scope: &IndexMap<String, String>,
    ) -> Result<Option<String>, String> {
        for token in value_tokens(css) {
            let Some(property) = dom_css_tokens::token_property(&token) else {
                continue;
            };
            let Some(value) = scope.get(&property) else {
                continue;
            };
            match read_css_token_value(value, false, &self.profile)? {
                CssTokenValue::Number { unit, .. } => return Ok(Some(unit)),
                CssTokenValue::Expression {
                    unit: Some(unit), ..
                } => return Ok(Some(unit)),
                _ => {}
            }
        }
        Ok(None)
    }

    fn expression(
        &self,
        value: &CssTokenValue,
        existing: Option<&Variable>,
        group: usize,
        mode: &ModeDraft,
        scope: &IndexMap<String, String>,
    ) -> Result<Option<TokenFields>, String> {
        let CssTokenValue::Expression { css, unit } = value else {
            return Ok(None);
        };
        let unit = match unit.clone() {
            Some(unit) => unit,
            None => self
                .referenced_unit(css, scope)?
                .or_else(|| existing.map(variable_unit))
                .unwrap_or_else(|| "none".into()),
        };
        let mut resolved = self.resolve.get(&format!("{css}|{unit}")).copied();
        if resolved.is_none()
            && let Some(existing) = existing
        {
            let mode_id = self.groups[group].existing.as_ref().and_then(|collection| {
                collection
                    .modes
                    .iter()
                    .find(|candidate| text(&candidate.name) == mode.name)
                    .map(|candidate| candidate.mode_id.clone())
            });
            if let Some(mode_id) = mode_id
                && let Some(VarValue::Num(current)) = existing.values_by_mode.get(&text(&mode_id))
            {
                resolved = Some(*current);
            }
        }
        let Some(resolved) = resolved else {
            return Ok(None);
        };
        let (type_, value_json, field_unit) = number_token(resolved, &unit);
        Ok(Some((type_, value_json, field_unit, Some(css.clone()))))
    }

    fn token(
        &self,
        name: &str,
        css: &str,
        group: usize,
        mode: &ModeDraft,
        scope: &IndexMap<String, String>,
    ) -> Result<Value, String> {
        let existing = self.existing_variable(name, group);
        let token_name = self.token_name(name, group);
        let value = read_css_token_value(css, names_font(name), &self.profile)?;
        let (type_, value_json, unit, expression, alias_data) = match &value {
            CssTokenValue::Reference { name } => {
                let (fields, alias_data) = self.alias(name);
                (
                    fields.get("type").cloned().unwrap_or_else(undefined),
                    fields.get("value").cloned().unwrap_or_else(undefined),
                    None,
                    None,
                    alias_data,
                )
            }
            CssTokenValue::Color { color, .. } => (
                json!("color"),
                color_token_value(color.clone(), Value::String(self.profile.clone()))
                    .unwrap_or(Value::Null),
                None,
                None,
                None,
            ),
            CssTokenValue::Number { value, unit } => {
                let (type_, value_json, _) = number_token(*value, unit);
                (type_, value_json, Some(unit.clone()), None, None)
            }
            CssTokenValue::String { value } => (json!("string"), json!(value), None, None, None),
            CssTokenValue::Font { family } => {
                (json!("fontFamily"), json!(family), None, None, None)
            }
            CssTokenValue::Expression { .. } => {
                match self.expression(&value, existing.as_ref(), group, mode, scope)? {
                    Some((type_, value_json, field_unit, expression)) => {
                        (type_, value_json, field_unit, expression, None)
                    }
                    None => (json!("number"), json!(css), None, None, None),
                }
            }
            CssTokenValue::Other { css } => (undefined(), json!(css), None, None, None),
        };
        let own = match &existing {
            Some(existing) => json!({
                "unit": optional(unit_for(existing, unit.as_deref())),
                "scopes": rest_value(existing, "scopes").unwrap_or_else(undefined),
                "codeSyntax": rest_value(existing, "codeSyntax").unwrap_or_else(undefined),
                "hiddenFromPublishing": existing.hidden_from_publishing,
                "expression": optional(expression.clone()),
            }),
            None => json!({
                "unit": optional(unit.clone()),
                "codeSyntax": { "WEB": css_name_code_syntax(name) },
                "expression": optional(expression.clone()),
            }),
        };
        let mut extensions = Map::new();
        extensions.insert(PAIRDRAW_EXTENSION.into(), own);
        if let Some(alias_data) = alias_data {
            extensions.insert("com.figma.aliasData".into(), alias_data);
        }
        Ok(json!({
            "path": token_path(token_name.clone()).unwrap_or_default(),
            "name": token_name,
            "type": type_,
            "value": value_json,
            "description": undefined(),
            "extensions": extensions,
        }))
    }

    fn collections(&self) -> Result<Vec<Value>, String> {
        let mut collections = Vec::new();
        for (group_index, group) in self.groups.iter().enumerate() {
            let owned: Vec<&String> = self
                .owners
                .iter()
                .filter(|(_, owner)| **owner == group_index)
                .map(|(name, _)| name)
                .collect();
            if owned.is_empty() {
                continue;
            }
            let mut modes = Vec::new();
            for (index, mode) in group.modes.iter().enumerate() {
                if index > 0 && !owned.iter().any(|name| mode.values.contains_key(*name)) {
                    continue;
                }
                let mut scope = IndexMap::new();
                for (name, value) in &self.base {
                    scope.insert(format!("--{name}"), value.clone());
                }
                for (name, value) in &mode.values {
                    scope.insert(format!("--{name}"), value.clone());
                }
                let mut tokens = Vec::new();
                for name in &owned {
                    let Some(css) = mode.values.get(*name).or_else(|| self.base.get(*name)) else {
                        continue;
                    };
                    tokens.push(self.token(name, css, group_index, mode, &scope)?);
                }
                modes.push(json!({
                    "name": mode.name,
                    "tokens": tokens,
                    "isDefault": index == 0,
                    "condition": optional(mode.condition.clone()),
                }));
            }
            let mode_attribute =
                if group.mode_attribute.as_deref() == Some(&default_attribute(&group.name)) {
                    None
                } else {
                    group.mode_attribute.clone()
                };
            collections.push(json!({
                "name": group.name,
                "modes": modes,
                "modeAttribute": if group.existing.is_some() { undefined() } else { optional(mode_attribute) },
            }));
        }
        Ok(collections)
    }
}

/// `readCSSDesignTokens(graph, css, options)`.
pub fn read_css_design_tokens(
    graph: &Graph,
    css: &str,
    options: ReadOptions,
) -> Result<Value, String> {
    let file = options.file;
    let profile = options.profile;
    let sheet = read_custom_properties(css);
    let known = known_tokens(graph);
    let mut reader = Reader {
        graph,
        known,
        file: file.clone(),
        profile,
        resolve: &options.resolve,
        groups: Vec::new(),
        group_index: IndexMap::new(),
        base: IndexMap::new(),
        owners: IndexMap::new(),
        issues: Vec::new(),
    };
    reader.read(&sheet);
    let mut issues: Vec<Value> = sheet
        .skipped
        .iter()
        .map(|rule| json!({ "kind": "unsupported-css", "file": file, "rule": rule }))
        .collect();
    issues.extend(reader.issues.clone());
    Ok(json!({
        "collections": reader.collections()?,
        "composites": [],
        "issues": issues,
    }))
}
