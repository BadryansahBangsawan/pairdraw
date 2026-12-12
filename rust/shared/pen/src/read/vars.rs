//! `buildVarContext` and the value resolvers of `packages/pen/src/variables.ts`: a document's
//! variables and themes as variable collections on the graph, and the context the reader resolves
//! `$name` references in.

use js_value::JsValue;
use js_value::ops::to_number;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, Val};

use super::ids;
use super::js::{
    array_at, black, entries, get, js_string, n, number_of_text, obj, parse_color, s, text, text_at,
};

/// A theme: axis names to values, in insertion order.
pub type Theme = Vec<(String, String)>;

fn theme_get<'a>(theme: &'a Theme, axis: &str) -> Option<&'a String> {
    theme.iter().find(|(k, _)| k == axis).map(|(_, v)| v)
}

fn theme_set(theme: &mut Theme, axis: &str, value: &str) {
    match theme.iter_mut().find(|(k, _)| k == axis) {
        Some(entry) => entry.1 = value.to_owned(),
        None => theme.push((axis.to_owned(), value.to_owned())),
    }
}

/// A theme value as the original's `Array#join` reads it: a null or missing value is no text.
/// The `.pen` schema types theme values as strings, so the two only meet on malformed input.
pub fn joined_text(value: &JsValue) -> String {
    match value {
        JsValue::Null | JsValue::Undefined => String::new(),
        other => text(other).unwrap_or_else(|| js_string(other)),
    }
}

/// A pen theme object as a theme.
pub fn theme_of(value: &JsValue) -> Theme {
    entries(value)
        .into_iter()
        .map(|(k, v)| (k, joined_text(v)))
        .collect()
}

#[derive(Clone, Debug)]
struct Axis {
    name: String,
    values: Vec<String>,
}

/// A resolved variable value, as `VariableValue`.
#[derive(Clone, Debug)]
pub enum Value {
    Num(f64),
    Str(String),
    Bool(bool),
    Color(JsValue),
    Alias(String),
}

impl Value {
    fn to_js(&self) -> JsValue {
        match self {
            Value::Num(x) => n(*x),
            Value::Str(t) => s(t),
            Value::Bool(b) => JsValue::Bool(*b),
            Value::Color(c) => c.clone(),
            Value::Alias(id) => obj(vec![("aliasId", s(id))]),
        }
    }
}

struct ThemeCollection {
    id: String,
    axes: Vec<usize>,
    themes: Vec<Theme>,
    modes: Vec<String>,
    mode_by_theme: Vec<(String, String)>,
}

struct Var {
    name: String,
    id: String,
    collection: usize,
    values: Vec<(String, Value)>,
}

/// `VarContext`. Warnings for unknown variables go to `warnings`, which the reader shares with
/// its other warnings so their order is kept.
pub struct VarContext {
    axes: Vec<Axis>,
    collections: Vec<ThemeCollection>,
    collection_of_axis: Vec<(String, usize)>,
    vars: Vec<Var>,
    current: Theme,
    pub warnings: Vec<(String, String)>,
}

pub fn is_var_ref(value: &JsValue) -> bool {
    matches!(value, JsValue::String(t) if t.first() == Some(&u16::from(b'$')) && t.len() > 1)
}

fn scene_type(type_: &str) -> &'static str {
    match type_ {
        "color" => "COLOR",
        "number" => "FLOAT",
        "boolean" => "BOOLEAN",
        _ => "STRING",
    }
}

fn empty_value(type_: &str) -> Value {
    match type_ {
        "COLOR" => Value::Color(black()),
        "FLOAT" => Value::Num(0.0),
        "BOOLEAN" => Value::Bool(false),
        _ => Value::Str(String::new()),
    }
}

fn combinations(axes: &[&Axis]) -> Vec<Theme> {
    axes.iter().fold(vec![Vec::new()], |themes, axis| {
        themes
            .iter()
            .flat_map(|theme| {
                axis.values.iter().map(move |value| {
                    let mut next = theme.clone();
                    theme_set(&mut next, &axis.name, value);
                    next
                })
            })
            .collect()
    })
}

/// `rawValue(definition, theme)`.
fn raw_value(definition: &JsValue, theme: &Theme) -> Option<JsValue> {
    let Some(list) = array_at(definition, "value") else {
        return get(definition, "value").cloned();
    };
    let mut found = None;
    for entry in list {
        let entry_theme = get(entry, "theme").map(theme_of).unwrap_or_default();
        if entry_theme
            .iter()
            .all(|(axis, value)| theme_get(theme, axis) == Some(value))
        {
            found = get(entry, "value").cloned();
        }
    }
    found
}

fn scene_value(raw: Option<&JsValue>, type_: &str, ids: &[(String, String)]) -> Value {
    let Some(raw) = raw else {
        return empty_value(type_);
    };
    if is_var_ref(raw) {
        let name = &js_string(raw)[1..];
        return match ids.iter().find(|(k, _)| k == name) {
            Some((_, id)) if !id.is_empty() => Value::Alias(id.clone()),
            _ => empty_value(type_),
        };
    }
    match type_ {
        "COLOR" => match text(raw) {
            Some(t) => Value::Color(parse_color(&t)),
            None => empty_value(type_),
        },
        "FLOAT" => {
            let value = to_number(raw).unwrap_or(f64::NAN);
            Value::Num(if value.is_finite() { value } else { 0.0 })
        }
        "BOOLEAN" => match raw {
            JsValue::Bool(b) => Value::Bool(*b),
            other => Value::Bool(text(other).as_deref() == Some("true")),
        },
        _ => Value::Str(js_string(raw)),
    }
}

impl VarContext {
    /// `ctx.byName.keys()`.
    pub fn by_name_keys(&self) -> Vec<String> {
        self.vars.iter().map(|v| v.name.clone()).collect()
    }

    fn axes_of(&self, definition: &JsValue) -> Vec<usize> {
        let Some(list) = array_at(definition, "value") else {
            return Vec::new();
        };
        let named: Vec<String> = list
            .iter()
            .flat_map(|entry| get(entry, "theme").map(theme_of).unwrap_or_default())
            .map(|(k, _)| k)
            .collect();
        (0..self.axes.len())
            .filter(|&i| named.contains(&self.axes[i].name))
            .collect()
    }

    /// A theme's value for one axis, missing counting as no text (`variables.ts:197`).
    fn joined_axis(theme: &Theme, axis: &Axis) -> String {
        theme_get(theme, &axis.name).cloned().unwrap_or_default()
    }

    fn theme_key(theme: &Theme, axes: &[&Axis]) -> String {
        axes.iter()
            .map(|axis| Self::joined_axis(theme, axis))
            .collect::<Vec<_>>()
            .join("\u{0}")
    }

    fn add_theme_collection(&mut self, g: &mut Graph, axes: Vec<usize>) -> Result<usize, String> {
        let axis_refs: Vec<&Axis> = axes.iter().map(|&i| &self.axes[i]).collect();
        let themes = combinations(&axis_refs);
        let mut modes = Vec::new();
        let mut mode_values = Vec::new();
        for theme in &themes {
            let id = ids::generate_id();
            let name = if axis_refs.is_empty() {
                "Default".to_owned()
            } else {
                axis_refs
                    .iter()
                    .map(|axis| Self::joined_axis(theme, axis))
                    .collect::<Vec<_>>()
                    .join(" / ")
            };
            mode_values.push(obj(vec![("modeId", s(&id)), ("name", s(&name))]));
            modes.push(id);
        }
        let id = ids::generate_id();
        let name = if axis_refs.is_empty() {
            "Variables".to_owned()
        } else {
            axis_refs
                .iter()
                .map(|axis| axis.name.clone())
                .collect::<Vec<_>>()
                .join(" / ")
        };
        let default = modes
            .first()
            .cloned()
            .ok_or("TypeError: Cannot read properties of undefined (reading 'modeId')")?;
        let collection = obj(vec![
            ("id", s(&id)),
            ("name", s(&name)),
            ("modes", JsValue::Array(mode_values)),
            ("defaultModeId", s(&default)),
            ("variableIds", JsValue::Array(Vec::new())),
        ]);
        let read = scene_graph::scene::variables::model::read_collection(Val::parse(
            &js_value::to_marker_json(&collection),
        )?)?;
        g.add_collection(read)?;
        let mode_by_theme = themes
            .iter()
            .zip(&modes)
            .map(|(theme, mode)| (Self::theme_key(theme, &axis_refs), mode.clone()))
            .collect();
        self.collections.push(ThemeCollection {
            id,
            axes,
            themes,
            modes,
            mode_by_theme,
        });
        Ok(self.collections.len() - 1)
    }

    /// `buildVarContext(graph, doc, onUnknownVariable)`.
    pub fn build(g: &mut Graph, doc: &JsValue) -> Result<VarContext, String> {
        let axes: Vec<Axis> = get(doc, "themes")
            .map(entries)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(name, values)| match values {
                JsValue::Array(items) if !items.is_empty() => Some(Axis {
                    name,
                    values: items.iter().map(joined_text).collect(),
                }),
                _ => None,
            })
            .collect();
        let mut ctx = VarContext {
            axes,
            collections: Vec::new(),
            collection_of_axis: Vec::new(),
            vars: Vec::new(),
            current: Vec::new(),
            warnings: Vec::new(),
        };
        let definitions: Vec<(String, &JsValue)> =
            get(doc, "variables").map(entries).unwrap_or_default();

        // axisGroups: a union of the axes each definition names together.
        let mut parent: Vec<usize> = (0..ctx.axes.len()).collect();
        fn root(parent: &[usize], i: usize) -> usize {
            if parent[i] == i {
                i
            } else {
                root(parent, parent[i])
            }
        }
        for (_, definition) in &definitions {
            let named = ctx.axes_of(definition);
            let Some(&first) = named.first() else {
                continue;
            };
            for &axis in &named[1..] {
                let (a, b) = (root(&parent, axis), root(&parent, first));
                parent[a] = b;
            }
        }
        let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
        for i in 0..ctx.axes.len() {
            let r = root(&parent, i);
            match groups.iter_mut().find(|(k, _)| *k == r) {
                Some((_, members)) => members.push(i),
                None => groups.push((r, vec![i])),
            }
        }
        for (_, group) in groups {
            ctx.add_theme_collection(g, group)?;
        }
        apply_mode_conditions(g, doc, &ctx)?;
        for (index, collection) in ctx.collections.iter().enumerate() {
            for &axis in &collection.axes {
                ctx.collection_of_axis
                    .push((ctx.axes[axis].name.clone(), index));
            }
        }
        let fallback = if !ctx.collections.is_empty() {
            Some(0)
        } else if !definitions.is_empty() {
            Some(ctx.add_theme_collection(g, Vec::new())?)
        } else {
            None
        };

        let ids: Vec<(String, String)> = definitions
            .iter()
            .map(|(name, _)| (name.clone(), ids::generate_id()))
            .collect();
        for ((name, definition), (_, id)) in definitions.iter().zip(&ids) {
            let type_ = scene_type(&text_at(definition, "type").unwrap_or_default());
            let first = ctx.axes_of(definition).first().copied();
            let collection = first
                .and_then(|axis| {
                    let axis = &ctx.axes[axis].name;
                    ctx.collection_of_axis
                        .iter()
                        .find(|(k, _)| k == axis)
                        .map(|(_, c)| *c)
                })
                .or(fallback);
            let Some(collection) = collection else {
                continue;
            };
            let c = &ctx.collections[collection];
            let values: Vec<(String, Value)> = c
                .themes
                .iter()
                .zip(&c.modes)
                .map(|(theme, mode)| {
                    let raw = raw_value(definition, theme);
                    (mode.clone(), scene_value(raw.as_ref(), type_, &ids))
                })
                .collect();
            let mut variable = vec![
                ("id", s(id)),
                ("name", s(name)),
                ("type", s(type_)),
                ("collectionId", s(&c.id)),
            ];
            let by_mode = values
                .iter()
                .map(|(mode, value)| (mode.as_str(), value.to_js()))
                .collect();
            variable.push(("valuesByMode", obj(by_mode)));
            variable.push(("description", s("")));
            variable.push(("hiddenFromPublishing", JsValue::Bool(false)));
            if let Some(code) = get(definition, "codeSyntax")
                && js_value::ops::truthy(code)
            {
                variable.push(("codeSyntax", code.clone()));
            }
            let read = scene_graph::scene::variables::model::read_variable(Val::parse(
                &js_value::to_marker_json(&obj(variable)),
            )?)?;
            g.add_variable(read)?;
            // A later definition with the same name replaces the earlier one in `byName`.
            ctx.vars.retain(|v| v.name != *name);
            ctx.vars.push(Var {
                name: name.clone(),
                id: id.clone(),
                collection,
                values,
            });
        }
        ctx.current = ctx
            .axes
            .iter()
            .map(|axis| (axis.name.clone(), axis.values[0].clone()))
            .collect();
        Ok(ctx)
    }

    fn mode_in(&self, collection: &ThemeCollection) -> String {
        let axes: Vec<&Axis> = collection.axes.iter().map(|&i| &self.axes[i]).collect();
        let key = Self::theme_key(&self.current, &axes);
        collection
            .mode_by_theme
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, m)| m.clone())
            .unwrap_or_else(|| collection.modes[0].clone())
    }

    /// The id of the variable `$name` names, for a binding.
    pub fn variable_id(&self, name: &str) -> Option<&str> {
        self.vars
            .iter()
            .find(|v| v.name == name)
            .map(|v| v.id.as_str())
    }

    fn resolve(&mut self, reference: &str) -> Option<Value> {
        let name = &reference[1..];
        let mut variable = self.vars.iter().position(|v| v.name == name);
        if variable.is_none() {
            self.warnings
                .push(("unknownVariable".to_owned(), name.to_owned()));
        }
        let mut hops = 0;
        while let Some(index) = variable {
            if hops > self.vars.len() {
                break;
            }
            let v = &self.vars[index];
            let mode = self.mode_in(&self.collections[v.collection]);
            let value = v.values.iter().find(|(m, _)| *m == mode).map(|(_, x)| x);
            match value {
                Some(Value::Alias(id)) => {
                    variable = self.vars.iter().position(|x| x.id == *id);
                }
                other => return other.cloned(),
            }
            hops += 1;
        }
        None
    }

    pub fn resolve_color(&mut self, reference: &str) -> JsValue {
        match self.resolve(reference) {
            Some(Value::Color(c)) => c,
            _ => black(),
        }
    }

    pub fn number_value(&mut self, reference: &str) -> Option<f64> {
        match self.resolve(reference) {
            Some(Value::Num(x)) => Some(x),
            _ => None,
        }
    }

    pub fn resolve_number_ref(&mut self, reference: &str) -> f64 {
        self.number_value(reference).unwrap_or(0.0)
    }

    pub fn resolve_string_ref(&mut self, reference: &str) -> String {
        match self.resolve(reference) {
            Some(Value::Str(t)) => t,
            _ => String::new(),
        }
    }

    pub fn resolve_boolean_ref(&mut self, reference: &str) -> bool {
        match self.resolve(reference) {
            Some(Value::Bool(b)) => b,
            Some(Value::Str(t)) => t != "false",
            Some(_) => true,
            None => false,
        }
    }

    /// `enterTheme(theme)`: the theme to restore with [`VarContext::leave_theme`].
    pub fn enter_theme(&mut self, theme: &Theme) -> Theme {
        let outer = self.current.clone();
        for (axis, value) in theme {
            if self
                .axes
                .iter()
                .any(|a| a.name == *axis && a.values.contains(value))
            {
                theme_set(&mut self.current, axis, value);
            }
        }
        outer
    }

    pub fn leave_theme(&mut self, outer: Theme) {
        self.current = outer;
    }

    /// `variableModes(theme)`.
    pub fn variable_modes(&self, theme: &Theme) -> JsValue {
        let mut touched: Vec<usize> = Vec::new();
        for (axis, _) in theme {
            if let Some((_, c)) = self.collection_of_axis.iter().find(|(k, _)| k == axis)
                && !touched.contains(c)
            {
                touched.push(*c);
            }
        }
        let list: Vec<(String, JsValue)> = touched
            .iter()
            .map(|&c| {
                let collection = &self.collections[c];
                (collection.id.clone(), s(&self.mode_in(collection)))
            })
            .collect();
        obj(list.iter().map(|(k, v)| (k.as_str(), v.clone())).collect())
    }
}

fn apply_mode_conditions(g: &mut Graph, doc: &JsValue, ctx: &VarContext) -> Result<(), String> {
    let Some(all) = get(doc, "modeConditions") else {
        return Ok(());
    };
    for created in &ctx.collections {
        let id = crate::read::js::key(created.id.as_str());
        let Some(collection) = g.vars().collections().get(&id) else {
            continue;
        };
        let name = crate::read::js::units_text(&collection.name.0);
        let Some(conditions) = get(all, &name).filter(|c| js_value::ops::truthy(c)) else {
            continue;
        };
        let conditions = conditions.clone();
        // Direct assignment on the collection object, as the reader does: no observer is told.
        g.with_variable_collection_mut(&id, |c| {
            for mode in &mut c.modes {
                if let Some(JsValue::String(condition)) =
                    get(&conditions, &crate::read::js::units_text(&mode.name.0))
                    && !condition.is_empty()
                {
                    mode.condition = scene_graph::types::Field::Value(JsString(condition.clone()));
                }
            }
        });
    }
    Ok(())
}

/// `resolveNumber(value, ctx, fallback)`.
pub fn resolve_number(value: Option<&JsValue>, ctx: &mut VarContext, fallback: f64) -> f64 {
    match value {
        None => fallback,
        Some(JsValue::Number(x)) => *x,
        Some(v) if is_var_ref(v) => ctx.resolve_number_ref(&js_string(v)),
        Some(v) => {
            let parsed = match v {
                JsValue::String(_) => number_of_text(&js_string(v)),
                other => to_number(other).unwrap_or(f64::NAN),
            };
            if parsed.is_finite() { parsed } else { fallback }
        }
    }
}

/// `resolveOptionalNumber(value, ctx)`.
pub fn resolve_optional_number(value: Option<&JsValue>, ctx: &mut VarContext) -> Option<f64> {
    match value {
        None => None,
        Some(JsValue::Number(x)) => Some(*x),
        Some(v) if is_var_ref(v) => ctx.number_value(&js_string(v)),
        Some(v) => {
            let parsed = match v {
                JsValue::String(_) => number_of_text(&js_string(v)),
                other => to_number(other).unwrap_or(f64::NAN),
            };
            parsed.is_finite().then_some(parsed)
        }
    }
}

/// `resolveBoolean(value, ctx, fallback)` that propagates JS `TypeError` on non-string values.
pub fn try_resolve_boolean(
    value: Option<&JsValue>,
    ctx: &mut VarContext,
    fallback: bool,
) -> Result<bool, String> {
    match value {
        None | Some(JsValue::Undefined) => Ok(fallback),
        Some(JsValue::Bool(b)) => Ok(*b),
        Some(JsValue::String(_)) => Ok(resolve_boolean(value, ctx, fallback)),
        Some(JsValue::Null) => {
            Err("TypeError: Cannot read properties of null (reading 'toLowerCase')".to_owned())
        }
        Some(_) => Err("TypeError: value.toLowerCase is not a function".to_owned()),
    }
}

/// `resolveBoolean(value, ctx, fallback)`.
pub fn resolve_boolean(value: Option<&JsValue>, ctx: &mut VarContext, fallback: bool) -> bool {
    match value {
        None => fallback,
        Some(JsValue::Bool(b)) => *b,
        Some(v) if is_var_ref(v) => ctx.resolve_boolean_ref(&js_string(v)),
        Some(v) => {
            let lower = js_string(v).to_lowercase();
            if lower == "true" || lower == "false" {
                lower == "true"
            } else {
                fallback
            }
        }
    }
}

/// `resolveString(value, ctx)`.
pub fn resolve_string(value: Option<&JsValue>, ctx: &mut VarContext) -> Option<String> {
    let v = value?;
    if is_var_ref(v) {
        Some(ctx.resolve_string_ref(&js_string(v)))
    } else {
        Some(js_string(v))
    }
}

/// `resolveColor(value, ctx)`.
pub fn resolve_color(value: &str, ctx: &mut VarContext) -> JsValue {
    if value.len() > 1 && value.starts_with('$') {
        ctx.resolve_color(value)
    } else {
        parse_color(value)
    }
}

/// `possibleValues(value, doc)` (`variables.ts:102`).
pub fn possible_values(value: Option<&JsValue>, doc: &JsValue) -> Vec<String> {
    let axes: Vec<Axis> = get(doc, "themes")
        .map(entries)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(name, values)| match values {
            JsValue::Array(items) if !items.is_empty() => Some(Axis {
                name,
                values: items.iter().map(js_string).collect(),
            }),
            _ => None,
        })
        .collect();
    let mut found: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    fn visit(
        raw: Option<&JsValue>,
        doc: &JsValue,
        axes: &[Axis],
        found: &mut Vec<String>,
        seen: &mut Vec<String>,
    ) {
        let Some(raw) = raw.filter(|v| !matches!(v, JsValue::Undefined)) else {
            return;
        };
        if !is_var_ref(raw) {
            let text = js_string(raw);
            if !found.contains(&text) {
                found.push(text);
            }
            return;
        }
        let raw_str = js_string(raw);
        let name = raw_str[1..].to_owned();
        let definition = get(doc, "variables").and_then(|vars| get(vars, &name));
        let Some(definition) = definition else {
            return;
        };
        if seen.contains(&name) {
            return;
        }
        seen.push(name);
        let kind = scene_type(&text_at(definition, "type").unwrap_or_default());
        let empty = empty_value(kind);
        let named: Vec<String> = array_at(definition, "value")
            .unwrap_or(&[])
            .iter()
            .flat_map(|entry| get(entry, "theme").map(theme_of).unwrap_or_default())
            .map(|(k, _)| k)
            .collect();
        let used_axes: Vec<&Axis> = axes
            .iter()
            .filter(|axis| named.contains(&axis.name))
            .collect();
        for theme in combinations(&used_axes) {
            match raw_value(definition, &theme) {
                Some(themed) => visit(Some(&themed), doc, axes, found, seen),
                None => {
                    let empty_js = empty.to_js();
                    if !matches!(empty_js, JsValue::Object(_)) {
                        let text = js_string(&empty_js);
                        if !found.contains(&text) {
                            found.push(text);
                        }
                    }
                }
            }
        }
    }
    visit(value, doc, &axes, &mut found, &mut seen);
    found
}
