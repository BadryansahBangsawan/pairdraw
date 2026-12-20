//! The Rust port of `rust/parity/app-clipboard/driver.ts`: the same JSON script ops over
//! `rust/shared/app-clipboard`, with fake editor/store/clipboard/OS/web seams.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use app_clipboard::{
    BuiltCode, ClipboardApp, ClipboardCommand, ClipboardHost, ClipboardPayload, CodeBuildError,
    CodeBuilder, CodePasteResult, FetchRequest, FetchResponse, FigmaFetcher, Flow,
    IMAGE_FETCH_TIMEOUT_MS, ImportPrompt, Json, NoticeLevel, NoticeSink, OsClipboard, PendingPaste,
    SystemClipboard, SystemClipboardKind, Thrown, Vector, WebCaptureInfo, WebCaptureRead,
    WebClipboardSupport, choose_clipboard_import, execute_clipboard_command,
    handle_clipboard_images_missing, handle_clipboard_pattern_sources_missing, is_code_paste_text,
    is_code_text, is_design_clipboard_html, is_layer_clipboard_html, is_layer_text,
    notify_clipboard_image_resolution, paste_code_text, paste_layer_text, paste_point,
    paste_text_or_layer, paste_web_clipboard_html, report_nothing_to_copy,
    resolve_figma_clipboard_images, resolve_system_clipboard,
};
use serde_json::{Map, Value, json};

fn jnum(value: f64) -> Value {
    if !value.is_finite() {
        return Value::Null;
    }
    if value == 0.0 {
        return json!(0);
    }
    if value.fract() == 0.0 && value >= i64::MIN as f64 && value <= i64::MAX as f64 {
        return json!(value as i64);
    }
    json!(value)
}

fn vec_json(vector: Vector) -> Value {
    let mut map = Map::new();
    map.insert("x".into(), jnum(vector.x));
    map.insert("y".into(), jnum(vector.y));
    Value::Object(map)
}

fn cursor_json(cursor: Option<Vector>) -> Value {
    cursor.map_or(Value::Null, vec_json)
}

fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n
            .as_f64()
            .is_some_and(|number| number != 0.0 && !number.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(_) | Value::Object(_)) => true,
    }
}

fn text(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn opt_cursor(value: Option<&Value>) -> Option<Vector> {
    value.filter(|v| !v.is_null()).and_then(Vector::from_json)
}

fn array_strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn number(value: Option<&Value>) -> f64 {
    value.and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn js_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => "null".to_owned(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::Array(items) => items.iter().map(js_string).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".to_owned(),
    }
}

fn thrown_from_spec(spec: &Value) -> Thrown {
    if spec.get("isError") == Some(&Value::Bool(false)) {
        let value = spec.get("value").cloned().unwrap_or(Value::Null);
        return Thrown::value(js_string(&value));
    }
    let message = match spec {
        Value::String(text) => text.clone(),
        Value::Object(_) => match spec.get("message") {
            Some(Value::String(message)) => message.clone(),
            _ => "[object Object]".to_owned(),
        },
        _ => js_string(spec),
    };
    Thrown::error(message)
}

fn normalize_report(value: Option<&Value>) -> Value {
    let object = value.map(|v| match v {
        Value::Object(map) => map.clone(),
        _ => Map::new(),
    });
    let object = object.unwrap_or_default();
    let mut out = Map::new();
    for (key, fallback) in [
        ("placeholders", 0.0),
        ("componentsAsFrames", 0.0),
        ("droppedProps", 0.0),
        ("approximations", 0.0),
        ("imagesAsPlaceholders", 0.0),
        ("layers", 1.0),
        ("variantsStripped", 0.0),
        ("tokensBound", 0.0),
        ("tokensAmbiguous", 0.0),
    ] {
        let number = object
            .get(key)
            .and_then(Value::as_f64)
            .filter(|n| n.is_finite())
            .unwrap_or(fallback);
        out.insert(key.to_owned(), jnum(number));
    }
    Value::Object(out)
}

fn u8_bytes(value: Option<&Value>) -> Vec<u8> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|item| {
                    let number = item.as_f64().filter(|n| n.is_finite()).unwrap_or(0.0);
                    (number.trunc() as i64).rem_euclid(256) as u8
                })
                .collect()
        })
        .unwrap_or_default()
}

fn level_name(level: NoticeLevel) -> &'static str {
    match level {
        NoticeLevel::Info => "info",
        NoticeLevel::Warning => "warning",
        NoticeLevel::Error => "error",
    }
}

fn notices_json(notices: &[app_clipboard::Notice]) -> Value {
    Value::Array(
        notices
            .iter()
            .map(|notice| {
                let mut map = Map::new();
                map.insert("level".into(), json!(level_name(notice.level)));
                map.insert("message".into(), json!(notice.message_en()));
                Value::Object(map)
            })
            .collect(),
    )
}

fn empty_plan() -> Value {
    json!({"collections": [], "styles": []})
}

fn prompt_json(prompt: &ImportPrompt) -> Value {
    let mut map = Map::new();
    map.insert("id".into(), json!(prompt.id));
    map.insert("plan".into(), prompt.plan.clone());
    Value::Object(map)
}

// --- fake host ---------------------------------------------------------------------------------

struct FakeHost {
    calls: Rc<RefCell<Vec<Value>>>,
    cfg: Value,
    selected: Vec<String>,
    center: Vector,
    pan_x: f64,
    pan_y: f64,
    zoom: f64,
    plan: Value,
}

impl FakeHost {
    fn new(cfg: &Value, calls: Rc<RefCell<Vec<Value>>>) -> Self {
        let center = cfg.get("center");
        Self {
            calls,
            cfg: cfg.clone(),
            selected: array_strings(cfg.get("selectedIds")),
            center: Vector {
                x: center
                    .and_then(|c| c.get("x"))
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0),
                y: center
                    .and_then(|c| c.get("y"))
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0),
            },
            pan_x: cfg.get("panX").and_then(Value::as_f64).unwrap_or(0.0),
            pan_y: cfg.get("panY").and_then(Value::as_f64).unwrap_or(0.0),
            zoom: cfg.get("zoom").and_then(Value::as_f64).unwrap_or(1.0),
            plan: cfg.get("plan").cloned().unwrap_or_else(empty_plan),
        }
    }

    fn push(&self, call: Value) {
        self.calls.borrow_mut().push(call);
    }

    fn maybe_throw(&self, name: &str) -> Result<(), Thrown> {
        let errors = self.cfg.get("errors");
        if let Some(spec) = errors.and_then(|e| e.get(name))
            && truthy(Some(spec))
        {
            return Err(thrown_from_spec(spec));
        }
        Ok(())
    }

    fn result_bool(&self, key: &str) -> bool {
        truthy(self.cfg.get(key))
    }
}

impl ClipboardHost for FakeHost {
    fn selected_ids(&self) -> Vec<String> {
        self.selected.clone()
    }

    fn set_selected_ids(&mut self, ids: &[String]) {
        self.selected = ids.to_vec();
    }

    fn viewport_center(&self) -> Vector {
        self.center
    }

    fn viewport_transform(&self) -> (f64, f64, f64) {
        (self.pan_x, self.pan_y, self.zoom)
    }

    fn plan_clipboard_import(&self, _snapshot: &Json) -> Result<Json, Thrown> {
        Ok(self.plan.clone())
    }

    fn paste_from_html(
        &mut self,
        html: &str,
        cursor: Option<Vector>,
        options: &Json,
    ) -> Result<(), Thrown> {
        self.push(Value::Array(vec![
            json!("pasteFromHTML"),
            json!(html),
            cursor_json(cursor),
            options.clone(),
        ]));
        self.maybe_throw("pasteFromHTML")
    }

    fn paste_snapshot(
        &mut self,
        snapshot: &Json,
        cursor: Option<Vector>,
        options: &Json,
    ) -> Result<(), Thrown> {
        self.push(Value::Array(vec![
            json!("pasteSnapshot"),
            snapshot.clone(),
            cursor_json(cursor),
            options.clone(),
        ]));
        self.maybe_throw("pasteSnapshot")
    }

    fn paste_plain_text(
        &mut self,
        text_value: &str,
        cx: Option<f64>,
        cy: Option<f64>,
    ) -> Result<bool, Thrown> {
        self.push(Value::Array(vec![
            json!("pastePlainText"),
            json!(text_value),
            cx.map_or(Value::Null, jnum),
            cy.map_or(Value::Null, jnum),
        ]));
        self.maybe_throw("pastePlainText")?;
        Ok(self.result_bool("pastePlainText"))
    }

    fn paste_svg(&mut self, markup: &str, x: f64, y: f64) -> Result<bool, Thrown> {
        self.push(Value::Array(vec![
            json!("pasteSVG"),
            json!(markup),
            jnum(x),
            jnum(y),
        ]));
        self.maybe_throw("pasteSVG")?;
        Ok(self.result_bool("pasteSVG"))
    }

    fn paste_mermaid(&mut self, text_value: &str, x: f64, y: f64) -> Result<bool, Thrown> {
        self.push(Value::Array(vec![
            json!("pasteMermaid"),
            json!(text_value),
            jnum(x),
            jnum(y),
        ]));
        self.maybe_throw("pasteMermaid")?;
        Ok(self.result_bool("pasteMermaid"))
    }

    fn paste_code(
        &mut self,
        graph: &Json,
        report: &Json,
        at: Vector,
    ) -> Result<CodePasteResult, Thrown> {
        self.push(Value::Array(vec![
            json!("pasteCode"),
            graph.clone(),
            report.clone(),
            vec_json(at),
        ]));
        self.maybe_throw("pasteCode")?;
        let config = self.cfg.get("pasteCode");
        let ids = array_strings(config.and_then(|c| c.get("ids")));
        let returned_report = match config
            .and_then(|c| c.get("report"))
            .filter(|v| !v.is_null())
        {
            Some(value) => normalize_report(Some(value)),
            None => report.clone(),
        };
        Ok(CodePasteResult {
            ids,
            report: returned_report,
        })
    }

    fn paste_styled_document(
        &mut self,
        styled: &Json,
        cursor: Option<Vector>,
        name: Option<&str>,
    ) -> Result<Vec<String>, Thrown> {
        self.push(Value::Array(vec![
            json!("pasteStyledDocument"),
            styled.clone(),
            cursor_json(cursor),
            name.map_or(Value::Null, |title| json!({"name": title})),
        ]));
        self.maybe_throw("pasteStyledDocument")?;
        Ok(array_strings(
            self.cfg.get("pasteStyled").and_then(|c| c.get("ids")),
        ))
    }

    fn paste_properties_from_snapshot(&mut self, snapshot: &Json) -> Result<(), Thrown> {
        self.push(Value::Array(vec![
            json!("pastePropertiesFromSnapshot"),
            snapshot.clone(),
        ]));
        self.maybe_throw("pastePropertiesFromSnapshot")
    }

    fn paste_properties_from_html(&mut self, html: &str) -> Result<(), Thrown> {
        self.push(Value::Array(vec![
            json!("pastePropertiesFromHTML"),
            json!(html),
        ]));
        self.maybe_throw("pastePropertiesFromHTML")
    }

    fn prepare_copy(&mut self, options: Option<&Json>) -> Result<Json, Thrown> {
        self.push(Value::Array(vec![
            json!("prepareCopy"),
            options.cloned().unwrap_or(Value::Null),
        ]));
        self.maybe_throw("prepareCopy")?;
        Ok(self
            .cfg
            .get("prepareCopy")
            .cloned()
            .unwrap_or_else(|| json!({"html": "", "plainText": ""})))
    }

    fn render_export_image(
        &mut self,
        ids: &[String],
        scale: f64,
        format: &str,
    ) -> Result<Option<Vec<u8>>, Thrown> {
        self.push(Value::Array(vec![
            json!("renderExportImage"),
            Value::Array(ids.iter().map(|id| json!(id)).collect()),
            jnum(scale),
            json!(format),
        ]));
        self.maybe_throw("renderExportImage")?;
        let Some(config) = self
            .cfg
            .get("renderExportImage")
            .filter(|v| truthy(Some(v)))
        else {
            return Ok(None);
        };
        if config.get("kind").and_then(Value::as_str) == Some("bytes") {
            return Ok(Some(u8_bytes(config.get("bytes"))));
        }
        Ok(None)
    }

    fn delete_selected(&mut self) {
        self.push(Value::Array(vec![json!("deleteSelected")]));
        self.selected = array_strings(self.cfg.get("afterDeleteSelection"));
    }

    fn replaceable_instance_layers(&self, ids: &[String]) -> Vec<String> {
        self.push(Value::Array(vec![
            json!("replaceableInstanceLayers"),
            Value::Array(ids.iter().map(|id| json!(id)).collect()),
        ]));
        array_strings(self.cfg.get("replaceable"))
    }
}

// --- fake system clipboard for executeClipboardCommand -----------------------------------------

struct FakeSystemClipboard {
    cfg: Value,
    calls: Rc<RefCell<Vec<Value>>>,
}

impl SystemClipboard for FakeSystemClipboard {
    fn copy(
        &mut self,
        host: &mut dyn ClipboardHost,
        _notices: &mut dyn NoticeSink,
        _options: Option<&Json>,
    ) -> Result<bool, Thrown> {
        self.calls
            .borrow_mut()
            .push(Value::Array(vec![json!("copy"), Value::Null]));
        if let Some(spec) = self.cfg.get("copyError").filter(|v| truthy(Some(v))) {
            return Err(thrown_from_spec(spec));
        }
        if let Some(selection) = self.cfg.get("afterCopySelection") {
            let ids = array_strings(Some(selection));
            host.set_selected_ids(&ids);
        }
        Ok(truthy(self.cfg.get("copy")))
    }

    fn paste(
        &mut self,
        _host: &mut dyn ClipboardHost,
        _notices: &mut dyn NoticeSink,
        cursor: Option<Vector>,
    ) -> Result<Flow<bool>, Thrown> {
        self.calls
            .borrow_mut()
            .push(Value::Array(vec![json!("paste"), cursor_json(cursor)]));
        if let Some(spec) = self.cfg.get("pasteError").filter(|v| truthy(Some(v))) {
            return Err(thrown_from_spec(spec));
        }
        Ok(Flow::Done(truthy(self.cfg.get("paste"))))
    }
}

// --- fake OS clipboard -------------------------------------------------------------------------

struct FakeOs {
    reads: VecDeque<Value>,
    write_html_error: Option<Value>,
    write_text_error: Option<Value>,
    write_image_error: Option<Value>,
    calls: Rc<RefCell<Vec<Value>>>,
}

impl FakeOs {
    fn new(cfg: &Value, calls: Rc<RefCell<Vec<Value>>>) -> Self {
        Self {
            reads: cfg
                .get("reads")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .into(),
            write_html_error: cfg
                .get("writeHtmlError")
                .filter(|v| truthy(Some(v)))
                .cloned(),
            write_text_error: cfg
                .get("writeTextError")
                .filter(|v| truthy(Some(v)))
                .cloned(),
            write_image_error: cfg
                .get("writeImageError")
                .filter(|v| truthy(Some(v)))
                .cloned(),
            calls,
        }
    }

    fn push(&self, call: Value) {
        self.calls.borrow_mut().push(call);
    }
}

impl OsClipboard for FakeOs {
    fn write_html(&mut self, html: &str, plain_text: &str) -> Result<(), Thrown> {
        self.push(Value::Array(vec![
            json!("writeHtml"),
            json!(html),
            json!(plain_text),
        ]));
        if let Some(spec) = &self.write_html_error {
            return Err(thrown_from_spec(spec));
        }
        Ok(())
    }

    fn write_text(&mut self, text_value: &str) -> Result<(), Thrown> {
        self.push(Value::Array(vec![json!("writeText"), json!(text_value)]));
        if let Some(spec) = &self.write_text_error {
            return Err(thrown_from_spec(spec));
        }
        Ok(())
    }

    fn write_image(&mut self, png: &[u8]) -> Result<(), Thrown> {
        self.push(Value::Array(vec![
            json!("writeImage"),
            Value::Array(png.iter().map(|b| json!(b)).collect()),
        ]));
        if let Some(spec) = &self.write_image_error {
            return Err(thrown_from_spec(spec));
        }
        Ok(())
    }

    fn read_text(&mut self) -> Result<Option<String>, Thrown> {
        self.push(Value::Array(vec![json!("readText")]));
        let Some(next) = self.reads.pop_front() else {
            return Ok(None);
        };
        if let Some(spec) = next.get("error") {
            return Err(thrown_from_spec(spec));
        }
        Ok(next.get("value").and_then(Value::as_str).map(str::to_owned))
    }
}

// --- fake web capture support ------------------------------------------------------------------

struct FakeWeb {
    seam: Value,
}

impl WebClipboardSupport for FakeWeb {
    fn read_capture(&mut self, _html: &str) -> Result<WebCaptureRead, Thrown> {
        let Some(read) = self.seam.get("read") else {
            return Ok(WebCaptureRead::None);
        };
        match read.get("kind").and_then(Value::as_str) {
            Some("none") => Ok(WebCaptureRead::None),
            Some("invalid") => Ok(WebCaptureRead::Invalid),
            Some("tooLarge") => Ok(WebCaptureRead::TooLarge),
            Some("unsupportedVersion") => Ok(WebCaptureRead::UnsupportedVersion),
            Some("capture") => Ok(WebCaptureRead::Capture(WebCaptureInfo {
                title: text(read.get("title")),
                truncated: truthy(read.get("truncated")),
                document: read.get("document").cloned().unwrap_or(Value::Null),
            })),
            Some("error") => Err(thrown_from_spec(read.get("error").unwrap_or(&Value::Null))),
            _ => Ok(WebCaptureRead::None),
        }
    }

    fn style_html(&mut self, _html: &str) -> Result<Option<Json>, Thrown> {
        let Some(style) = self.seam.get("style") else {
            return Ok(None);
        };
        match style.get("kind").and_then(Value::as_str) {
            Some("document") => Ok(Some(style.get("document").cloned().unwrap_or(Value::Null))),
            Some("error") => Err(thrown_from_spec(style.get("error").unwrap_or(&Value::Null))),
            _ => Ok(None),
        }
    }
}

// --- fake code builder -------------------------------------------------------------------------

struct FakeBuilder {
    cfg: Value,
    builds: Rc<RefCell<Vec<Value>>>,
}

impl CodeBuilder for FakeBuilder {
    fn build(&mut self, code: &str, kind: &str) -> Result<BuiltCode, CodeBuildError> {
        self.builds
            .borrow_mut()
            .push(Value::Array(vec![json!(code), json!(kind)]));
        if truthy(self.cfg.get("tooLarge")) {
            return Err(CodeBuildError::TooLarge);
        }
        if self.cfg.get("error").is_some_and(|v| truthy(Some(v))) {
            return Err(CodeBuildError::Other);
        }
        let graph_tag = self
            .cfg
            .get("graphTag")
            .and_then(Value::as_str)
            .unwrap_or("built");
        let graph = json!({"tag": graph_tag});
        let first_page_children = if truthy(self.cfg.get("noPages")) {
            Vec::new()
        } else if self.cfg.get("firstPageChildren").is_some() {
            array_strings(self.cfg.get("firstPageChildren"))
        } else {
            vec!["layer".to_owned()]
        };
        let report = normalize_report(self.cfg.get("report"));
        Ok(BuiltCode {
            graph,
            report,
            first_page_children,
        })
    }
}

// --- fake figma fetcher ------------------------------------------------------------------------

struct PortFetcher {
    responses: Vec<Value>,
    index: usize,
    calls: Vec<Value>,
}

impl FigmaFetcher for PortFetcher {
    fn fetch(&mut self, request: FetchRequest) -> Result<FetchResponse, Thrown> {
        let headers = if request.headers.is_empty() {
            Value::Null
        } else {
            let mut map = Map::new();
            for (name, value) in &request.headers {
                map.insert(name.clone(), Value::String(value.clone()));
            }
            Value::Object(map)
        };
        let mut call = Map::new();
        call.insert("url".into(), json!(request.url));
        call.insert(
            "method".into(),
            request.method.clone().map_or(Value::Null, Value::String),
        );
        call.insert("headers".into(), headers);
        call.insert(
            "body".into(),
            request.body.clone().map_or(Value::Null, Value::String),
        );
        call.insert("hasSignal".into(), Value::Bool(true));
        self.calls.push(Value::Object(call));
        let Some(next) = self.responses.get(self.index).cloned() else {
            return Err(Thrown::error("unexpected fetch"));
        };
        if !truthy(Some(&next)) {
            return Err(Thrown::error("unexpected fetch"));
        }
        self.index += 1;
        if let Some(spec) = next.get("throws").filter(|v| !v.is_null()) {
            return Err(thrown_from_spec(spec));
        }
        if let Some(spec) = next.get("error").filter(|v| !v.is_null()) {
            return Err(thrown_from_spec(spec));
        }
        let status = next
            .get("status")
            .and_then(Value::as_i64)
            .filter(|n| *n >= 0)
            .and_then(|n| u16::try_from(n).ok())
            .unwrap_or(200);
        let ok = next
            .get("ok")
            .and_then(Value::as_bool)
            .unwrap_or((200..300).contains(&status));
        let json_result = if let Some(json_error) = next.get("jsonError").filter(|v| !v.is_null()) {
            Err(Thrown::error(match json_error {
                Value::String(message) => message.clone(),
                other => js_string(other),
            }))
        } else {
            Ok(next.get("json").cloned().unwrap_or(Value::Null))
        };
        let bytes = u8_bytes(next.get("bytes"));
        Ok(FetchResponse {
            ok,
            status,
            json: json_result,
            array_buffer: Ok(bytes),
        })
    }
}

// --- script state ------------------------------------------------------------------------------

struct PromptEntry {
    index: usize,
    settled: Option<Value>,
}

struct PortState {
    app: ClipboardApp,
    pending: Vec<PromptEntry>,
    active_explicit: Option<usize>,
}

impl PortState {
    fn new() -> Self {
        Self {
            app: ClipboardApp::new(),
            pending: Vec::new(),
            active_explicit: None,
        }
    }

    fn prompt_json(&self) -> Value {
        self.app.prompts.prompt().map_or(Value::Null, prompt_json)
    }

    fn pending_json(&self) -> Value {
        Value::Array(
            self.pending
                .iter()
                .map(|entry| match &entry.settled {
                    Some(answer) => {
                        let mut map = Map::new();
                        map.insert("index".into(), json!(entry.index));
                        map.insert("answer".into(), answer.clone());
                        Value::Object(map)
                    }
                    None => {
                        let mut map = Map::new();
                        map.insert("index".into(), json!(entry.index));
                        map.insert("pending".into(), Value::Bool(true));
                        Value::Object(map)
                    }
                })
                .collect(),
        )
    }

    fn prompt_state_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("prompt".into(), self.prompt_json());
        map.insert("pending".into(), self.pending_json());
        Value::Object(map)
    }

    fn settle_active(&mut self, answer: Value) {
        if let Some(index) = self.active_explicit.take()
            && let Some(entry) = self.pending.get_mut(index)
        {
            entry.settled = Some(answer);
        }
    }

    fn prompt_request(&mut self, plan: Value) -> Value {
        let (_, cancelled) = self.app.prompts.request(plan);
        if cancelled.is_some() {
            self.settle_active(Value::Null);
        }
        let index = self.pending.len();
        self.pending.push(PromptEntry {
            index,
            settled: None,
        });
        self.active_explicit = Some(index);
        self.prompt_state_json()
    }

    fn prompt_answer(&mut self, choice: Value) -> Value {
        let option = if choice.is_null() {
            None
        } else {
            Some(choice.clone())
        };
        if self.app.prompts.answer(option).is_some() {
            self.settle_active(choice);
        }
        self.prompt_state_json()
    }
}

fn choice_option(value: &Value) -> Option<Json> {
    if value.is_null() {
        None
    } else {
        Some(value.clone())
    }
}

/// Handles a flow that paused on the import question for a call op.
fn answer_or_pause(
    state: &mut PortState,
    host: &mut FakeHost,
    op: &Value,
    prompt: ImportPrompt,
    pending: Box<PendingPaste>,
    had_prompt: bool,
) -> Result<(bool, Value), String> {
    if had_prompt {
        state.settle_active(Value::Null);
    }
    let asked = prompt_json(&prompt);
    if let Some(answer) = op.get("promptAnswer") {
        let choice = choice_option(answer);
        state.app.prompts.answer(choice.clone());
        state
            .app
            .resume(host, &pending, choice)
            .map_err(|t| t.message)?;
        Ok((false, asked))
    } else {
        Ok((true, asked))
    }
}

fn run_call(op: &Value, state: &mut PortState) -> Result<Value, String> {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let os_calls = Rc::new(RefCell::new(Vec::new()));
    let builds = Rc::new(RefCell::new(Vec::new()));
    let host_cfg = op.get("host").cloned().unwrap_or_else(|| json!({}));
    let mut host = FakeHost::new(&host_cfg, calls.clone());
    let os_cfg = op.get("plugin").cloned().unwrap_or_else(|| json!({}));
    let mut os = FakeOs::new(&os_cfg, os_calls.clone());
    let mut builder = FakeBuilder {
        cfg: op.get("build").cloned().unwrap_or_else(|| json!({})),
        builds: builds.clone(),
    };
    let seam = op
        .get("webSeam")
        .cloned()
        .unwrap_or_else(|| json!({"read": {"kind": "none"}, "style": {"kind": "none"}}));
    let mut web = FakeWeb { seam };
    let mut notices: Vec<app_clipboard::Notice> = Vec::new();
    let method = text(op.get("method"));
    let mut result = Value::Null;
    let mut prompt = Value::Null;

    match method.as_str() {
        "reportNothingToCopy" => report_nothing_to_copy(&mut notices),
        "notifyClipboardImageResolution" => {
            notify_clipboard_image_resolution(
                &mut notices,
                number(op.get("total")),
                number(op.get("missing")),
                truthy(op.get("fetchAttempted")),
            );
        }
        "bindClipboardNotifications" => {
            for event in op
                .get("events")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
            {
                let name = text(event.get("event"));
                let payload = event.get("payload").cloned().unwrap_or(Value::Null);
                if name == "clipboard:images-missing" {
                    handle_clipboard_images_missing(&mut notices, &payload);
                } else if name == "clipboard:pattern-sources-missing" {
                    handle_clipboard_pattern_sources_missing(&mut notices, &payload);
                }
            }
            result = Value::Array(vec![
                json!("clipboard:images-missing"),
                json!("clipboard:pattern-sources-missing"),
            ]);
        }
        "readClipboardHTML" => {
            result = state
                .app
                .read_clipboard_html(&mut os)
                .map_or(Value::Null, Value::String);
        }
        "readClipboardText" => {
            result = state
                .app
                .read_clipboard_text(&mut os)
                .map_or(Value::Null, Value::String);
        }
        "pasteClipboardHTML" => {
            let options = op.get("options").cloned().unwrap_or_else(|| json!({}));
            let cursor = opt_cursor(op.get("cursorPos"));
            let html = text(op.get("html"));
            let had_prompt = state.app.prompts.prompt().is_some();
            let flow = state
                .app
                .paste_clipboard_html(&mut host, &mut web, &mut notices, &html, cursor, &options)
                .map_err(|t| t.message)?;
            match flow {
                Flow::Done(()) => {}
                Flow::NeedsImport {
                    prompt: asked,
                    pending,
                } => {
                    let (paused, asked_json) =
                        answer_or_pause(state, &mut host, op, asked, pending, had_prompt)?;
                    prompt = asked_json;
                    if paused {
                        result = json!("paused");
                    }
                }
            }
        }
        "pasteLayerText" | "pasteTextOrLayer" | "pasteCodeText" => {
            let text_value = text(op.get("text"));
            let cursor = opt_cursor(op.get("cursorPos"));
            let force = truthy(op.get("force"));
            let pasted = match method.as_str() {
                "pasteLayerText" => paste_layer_text(
                    &mut host,
                    &mut builder,
                    &mut notices,
                    &text_value,
                    cursor,
                    force,
                ),
                "pasteTextOrLayer" => paste_text_or_layer(
                    &mut host,
                    &mut builder,
                    &mut notices,
                    &text_value,
                    cursor,
                    force,
                ),
                _ => paste_code_text(
                    &mut host,
                    &mut builder,
                    &mut notices,
                    &text_value,
                    cursor,
                    force,
                ),
            }
            .map_err(|t| t.message)?;
            result = Value::Bool(pasted);
        }
        "pastePoint" => {
            let cursor = opt_cursor(op.get("cursorPos"));
            result = vec_json(paste_point(&host, cursor));
        }
        "pasteWebClipboardHTML" => {
            let html = text(op.get("html"));
            let cursor = opt_cursor(op.get("cursorPos"));
            result = Value::Bool(paste_web_clipboard_html(
                &mut host,
                &mut web,
                &mut notices,
                &html,
                cursor,
            ));
        }
        "copyLayersAsPNG" => {
            let ids = array_strings(op.get("ids"));
            state
                .app
                .copy_layers_as_png(&mut host, &mut notices, &mut os, &ids)
                .map_err(|t| t.message)?;
        }
        "copySelectionAsPNG" => {
            state
                .app
                .copy_selection_as_png(&mut host, &mut notices, &mut os)
                .map_err(|t| t.message)?;
        }
        "copyText" => {
            state
                .app
                .copy_text(
                    &mut os,
                    &mut notices,
                    &text(op.get("text")),
                    &text(op.get("label")),
                )
                .map_err(|t| t.message)?;
        }
        "copyPendingText" => {
            let raw_spec = op.get("textResult").cloned().unwrap_or(Value::Null);
            let spec = raw_spec.clone();
            let text_result = if truthy(spec.get("ok")) {
                Ok(text(spec.get("value")))
            } else if spec.get("isError") == Some(&Value::Bool(false)) {
                Err(Thrown::value(js_string(
                    spec.get("value").unwrap_or(&Value::Null),
                )))
            } else {
                let message = match spec.get("message") {
                    Some(Value::String(message)) => message.clone(),
                    _ if raw_spec.is_null() => "rejected".to_owned(),
                    _ if raw_spec.is_object() => "[object Object]".to_owned(),
                    _ => js_string(&raw_spec),
                };
                Err(Thrown::error(message))
            };
            state
                .app
                .copy_pending_text(&mut os, &mut notices, text_result, &text(op.get("label")))
                .map_err(|t| t.message)?;
        }
        "tauriClipboardCopy" => {
            let options = op.get("options").cloned().filter(|v| !v.is_null());
            result = Value::Bool(state.app.copy(
                &mut host,
                &mut notices,
                options.as_ref(),
                &mut os,
            ));
        }
        "tauriClipboardPaste" => {
            let cursor = opt_cursor(op.get("cursorPos"));
            let had_prompt = state.app.prompts.prompt().is_some();
            let flow = state.app.paste(
                &mut host,
                &mut notices,
                cursor,
                &mut os,
                &mut web,
                &mut builder,
            );
            match flow {
                Flow::Done(pasted) => result = Value::Bool(pasted),
                Flow::NeedsImport {
                    prompt: asked,
                    pending,
                } => {
                    let (paused, asked_json) =
                        answer_or_pause(state, &mut host, op, asked, pending, had_prompt)?;
                    prompt = asked_json;
                    result = if paused {
                        json!("paused")
                    } else {
                        Value::Bool(true)
                    };
                }
            }
        }
        "copySelectionProperties" => {
            state.app.copy_properties(&mut host, &mut notices, &mut os);
        }
        "pasteClipboardProperties" => {
            state.app.paste_properties(&mut host, &mut notices, &mut os);
        }
        "pasteClipboardToReplace" => {
            let had_prompt = state.app.prompts.prompt().is_some();
            let flow = state
                .app
                .paste_to_replace(&mut host, &mut web, &mut notices, &mut os);
            match flow {
                Flow::Done(()) => {}
                Flow::NeedsImport {
                    prompt: asked,
                    pending,
                } => {
                    let (paused, asked_json) =
                        answer_or_pause(state, &mut host, op, asked, pending, had_prompt)?;
                    prompt = asked_json;
                    if paused {
                        result = json!("paused");
                    }
                }
            }
        }
        "pasteClipboardToReplaceInInstance" => {
            let had_prompt = state.app.prompts.prompt().is_some();
            let flow =
                state
                    .app
                    .paste_to_replace_in_instance(&mut host, &mut web, &mut notices, &mut os);
            match flow {
                Flow::Done(()) => {}
                Flow::NeedsImport {
                    prompt: asked,
                    pending,
                } => {
                    let (paused, asked_json) =
                        answer_or_pause(state, &mut host, op, asked, pending, had_prompt)?;
                    prompt = asked_json;
                    if paused {
                        result = json!("paused");
                    }
                }
            }
        }
        "executeClipboardCommand" => {
            let command = match text(op.get("command")).as_str() {
                "copy" => ClipboardCommand::Copy,
                "cut" => ClipboardCommand::Cut,
                _ => ClipboardCommand::Paste,
            };
            let cursor = opt_cursor(op.get("cursorPos"));
            let clip_cfg = op.get("clipboard").cloned().unwrap_or_else(|| json!({}));
            let mut clipboard = FakeSystemClipboard {
                cfg: clip_cfg,
                calls: calls.clone(),
            };
            let flow =
                execute_clipboard_command(&mut host, &mut notices, command, cursor, &mut clipboard)
                    .map_err(|t| t.message)?;
            result = Value::Bool(match flow {
                Flow::Done(value) => value,
                Flow::NeedsImport { .. } => false,
            });
        }
        "resolveSystemClipboard" => {
            result = json!(match resolve_system_clipboard(truthy(op.get("tauri"))) {
                SystemClipboardKind::Tauri => "tauri",
                SystemClipboardKind::Browser => "browser",
            });
        }
        other => return Err(format!("unknown method {other}")),
    }

    let calls_value = Value::Array(calls.borrow().clone());
    let builds_value = Value::Array(builds.borrow().clone());
    let plugin_value = Value::Array(os_calls.borrow().clone());
    let mut out = Map::new();
    out.insert("result".into(), result);
    out.insert("prompt".into(), prompt);
    out.insert("calls".into(), calls_value);
    out.insert("notices".into(), notices_json(&notices));
    out.insert("builds".into(), builds_value);
    out.insert("pluginCalls".into(), plugin_value);
    Ok(Value::Object(out))
}

fn run_figma_images(op: &Value) -> Result<Value, String> {
    let file_key = text(op.get("fileKey"));
    let hashes = array_strings(op.get("hashes"));
    let timeout = op
        .get("timeoutMs")
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(IMAGE_FETCH_TIMEOUT_MS);
    let mut fetcher = PortFetcher {
        responses: op
            .get("responses")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        index: 0,
        calls: Vec::new(),
    };
    let images = resolve_figma_clipboard_images(&file_key, &hashes, &mut fetcher, timeout)
        .map_err(|t| t.message)?;
    let images_value = Value::Array(
        images
            .into_iter()
            .map(|(hash, bytes)| {
                Value::Array(vec![
                    Value::String(hash),
                    Value::Array(bytes.iter().map(|b| json!(b)).collect()),
                ])
            })
            .collect(),
    );
    let mut out = Map::new();
    out.insert("images".into(), images_value);
    out.insert("calls".into(), Value::Array(fetcher.calls));
    Ok(Value::Object(out))
}

fn run_choose_import(op: &Value, state: &mut PortState) -> Result<Value, String> {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let host_cfg = json!({
        "plan": op.get("plan").cloned().unwrap_or_else(empty_plan),
    });
    let host = FakeHost::new(&host_cfg, calls);
    let snapshot = op.get("snapshot").cloned().unwrap_or(Value::Null);
    let had_prompt = state.app.prompts.prompt().is_some();
    let decision =
        choose_clipboard_import(&host, &snapshot, &mut state.app.prompts).map_err(|t| t.message)?;
    let mut out = Map::new();
    match decision {
        app_clipboard::ImportDecision::NoQuestion => {
            out.insert("prompt".into(), Value::Null);
            out.insert("resolved".into(), Value::Bool(true));
            out.insert("result".into(), Value::Null);
        }
        app_clipboard::ImportDecision::Asked { prompt } => {
            if had_prompt {
                state.settle_active(Value::Null);
            }
            let asked = prompt_json(&prompt);
            out.insert("prompt".into(), asked);
            if let Some(answer) = op.get("answer") {
                state.app.prompts.answer(choice_option(answer));
                out.insert("resolved".into(), Value::Bool(true));
                out.insert("result".into(), answer.clone());
            } else {
                out.insert("resolved".into(), Value::Bool(false));
                out.insert("result".into(), Value::Null);
            }
        }
    }
    Ok(Value::Object(out))
}

fn run_op(op: &Value, state: &mut PortState) -> Result<Value, String> {
    let kind = text(op.get("op"));
    match kind.as_str() {
        "isLayerClipboardHTML" => Ok(Value::Bool(is_layer_clipboard_html(&text(op.get("html"))))),
        "isDesignClipboardHTML" => Ok(Value::Bool(is_design_clipboard_html(&text(op.get("html"))))),
        "isCodeText" => Ok(Value::Bool(is_code_text(&text(op.get("text"))))),
        "isCodePasteText" => Ok(Value::Bool(is_code_paste_text(&text(op.get("text"))))),
        "isLayerText" => Ok(Value::Bool(is_layer_text(&text(op.get("text"))))),
        "memorySetPayload" => {
            let payload = op.get("payload").cloned().unwrap_or(Value::Null);
            let html = text(payload.get("html"));
            let plain_text = text(payload.get("plainText"));
            let snapshot = payload.get("snapshot").filter(|v| truthy(Some(v))).cloned();
            state.app.memory.set_payload(ClipboardPayload {
                html,
                plain_text,
                snapshot,
            });
            Ok(Value::Null)
        }
        "memorySetHTML" => {
            state
                .app
                .memory
                .set_html(text(op.get("html")), text(op.get("plainText")));
            Ok(Value::Null)
        }
        "memoryClear" => {
            state.app.memory.clear();
            Ok(Value::Null)
        }
        "memoryMatchingSnapshot" => Ok(state
            .app
            .memory
            .matching_snapshot(&text(op.get("html")))
            .unwrap_or(Value::Null)),
        "memoryGetHTML" => {
            let html = if op.get("matchingPlainText").is_some() {
                let matching = op
                    .get("matchingPlainText")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                state.app.memory.get_html(Some(matching))
            } else {
                state.app.memory.get_html(None)
            };
            Ok(Value::String(html))
        }
        "memoryHasHTML" => Ok(Value::Bool(state.app.memory.has_html())),
        "promptRequest" => {
            let plan = op.get("plan").cloned().unwrap_or(Value::Null);
            Ok(state.prompt_request(plan))
        }
        "promptAnswer" => {
            let choice = op.get("choice").cloned().unwrap_or(Value::Null);
            Ok(state.prompt_answer(choice))
        }
        "promptState" => Ok(state.prompt_state_json()),
        "chooseImport" => run_choose_import(op, state),
        "figmaImages" => run_figma_images(op),
        "call" => run_call(op, state),
        other => Ok(json!({"error": format!("unknown op {other}")})),
    }
}

pub async fn run_app_clipboard_script(script: String) -> Result<String, String> {
    let parsed: Value = match serde_json::from_str(&script) {
        Ok(value) => value,
        Err(_) => return Ok(json!({"error": "invalid script"}).to_string()),
    };
    if !parsed.is_object() {
        return Ok(json!({"error": "invalid script"}).to_string());
    }
    let mut state = PortState::new();
    let mut results: Vec<Value> = Vec::new();
    let ops = parsed
        .get("ops")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for op in ops {
        match run_op(&op, &mut state) {
            Ok(value) => results.push(value),
            Err(message) => return Ok(json!({"error": message}).to_string()),
        }
    }
    Ok(json!({"results": results}).to_string())
}
