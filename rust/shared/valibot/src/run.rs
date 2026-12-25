//! The `~run` of each schema and action, as Valibot 1.5.0 runs them.

use js_json::Json;
use js_value::{JsObject, JsValue, ops, units};

use crate::issue::{Context, add_issue, add_issue_with};
use crate::{
    Action, ActionKind, Config, Dataset, IssueInfo, Item, Kind, ObjectMode, Origin, PathItem,
    Schema, join_expects, stringify,
};

const ABORT_EARLY: Config = Config {
    abort_early: true,
    abort_pipe_early: false,
};

/// `input && typeof input === "object"`.
fn is_object(value: &JsValue) -> bool {
    !matches!(
        value,
        JsValue::Undefined
            | JsValue::Null
            | JsValue::Bool(_)
            | JsValue::Number(_)
            | JsValue::String(_)
            | JsValue::BigInt(_)
    )
}

fn index(key: &str, len: usize) -> bool {
    js_json::array_index(&units(key)).is_some_and(|i| (i as usize) < len)
}

/// `key in input` for an object, over the properties this crate models.
fn has(input: &JsValue, key: &str) -> bool {
    match input {
        JsValue::Object(object) => object.contains_key(key),
        JsValue::Array(items) => key == "length" || index(key, items.len()),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => {
            key == "length" || key == "byteLength" || index(key, bytes.len())
        }
        JsValue::Map(_) | JsValue::Set(_) => key == "size",
        _ => false,
    }
}

/// `input[key]`.
fn get(input: &JsValue, key: &str) -> JsValue {
    ops::get(input, key).unwrap_or(JsValue::Undefined)
}

/// `input[key]` for a key given as UTF-16 code units, which may hold a lone surrogate.
fn get_units(input: &JsValue, key: &[u16]) -> JsValue {
    match input {
        JsValue::Object(object) => object.get(key).cloned().unwrap_or(JsValue::Undefined),
        _ => get(input, &String::from_utf16_lossy(key)),
    }
}

/// The keys `for (const key in input)` visits, as UTF-16 code units: an object key may hold a
/// lone surrogate, which a Rust `String` cannot.
fn keys_in(input: &JsValue) -> Vec<Vec<u16>> {
    let indexes = |n: usize| (0..n).map(|i| units(&i.to_string())).collect();
    match input {
        JsValue::Object(object) => object.keys().map(<[u16]>::to_vec).collect(),
        JsValue::Array(items) => indexes(items.len()),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => indexes(bytes.len()),
        _ => Vec::new(),
    }
}

/// `_isValidObjectKey`: an own key that is not `__proto__`, `prototype` or `constructor`.
fn valid_key(input: &JsValue, key: &[u16]) -> bool {
    let own = match input {
        JsValue::Object(object) => object.contains_key(key),
        _ => keys_in(input).iter().any(|k| k == key),
    };
    own && !["__proto__", "prototype", "constructor"]
        .iter()
        .any(|name| name.encode_utf16().eq(key.iter().copied()))
}

/// A value `JSON.parse` returns: plain objects, never markers.
pub(crate) fn from_json(json: &Json) -> JsValue {
    match json {
        Json::Null => JsValue::Null,
        Json::Bool(b) => JsValue::Bool(*b),
        Json::Num(n) => JsValue::Number(*n),
        Json::Str(s) => JsValue::String(s.clone()),
        Json::Arr(items) => JsValue::Array(items.iter().map(from_json).collect()),
        Json::Obj(entries) => {
            let mut object = JsObject::new();
            for (key, value) in entries {
                object.insert(key, from_json(value));
            }
            JsValue::Object(object)
        }
    }
}

fn path_item(type_: &'static str, origin: Origin, input: &JsValue, key: JsValue) -> PathItem {
    let value = match &key {
        JsValue::Number(n) => ops::get_at(input, *n).unwrap_or(JsValue::Undefined),
        JsValue::String(s) => get_units(input, s),
        _ => JsValue::Undefined,
    };
    PathItem {
        type_,
        origin,
        input: input.clone(),
        key,
        value,
    }
}

/// Moves a child's issues into `dataset`, each with `item` first in its path. The item, which
/// holds a copy of the whole input, is built only for a child with issues.
fn adopt(
    dataset: &mut Dataset,
    child: Option<Vec<crate::Issue>>,
    item: impl FnOnce() -> PathItem,
) -> bool {
    let Some(issues) = child else {
        return false;
    };
    let item = item();
    let all = dataset.issues.get_or_insert_with(Vec::new);
    for mut issue in issues {
        issue
            .path
            .get_or_insert_with(Vec::new)
            .insert(0, item.clone());
        all.push(issue);
    }
    true
}

fn is_optional(schema: &Schema) -> bool {
    matches!(
        schema.type_name(),
        "optional" | "exact_optional" | "nullish"
    )
}

impl Schema {
    fn context(&self) -> Context<'_> {
        Context {
            kind: "schema",
            type_: self.type_name(),
            expects: Some(self.expects()),
            message: self.head().0.message.as_ref(),
        }
    }

    fn type_issue(&self, dataset: &mut Dataset) {
        add_issue(&self.context(), "type", dataset, IssueInfo::default());
    }

    pub(crate) fn run(&self, mut dataset: Dataset, config: Config) -> Dataset {
        if dataset.thrown.is_some() {
            return dataset;
        }
        match &self.0.kind {
            Kind::Object(mode, entries) if is_object(&dataset.value) => {
                let input = std::mem::replace(&mut dataset.value, JsValue::Undefined);
                return self.run_object(*mode, entries, &input, dataset, config);
            }
            Kind::Array(item) if matches!(dataset.value, JsValue::Array(_)) => {
                let input = std::mem::replace(&mut dataset.value, JsValue::Undefined);
                return self.run_array(item, &input, dataset, config);
            }
            Kind::Tuple(items, strict) => return self.run_tuple(items, *strict, dataset, config),
            Kind::Union(options) => return self.run_union(options, dataset, config),
            Kind::Variant(..) => return self.run_variant(dataset, config),
            Kind::Record(key, value) if is_object(&dataset.value) => {
                let input = std::mem::replace(&mut dataset.value, JsValue::Undefined);
                return self.run_record(key, value, &input, dataset, config);
            }
            Kind::Pipe(first, rest) => return run_pipe(first, rest, dataset, config),
            Kind::Lazy(getter) => return getter(&dataset.value).run(dataset, config),
            Kind::Optional(wrapped, default) | Kind::Nullable(wrapped, default) => {
                let empty = if matches!(self.0.kind, Kind::Optional(..)) {
                    JsValue::Undefined
                } else {
                    JsValue::Null
                };
                if dataset.value == empty {
                    if let Some(default) = default {
                        dataset.value = default.clone();
                    }
                    if dataset.value == empty {
                        dataset.typed = true;
                        return dataset;
                    }
                }
                return wrapped.run(dataset, config);
            }
            _ => {}
        }
        let ok = match (&self.0.kind, &dataset.value) {
            (Kind::Number, JsValue::Number(n)) => !n.is_nan(),
            (Kind::String, JsValue::String(_)) | (Kind::Boolean, JsValue::Bool(_)) => true,
            (Kind::Unknown, _) => true,
            (Kind::Picklist(options), value) => {
                options.iter().any(|o| ops::same_value_zero(value, o))
            }
            (Kind::Literal(literal), value) => ops::same_value_zero(value, literal),
            _ => false,
        };
        if ok {
            dataset.typed = true;
        } else {
            self.type_issue(&mut dataset);
        }
        dataset
    }

    /// [`Schema::run`] of a value inside another one, read in place: a document nested `n` deep
    /// would otherwise be copied once per level, `n` times over.
    fn run_ref(&self, input: &JsValue, config: Config) -> Dataset {
        let empty = Dataset::of(JsValue::Undefined);
        match &self.0.kind {
            Kind::Object(mode, entries) if is_object(input) => {
                self.run_object(*mode, entries, input, empty, config)
            }
            Kind::Array(item) if matches!(input, JsValue::Array(_)) => {
                self.run_array(item, input, empty, config)
            }
            Kind::Record(key, value) if is_object(input) => {
                self.run_record(key, value, input, empty, config)
            }
            Kind::Lazy(getter) => getter(input).run_ref(input, config),
            Kind::Optional(wrapped, _) if *input != JsValue::Undefined => {
                wrapped.run_ref(input, config)
            }
            Kind::Nullable(wrapped, _) if *input != JsValue::Null => wrapped.run_ref(input, config),
            _ => self.run(Dataset::of(input.clone()), config),
        }
    }

    /// `input` is an object, taken out of `dataset`.
    fn run_object(
        &self,
        mode: ObjectMode,
        entries: &[(String, Schema)],
        input: &JsValue,
        mut dataset: Dataset,
        config: Config,
    ) -> Dataset {
        dataset.typed = true;
        let mut out = JsObject::new();
        for (key, schema) in entries {
            let present = has(input, key);
            let default = schema.default_value().filter(|_| is_optional(schema));
            if present || default.is_some() {
                let child = match (default, input) {
                    (Some(default), _) if !present => schema.run_ref(default, config),
                    (_, JsValue::Object(object)) => {
                        let value = object.get(key.as_str()).unwrap_or(&JsValue::Undefined);
                        schema.run_ref(value, config)
                    }
                    _ => schema.run(Dataset::of(get(input, key)), config),
                };
                let item = || path_item("object", Origin::Value, input, JsValue::string(key));
                if adopt(&mut dataset, child.issues, item) && config.abort_early {
                    dataset.typed = false;
                    break;
                }
                if !child.typed {
                    dataset.typed = false;
                }
                out.insert(key.as_str(), child.value);
            } else if !is_optional(schema) {
                let path = vec![path_item(
                    "object",
                    Origin::Key,
                    input,
                    JsValue::string(key),
                )];
                let info = IssueInfo {
                    input: Some(JsValue::Undefined),
                    expected: Some(format!("\"{key}\"")),
                    path: Some(path),
                    ..IssueInfo::default()
                };
                add_issue(&self.context(), "key", &mut dataset, info);
                if config.abort_early {
                    break;
                }
            }
        }
        if dataset.issues.is_none() || !config.abort_early {
            let known = |k: &[u16]| {
                entries
                    .iter()
                    .any(|(e, _)| e.encode_utf16().eq(k.iter().copied()))
            };
            for key in keys_in(input) {
                match mode {
                    ObjectMode::Strict if !known(&key) => {
                        let path = vec![path_item(
                            "object",
                            Origin::Key,
                            input,
                            JsValue::String(key.clone()),
                        )];
                        let info = IssueInfo {
                            input: Some(JsValue::String(key.clone())),
                            expected: Some("never".into()),
                            path: Some(path),
                            ..IssueInfo::default()
                        };
                        add_issue(&self.context(), "key", &mut dataset, info);
                        break;
                    }
                    ObjectMode::Loose if valid_key(input, &key) && !known(&key) => {
                        out.insert(&key[..], get_units(input, &key));
                    }
                    _ => {}
                }
            }
        }
        dataset.value = JsValue::Object(out);
        dataset
    }

    /// `whole` is an array, taken out of `dataset`.
    fn run_array(
        &self,
        item: &Schema,
        whole: &JsValue,
        mut dataset: Dataset,
        config: Config,
    ) -> Dataset {
        let JsValue::Array(input) = whole else {
            return dataset;
        };
        dataset.typed = true;
        let mut out = Vec::new();
        for (key, value) in input.iter().enumerate() {
            let child = item.run_ref(value, config);
            let at = || path_item("array", Origin::Value, whole, JsValue::Number(key as f64));
            if adopt(&mut dataset, child.issues, at) && config.abort_early {
                dataset.typed = false;
                break;
            }
            if !child.typed {
                dataset.typed = false;
            }
            out.push(child.value);
        }
        dataset.value = JsValue::Array(out);
        dataset
    }

    fn run_tuple(
        &self,
        items: &[Schema],
        strict: bool,
        mut dataset: Dataset,
        config: Config,
    ) -> Dataset {
        let whole = dataset.value.clone();
        let JsValue::Array(input) = &whole else {
            self.type_issue(&mut dataset);
            return dataset;
        };
        let extra = input.get(items.len()).cloned();
        dataset.typed = true;
        let mut out = Vec::new();
        for (key, schema) in items.iter().enumerate() {
            let value = ops::get_at(&whole, key as f64).unwrap_or(JsValue::Undefined);
            let child = schema.run(Dataset::of(value), config);
            let at = || path_item("array", Origin::Value, &whole, JsValue::Number(key as f64));
            if adopt(&mut dataset, child.issues, at) && config.abort_early {
                dataset.typed = false;
                break;
            }
            if !child.typed {
                dataset.typed = false;
            }
            out.push(child.value);
        }
        dataset.value = JsValue::Array(out);
        let aborted = dataset.issues.is_some() && config.abort_early;
        if let (true, false, Some(extra)) = (strict, aborted, extra) {
            let key = JsValue::Number(items.len() as f64);
            let info = IssueInfo {
                input: Some(extra),
                expected: Some("never".into()),
                path: Some(vec![path_item("array", Origin::Value, &whole, key)]),
                ..IssueInfo::default()
            };
            add_issue(&self.context(), "type", &mut dataset, info);
        }
        dataset
    }

    fn run_union(&self, options: &[Schema], mut dataset: Dataset, config: Config) -> Dataset {
        let mut typed: Vec<Dataset> = Vec::new();
        let mut untyped: Vec<Dataset> = Vec::new();
        for schema in options {
            let option = schema.run(Dataset::of(dataset.value.clone()), config);
            match (option.typed, option.issues.is_some()) {
                (true, false) => return option,
                (true, true) => typed.push(option),
                _ => untyped.push(option),
            }
        }
        let sub = |datasets: Vec<Dataset>| {
            let all: Vec<_> = datasets
                .into_iter()
                .flat_map(|d| d.issues.unwrap_or_default())
                .collect();
            Some(all)
        };
        if !typed.is_empty() {
            if typed.len() == 1 {
                return typed.remove(0);
            }
            add_issue_with(
                &self.context(),
                "type",
                &mut dataset,
                IssueInfo::default(),
                sub(typed),
            );
            dataset.typed = true;
        } else if untyped.len() == 1 {
            return untyped.remove(0);
        } else {
            let issues = if untyped.is_empty() {
                None
            } else {
                sub(untyped)
            };
            add_issue_with(
                &self.context(),
                "type",
                &mut dataset,
                IssueInfo::default(),
                issues,
            );
        }
        dataset
    }

    /// `input` is an object, taken out of `dataset`.
    fn run_record(
        &self,
        key: &Schema,
        value: &Schema,
        input: &JsValue,
        mut dataset: Dataset,
        config: Config,
    ) -> Dataset {
        dataset.typed = true;
        let mut out = JsObject::new();
        for entry_key in keys_in(input) {
            if !valid_key(input, &entry_key) {
                continue;
            }
            let key_set = key.run(Dataset::of(JsValue::String(entry_key.clone())), config);
            if let Some(issues) = key_set.issues.clone() {
                let item = path_item(
                    "object",
                    Origin::Key,
                    input,
                    JsValue::String(entry_key.clone()),
                );
                let all = dataset.issues.get_or_insert_with(Vec::new);
                for mut issue in issues {
                    issue.path = Some(vec![item.clone()]);
                    all.push(issue);
                }
                if config.abort_early {
                    dataset.typed = false;
                    break;
                }
            }
            let value_set = match input {
                JsValue::Object(object) => {
                    let entry = object.get(&entry_key[..]).unwrap_or(&JsValue::Undefined);
                    value.run_ref(entry, config)
                }
                _ => value.run(Dataset::of(get_units(input, &entry_key)), config),
            };
            let item = || {
                path_item(
                    "object",
                    Origin::Value,
                    input,
                    JsValue::String(entry_key.clone()),
                )
            };
            if adopt(&mut dataset, value_set.issues, item) && config.abort_early {
                dataset.typed = false;
                break;
            }
            if !key_set.typed || !value_set.typed {
                dataset.typed = false;
            }
            if key_set.typed {
                let name = ops::to_js_string(&key_set.value).unwrap_or_default();
                out.insert(&name, value_set.value);
            }
        }
        dataset.value = JsValue::Object(out);
        dataset
    }

    fn run_variant(&self, mut dataset: Dataset, config: Config) -> Dataset {
        let input = dataset.value.clone();
        let Kind::Variant(key, _) = &self.0.kind else {
            return dataset;
        };
        if !is_object(&input) {
            self.type_issue(&mut dataset);
            return dataset;
        }
        let mut state = VariantState {
            input: &input,
            config,
            output: None,
            max_priority: 0,
            invalid_key: key.clone(),
            expected: Vec::new(),
        };
        state.parse_options(self, std::slice::from_ref(key));
        if let Some(output) = state.output {
            return output;
        }
        let invalid = state.invalid_key;
        let info = IssueInfo {
            input: Some(get(&input, &invalid)),
            expected: Some(join_expects(state.expected.into_iter(), "|")),
            path: Some(vec![path_item(
                "object",
                Origin::Value,
                &input,
                JsValue::string(&invalid),
            )]),
            ..IssueInfo::default()
        };
        add_issue(&self.context(), "type", &mut dataset, info);
        dataset
    }
}

struct VariantState<'a> {
    input: &'a JsValue,
    config: Config,
    output: Option<Dataset>,
    max_priority: usize,
    invalid_key: String,
    expected: Vec<String>,
}

impl VariantState<'_> {
    fn parse_options(&mut self, variant: &Schema, all_keys: &[String]) {
        let Kind::Variant(_, options) = &variant.head().0.kind else {
            return;
        };
        for schema in options {
            if let Kind::Variant(nested, _) = &schema.head().0.kind {
                let mut keys = all_keys.to_vec();
                if !keys.contains(nested) {
                    keys.push(nested.clone());
                }
                self.parse_options(schema, &keys);
            } else {
                self.try_option(schema, all_keys);
            }
            if self.output.as_ref().is_some_and(|o| o.issues.is_none()) {
                break;
            }
        }
    }

    fn try_option(&mut self, schema: &Schema, all_keys: &[String]) {
        let input = self.input;
        for (priority, current) in all_keys.iter().enumerate() {
            let discriminator = schema.entries().iter().find(|(k, _)| k == current);
            let present = has(input, current);
            let fails = match discriminator {
                Some((_, d)) if present => {
                    let start = Dataset::of(get(input, current));
                    d.run(start, ABORT_EARLY).issues.is_some()
                }
                Some((_, d)) => !is_optional(d),
                None => true,
            };
            if fails {
                if self.invalid_key != *current
                    && (self.max_priority < priority
                        || (self.max_priority == priority
                            && present
                            && !has(input, &self.invalid_key)))
                {
                    self.max_priority = priority;
                    self.invalid_key = current.clone();
                    self.expected.clear();
                }
                if self.invalid_key == *current {
                    let expects =
                        discriminator.map_or_else(|| "never".into(), |(_, d)| d.expects());
                    self.expected.push(expects);
                }
                return;
            }
        }
        let option = schema.run(Dataset::of(input.clone()), self.config);
        if self
            .output
            .as_ref()
            .is_none_or(|o| !o.typed && option.typed)
        {
            self.output = Some(option);
        }
    }
}

fn run_pipe(first: &Schema, rest: &[Item], mut dataset: Dataset, config: Config) -> Dataset {
    let items = std::iter::once(Step::Schema(first)).chain(rest.iter().map(|item| match item {
        Item::Schema(schema) => Step::Schema(schema),
        Item::Action(action) => Step::Action(action),
    }));
    for step in items {
        if dataset.thrown.is_some() {
            break;
        }
        let breaks = match step {
            Step::Schema(_) => true,
            Step::Action(action) => match action.kind_name() {
                "metadata" => continue,
                kind => kind == "transformation",
            },
        };
        if dataset.issues.is_some() && breaks {
            dataset.typed = false;
            break;
        }
        if dataset.issues.is_none() || (!config.abort_early && !config.abort_pipe_early) {
            dataset = match step {
                Step::Schema(schema) => schema.run(dataset, config),
                Step::Action(action) => action.run(dataset),
            };
        }
    }
    dataset
}

enum Step<'a> {
    Schema(&'a Schema),
    Action(&'a Action),
}

/// `a >= b` (or `a <= b` with `less`), as JavaScript compares.
fn compare(a: &JsValue, b: &JsValue, less: bool) -> bool {
    if let (JsValue::String(x), JsValue::String(y)) = (a, b) {
        return if less { x <= y } else { x >= y };
    }
    let number = |v: &JsValue| ops::to_number(v).unwrap_or(f64::NAN);
    let (x, y) = (number(a), number(b));
    if less { x <= y } else { x >= y }
}

/// What a value action reports as received: `toJSON()` of a date, `_stringify` otherwise.
fn received_value(value: &JsValue) -> String {
    match value {
        JsValue::Date(text) if text == "Invalid" => "null".into(),
        JsValue::Date(text) => text.clone(),
        other => stringify(other),
    }
}

fn length_of(value: &JsValue) -> JsValue {
    get(value, "length")
}

impl Action {
    fn kind_name(&self) -> &'static str {
        match self.kind {
            ActionKind::Trim | ActionKind::Transform(_) | ActionKind::ParseJson => "transformation",
            ActionKind::Description => "metadata",
            _ => "validation",
        }
    }

    fn type_name(&self) -> &'static str {
        match self.kind {
            ActionKind::MinValue(_) => "min_value",
            ActionKind::MaxValue(_) => "max_value",
            ActionKind::Finite => "finite",
            ActionKind::Integer => "integer",
            ActionKind::MinLength(_) => "min_length",
            ActionKind::MaxLength(_) => "max_length",
            ActionKind::MinEntries(_) => "min_entries",
            ActionKind::Length(_) => "length",
            ActionKind::NonEmpty => "non_empty",
            ActionKind::Trim => "trim",
            ActionKind::Transform(_) => "transform",
            ActionKind::Check(_) => "check",
            ActionKind::RawCheck(_) => "raw_check",
            ActionKind::ParseJson => "parse_json",
            ActionKind::Description => "description",
        }
    }

    fn context(&self, expects: Option<String>) -> Context<'_> {
        Context {
            kind: self.kind_name(),
            type_: self.type_name(),
            expects,
            message: self.message.as_ref(),
        }
    }

    fn run(&self, mut dataset: Dataset) -> Dataset {
        if dataset.thrown.is_some() {
            return dataset;
        }
        let number = |n: f64| js_json::number_to_string(n);
        let value = dataset.value.clone();
        let typed = dataset.typed;
        let issue = |dataset: &mut Dataset,
                     label: &str,
                     expects: Option<String>,
                     received: Option<String>| {
            let info = IssueInfo {
                received,
                ..IssueInfo::default()
            };
            add_issue(&self.context(expects), label, dataset, info);
        };
        let finite = matches!(value, JsValue::Number(n) if n.is_finite());
        match &self.kind {
            ActionKind::MinValue(req) | ActionKind::MaxValue(req) => {
                let max = matches!(self.kind, ActionKind::MaxValue(_));
                if typed && !compare(&value, req, max) {
                    let sign = if max { "<=" } else { ">=" };
                    let expects = format!("{sign}{}", stringify(req));
                    issue(
                        &mut dataset,
                        "value",
                        Some(expects),
                        Some(received_value(&value)),
                    );
                }
            }
            ActionKind::Finite if typed && !finite => issue(&mut dataset, "finite", None, None),
            ActionKind::Integer
                if typed && !(finite && matches!(value, JsValue::Number(n) if n.trunc() == n)) =>
            {
                issue(&mut dataset, "integer", None, None);
            }
            ActionKind::MinEntries(req) if typed => {
                if matches!(value, JsValue::Null | JsValue::Undefined) {
                    dataset.thrown =
                        Some("TypeError: Cannot convert undefined or null to object".into());
                    return dataset;
                }
                let count = match &value {
                    JsValue::String(text) => text.len(),
                    other => keys_in(other).len(),
                } as f64;
                if count < *req {
                    let expects = format!(">={}", number(*req));
                    issue(&mut dataset, "entries", Some(expects), Some(number(count)));
                }
            }
            ActionKind::MinLength(_)
            | ActionKind::MaxLength(_)
            | ActionKind::Length(_)
            | ActionKind::NonEmpty
                if typed =>
            {
                let length = length_of(&value);
                let n = ops::to_number(&length).unwrap_or(f64::NAN);
                let (fails, expects) = match &self.kind {
                    ActionKind::MinLength(req) => (n < *req, format!(">={}", number(*req))),
                    ActionKind::MaxLength(req) => (n > *req, format!("<={}", number(*req))),
                    ActionKind::Length(req) => (
                        !ops::strict_equals(&length, &JsValue::Number(*req)),
                        number(*req),
                    ),
                    _ => (
                        n == 0.0 && matches!(length, JsValue::Number(_)),
                        "!0".into(),
                    ),
                };
                if fails {
                    let received = ops::to_js_string(&length).map(|u| String::from_utf16_lossy(&u));
                    issue(&mut dataset, "length", Some(expects), received.ok());
                }
            }
            ActionKind::Check(requirement) if typed && !requirement(&value) => {
                issue(&mut dataset, "input", None, None);
            }
            ActionKind::RawCheck(action) => {
                let context = Context {
                    message: None,
                    ..self.context(None)
                };
                for info in action(&dataset) {
                    let label = info.label.clone().unwrap_or_else(|| "input".into());
                    add_issue(&context, &label, &mut dataset, info);
                }
            }
            ActionKind::Trim => {
                if let JsValue::String(s) = &value {
                    let space =
                        |u: &u16| char::from_u32(u32::from(*u)).is_some_and(ops::is_js_space);
                    let start = s.iter().position(|u| !space(u)).unwrap_or(s.len());
                    let end = s.iter().rposition(|u| !space(u)).map_or(start, |i| i + 1);
                    dataset.value = JsValue::String(s[start..end].to_vec());
                }
            }
            ActionKind::Transform(operation) => dataset.value = operation(value),
            ActionKind::ParseJson => {
                let text = ops::to_js_string(&value).ok();
                let parsed = text.as_deref().and_then(js_json::parse);
                match parsed {
                    Some(json) => dataset.value = from_json(&json),
                    None => {
                        let message = text
                            .as_deref()
                            .and_then(js_json::parse_error)
                            .unwrap_or_else(|| "SyntaxError".to_owned());
                        issue(&mut dataset, "JSON", None, Some(format!("\"{message}\"")));
                        dataset.typed = false;
                    }
                }
            }
            _ => {}
        }
        dataset
    }
}
