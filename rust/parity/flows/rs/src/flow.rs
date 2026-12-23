//! The flow file schema (`rust/parity/flows/SCHEMA.md`, `ts/schema.ts`): serde-saphyr YAML 1.2
//! deserialization into typed structs with `deny_unknown_fields`, plus the value validations the
//! TS Zod schema applies (non-empty strings, ranges, finite numbers, non-empty lists).

use serde::Deserialize;

use crate::keys::Modifier;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FlowEngine {
    #[default]
    Chromium,
    Webkit,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flow {
    pub id: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default = "default_fixture")]
    pub fixture: String,
    #[serde(default = "default_id_session")]
    pub id_session: u32,
    #[serde(default)]
    pub chrome: bool,
    #[serde(default)]
    pub browser: bool,
    #[serde(default)]
    pub engine: FlowEngine,
    #[serde(default)]
    pub viewport: ViewportSpec,
    pub steps: Vec<Step>,
}

fn default_fixture() -> String {
    "empty".to_owned()
}

fn default_id_session() -> u32 {
    7
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewportSpec {
    #[serde(default = "default_width")]
    pub width: f64,
    #[serde(default = "default_height")]
    pub height: f64,
    #[serde(default = "default_scale")]
    pub scale: f64,
    #[serde(default)]
    pub pan: [f64; 2],
    #[serde(default = "default_zoom")]
    pub zoom: f64,
}

fn default_width() -> f64 {
    1280.0
}

fn default_height() -> f64 {
    800.0
}

fn default_scale() -> f64 {
    2.0
}

fn default_zoom() -> f64 {
    1.0
}

impl Default for ViewportSpec {
    fn default() -> Self {
        ViewportSpec {
            width: default_width(),
            height: default_height(),
            scale: default_scale(),
            pan: [0.0, 0.0],
            zoom: default_zoom(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Step {
    Key(String),
    Pointer(PointerAction),
    Command(String),
    Menu(Vec<String>),
    Field {
        region: String,
        label: String,
        value: FieldValue,
    },
    Click {
        role: String,
        #[serde(default)]
        label: Option<String>,
        /// The control's visible text when it has no accessible name.
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        nth: Option<u32>,
        /// Only controls inside the `role=region` with this accessible name.
        #[serde(default)]
        region: Option<String>,
        /// A double click (`dblclick()`).
        #[serde(default)]
        double: bool,
        /// The click saves a file under this name (a download in the TS app).
        #[serde(rename = "saveAs", default)]
        save_as: Option<String>,
    },
    /// Press the middle of a control, move `dx` px sideways in one move, release.
    Scrub {
        role: String,
        label: String,
        #[serde(default)]
        nth: Option<u32>,
        dx: i64,
    },
    /// Drags one control onto another (`locator.dragTo`), dropped `at` px from the target's
    /// top-left corner, or at its centre.
    Drag {
        from: ClickTarget,
        to: ClickTarget,
        #[serde(default)]
        at: Option<[f64; 2]>,
    },
    Type(String),
    Save {
        #[serde(rename = "as")]
        as_name: String,
    },
    Reopen(String),
    Outside {
        file: String,
        from: String,
    },
    Window(WindowAction),
    Route {
        url: String,
        #[serde(default)]
        status: Option<u16>,
        #[serde(rename = "contentType", default)]
        content_type: Option<String>,
        #[serde(default)]
        body: Option<String>,
        #[serde(rename = "bodyBase64", default)]
        body_base64: Option<String>,
    },
    Export {
        format: ExportFormat,
        #[serde(default)]
        scale: Option<f64>,
        #[serde(rename = "as", default)]
        as_name: Option<String>,
    },
    Place {
        name: String,
        mime: String,
        #[serde(default)]
        content: Option<String>,
        #[serde(default)]
        base64: Option<String>,
    },
    Paste {
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        html: Option<String>,
        #[serde(default)]
        copied: bool,
    },
    Wait(Wait),
    Expect(Expectation),
    /// Steps only the web app plays, where the owner had the native app changed (ADR-066).
    Web(Vec<Step>),
    /// Steps only the native app plays.
    Native(Vec<Step>),
}

/// A control a drag starts on or ends over (`clickTargetSchema`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClickTarget {
    pub role: String,
    pub label: String,
    #[serde(default)]
    pub nth: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum FieldValue {
    Text(String),
    Number(f64),
}

/// Window lifecycle events driven by flows (`window: blur` / `window: hide`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowAction {
    Blur,
    Hide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Button {
    Left,
    Middle,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Png,
    Svg,
    Pdf,
    Jsx,
    Html,
    Pen,
    Fig,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Png => "png",
            ExportFormat::Svg => "svg",
            ExportFormat::Pdf => "pdf",
            ExportFormat::Jsx => "jsx",
            ExportFormat::Html => "html",
            ExportFormat::Pen => "pen",
            ExportFormat::Fig => "fig",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Wait {
    Named(WaitName),
    Millis(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WaitName {
    Render,
    Autosave,
    Settle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Checkpoint {
    Doc,
    Canvas,
    File,
}

impl Checkpoint {
    pub fn name(self) -> &'static str {
        match self {
            Checkpoint::Doc => "doc",
            Checkpoint::Canvas => "canvas",
            Checkpoint::File => "file",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Expectation {
    One(Checkpoint),
    Many(Vec<Checkpoint>),
}

impl Expectation {
    pub fn checkpoints(&self) -> &[Checkpoint] {
        match self {
            Expectation::One(checkpoint) => std::slice::from_ref(checkpoint),
            Expectation::Many(checkpoints) => checkpoints,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum PointerAction {
    Click(ClickAction),
    DoubleClick(DoubleClickAction),
    Drag(DragAction),
    Move(MoveAction),
    Wheel(WheelAction),
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClickAction {
    pub click: [f64; 2],
    #[serde(default)]
    pub mods: Vec<Modifier>,
    #[serde(default)]
    pub button: Option<Button>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DoubleClickAction {
    #[serde(rename = "doubleClick")]
    pub point: [f64; 2],
    #[serde(default)]
    pub mods: Vec<Modifier>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DragAction {
    pub drag: [[f64; 2]; 2],
    #[serde(default)]
    pub mods: Vec<Modifier>,
    #[serde(default)]
    pub steps: Option<u32>,
}

impl DragAction {
    pub fn from_point(&self) -> [f64; 2] {
        self.drag[0]
    }

    pub fn to_point(&self) -> [f64; 2] {
        self.drag[1]
    }

    pub fn steps_or_default(&self) -> u32 {
        self.steps.unwrap_or(10)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveAction {
    #[serde(rename = "move")]
    pub point: [f64; 2],
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WheelAction {
    pub wheel: WheelSpec,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WheelSpec {
    pub at: [f64; 2],
    #[serde(default)]
    pub dx: f64,
    pub dy: f64,
    #[serde(default)]
    pub mods: Vec<Modifier>,
}

impl Flow {
    /// Parses one flow YAML document (YAML 1.2 via serde-saphyr), rejecting unknown fields and
    /// every value the TS schema rejects.
    pub fn parse_yaml_text(text: &str, source: &str) -> Result<Flow, String> {
        let mut flow: Flow = serde_saphyr::from_str(text)
            .map_err(|error| format!("{source}: invalid flow: {error}"))?;
        flow.validate()
            .map_err(|error| format!("{source}: invalid flow: {error}"))?;
        flow.steps = (flow.steps.into_iter())
            .flat_map(|step| match step {
                Step::Web(_) => Vec::new(),
                Step::Native(steps) => steps,
                step => vec![step],
            })
            .collect();
        Ok(flow)
    }

    fn validate(&self) -> Result<(), String> {
        validate_flow_id(&self.id)?;
        if let Some(description) = &self.description
            && description.is_empty()
        {
            return Err("description: must not be empty".to_owned());
        }
        if self.fixture.is_empty() {
            return Err("fixture: must not be empty".to_owned());
        }
        if self.id_session > i32::MAX as u32 {
            return Err("id_session: must be in 0..=2147483647".to_owned());
        }
        validate_viewport(&self.viewport)?;
        if self.steps.is_empty() {
            return Err("steps: must contain at least one step".to_owned());
        }
        for (index, step) in self.steps.iter().enumerate() {
            validate_step(step, &format!("steps[{index}]"))?;
        }
        Ok(())
    }
}

fn validate_flow_id(id: &str) -> Result<(), String> {
    let Some((area, name)) = id.split_once('/') else {
        return Err(format!("id: \"{id}\" must be \"<area>/<name>\""));
    };
    let area_ok = !area.is_empty()
        && area
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-');
    let name_ok = !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'));
    if !area_ok || !name_ok {
        return Err(format!("id: \"{id}\" must be \"<area>/<name>\""));
    }
    Ok(())
}

fn validate_viewport(viewport: &ViewportSpec) -> Result<(), String> {
    if !viewport.width.is_finite() || viewport.width <= 0.0 || viewport.width.fract() != 0.0 {
        return Err("viewport.width: must be a positive integer".to_owned());
    }
    if !viewport.height.is_finite() || viewport.height <= 0.0 || viewport.height.fract() != 0.0 {
        return Err("viewport.height: must be a positive integer".to_owned());
    }
    if !viewport.scale.is_finite() || viewport.scale <= 0.0 {
        return Err("viewport.scale: must be positive".to_owned());
    }
    if !viewport.zoom.is_finite() || viewport.zoom <= 0.0 {
        return Err("viewport.zoom: must be positive".to_owned());
    }
    if viewport.pan.iter().any(|value| !value.is_finite()) {
        return Err("viewport.pan: must be two finite numbers".to_owned());
    }
    Ok(())
}

fn validate_point(point: [f64; 2], path: &str) -> Result<(), String> {
    if point.iter().any(|value| !value.is_finite()) {
        return Err(format!("{path}: must be two finite numbers"));
    }
    Ok(())
}

fn validate_non_empty(text: &str, path: &str) -> Result<(), String> {
    if text.is_empty() {
        return Err(format!("{path}: must not be empty"));
    }
    Ok(())
}

fn validate_step(step: &Step, path: &str) -> Result<(), String> {
    match step {
        Step::Key(key) => validate_non_empty(key, &format!("{path}.key")),
        Step::Command(command) => validate_non_empty(command, &format!("{path}.command")),
        Step::Menu(labels) => {
            if labels.is_empty() {
                return Err(format!("{path}.menu: must contain at least one item"));
            }
            for (index, label) in labels.iter().enumerate() {
                validate_non_empty(label, &format!("{path}.menu[{index}]"))?;
            }
            Ok(())
        }
        Step::Field {
            region,
            label,
            value,
        } => {
            validate_non_empty(region, &format!("{path}.field.region"))?;
            validate_non_empty(label, &format!("{path}.field.label"))?;
            if let FieldValue::Number(number) = value
                && !number.is_finite()
            {
                return Err(format!("{path}.field.value: must be a finite number"));
            }
            Ok(())
        }
        Step::Click {
            role,
            label,
            text,
            region,
            save_as,
            ..
        } => {
            validate_non_empty(role, &format!("{path}.click.role"))?;
            if label.is_some() == text.is_some() {
                return Err(format!("{path}.click: click needs label or text, not both"));
            }
            if let Some(label) = label {
                validate_non_empty(label, &format!("{path}.click.label"))?;
            }
            if let Some(text) = text {
                validate_non_empty(text, &format!("{path}.click.text"))?;
            }
            if let Some(region) = region {
                validate_non_empty(region, &format!("{path}.click.region"))?;
            }
            if let Some(name) = save_as {
                validate_non_empty(name, &format!("{path}.click.saveAs"))?;
            }
            Ok(())
        }
        Step::Scrub { role, label, .. } => {
            validate_non_empty(role, &format!("{path}.scrub.role"))?;
            validate_non_empty(label, &format!("{path}.scrub.label"))
        }
        Step::Drag { from, to, at } => {
            for (name, target) in [("from", from), ("to", to)] {
                validate_non_empty(&target.role, &format!("{path}.drag.{name}.role"))?;
                validate_non_empty(&target.label, &format!("{path}.drag.{name}.label"))?;
            }
            if let Some(point) = at {
                validate_point(*point, &format!("{path}.drag.at"))?;
            }
            Ok(())
        }
        Step::Type(_) => Ok(()),
        Step::Save { as_name } => validate_non_empty(as_name, &format!("{path}.save.as")),
        Step::Reopen(name) => validate_non_empty(name, &format!("{path}.reopen")),
        Step::Outside { file, from } => {
            validate_non_empty(file, &format!("{path}.outside.file"))?;
            validate_non_empty(from, &format!("{path}.outside.from"))
        }
        Step::Window(_) => Ok(()),
        Step::Route {
            url,
            status,
            content_type,
            ..
        } => {
            validate_non_empty(url, &format!("{path}.route.url"))?;
            if let Some(code) = status
                && !(100..=599).contains(code)
            {
                return Err(format!("{path}.route.status: must be 100..=599"));
            }
            if let Some(ct) = content_type {
                validate_non_empty(ct, &format!("{path}.route.contentType"))?;
            }
            Ok(())
        }
        Step::Export { scale, as_name, .. } => {
            if let Some(scale) = scale
                && (!scale.is_finite() || *scale <= 0.0)
            {
                return Err(format!("{path}.export.scale: must be positive"));
            }
            if let Some(name) = as_name {
                validate_non_empty(name, &format!("{path}.export.as"))?;
            }
            Ok(())
        }
        Step::Place { name, mime, .. } => {
            validate_non_empty(name, &format!("{path}.place.name"))?;
            validate_non_empty(mime, &format!("{path}.place.mime"))
        }
        Step::Paste { .. } => Ok(()),
        Step::Web(steps) | Step::Native(steps) => {
            if steps.is_empty() {
                return Err(format!("{path}: must contain at least one step"));
            }
            for (index, step) in steps.iter().enumerate() {
                let path = format!("{path}[{index}]");
                if matches!(step, Step::Web(_) | Step::Native(_)) {
                    return Err(format!("{path}: web and native steps do not nest"));
                }
                validate_step(step, &path)?;
            }
            Ok(())
        }
        Step::Wait(wait) => match wait {
            Wait::Millis(millis) if !millis.is_finite() || *millis < 0.0 => Err(format!(
                "{path}.wait: milliseconds must be non-negative and finite"
            )),
            _ => Ok(()),
        },
        Step::Expect(expectation) => match expectation {
            Expectation::Many(checkpoints) if checkpoints.is_empty() => {
                Err(format!("{path}.expect: must name at least one checkpoint"))
            }
            _ => Ok(()),
        },
        Step::Pointer(action) => match action {
            PointerAction::Click(click) => {
                validate_point(click.click, &format!("{path}.pointer.click"))
            }
            PointerAction::DoubleClick(double) => {
                validate_point(double.point, &format!("{path}.pointer.doubleClick"))
            }
            PointerAction::Drag(drag) => {
                validate_point(drag.from_point(), &format!("{path}.pointer.drag[0]"))?;
                validate_point(drag.to_point(), &format!("{path}.pointer.drag[1]"))?;
                if drag.steps == Some(0) {
                    return Err(format!(
                        "{path}.pointer.drag.steps: must be a positive integer"
                    ));
                }
                Ok(())
            }
            PointerAction::Move(move_action) => {
                validate_point(move_action.point, &format!("{path}.pointer.move"))
            }
            PointerAction::Wheel(wheel) => {
                validate_point(wheel.wheel.at, &format!("{path}.pointer.wheel.at"))?;
                if !wheel.wheel.dx.is_finite() || !wheel.wheel.dy.is_finite() {
                    return Err(format!(
                        "{path}.pointer.wheel: deltas must be finite numbers"
                    ));
                }
                Ok(())
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn flows_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    fn read_flow(name: &str) -> Flow {
        let path = flows_root().join("core").join(name);
        let text = fs::read_to_string(&path).expect("read flow");
        Flow::parse_yaml_text(&text, name).expect("valid flow")
    }

    fn parse_invalid(text: &str) -> String {
        match Flow::parse_yaml_text(text, "<test>") {
            Ok(_) => panic!("the flow should be rejected"),
            Err(error) => error,
        }
    }

    #[test]
    fn parses_the_committed_flow_files() {
        let f01 = read_flow("F01.yaml");
        assert_eq!(f01.id, "core/F01");
        assert_eq!(f01.id_session, 7);
        assert_eq!(f01.steps.len(), 3);
        assert!(matches!(&f01.steps[0], Step::Key(key) if key == "f"));
        assert!(matches!(
            &f01.steps[1],
            Step::Pointer(PointerAction::Drag(drag))
                if drag.drag == [[100.0, 100.0], [300.0, 220.0]]
                    && drag.mods.is_empty()
                    && drag.steps.is_none()
        ));
        assert_eq!(
            f01.steps[2],
            Step::Expect(Expectation::One(Checkpoint::Doc))
        );

        let f03 = read_flow("F03.yaml");
        assert_eq!(f03.steps.len(), 17);

        let f07 = read_flow("F07.yaml");
        assert_eq!(f07.steps.len(), 55);
        let undo = f07
            .steps
            .iter()
            .filter(|step| matches!(step, Step::Key(key) if key == "secondary-z"))
            .count();
        let redo = f07
            .steps
            .iter()
            .filter(|step| matches!(step, Step::Key(key) if key == "secondary-shift-z"))
            .count();
        assert_eq!((undo, redo), (9, 9));

        let f24 = read_flow("F24.yaml");
        assert_eq!(f24.steps.len(), 19);
        assert!(matches!(
            f24.steps.iter().find(|step| matches!(step, Step::Pointer(PointerAction::Wheel(_)))),
            Some(Step::Pointer(PointerAction::Wheel(WheelAction { wheel })))
                if wheel.at == [640.0, 400.0]
                    && wheel.dy == -120.0
                    && wheel.dx == 0.0
                    && wheel.mods == vec![Modifier::Ctrl]
        ));
    }

    #[test]
    fn rejects_unknown_step_and_top_level_keys() {
        let error = parse_invalid("id: core/x\nsteps:\n  - bogus: 1\n");
        assert!(
            error.to_lowercase().contains("unknown") || error.contains("bogus"),
            "{error}"
        );
        let error = parse_invalid("id: core/x\nextra: 1\nsteps:\n  - key: a\n");
        assert!(error.contains("extra"), "{error}");
        let error = parse_invalid("id: core/x\nsteps:\n  - key: a\n    type: b\n");
        assert!(
            error.to_lowercase().contains("unknown")
                || error.contains("type")
                || error.contains("single"),
            "{error}"
        );
        let error = parse_invalid("id: core/x\nsteps:\n  - pointer: { click: [1, 2], bogus: 1 }\n");
        assert!(!error.is_empty());
        let error = parse_invalid("id: core/x\nsteps:\n  - wait: later\n");
        assert!(!error.is_empty());
    }

    #[test]
    fn fills_viewport_and_session_defaults() {
        let flow =
            Flow::parse_yaml_text("id: core/x\nsteps:\n  - key: a\n", "<test>").expect("valid");
        assert_eq!(flow.fixture, "empty");
        assert_eq!(flow.id_session, 7);
        assert!(!flow.chrome);
        assert_eq!(flow.viewport, ViewportSpec::default());
    }

    #[test]
    fn rejects_out_of_range_values() {
        assert!(parse_invalid("id: wrong\nsteps:\n  - key: a\n").contains("id"));
        assert!(parse_invalid("id: core/x\nsteps: []\n").contains("steps"));
        assert!(
            !parse_invalid("id: core/x\nviewport: { width: 0 }\nsteps:\n  - key: a\n").is_empty()
        );
        assert!(!parse_invalid("id: core/x\nsteps:\n  - wait: -1\n").is_empty());
        assert!(!parse_invalid("id: core/x\nsteps:\n  - key: ''\n").is_empty());
    }

    #[test]
    fn parses_every_step_kind() {
        let text = r#"
id: core/all
fixture: slots.fig
chrome: true
viewport: { width: 900, height: 600, scale: 1, pan: [10, -5], zoom: 0.5 }
steps:
  - key: secondary-shift-z
  - pointer: { click: [10, 20], mods: [shift], button: right }
  - pointer: { doubleClick: [30, 40] }
  - pointer: { drag: [[1, 2], [3, 4]], mods: [alt], steps: 3 }
  - pointer: { move: [5, 6] }
  - pointer: { wheel: { at: [7, 8], dx: 1, dy: -120, mods: [ctrl] } }
  - command: align-left
  - menu: [Edit, Duplicate]
  - field: { region: Design, label: W, value: 120 }
  - field: { region: Design, label: Name, value: Title }
  - click: { role: button, label: "Add fill", nth: 2 }
  - type: "Hello"
  - save: { as: out.pen }
  - reopen: out.pen
  - export: { format: png, scale: 2, as: shot.png }
  - wait: autosave
  - wait: 250
  - expect: [doc, canvas, file]
"#;
        let flow = Flow::parse_yaml_text(text, "<test>").expect("valid");
        assert_eq!(flow.steps.len(), 18);
        assert_eq!(flow.viewport.pan, [10.0, -5.0]);
        assert_eq!(flow.fixture, "slots.fig");
        assert!(flow.chrome);
        assert!(matches!(
            &flow.steps[1],
            Step::Pointer(PointerAction::Click(ClickAction {
                click: [10.0, 20.0],
                mods,
                button: Some(Button::Right),
            })) if mods == &[Modifier::Shift]
        ));
        assert!(matches!(
            &flow.steps[2],
            Step::Pointer(PointerAction::DoubleClick(DoubleClickAction {
                point: [30.0, 40.0],
                mods,
            })) if mods.is_empty()
        ));
        assert!(matches!(
            &flow.steps[3],
            Step::Pointer(PointerAction::Drag(DragAction {
                drag: [[1.0, 2.0], [3.0, 4.0]],
                mods,
                steps: Some(3),
            })) if mods == &[Modifier::Alt]
        ));
        assert!(matches!(
            &flow.steps[4],
            Step::Pointer(PointerAction::Move(MoveAction { point: [5.0, 6.0] }))
        ));
        assert!(matches!(
            &flow.steps[5],
            Step::Pointer(PointerAction::Wheel(WheelAction { wheel: WheelSpec { at: [7.0, 8.0], dx: 1.0, dy: -120.0, mods } }))
                if mods == &[Modifier::Ctrl]
        ));
        assert!(matches!(
            &flow.steps[8],
            Step::Field { region, label, value: FieldValue::Number(number) }
                if region == "Design" && label == "W" && *number == 120.0
        ));
        assert!(matches!(
            &flow.steps[9],
            Step::Field { value: FieldValue::Text(text), .. } if text == "Title"
        ));
        assert!(matches!(
            &flow.steps[10],
            Step::Click { role, label, nth: Some(2), .. }
                if role == "button" && label.as_deref() == Some("Add fill")
        ));
        assert!(matches!(
            flow.steps.iter().find(|step| matches!(step, Step::Export { .. })),
            Some(Step::Export {
                format: ExportFormat::Png,
                scale: Some(2.0),
                as_name
            }) if as_name.as_deref() == Some("shot.png")
        ));
        assert_eq!(flow.steps[15], Step::Wait(Wait::Named(WaitName::Autosave)));
        assert_eq!(flow.steps[16], Step::Wait(Wait::Millis(250.0)));
        assert_eq!(
            flow.steps[17],
            Step::Expect(Expectation::Many(vec![
                Checkpoint::Doc,
                Checkpoint::Canvas,
                Checkpoint::File
            ]))
        );
    }

    #[test]
    fn parses_click_text_and_scrub_steps() {
        let flow = Flow::parse_yaml_text(
            "id: core/x\nsteps:\n  - click: { role: combobox, text: \"Linear\" }\n  - scrub: { role: slider, label: \"Gradient stop 2\", nth: 1, dx: -48 }\n",
            "<test>",
        )
        .expect("valid");
        assert_eq!(
            flow.steps[0],
            Step::Click {
                role: "combobox".to_owned(),
                label: None,
                text: Some("Linear".to_owned()),
                nth: None,
                region: None,
                double: false,
                save_as: None,
            }
        );
        assert_eq!(
            flow.steps[1],
            Step::Scrub {
                role: "slider".to_owned(),
                label: "Gradient stop 2".to_owned(),
                nth: Some(1),
                dx: -48,
            }
        );
    }

    #[test]
    fn plays_the_native_steps_and_not_the_web_ones() {
        let flow = Flow::parse_yaml_text(
            "id: core/x\nsteps:\n  - key: a\n  - web:\n      - key: b\n  - native:\n      - key: c\n      - key: d\n",
            "<test>",
        )
        .expect("valid");
        let keys = ["a", "c", "d"].map(|key| Step::Key(key.to_owned()));
        assert_eq!(flow.steps, keys);
        for steps in [
            "native: []",
            "web: [{ native: [{ key: a }] }]",
            "web: [{ key: '' }]",
        ] {
            parse_invalid(&format!("id: core/x\nsteps:\n  - {steps}\n"));
        }
    }

    #[test]
    fn rejects_click_with_neither_or_both_label_and_text() {
        for step in [
            "click: { role: button }",
            "click: { role: button, label: Add, text: Add }",
            "click: { role: button, text: '' }",
        ] {
            let error = parse_invalid(&format!("id: core/x\nsteps:\n  - {step}\n"));
            assert!(
                error.contains("click needs label or text") || error.contains("must not be empty"),
                "{error}"
            );
        }
        let error =
            parse_invalid("id: core/x\nsteps:\n  - scrub: { role: slider, label: S, dx: 1.5 }\n");
        assert!(!error.is_empty());
    }

    #[test]
    fn ts_and_rust_parse_the_same_steps() {
        let flows_root = flows_root();
        let script = flows_root.join("ts").join("parse-flow.ts");
        let names = ["F01.yaml", "F03.yaml", "F07.yaml", "F24.yaml"];
        let paths: Vec<PathBuf> = names
            .iter()
            .map(|name| flows_root.join("core").join(name))
            .collect();
        let output = std::process::Command::new("bun")
            .env_remove("CI")
            .arg(&script)
            .args(&paths)
            .output()
            .expect("run bun ts/parse-flow.ts");
        assert!(
            output.status.success(),
            "bun parse-flow.ts failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let parsed: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("TS parser output is JSON");
        let array = parsed.as_array().expect("an array of parsed flows");
        assert_eq!(array.len(), names.len());
        for (index, name) in names.iter().enumerate() {
            let text = fs::read_to_string(&paths[index]).expect("read flow");
            let rust_flow = Flow::parse_yaml_text(&text, name).expect("Rust parses the flow");
            let ts_steps: Vec<Step> = serde_json::from_value(array[index]["steps"].clone())
                .unwrap_or_else(|error| panic!("TS steps for {name}: {error}"));
            assert_eq!(rust_flow.steps, ts_steps, "steps differ for {name}");
        }
    }
}
