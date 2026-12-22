//! The Rust port of `rust/parity/app-icons/driver.ts`: the same JSON script, executed on
//! `rust/shared/app-icons` and the public icon provider of `core_editor::icons`.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use app_icons::history::IconHistory;
use app_icons::picker::{
    EmptyLabel, FooterSummary, PickerGroup, PickerItem, empty_label, footer_summary,
    highlight_details, picker_items,
};
use app_icons::search::{IconSearch, IconSearchRequest, PAGE_SIZE, SEARCH_DEBOUNCE_MS};
use app_icons::section::IconSection;
use core_editor::Editor;
use core_editor::e7::IconData;
use core_editor::icons::{
    FetchError, FetchInit, FetchResponse, IconCollection, IconOption, IconProvider,
    IconSearchOptions, IconSearchResult, IconSetSource, IconSetsProvider, IconifyApiClient,
    IconifyProvider, MaterialSymbolsProvider, WebFontFetch,
};
use indexmap::IndexMap;
use js_json::Json;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::decode_node_patch;
use serde_json::{Map, Value};

type R<T> = Result<T, String>;

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn s(value: &str) -> Json {
    Json::Str(u(value))
}

fn obj(pairs: Vec<(&str, Json)>) -> Json {
    Json::Obj(pairs.into_iter().map(|(k, v)| (u(k), v)).collect())
}

fn opt_str(value: Option<&str>) -> Json {
    value.map_or(Json::Null, s)
}

fn stringify(value: &Json) -> String {
    String::from_utf16_lossy(&js_json::stringify(value))
}

fn str_value(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn num_value(value: Option<&Value>, fallback: f64) -> f64 {
    value.and_then(Value::as_f64).unwrap_or(fallback)
}

fn is_object(value: Option<&Value>) -> Option<&Map<String, Value>> {
    value.and_then(Value::as_object)
}

/// `value & 0xff` (driver.ts:76): JS `ToInt32` (ECMA-262 7.1.6), then the low byte.
fn js_byte(value: f64) -> u8 {
    if !value.is_finite() || value == 0.0 {
        return 0;
    }
    let t = value.trunc();
    let m = t.rem_euclid(4_294_967_296.0);
    (m as u32 & 0xff) as u8
}

fn from_value(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(flag) => Json::Bool(*flag),
        Value::Number(number) => Json::Num(number.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => Json::Str(u(text)),
        Value::Array(items) => Json::Arr(items.iter().map(from_value).collect()),
        Value::Object(entries) => Json::Obj(
            entries
                .iter()
                .map(|(key, value)| (u(key), from_value(value)))
                .collect(),
        ),
    }
}

fn string_list(value: Option<&Value>) -> Vec<String> {
    match value.and_then(Value::as_array) {
        Some(items) => items.iter().map(|v| str_value(Some(v))).collect(),
        None => Vec::new(),
    }
}

// ---------------------------------------------------------------------------------------------
// Stubbed HTTP for the provider ops

#[derive(Clone)]
struct ScriptFetch {
    responses: Rc<Map<String, Value>>,
    counts: Rc<RefCell<HashMap<String, usize>>>,
}

/// JS `String(value)` for the JSON values a driver script can hold.
fn js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(true) => "true".to_owned(),
        Value::Bool(false) => "false".to_owned(),
        Value::Number(number) => js_json::number_to_string(number.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                other => js_string(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".to_owned(),
    }
}

fn js_number(value: &Value) -> f64 {
    match value {
        Value::Null => 0.0,
        Value::Bool(true) => 1.0,
        Value::Bool(false) => 0.0,
        Value::Number(number) => number.as_f64().unwrap_or(f64::NAN),
        Value::String(text) => js_parse_number(text),
        Value::Array(_) => js_parse_number(&js_string(value)),
        Value::Object(_) => f64::NAN,
    }
}

fn js_parse_number(text: &str) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    match trimmed {
        "Infinity" | "+Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        _ => trimmed.parse::<f64>().unwrap_or(f64::NAN),
    }
}

/// WebIDL `unsigned short`: ToNumber, then modulo 2^16.
fn js_uint16(value: &Value) -> u16 {
    let number = js_number(value);
    if !number.is_finite() || number == 0.0 {
        return 0;
    }
    number.trunc().rem_euclid(65_536.0) as u16
}

/// WebIDL `ByteString`: a DOMString whose UTF-16 code units are all <= 255.
fn js_byte_string(value: &Value) -> Result<String, FetchError> {
    let text = js_string(value);
    for (index, unit) in text.encode_utf16().enumerate() {
        if unit > 255 {
            return Err(FetchError(format!(
                "Cannot convert argument to a ByteString because the character at index {index} has a value of {unit} which is greater than 255."
            )));
        }
    }
    Ok(text)
}

impl WebFontFetch for ScriptFetch {
    fn fetch(&mut self, url: &str, _init: &FetchInit) -> Result<FetchResponse, FetchError> {
        let Some(raw) = self.responses.get(url) else {
            return Ok(FetchResponse::new(404, Vec::new()));
        };
        let spec = if let Some(sequence) = raw.get("sequence").and_then(Value::as_array) {
            let mut counts = self.counts.borrow_mut();
            let count = *counts.get(url).unwrap_or(&0);
            counts.insert(url.to_owned(), count + 1);
            let index = count.min(sequence.len().saturating_sub(1));
            &sequence[index]
        } else {
            raw
        };
        if let Some(thrown) = spec.get("throw") {
            return Err(FetchError(js_string(thrown)));
        }
        // `new Response` converts the headers before it checks the status.
        if let Some(content_type) = spec.get("contentType").filter(|value| !value.is_null()) {
            js_byte_string(content_type)?;
        }
        let status = match spec.get("status").filter(|value| !value.is_null()) {
            None => 200,
            Some(value) => js_uint16(value),
        };
        if !(200..=599).contains(&status) {
            return Err(FetchError(
                "init[\"status\"] must be in the range of 200 to 599, inclusive.".to_owned(),
            ));
        }
        // The stub always passes a body (`Uint8Array`, even when empty), which `Response` refuses
        // for its null-body statuses.
        if matches!(status, 204 | 205 | 304) {
            return Err(FetchError(format!(
                "Response constructor: Invalid response status code {status}"
            )));
        }
        let bytes = if let Some(items) = spec.get("bytes").and_then(Value::as_array) {
            items
                .iter()
                .map(|value| value.as_f64().map_or(0, js_byte))
                .collect()
        } else {
            spec.get("body")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .as_bytes()
                .to_vec()
        };
        Ok(FetchResponse::new(status, bytes))
    }
}

fn script_fetch(
    responses: Rc<Map<String, Value>>,
    counts: Rc<RefCell<HashMap<String, usize>>>,
) -> ScriptFetch {
    ScriptFetch { responses, counts }
}

fn shape_text(data: &[u8], text: &str) -> Option<Vec<u16>> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let glyphs = core_font_host::shape_segment_data(
        data,
        &[],
        &units,
        &core_font_host::ShapingOptions::default(),
    )?;
    Some(glyphs.iter().map(|glyph| glyph.id).collect())
}

fn glyph_outline(
    data: &[u8],
    variations: &[(String, f64)],
    glyph: u16,
) -> Option<core_editor::e10::GlyphOutline> {
    let commands = core_font_host::glyph_outline_data(data, variations, glyph)?;
    Some(core_editor::e10::GlyphOutline {
        upem: core_font_host::font_units_per_em_data(data),
        commands: commands
            .into_iter()
            .map(|command| core_editor::e10::GlyphCommand {
                kind: command.kind,
                coords: command.coords,
                count: command.count,
            })
            .collect(),
    })
}

fn install_material_hooks() {
    core_editor::e10::set_material_symbols_hooks(shape_text, glyph_outline);
}

fn provider_from_kind(kind: &str, fetch: ScriptFetch) -> R<Box<dyn IconProvider>> {
    match kind {
        "iconify" => Ok(Box::new(IconifyProvider::with_fetcher(Box::new(fetch)))),
        "material" => {
            install_material_hooks();
            Ok(Box::new(MaterialSymbolsProvider::with_fetcher(Box::new(
                fetch,
            ))))
        }
        other => Err(format!("unknown provider kind \"{other}\"")),
    }
}

fn search_options(op: &Map<String, Value>) -> IconSearchOptions {
    let mut options = IconSearchOptions::default();
    if let Some(limit) = op.get("limit").and_then(Value::as_f64) {
        options.limit = Some(limit);
    }
    if let Some(prefix) = op.get("prefix").and_then(Value::as_str) {
        options.prefix = Some(prefix.to_owned());
    }
    options
}

fn icon_options(value: Option<&Value>) -> R<Option<JsValue>> {
    let Some(Value::Object(entries)) = value else {
        return Ok(None);
    };
    let text = serde_json::to_string(entries).map_err(|error| error.to_string())?;
    js_value::from_marker_json(&text).map(Some)
}

fn network_json(network: &scene_graph::types::VectorNetwork) -> Json {
    let vertices = network
        .vertices
        .iter()
        .map(|vertex| obj(vec![("x", Json::Num(vertex.x)), ("y", Json::Num(vertex.y))]))
        .collect();
    let segments = network
        .segments
        .iter()
        .map(|segment| {
            obj(vec![
                ("start", Json::Num(segment.start)),
                ("end", Json::Num(segment.end)),
                (
                    "tangentStart",
                    obj(vec![
                        ("x", Json::Num(segment.tangent_start.x)),
                        ("y", Json::Num(segment.tangent_start.y)),
                    ]),
                ),
                (
                    "tangentEnd",
                    obj(vec![
                        ("x", Json::Num(segment.tangent_end.x)),
                        ("y", Json::Num(segment.tangent_end.y)),
                    ]),
                ),
            ])
        })
        .collect();
    let regions = network
        .regions
        .iter()
        .map(|region| {
            obj(vec![
                (
                    "loops",
                    Json::Arr(
                        region
                            .loops
                            .iter()
                            .map(|loop_values| {
                                Json::Arr(loop_values.iter().map(|v| Json::Num(*v)).collect())
                            })
                            .collect(),
                    ),
                ),
                ("windingRule", s(region.winding_rule.as_str())),
            ])
        })
        .collect();
    obj(vec![
        ("vertices", Json::Arr(vertices)),
        ("segments", Json::Arr(segments)),
        ("regions", Json::Arr(regions)),
    ])
}

fn icon_json(icon: &IconData) -> Json {
    let paths = icon
        .paths
        .iter()
        .map(|path| {
            obj(vec![
                ("fill", opt_str(path.fill.as_deref())),
                ("stroke", opt_str(path.stroke.as_deref())),
                ("strokeWidth", Json::Num(path.stroke_width)),
                ("strokeCap", s(&path.stroke_cap)),
                ("strokeJoin", s(&path.stroke_join)),
                ("network", network_json(&path.vector_network)),
            ])
        })
        .collect();
    let options = match &icon.options {
        None | Some(JsValue::Undefined) | Some(JsValue::Null) => Json::Null,
        Some(value) => js_value::to_json(value),
    };
    obj(vec![
        ("prefix", s(&icon.prefix)),
        ("name", s(&icon.name)),
        ("width", Json::Num(icon.width)),
        ("height", Json::Num(icon.width)),
        ("options", options),
        ("paths", Json::Arr(paths)),
    ])
}

fn collection_json(info: &IconCollection) -> Json {
    let mut pairs = vec![
        ("prefix", s(&info.prefix)),
        ("name", s(&info.name)),
        ("total", Json::Num(info.total)),
        ("category", opt_str(info.category.as_deref())),
        ("license", opt_str(info.license.as_deref())),
        ("multicolor", Json::Bool(info.multicolor)),
    ];
    if let Some(options) = &info.options {
        pairs.push((
            "options",
            Json::Arr(
                options
                    .iter()
                    .map(|option| match option {
                        IconOption::Range {
                            key,
                            name,
                            min,
                            max,
                            default,
                            step,
                        } => obj(vec![
                            ("key", s(key)),
                            ("name", s(name)),
                            ("min", Json::Num(*min)),
                            ("max", Json::Num(*max)),
                            ("default", Json::Num(*default)),
                            ("step", Json::Num(*step)),
                        ]),
                        IconOption::Choice {
                            key,
                            name,
                            values,
                            default,
                        } => obj(vec![
                            ("key", s(key)),
                            ("name", s(name)),
                            ("values", Json::Arr(values.iter().map(|v| s(v)).collect())),
                            ("default", s(default)),
                        ]),
                    })
                    .collect(),
            ),
        ));
    }
    obj(pairs)
}

fn search_result_json(result: &IconSearchResult) -> Json {
    obj(vec![
        (
            "icons",
            Json::Arr(result.icons.iter().map(|name| s(name)).collect()),
        ),
        ("total", Json::Num(result.total)),
        ("collections", from_value(&result.collections)),
    ])
}

// ---------------------------------------------------------------------------------------------
// Picker provider stub and virtual clock

#[derive(Clone, Debug, Default)]
struct MockSpec {
    value: Option<Value>,
    reject: Option<String>,
    delay: Option<f64>,
}

fn parse_spec(value: Option<&Value>) -> MockSpec {
    let Some(entries) = is_object(value) else {
        return MockSpec::default();
    };
    MockSpec {
        value: entries.get("value").cloned(),
        reject: entries.get("reject").map(js_string),
        delay: entries.get("delay").and_then(Value::as_f64),
    }
}

#[derive(Clone, Debug, Default)]
struct PreviewsSpec {
    svg: HashMap<String, String>,
    fail: Option<String>,
    delay: Option<f64>,
}

#[derive(Clone, Debug, Default)]
struct MockConfig {
    search: HashMap<String, MockSpec>,
    browse: HashMap<String, MockSpec>,
    collections: MockSpec,
    previews: PreviewsSpec,
}

fn parse_mock_config(value: Option<&Value>) -> MockConfig {
    let Some(entries) = is_object(value) else {
        return MockConfig::default();
    };
    let mut search = HashMap::new();
    if let Some(map) = is_object(entries.get("search")) {
        for (key, value) in map {
            search.insert(key.clone(), parse_spec(Some(value)));
        }
    }
    let mut browse = HashMap::new();
    if let Some(map) = is_object(entries.get("browse")) {
        for (key, value) in map {
            browse.insert(key.clone(), parse_spec(Some(value)));
        }
    }
    let collections = parse_spec(entries.get("collections"));
    let mut previews = PreviewsSpec::default();
    if let Some(spec) = is_object(entries.get("previews")) {
        previews.fail = spec.get("fail").map(js_string);
        previews.delay = spec.get("delay").and_then(Value::as_f64);
        if let Some(svg) = is_object(spec.get("svg")) {
            for (name, value) in svg {
                if let Some(text) = value.as_str() {
                    previews.svg.insert(name.clone(), text.to_owned());
                }
            }
        }
    }
    MockConfig {
        search,
        browse,
        collections,
        previews,
    }
}

fn parse_icon_option(value: &Value) -> IconOption {
    let entries = value.as_object();
    let get = |key: &str| entries.and_then(|e| e.get(key));
    let key = str_value(get("key"));
    let name = str_value(get("name"));
    if let Some(values) = get("values").and_then(Value::as_array) {
        return IconOption::Choice {
            key,
            name,
            values: values.iter().map(|v| str_value(Some(v))).collect(),
            default: str_value(get("default")),
        };
    }
    IconOption::Range {
        key,
        name,
        min: num_value(get("min"), 0.0),
        max: num_value(get("max"), 0.0),
        default: num_value(get("default"), 0.0),
        step: num_value(get("step"), 0.0),
    }
}

fn parse_collection(value: &Value) -> IconCollection {
    let entries = value.as_object();
    let get = |key: &str| entries.and_then(|e| e.get(key));
    let mut collection = IconCollection {
        prefix: str_value(get("prefix")),
        name: str_value(get("name")),
        total: num_value(get("total"), 0.0),
        category: get("category").and_then(Value::as_str).map(str::to_owned),
        license: get("license").and_then(Value::as_str).map(str::to_owned),
        multicolor: get("multicolor").and_then(Value::as_bool).unwrap_or(false),
        options: None,
    };
    if let Some(options) = get("options").and_then(Value::as_array) {
        collection.options = Some(options.iter().map(parse_icon_option).collect());
    }
    collection
}

fn parse_collections_value(value: Option<&Value>) -> Vec<IconCollection> {
    match value.and_then(Value::as_array) {
        Some(items) => items.iter().map(parse_collection).collect(),
        None => Vec::new(),
    }
}

fn search_result_from_json(value: Option<&Value>) -> IconSearchResult {
    let entries = is_object(value);
    let get = |key: &str| entries.and_then(|e| e.get(key));
    let icons = match get("icons").and_then(Value::as_array) {
        Some(items) => items.iter().map(|v| str_value(Some(v))).collect(),
        None => Vec::new(),
    };
    let total = num_value(get("total"), 0.0);
    let collections = match get("collections") {
        Some(Value::Object(map)) => Value::Object(map.clone()),
        _ => Value::Object(Map::new()),
    };
    IconSearchResult {
        icons,
        total,
        collections,
    }
}

fn browse_from_json(value: Option<&Value>) -> Vec<String> {
    match value.and_then(Value::as_array) {
        Some(items) => items.iter().map(|v| str_value(Some(v))).collect(),
        None => Vec::new(),
    }
}

fn js_slice_end(value: f64, len: usize) -> usize {
    let len_f = len as f64;
    if value.is_nan() || value == f64::NEG_INFINITY {
        return 0;
    }
    if value == f64::INFINITY {
        return len;
    }
    let mut end = value.trunc();
    if end < 0.0 {
        end += len_f;
    }
    if end <= 0.0 {
        0
    } else if end >= len_f {
        len
    } else {
        end as usize
    }
}

fn max_slice(limit: usize, len: usize) -> usize {
    limit.min(len)
}

enum TimerKind {
    Debounce,
    SearchAnswer {
        request: IconSearchRequest,
        result: Result<IconSearchResult, String>,
    },
    BrowseAnswer {
        request: IconSearchRequest,
        result: Result<Vec<String>, String>,
    },
    SetsAnswer(Result<Vec<IconCollection>, String>),
    Previews {
        batch: Vec<String>,
        result: Result<IndexMap<String, String>, String>,
    },
}

struct PickerTimer {
    seq: u64,
    at: f64,
    kind: TimerKind,
}

struct PickerDriver {
    search: IconSearch,
    config: MockConfig,
    now: f64,
    next_seq: u64,
    timers: Vec<PickerTimer>,
}

impl PickerDriver {
    fn new(config: MockConfig) -> Self {
        Self {
            search: IconSearch::new(),
            config,
            now: 0.0,
            next_seq: 1,
            timers: Vec::new(),
        }
    }

    fn schedule(&mut self, delay: f64, kind: TimerKind) {
        let at = self.now + delay;
        let seq = self.next_seq;
        self.next_seq += 1;
        self.timers.push(PickerTimer { seq, at, kind });
    }

    fn flush_watcher(&mut self) {
        let visible = self.search.visible();
        let batch = self.search.want(&visible);
        if !batch.is_empty() {
            self.fetch_previews(batch);
        }
    }

    fn fetch_previews(&mut self, batch: Vec<String>) {
        let spec = self.config.previews.clone();
        let result = match &spec.fail {
            Some(error) => Err(error.clone()),
            None => {
                let mut drawn = IndexMap::new();
                for name in &batch {
                    if let Some(svg) = spec.svg.get(name) {
                        drawn.insert(name.clone(), svg.clone());
                    }
                }
                Ok(drawn)
            }
        };
        match spec.delay {
            Some(delay) if delay > 0.0 => {
                self.schedule(delay, TimerKind::Previews { batch, result });
            }
            _ => {
                self.search.finish_previews(&batch, result);
            }
        }
    }

    fn apply_search(
        &mut self,
        request: IconSearchRequest,
        result: &Result<IconSearchResult, String>,
    ) {
        let applied = self.search.finish_search(&request, result);
        if applied && result.is_ok() {
            self.flush_watcher();
        }
    }

    fn apply_browse(&mut self, request: IconSearchRequest, result: &Result<Vec<String>, String>) {
        match result {
            Ok(names) => {
                if self.search.finish_browse(&request, names) {
                    self.flush_watcher();
                }
            }
            Err(_) => {
                self.search.fail_request(request.version());
            }
        }
    }

    fn make_request(&mut self, request: IconSearchRequest) {
        match request.clone() {
            IconSearchRequest::Search { query, limit, .. } => {
                let spec = self.config.search.get(&query).cloned().unwrap_or_default();
                let mut value = if spec.value.is_some() {
                    search_result_from_json(spec.value.as_ref())
                } else {
                    IconSearchResult {
                        icons: Vec::new(),
                        total: 0.0,
                        collections: Value::Object(Map::new()),
                    }
                };
                let bound = max_slice(limit, value.icons.len());
                value.icons.truncate(bound);
                let result = match &spec.reject {
                    Some(error) => Err(error.clone()),
                    None => Ok(value),
                };
                match spec.delay {
                    Some(delay) if delay > 0.0 => {
                        self.schedule(delay, TimerKind::SearchAnswer { request, result })
                    }
                    _ => self.apply_search(request, &result),
                }
            }
            IconSearchRequest::Browse { prefix, .. } => {
                let spec = self.config.browse.get(&prefix).cloned().unwrap_or_default();
                let value = browse_from_json(spec.value.as_ref());
                let result = match &spec.reject {
                    Some(error) => Err(error.clone()),
                    None => Ok(value),
                };
                match spec.delay {
                    Some(delay) if delay > 0.0 => {
                        self.schedule(delay, TimerKind::BrowseAnswer { request, result })
                    }
                    _ => self.apply_browse(request, &result),
                }
            }
        }
    }

    fn apply_timer(&mut self, kind: TimerKind) {
        match kind {
            TimerKind::Debounce => {
                if let Some(request) = self.search.take_debounced_request() {
                    self.make_request(request);
                }
            }
            TimerKind::SearchAnswer { request, result } => self.apply_search(request, &result),
            TimerKind::BrowseAnswer { request, result } => self.apply_browse(request, &result),
            TimerKind::SetsAnswer(result) => self.search.finish_load_sets(&result),
            TimerKind::Previews { batch, result } => {
                self.search.finish_previews(&batch, result);
            }
        }
    }

    fn advance(&mut self, ms: f64) {
        let target = self.now + ms;
        loop {
            let mut best: Option<usize> = None;
            for (index, timer) in self.timers.iter().enumerate() {
                if timer.at <= target
                    && best.is_none_or(|current| {
                        let current = &self.timers[current];
                        timer.at < current.at || (timer.at == current.at && timer.seq < current.seq)
                    })
                {
                    best = Some(index);
                }
            }
            let Some(index) = best else {
                break;
            };
            let timer = self.timers.remove(index);
            self.now = timer.at;
            self.apply_timer(timer.kind);
        }
        self.now = target;
    }

    fn set_query(&mut self, value: &str) {
        if !self.search.set_query(value) {
            return;
        }
        // watchDebounced resets its timer on every query change.
        self.timers
            .retain(|timer| !matches!(timer.kind, TimerKind::Debounce));
        self.schedule(SEARCH_DEBOUNCE_MS, TimerKind::Debounce);
        if self.search.results.is_none() {
            // `invalidate` only clears results when nothing is loading; visible stays empty.
            let visible = self.search.visible();
            if visible.is_empty() {
                let _ = self.search.want(&visible);
            }
        }
    }

    fn set_set(&mut self, value: Option<&str>) {
        let had_results = self.search.results.is_some();
        if !self.search.set_set(value) {
            return;
        }
        if had_results && self.search.results.is_none() {
            self.flush_watcher();
        }
        if let Some(request) = self.search.begin_request() {
            self.make_request(request);
        }
    }

    fn load_sets(&mut self) {
        if !self.search.begin_load_sets() {
            return;
        }
        let spec = self.config.collections.clone();
        let value = parse_collections_value(spec.value.as_ref());
        let result = match &spec.reject {
            Some(error) => Err(error.clone()),
            None => Ok(value),
        };
        match spec.delay {
            Some(delay) if delay > 0.0 => {
                self.schedule(delay, TimerKind::SetsAnswer(result));
            }
            _ => self.search.finish_load_sets(&result),
        }
    }

    fn load_more(&mut self) {
        let more = self.search.has_more();
        self.search.load_more();
        if more {
            self.flush_watcher();
        }
    }

    fn want(&mut self, names: &[String]) {
        let batch = self.search.want(names);
        if !batch.is_empty() {
            self.fetch_previews(batch);
        }
    }

    fn read(&self, probes: &[String]) -> Json {
        let visible = self.search.visible();
        let results = self
            .search
            .results
            .as_ref()
            .map(|items| Json::Arr(items.iter().map(|name| s(name)).collect()))
            .unwrap_or(Json::Null);
        let _ = results;
        obj(vec![
            ("query", s(&self.search.query)),
            ("set", opt_str(self.search.set.as_deref())),
            ("found", Json::Num(self.search.found() as f64)),
            ("capped", Json::Bool(self.search.capped)),
            (
                "visible",
                Json::Arr(visible.iter().map(|name| s(name)).collect()),
            ),
            ("hasMore", Json::Bool(self.search.has_more())),
            ("loading", Json::Bool(self.search.loading)),
            ("failed", Json::Bool(self.search.failed)),
            (
                "sets",
                Json::Arr(self.search.sets.iter().map(collection_json).collect()),
            ),
            ("setsLoading", Json::Bool(self.search.sets_loading)),
            (
                "names",
                Json::Arr(
                    probes
                        .iter()
                        .map(|name| s(&self.search.set_name(name)))
                        .collect(),
                ),
            ),
            (
                "previews",
                Json::Arr(
                    self.search
                        .previews
                        .iter()
                        .map(|(name, svg)| Json::Arr(vec![s(name), s(svg)]))
                        .collect(),
                ),
            ),
        ])
    }
}

// ---------------------------------------------------------------------------------------------
// IconPicker.vue's view data

fn picker_view(input: &Map<String, Value>) -> Json {
    let mut search = IconSearch::new();
    search.query = str_value(input.get("query"));
    search.set = input
        .get("set")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let results = string_list(input.get("results"));
    let shown = input
        .get("shown")
        .and_then(Value::as_f64)
        .unwrap_or(PAGE_SIZE as f64);
    search.shown = js_slice_end(shown, results.len());
    search.results = Some(results);
    search.loading = input
        .get("loading")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    search.capped = input
        .get("capped")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    search.failed = input
        .get("failed")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    search.sets = parse_collections_value(input.get("sets"));
    for info in &search.sets {
        search
            .set_names
            .insert(info.prefix.clone(), info.name.clone());
    }
    if let Some(entries) = input.get("setNames").and_then(Value::as_array) {
        for entry in entries {
            if let Some(pair) = entry.as_array()
                && pair.len() == 2
            {
                search
                    .set_names
                    .insert(str_value(pair.first()), str_value(pair.get(1)));
            }
        }
    }
    let placed = string_list(input.get("placed"));
    let recent = string_list(input.get("recent"));
    let visible = search.visible();
    let items = picker_items(&search, &placed, &recent, &visible);
    let items_json = Json::Arr(
        items
            .iter()
            .map(|item| picker_item_json(&search, item))
            .collect(),
    );
    let summary = footer_summary_json(&footer_summary(&search));
    let details = match input.get("highlighted").and_then(Value::as_str) {
        Some(name) if !name.is_empty() => details_json(&search, name),
        _ => Json::Null,
    };
    let empty = empty_label_json(&empty_label(&search));
    obj(vec![
        ("items", items_json),
        ("summary", summary),
        ("details", details),
        ("emptyLabel", empty),
    ])
}

fn picker_item_json(search: &IconSearch, item: &PickerItem) -> Json {
    let group = match &item.group {
        None => Json::Null,
        Some(PickerGroup::IconsInFile) => obj(vec![("kind", s("iconsInFile"))]),
        Some(PickerGroup::RecentIcons) => obj(vec![("kind", s("recentIcons"))]),
        Some(PickerGroup::Set(name)) => obj(vec![("kind", s("set")), ("name", s(name))]),
    };
    obj(vec![
        ("value", s(&item.value)),
        ("label", s(&item.label)),
        ("description", Json::Str(search.set_name_units(&item.value))),
        ("group", group),
    ])
}

fn footer_summary_json(summary: &FooterSummary) -> Json {
    match summary {
        FooterSummary::Blank => obj(vec![("kind", s("blank"))]),
        FooterSummary::ResultCount(count) => obj(vec![
            ("kind", s("resultCount")),
            ("count", Json::Num(*count as f64)),
        ]),
        FooterSummary::ResultCountCapped(count) => obj(vec![
            ("kind", s("resultCountCapped")),
            ("count", Json::Num(*count as f64)),
        ]),
        FooterSummary::SetInfo {
            name,
            license,
            total,
        } => obj(vec![
            ("kind", s("setInfo")),
            ("name", s(name)),
            ("license", opt_str(license.as_deref())),
            ("total", Json::Num(*total)),
        ]),
        FooterSummary::SearchHint => obj(vec![("kind", s("hint"))]),
    }
}

fn details_json(search: &IconSearch, name: &str) -> Json {
    let details = highlight_details(search, name);
    obj(vec![
        ("setName", Json::Str(search.set_name_units(name))),
        ("license", opt_str(details.license.as_deref())),
    ])
}

fn empty_label_json(label: &EmptyLabel) -> Json {
    let kind = match label {
        EmptyLabel::SearchFailed => "failed",
        EmptyLabel::SearchingIcons => "searchingIcons",
        EmptyLabel::LoadingIcons => "loadingIcons",
        EmptyLabel::NoIconsFound => "noIconsFound",
        EmptyLabel::SearchHint => "hint",
    };
    obj(vec![("kind", s(kind))])
}

// ---------------------------------------------------------------------------------------------
// Icon section (`useIcon`)

fn color_json(color: &scene_graph::types::Color) -> Json {
    obj(vec![
        ("r", Json::Num(color.r)),
        ("g", Json::Num(color.g)),
        ("b", Json::Num(color.b)),
        ("a", Json::Num(color.a)),
    ])
}

fn icon_read(editor: &Editor, graph: &Graph, config: &MockConfig) -> R<Json> {
    let mut section = IconSection::new();
    let name = section.begin_watch(editor, graph);
    if let Some(current) = &name {
        let preview = if config.previews.fail.is_some() {
            None
        } else {
            config.previews.svg.get(current).cloned()
        };
        let sets = match &config.collections.reject {
            Some(_) => Vec::new(),
            None => parse_collections_value(config.collections.value.as_ref()),
        };
        section.finish_watch(current, editor, graph, preview, &sets);
    }
    let option_keys = section
        .option_controls
        .iter()
        .map(|option| s(option.key()))
        .collect();
    let options = Json::Obj(
        section
            .options
            .iter()
            .map(|(key, value)| (u(key), js_value::to_json(value)))
            .collect(),
    );
    Ok(obj(vec![
        (
            "frameId",
            section
                .frame_id
                .as_ref()
                .map_or(Json::Null, |id| Json::Str(id.0.clone())),
        ),
        ("name", opt_str(section.name.as_deref())),
        (
            "color",
            section.color.as_ref().map_or(Json::Null, color_json),
        ),
        ("preview", opt_str(section.preview.as_deref())),
        ("setName", opt_str(section.set_name.as_deref())),
        ("modified", Json::Bool(section.modified)),
        ("optionKeys", Json::Arr(option_keys)),
        ("options", options),
    ]))
}

// ---------------------------------------------------------------------------------------------
// Run the script

struct Runner {
    responses: Rc<Map<String, Value>>,
    counts: Rc<RefCell<HashMap<String, usize>>>,
    clients: HashMap<String, IconifyApiClient>,
    providers: HashMap<String, Box<dyn IconProvider>>,
    picker: Option<PickerDriver>,
    icon: Option<(Editor, Graph, MockConfig, u64)>,
}

impl Runner {
    fn fetch(&self) -> ScriptFetch {
        script_fetch(Rc::clone(&self.responses), Rc::clone(&self.counts))
    }

    fn run_op(&mut self, op: &Map<String, Value>) -> R<Json> {
        let name = str_value(op.get("op"));
        match name.as_str() {
            "client.create" => {
                let id = str_value(op.get("id"));
                let fetch = self.fetch();
                let client = match op.get("baseURL").and_then(Value::as_str) {
                    Some(base) => IconifyApiClient::with_base_url(Box::new(fetch), base),
                    None => IconifyApiClient::with_fetcher(Box::new(fetch)),
                };
                self.clients.insert(id, client);
                Ok(Json::Null)
            }
            "provider.create" => {
                let id = str_value(op.get("id"));
                let kind = str_value(op.get("kind"));
                if kind == "sets" {
                    let mut sources = Vec::new();
                    if let Some(specs) = op.get("sources").and_then(Value::as_array) {
                        for entry in specs {
                            let spec = entry.as_object();
                            let kind = str_value(spec.and_then(|e| e.get("kind")));
                            let provider = provider_from_kind(&kind, self.fetch())?;
                            let prefixes = string_list(spec.and_then(|e| e.get("prefixes")));
                            sources.push(IconSetSource { prefixes, provider });
                        }
                    }
                    let fallback_kind = op
                        .get("fallbackKind")
                        .and_then(Value::as_str)
                        .unwrap_or("iconify");
                    let fallback = provider_from_kind(fallback_kind, self.fetch())
                        .map_err(|_| format!("unknown provider kind \"{fallback_kind}\""))?;
                    let replaced = string_list(op.get("replaced"));
                    self.providers.insert(
                        id,
                        Box::new(IconSetsProvider::new(sources, fallback, replaced)),
                    );
                } else {
                    let provider = provider_from_kind(&kind, self.fetch())
                        .map_err(|_| format!("unknown provider kind \"{kind}\""))?;
                    self.providers.insert(id, provider);
                }
                Ok(Json::Null)
            }
            "client.collections" => {
                let id = str_value(op.get("id"));
                let client = self
                    .clients
                    .get_mut(&id)
                    .ok_or_else(|| format!("unknown client \"{id}\""))?;
                let list = client.collections()?;
                Ok(Json::Arr(list.iter().map(collection_json).collect()))
            }
            "client.collectionIcons" => {
                let id = str_value(op.get("id"));
                let prefix = str_value(op.get("prefix"));
                let client = self
                    .clients
                    .get_mut(&id)
                    .ok_or_else(|| format!("unknown client \"{id}\""))?;
                let names = client.collection_icons(&prefix)?;
                Ok(Json::Arr(names.iter().map(|n| s(n)).collect()))
            }
            "client.search" => {
                let id = str_value(op.get("id"));
                let query = str_value(op.get("query"));
                let options = search_options(op);
                let client = self
                    .clients
                    .get_mut(&id)
                    .ok_or_else(|| format!("unknown client \"{id}\""))?;
                let found = client.search(&query, &options)?;
                Ok(search_result_json(&found))
            }
            "provider.search" => {
                let id = str_value(op.get("id"));
                let query = str_value(op.get("query"));
                let options = search_options(op);
                let provider = self
                    .providers
                    .get_mut(&id)
                    .ok_or_else(|| format!("unknown provider \"{id}\""))?;
                let found = provider.search(&query, &options)?;
                Ok(search_result_json(&found))
            }
            "provider.icons" => {
                let id = str_value(op.get("id"));
                let names = string_list(op.get("names"));
                let size = num_value(op.get("size"), f64::NAN);
                let options = icon_options(op.get("options"))?;
                let provider = self
                    .providers
                    .get_mut(&id)
                    .ok_or_else(|| format!("unknown provider \"{id}\""))?;
                let found = provider.icons(&names, size, options.as_ref())?;
                Ok(Json::Arr(
                    found
                        .iter()
                        .map(|(key, value)| Json::Arr(vec![s(key), icon_json(value)]))
                        .collect(),
                ))
            }
            "provider.previews" => {
                let id = str_value(op.get("id"));
                let names = string_list(op.get("names"));
                let provider = self
                    .providers
                    .get_mut(&id)
                    .ok_or_else(|| format!("unknown provider \"{id}\""))?;
                let found = provider.previews(&names)?;
                Ok(Json::Arr(
                    found
                        .iter()
                        .map(|(key, value)| Json::Arr(vec![s(key), s(value)]))
                        .collect(),
                ))
            }
            "provider.collections" => {
                let id = str_value(op.get("id"));
                let provider = self
                    .providers
                    .get_mut(&id)
                    .ok_or_else(|| format!("unknown provider \"{id}\""))?;
                let list = provider.collections()?;
                Ok(Json::Arr(list.iter().map(collection_json).collect()))
            }
            "provider.browse" => {
                let id = str_value(op.get("id"));
                let prefix = str_value(op.get("prefix"));
                let provider = self
                    .providers
                    .get_mut(&id)
                    .ok_or_else(|| format!("unknown provider \"{id}\""))?;
                let names = provider.browse(&prefix)?;
                Ok(Json::Arr(names.iter().map(|n| s(n)).collect()))
            }
            "picker.create" => {
                let config = parse_mock_config(op.get("provider"));
                self.picker = Some(PickerDriver::new(config));
                Ok(Json::Null)
            }
            "picker.query" => {
                let value = str_value(op.get("value"));
                let Some(picker) = self.picker.as_mut() else {
                    return Err("no picker".to_owned());
                };
                picker.set_query(&value);
                Ok(Json::Null)
            }
            "picker.set" => {
                let value = op
                    .get("value")
                    .and_then(Value::as_str)
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned);
                let Some(picker) = self.picker.as_mut() else {
                    return Err("no picker".to_owned());
                };
                picker.set_set(value.as_deref());
                Ok(Json::Null)
            }
            "picker.advance" => {
                let ms = num_value(op.get("ms"), 0.0);
                let Some(picker) = self.picker.as_mut() else {
                    return Err("no picker".to_owned());
                };
                picker.advance(ms);
                Ok(Json::Null)
            }
            "picker.loadSets" => {
                let Some(picker) = self.picker.as_mut() else {
                    return Err("no picker".to_owned());
                };
                picker.load_sets();
                Ok(Json::Null)
            }
            "picker.loadMore" => {
                let Some(picker) = self.picker.as_mut() else {
                    return Err("no picker".to_owned());
                };
                picker.load_more();
                Ok(Json::Null)
            }
            "picker.want" => {
                let names = string_list(op.get("names"));
                let Some(picker) = self.picker.as_mut() else {
                    return Err("no picker".to_owned());
                };
                picker.want(&names);
                Ok(Json::Null)
            }
            "picker.read" => {
                let probes = string_list(op.get("names"));
                let Some(picker) = self.picker.as_ref() else {
                    return Err("no picker".to_owned());
                };
                Ok(picker.read(&probes))
            }
            "history.remember" => {
                let names = string_list(op.get("names"));
                let mut history = IconHistory::default();
                for name in names {
                    history.remember(&name);
                }
                Ok(Json::Arr(history.recent.iter().map(|n| s(n)).collect()))
            }
            "history.set" => {
                let value = str_value(op.get("value"));
                let history = IconHistory {
                    last_set: value,
                    ..IconHistory::default()
                };
                Ok(s(&history.last_set))
            }
            "pickerView" => {
                let input = op
                    .get("input")
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                Ok(picker_view(&input))
            }
            "icon.create" => {
                let config = parse_mock_config(op.get("provider"));
                let counter = Rc::new(RefCell::new(0_u64));
                let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_g: &Graph| {
                    let mut next = counter.borrow_mut();
                    *next += 1;
                    format!("0:{next}")
                }));
                let graph = Graph::new(ids)?;
                let editor = Editor::new(&graph)?;
                self.icon = Some((editor, graph, config, 0));
                Ok(Json::Null)
            }
            "icon.createNode" => {
                if self.icon.is_none() {
                    return Err("no icon run".to_owned());
                }
                let Some(Value::String(node_type)) = op.get("type") else {
                    return Err("\"type\" must be a string".to_owned());
                };
                if scene_graph::types::NodeType::from_units(&u(node_type)).is_none() {
                    return Err("unsupported node type".to_owned());
                }
                let node_type = node_type.clone();
                let parent = str_value(op.get("parent"));
                let patch_text = match op.get("overrides") {
                    None | Some(Value::Null) => "{}".to_owned(),
                    Some(Value::Object(entries)) => {
                        serde_json::to_string(entries).map_err(|error| error.to_string())?
                    }
                    Some(_) => return Err("\"overrides\" must be an object".to_owned()),
                };
                let overrides = decode_node_patch(&patch_text).map_err(|error| {
                    error
                        .strip_prefix("InvalidField: ")
                        .unwrap_or(&error)
                        .to_owned()
                })?;
                let parent_id = scene_graph::types::JsString(u(&parent));
                let Some((_, graph, _, _)) = self.icon.as_mut() else {
                    return Err("no icon run".to_owned());
                };
                if graph.node(&parent_id).is_none() {
                    return Err(format!("Parent \"{parent}\" does not exist"));
                }
                let id = graph.create_node(&node_type, &parent_id, &overrides)?;
                Ok(Json::Str(id.0))
            }
            "icon.select" => {
                let ids: Vec<scene_graph::types::JsString> = string_list(op.get("ids"))
                    .into_iter()
                    .map(|id| scene_graph::types::JsString(u(&id)))
                    .collect();
                let Some((editor, graph, _, _)) = self.icon.as_mut() else {
                    return Err("no icon run".to_owned());
                };
                editor.select(graph, &ids, false)?;
                Ok(Json::Null)
            }
            "icon.read" => {
                let Some((editor, graph, config, _)) = self.icon.as_ref() else {
                    return Err("no icon run".to_owned());
                };
                icon_read(editor, graph, config)
            }
            "icon.setColorPicking" => {
                let open = op.get("open").and_then(Value::as_bool).unwrap_or(false);
                Ok(obj(vec![("picking", Json::Bool(open))]))
            }
            other => Err(format!("unknown operation \"{other}\"")),
        }
    }
}

/// Port of `runAppIconsScript` (`driver.ts`).
pub async fn run_app_icons_script(script: String) -> Result<String, String> {
    let value: Value = match serde_json::from_str(&script) {
        Ok(value) => value,
        Err(_) => return Ok("{\"error\":\"script is not a JSON object\"}".to_owned()),
    };
    let Some(script) = value.as_object() else {
        return Ok("{\"error\":\"script is not a JSON object\"}".to_owned());
    };
    let responses = script
        .get("responses")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut runner = Runner {
        responses: Rc::new(responses),
        counts: Rc::new(RefCell::new(HashMap::new())),
        clients: HashMap::new(),
        providers: HashMap::new(),
        picker: None,
        icon: None,
    };
    let ops = script
        .get("ops")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut results = Vec::with_capacity(ops.len());
    for raw in &ops {
        let Some(op) = raw.as_object() else {
            results.push(obj(vec![("error", s("an operation must be an object"))]));
            continue;
        };
        match runner.run_op(op) {
            Ok(value) => results.push(obj(vec![("ok", value)])),
            Err(error) => {
                // The JS driver records `error.message`; JS built-in errors have no name prefix.
                let message = error.strip_prefix("TypeError: ").unwrap_or(&error);
                results.push(obj(vec![("error", s(message))]));
            }
        }
    }
    let out = obj(vec![("results", Json::Arr(results))]);
    Ok(stringify(&out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_remembers_newest_first() {
        let mut history = IconHistory::default();
        history.remember("lucide:home");
        history.remember("mdi:star");
        assert_eq!(
            history.recent,
            vec!["mdi:star".to_owned(), "lucide:home".to_owned()]
        );
    }
}
