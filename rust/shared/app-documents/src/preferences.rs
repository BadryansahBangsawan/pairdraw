//! Kept app settings and automation settings (`src/app/settings/preferences/store.ts`,
//! `src/app/settings/automation.ts`).

use serde_json::{Map, Value, json};

pub const STORAGE_KEY: &str = "pairdraw:preferences:v1";
pub const THEME_STORAGE_KEY: &str = "pairdraw:theme";
pub const LOCALE_STORAGE_KEY: &str = "pairdraw:locale";
pub const APP_THEMES: [&str; 3] = ["dark", "light", "auto"];
pub const DEFAULT_THEME: &str = "dark";
pub const AVAILABLE_LOCALES: [&str; 10] = [
    "en", "de", "es", "fr", "id", "it", "ja", "pl", "ru", "zh-CN",
];
pub const DEFAULT_LOCALE: &str = "en";
pub const ANIMATION_PREFERENCES: [&str; 3] = ["system", "off", "full"];
pub const REASONING_DISPLAYS: [&str; 3] = ["collapsed", "while-thinking", "expanded"];
pub const CHANGE_PREVIEW_SIZES: [&str; 4] = ["off", "small", "medium", "large"];
pub const CANVAS_RENDERING_MODES: [&str; 2] = ["retained", "tiled"];
pub const ZOOM_SPEEDS: [f64; 7] = [0.1, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0];
pub const DESIGN_CHECK_PRESETS: [&str; 3] = ["recommended", "strict", "accessibility"];
pub const ACCENT_PRESETS: [&str; 9] = [
    "pairdraw", "blue", "purple", "pink", "red", "orange", "yellow", "green", "graphite",
];
pub const COMMENT_SORTS: [&str; 2] = ["newest", "oldest"];
pub const AI_SETUP_STATES: [&str; 2] = ["pending", "done"];
pub const DESIGN_PROMPT_MODES: [&str; 2] = ["add", "replace"];
pub const DEFAULT_AGENT_STEPS: i64 = 50;
pub const AGENT_STEP_LIMIT_MIN: i64 = 1;
pub const AGENT_STEP_LIMIT_MAX: i64 = 1000;
pub const NUDGE_DISTANCE_MIN: f64 = 0.1;
pub const NUDGE_DISTANCE_MAX: f64 = 1000.0;
pub const DEFAULT_TOOLBAR_GROUPS: [&[&str]; 13] = [
    &["SELECT", "SCALE"],
    &["FRAME", "SECTION"],
    &["RECTANGLE", "LINE", "ELLIPSE", "POLYGON", "STAR"],
    &["PEN", "PENCIL"],
    &["SLICE"],
    &["TEXT"],
    &["STICKY"],
    &["SHAPE_WITH_TEXT"],
    &["CONNECTOR"],
    &["HAND", "ZOOM"],
    &["COMMENT"],
    &["place-image"],
    &["insert-icon"],
];
pub const TOOLBAR_ENTRIES: [&str; 21] = [
    "SELECT",
    "SCALE",
    "FRAME",
    "SECTION",
    "RECTANGLE",
    "LINE",
    "ELLIPSE",
    "POLYGON",
    "STAR",
    "PEN",
    "PENCIL",
    "SLICE",
    "TEXT",
    "STICKY",
    "SHAPE_WITH_TEXT",
    "CONNECTOR",
    "HAND",
    "ZOOM",
    "COMMENT",
    "place-image",
    "insert-icon",
];
pub const TOOLBAR_ACTIONS: [&str; 2] = ["place-image", "insert-icon"];
pub const HIDDEN_BY_DEFAULT: [&str; 2] = ["SHAPE_WITH_TEXT", "CONNECTOR"];
pub const PINNED_TOOLBAR_ENTRY: &str = "SELECT";
/// `Object.keys(allRules)` (`packages/core/src/lint/rules/index.ts`).
pub const LINT_RULES: [&str; 23] = [
    "no-hardcoded-colors",
    "no-unbound-token-values",
    "no-default-names",
    "prefer-auto-layout",
    "consistent-spacing",
    "consistent-radius",
    "color-contrast",
    "touch-target-size",
    "text-style-required",
    "min-text-size",
    "no-hidden-layers",
    "no-deeply-nested",
    "no-empty-frames",
    "pixel-perfect",
    "no-groups",
    "effect-style-required",
    "no-mixed-styles",
    "no-detached-instances",
    "design-memory-colors",
    "design-memory-fonts",
    "design-memory-font-sizes",
    "design-memory-spacing",
    "design-memory-radius",
];

fn default_accent() -> Value {
    json!({"kind": "preset", "preset": "pairdraw"})
}

fn default_toolbar_groups() -> Vec<Vec<String>> {
    DEFAULT_TOOLBAR_GROUPS
        .iter()
        .map(|group| group.iter().map(|entry| (*entry).to_owned()).collect())
        .collect()
}

fn toolbar_value(
    groups: Vec<Vec<String>>,
    hidden: Vec<String>,
    extra: Option<&Map<String, Value>>,
) -> Value {
    let mut map = Map::new();
    if let Some(extra) = extra {
        for (key, value) in extra {
            map.insert(key.clone(), value.clone());
        }
    }
    map.insert(
        "groups".into(),
        Value::Array(
            groups
                .into_iter()
                .map(|group| Value::Array(group.into_iter().map(Value::String).collect()))
                .collect(),
        ),
    );
    map.insert(
        "hidden".into(),
        Value::Array(hidden.into_iter().map(Value::String).collect()),
    );
    Value::Object(map)
}

fn default_toolbar() -> Value {
    toolbar_value(
        default_toolbar_groups(),
        HIDDEN_BY_DEFAULT.map(str::to_owned).to_vec(),
        None,
    )
}

fn group_of(groups: &[Vec<String>], entry: &str) -> Option<usize> {
    groups
        .iter()
        .position(|group| group.iter().any(|member| member == entry))
}

fn default_group_of(entry: &str) -> Option<&'static [&'static str]> {
    DEFAULT_TOOLBAR_GROUPS
        .iter()
        .find(|group| group.contains(&entry))
        .copied()
}

fn place_missing(groups: &mut Vec<Vec<String>>, entry: &str) {
    let home: Vec<&str> = default_group_of(entry)
        .map(<[&str]>::to_vec)
        .unwrap_or_else(|| vec![entry]);
    let sibling = home
        .iter()
        .find(|member| **member != entry && group_of(groups, member).is_some())
        .copied();
    if let Some(sibling) = sibling
        && let Some(group_at) = group_of(groups, sibling)
    {
        let split = home
            .iter()
            .position(|member| *member == entry)
            .unwrap_or(home.len());
        let before = home[..split]
            .iter()
            .rev()
            .find(|member| groups[group_at].iter().any(|placed| placed == **member))
            .copied();
        let at = before
            .and_then(|before| groups[group_at].iter().position(|placed| placed == before))
            .map_or(0, |index| index + 1);
        groups[group_at].insert(at, entry.to_owned());
        return;
    }
    let entry_index = TOOLBAR_ENTRIES
        .iter()
        .position(|candidate| *candidate == entry);
    let anchor = entry_index.and_then(|index| {
        TOOLBAR_ENTRIES[..index]
            .iter()
            .rev()
            .find(|other| group_of(groups, other).is_some())
            .copied()
    });
    let at = anchor
        .and_then(|anchor| group_of(groups, anchor))
        .map_or(0, |index| index + 1);
    groups.insert(at, vec![entry.to_owned()]);
}

/// `normalizeToolbarLayout`: drops unknown entries and repeats, actions stand alone, empty groups
/// go, and unmentioned entries are placed by `placeMissing`.
pub fn normalize_toolbar_layout(
    stored_groups: &[Value],
    stored_hidden: &[Value],
) -> (Vec<Vec<String>>, Vec<String>) {
    let mut groups: Vec<Vec<String>> = Vec::new();
    let mut placed: Vec<String> = Vec::new();
    for stored in stored_groups {
        let mut group: Vec<String> = Vec::new();
        let Some(entries) = stored.as_array() else {
            continue;
        };
        for value in entries {
            let Some(entry) = value.as_str() else {
                continue;
            };
            if !TOOLBAR_ENTRIES.contains(&entry) || placed.iter().any(|seen| seen == entry) {
                continue;
            }
            placed.push(entry.to_owned());
            if !TOOLBAR_ACTIONS.contains(&entry) {
                group.push(entry.to_owned());
                continue;
            }
            if !group.is_empty() {
                groups.push(std::mem::take(&mut group));
            }
            groups.push(vec![entry.to_owned()]);
        }
        if !group.is_empty() {
            groups.push(group);
        }
    }
    let missing: Vec<&str> = TOOLBAR_ENTRIES
        .iter()
        .copied()
        .filter(|entry| !placed.iter().any(|seen| seen == entry))
        .collect();
    for entry in &missing {
        place_missing(&mut groups, entry);
    }
    let hidden_missing: Vec<String> = missing
        .iter()
        .filter(|entry| HIDDEN_BY_DEFAULT.contains(entry))
        .map(|entry| (*entry).to_owned())
        .collect();
    let mut hidden: Vec<String> = Vec::new();
    for value in stored_hidden {
        if let Some(entry) = value.as_str()
            && TOOLBAR_ENTRIES.contains(&entry)
            && !hidden.contains(&entry.to_owned())
        {
            hidden.push(entry.to_owned());
        }
    }
    for entry in hidden_missing {
        if !hidden.contains(&entry) {
            hidden.push(entry);
        }
    }
    hidden.retain(|entry| entry != PINNED_TOOLBAR_ENTRY);
    (groups, hidden)
}

fn parse_toolbar(value: Option<&Value>) -> Value {
    let Some(Value::Object(object)) = value else {
        return default_toolbar();
    };
    let groups: Vec<Value> = match object.get("groups") {
        Some(Value::Array(outer)) if outer.iter().all(Value::is_array) => outer.clone(),
        _ => DEFAULT_TOOLBAR_GROUPS
            .iter()
            .map(|group| {
                Value::Array(
                    group
                        .iter()
                        .map(|entry| Value::String((*entry).to_owned()))
                        .collect(),
                )
            })
            .collect(),
    };
    let hidden: Vec<Value> = match object.get("hidden") {
        Some(Value::Array(items)) => items.clone(),
        _ => Vec::new(),
    };
    let (normalized_groups, normalized_hidden) = normalize_toolbar_layout(&groups, &hidden);
    let mut extra = Map::new();
    for (key, value) in object {
        if key != "groups" && key != "hidden" {
            extra.insert(key.clone(), value.clone());
        }
    }
    toolbar_value(normalized_groups, normalized_hidden, Some(&extra))
}

fn pick_string(value: Option<&Value>, options: &[&str], default: &str) -> Value {
    match value.and_then(Value::as_str) {
        Some(text) if options.contains(&text) => Value::String(text.to_owned()),
        _ => Value::String(default.to_owned()),
    }
}

fn pick_number(value: Option<&Value>, options: &[f64], default: f64) -> Value {
    let Some(number) = value.and_then(Value::as_f64) else {
        return js_number(default);
    };
    if let Some(found) = options.iter().find(|option| **option == number) {
        js_number(*found)
    } else {
        js_number(default)
    }
}

fn bool_or(value: Option<&Value>, default: bool) -> Value {
    match value.and_then(Value::as_bool) {
        Some(value) => Value::Bool(value),
        None => Value::Bool(default),
    }
}

fn integer_in(value: Option<&Value>, min: f64, max: f64, default: i64) -> Value {
    let Some(number) = value.and_then(Value::as_f64) else {
        return json!(default);
    };
    if number.fract() != 0.0 || number < min || number > max {
        return json!(default);
    }
    json!(number as i64)
}

fn resolve_agent_step_limit(value: Option<&Value>) -> i64 {
    let Some(number) = value.and_then(Value::as_f64) else {
        return DEFAULT_AGENT_STEPS;
    };
    if number.fract() != 0.0
        || number < AGENT_STEP_LIMIT_MIN as f64
        || number > AGENT_STEP_LIMIT_MAX as f64
    {
        return DEFAULT_AGENT_STEPS;
    }
    #[expect(clippy::cast_possible_truncation, reason = "checked integer")]
    let steps = number as i64;
    steps
}

/// A JS number as JSON: a whole number prints without `.0`, as `JSON.stringify` does.
fn js_number(value: f64) -> Value {
    if value.is_finite() && value.fract() == 0.0 && value.abs() <= 9_007_199_254_740_992.0 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "whole finite number within the safe integer range"
        )]
        let integer = value as i64;
        json!(integer)
    } else {
        json!(value)
    }
}

fn nudge_or(value: Option<&Value>, default: f64) -> Value {
    let Some(number) = value.and_then(Value::as_f64) else {
        return js_number(default);
    };
    if !number.is_finite() || number < NUDGE_DISTANCE_MIN || number > NUDGE_DISTANCE_MAX {
        return js_number(default);
    }
    js_number(number)
}

fn nullable_string(value: Option<&Value>) -> Value {
    match value {
        Some(Value::String(text)) => Value::String(text.clone()),
        _ => Value::Null,
    }
}

fn parse_accent(value: Option<&Value>) -> Value {
    let Some(Value::Object(object)) = value else {
        return default_accent();
    };
    match object.get("kind").and_then(Value::as_str) {
        Some("preset") => match object.get("preset").and_then(Value::as_str) {
            Some(preset) if ACCENT_PRESETS.contains(&preset) => {
                json!({"kind": "preset", "preset": preset})
            }
            _ => default_accent(),
        },
        Some("custom") => match object.get("color").and_then(Value::as_str) {
            Some(color)
                if color.len() == 7
                    && color.starts_with('#')
                    && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit()) =>
            {
                json!({"kind": "custom", "color": color.to_ascii_uppercase()})
            }
            _ => default_accent(),
        },
        _ => default_accent(),
    }
}

fn parse_disabled_rules(value: Option<&Value>) -> Value {
    let Some(Value::Array(items)) = value else {
        return json!([]);
    };
    let mut rules: Vec<String> = Vec::new();
    for item in items {
        if let Some(rule) = item.as_str()
            && !rules.iter().any(|seen| seen == rule)
        {
            rules.push(rule.to_owned());
        }
    }
    Value::Array(rules.into_iter().map(Value::String).collect())
}

fn unknown_keys(
    object: &Map<String, Value>,
    declared: &[&str],
    removed: &[&str],
) -> Vec<(String, Value)> {
    object
        .iter()
        .filter(|(key, _)| !declared.contains(&key.as_str()) && !removed.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

fn finish_section(
    fields: Vec<(&str, Value)>,
    object: Option<&Map<String, Value>>,
    removed: &[&str],
) -> Value {
    let mut map = Map::new();
    let declared: Vec<&str> = fields.iter().map(|(key, _)| *key).collect();
    let unknown = object.map(|object| unknown_keys(object, &declared, removed));
    for (key, value) in fields {
        map.insert(key.to_owned(), value);
    }
    if let Some(unknown) = unknown {
        for (key, value) in unknown {
            map.insert(key, value);
        }
    }
    Value::Object(map)
}

fn parse_section_value(
    value: Option<&Value>,
    parse: &impl Fn(Option<&Map<String, Value>>) -> Value,
) -> Value {
    match value {
        Some(Value::Object(object)) => parse(Some(object)),
        _ => parse(None),
    }
}

pub fn default_app_preferences() -> Value {
    let object = Map::new();
    // The full schema defaults, built by parsing an empty object.
    parse_app_preferences(&Value::Object(object))
}

/// `parseAppPreferences`: stored preferences read field by field; one bad value keeps the rest.
pub fn parse_app_preferences(value: &Value) -> Value {
    let Some(root) = value.as_object() else {
        return default_app_preferences();
    };
    let appearance = parse_section_value(root.get("appearance"), &|obj| {
        let animations = pick_string(
            obj.and_then(|o| o.get("animations")),
            &ANIMATION_PREFERENCES,
            "system",
        );
        let accent = parse_accent(obj.and_then(|o| o.get("accent")));
        finish_section(
            vec![("animations", animations), ("accent", accent)],
            obj,
            &[],
        )
    });
    let chat = parse_section_value(root.get("chat"), &|obj| {
        let reasoning_display = pick_string(
            obj.and_then(|o| o.get("reasoningDisplay")),
            &REASONING_DISPLAYS,
            "collapsed",
        );
        let max_steps = json!(resolve_agent_step_limit(
            obj.and_then(|o| o.get("maxAgentSteps"))
        ));
        let change_preview = pick_string(
            obj.and_then(|o| o.get("changePreviewSize")),
            &CHANGE_PREVIEW_SIZES,
            "medium",
        );
        finish_section(
            vec![
                ("reasoningDisplay", reasoning_display),
                ("maxAgentSteps", max_steps),
                ("changePreviewSize", change_preview),
                (
                    "followAgents",
                    bool_or(obj.and_then(|o| o.get("followAgents")), true),
                ),
                (
                    "columnOpen",
                    bool_or(obj.and_then(|o| o.get("columnOpen")), false),
                ),
                (
                    "canvasPrompt",
                    bool_or(obj.and_then(|o| o.get("canvasPrompt")), true),
                ),
                (
                    "animateEdits",
                    bool_or(obj.and_then(|o| o.get("animateEdits")), true),
                ),
                (
                    "alwaysAllow",
                    bool_or(obj.and_then(|o| o.get("alwaysAllow")), false),
                ),
                (
                    "turnRenders",
                    bool_or(obj.and_then(|o| o.get("turnRenders")), true),
                ),
                (
                    "compactAutomatically",
                    bool_or(obj.and_then(|o| o.get("compactAutomatically")), true),
                ),
                (
                    "showTokenUsage",
                    bool_or(obj.and_then(|o| o.get("showTokenUsage")), true),
                ),
            ],
            obj,
            &["approveActions"],
        )
    });
    let files = parse_section_value(root.get("files"), &|obj| {
        let recent_limit = integer_in(obj.and_then(|o| o.get("recentLimit")), 1.0, 1000.0, 10);
        finish_section(
            vec![
                ("recentLimit", recent_limit),
                (
                    "autosave",
                    bool_or(obj.and_then(|o| o.get("autosave")), true),
                ),
            ],
            obj,
            &[],
        )
    });
    let version = json!(1);
    let recovery = parse_section_value(root.get("recovery"), &|obj| {
        finish_section(
            vec![("enabled", bool_or(obj.and_then(|o| o.get("enabled")), true))],
            obj,
            &[],
        )
    });
    let editing = parse_section_value(root.get("editing"), &|obj| {
        let snapping = parse_section_value(obj.and_then(|o| o.get("snapping")), &|snap| {
            finish_section(
                vec![
                    (
                        "geometry",
                        bool_or(snap.and_then(|s| s.get("geometry")), true),
                    ),
                    (
                        "objects",
                        bool_or(snap.and_then(|s| s.get("objects")), true),
                    ),
                    (
                        "pixelGrid",
                        bool_or(snap.and_then(|s| s.get("pixelGrid")), true),
                    ),
                    (
                        "halfPixel",
                        bool_or(snap.and_then(|s| s.get("halfPixel")), false),
                    ),
                ],
                snap,
                &[],
            )
        });
        let nudge = parse_section_value(obj.and_then(|o| o.get("nudge")), &|nudge| {
            finish_section(
                vec![
                    ("small", nudge_or(nudge.and_then(|n| n.get("small")), 1.0)),
                    ("large", nudge_or(nudge.and_then(|n| n.get("large")), 10.0)),
                ],
                nudge,
                &[],
            )
        });
        finish_section(vec![("snapping", snapping), ("nudge", nudge)], obj, &[])
    });
    let navigation = parse_section_value(root.get("navigation"), &|obj| {
        let zoom = pick_number(obj.and_then(|o| o.get("zoomSpeed")), &ZOOM_SPEEDS, 1.0);
        finish_section(
            vec![
                ("zoomSpeed", zoom),
                (
                    "wheelZoom",
                    bool_or(obj.and_then(|o| o.get("wheelZoom")), false),
                ),
                (
                    "invertZoom",
                    bool_or(obj.and_then(|o| o.get("invertZoom")), false),
                ),
            ],
            obj,
            &[],
        )
    });
    let rendering = parse_section_value(root.get("rendering"), &|obj| {
        let canvas_mode = pick_string(
            obj.and_then(|o| o.get("canvasMode")),
            &CANVAS_RENDERING_MODES,
            "retained",
        );
        finish_section(
            vec![
                ("canvasMode", canvas_mode),
                (
                    "ultralight",
                    bool_or(obj.and_then(|o| o.get("ultralight")), false),
                ),
            ],
            obj,
            &[],
        )
    });
    let view = parse_section_value(root.get("view"), &|obj| {
        finish_section(
            vec![
                (
                    "pixelGrid",
                    bool_or(obj.and_then(|o| o.get("pixelGrid")), true),
                ),
                (
                    "layoutGrids",
                    bool_or(obj.and_then(|o| o.get("layoutGrids")), true),
                ),
            ],
            obj,
            &[],
        )
    });
    let workspace = parse_section_value(root.get("workspace"), &|obj| {
        finish_section(
            vec![(
                "layersOpen",
                bool_or(obj.and_then(|o| o.get("layersOpen")), false),
            )],
            obj,
            &["propertiesOpen"],
        )
    });
    let design_check = parse_section_value(root.get("designCheck"), &|obj| {
        let preset = pick_string(
            obj.and_then(|o| o.get("preset")),
            &DESIGN_CHECK_PRESETS,
            "recommended",
        );
        let disabled = parse_disabled_rules(obj.and_then(|o| o.get("disabledRules")));
        finish_section(
            vec![("preset", preset), ("disabledRules", disabled)],
            obj,
            &["showOnCanvas"],
        )
    });
    let comments = parse_section_value(root.get("comments"), &|obj| {
        let sort = pick_string(obj.and_then(|o| o.get("sort")), &COMMENT_SORTS, "newest");
        finish_section(
            vec![
                (
                    "showOnCanvas",
                    bool_or(obj.and_then(|o| o.get("showOnCanvas")), true),
                ),
                (
                    "showResolved",
                    bool_or(obj.and_then(|o| o.get("showResolved")), false),
                ),
                (
                    "onlyPage",
                    bool_or(obj.and_then(|o| o.get("onlyPage")), false),
                ),
                (
                    "onlyMine",
                    bool_or(obj.and_then(|o| o.get("onlyMine")), false),
                ),
                ("sort", sort),
            ],
            obj,
            &[],
        )
    });
    let toolbar = parse_toolbar(root.get("toolbar"));
    let onboarding = parse_section_value(root.get("onboarding"), &|obj| {
        let ai_setup = pick_string(
            obj.and_then(|o| o.get("aiSetup")),
            &AI_SETUP_STATES,
            "pending",
        );
        finish_section(vec![("aiSetup", ai_setup)], obj, &[])
    });
    let notifications = parse_section_value(root.get("notifications"), &|obj| {
        finish_section(
            vec![
                (
                    "agentNeedsInput",
                    bool_or(obj.and_then(|o| o.get("agentNeedsInput")), true),
                ),
                (
                    "agentFinished",
                    bool_or(obj.and_then(|o| o.get("agentFinished")), false),
                ),
                (
                    "agentFailed",
                    bool_or(obj.and_then(|o| o.get("agentFailed")), false),
                ),
            ],
            obj,
            &[],
        )
    });
    let prompts = parse_section_value(root.get("prompts"), &|obj| {
        let review = nullable_string(obj.and_then(|o| o.get("review")));
        let title = nullable_string(obj.and_then(|o| o.get("title")));
        let summary = nullable_string(obj.and_then(|o| o.get("summary")));
        let design = parse_section_value(obj.and_then(|o| o.get("design")), &|design| {
            let mode = pick_string(
                design.and_then(|d| d.get("mode")),
                &DESIGN_PROMPT_MODES,
                "add",
            );
            let text = match design.and_then(|d| d.get("text")) {
                Some(Value::String(text)) => Value::String(text.clone()),
                _ => Value::String(String::new()),
            };
            finish_section(vec![("mode", mode), ("text", text)], design, &[])
        });
        finish_section(
            vec![
                ("review", review),
                ("title", title),
                ("summary", summary),
                ("design", design),
            ],
            obj,
            &[],
        )
    });
    finish_section(
        vec![
            ("appearance", appearance),
            ("chat", chat),
            ("files", files),
            ("version", version),
            ("recovery", recovery),
            ("editing", editing),
            ("navigation", navigation),
            ("rendering", rendering),
            ("view", view),
            ("workspace", workspace),
            ("designCheck", design_check),
            ("comments", comments),
            ("toolbar", toolbar),
            ("onboarding", onboarding),
            ("notifications", notifications),
            ("prompts", prompts),
        ],
        Some(root),
        &["sharing"],
    )
}

/// `readStoredAppPreferences`: invalid JSON or a bad root falls back to defaults.
pub fn read_stored_app_preferences(raw: &str) -> Value {
    match serde_json::from_str::<Value>(raw) {
        Ok(value @ Value::Object(_)) => parse_app_preferences(&value),
        _ => default_app_preferences(),
    }
}

// ---------------------------------------------------------------------------------------------
// Automation settings (`src/app/settings/automation.ts`)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct PreferencesState {
    pub preferences: Value,
    pub theme: String,
    pub locale: String,
}

impl Default for PreferencesState {
    fn default() -> Self {
        Self {
            preferences: default_app_preferences(),
            theme: DEFAULT_THEME.to_owned(),
            locale: DEFAULT_LOCALE.to_owned(),
        }
    }
}

impl PreferencesState {
    /// `readAutomationSettings`: the settings automation clients may read and change.
    pub fn read_automation_settings(&self) -> Value {
        let prefs = &self.preferences;
        let appearance = prefs.get("appearance").cloned().unwrap_or(json!({}));
        let chat = prefs.get("chat").cloned().unwrap_or(json!({}));
        let editing = prefs.get("editing").cloned().unwrap_or(json!({}));
        let rendering = prefs.get("rendering").cloned().unwrap_or(json!({}));
        let recovery = prefs.get("recovery").cloned().unwrap_or(json!({}));
        let design_check = prefs.get("designCheck").cloned().unwrap_or(json!({}));
        json!({
            "appearance": {
                "theme": self.theme,
                "language": self.locale,
                "animations": appearance.get("animations").cloned().unwrap_or(json!("system")),
                "accent": appearance.get("accent").cloned().unwrap_or_else(default_accent),
            },
            "editing": {
                "snapping": editing.get("snapping").cloned().unwrap_or(json!({})),
                "nudge": editing.get("nudge").cloned().unwrap_or(json!({})),
            },
            "rendering": rendering,
            "recovery": recovery,
            "chat": chat,
            "designCheck": {
                "preset": design_check.get("preset").cloned().unwrap_or(json!("recommended")),
                "disabledRules": design_check.get("disabledRules").cloned().unwrap_or(json!([])),
            }
        })
    }

    /// `updateAutomationSettings`: validates a partial patch, applies it, returns the result.
    pub fn update_automation_settings(&mut self, input: &Value) -> Result<Value, String> {
        let patch = validate_automation_patch(input).map_err(|(path, message)| {
            if path.is_empty() {
                format!("Invalid settings: {message}")
            } else {
                format!("Invalid settings at \"{path}\": {message}")
            }
        })?;
        let Some(patch_object) = patch.as_object() else {
            return Err("Invalid settings: Invalid type: Expected Object but received null".into());
        };
        if let Some(appearance) = patch_object.get("appearance").and_then(Value::as_object) {
            if let Some(theme) = appearance.get("theme").and_then(Value::as_str) {
                self.theme = theme.to_owned();
            }
            if let Some(language) = appearance.get("language").and_then(Value::as_str) {
                self.locale = language.to_owned();
            }
        }
        let mut current = self.preferences.clone();
        if let Some(patch_appearance) = patch_object.get("appearance").and_then(Value::as_object)
            && let Some(current_appearance) =
                current.get_mut("appearance").and_then(Value::as_object_mut)
        {
            for key in ["animations", "accent"] {
                if let Some(value) = patch_appearance.get(key) {
                    current_appearance.insert(key.to_owned(), value.clone());
                }
            }
        }
        for section in ["rendering", "recovery", "chat"] {
            if let Some(patch_section) = patch_object.get(section).and_then(Value::as_object)
                && let Some(current_section) =
                    current.get_mut(section).and_then(Value::as_object_mut)
            {
                for (key, value) in patch_section {
                    current_section.insert(key.clone(), value.clone());
                }
            }
        }
        if let Some(editing_patch) = patch_object.get("editing").and_then(Value::as_object)
            && let Some(current_editing) = current.get_mut("editing").and_then(Value::as_object_mut)
        {
            for (section, key) in [("snapping", "snapping"), ("nudge", "nudge")] {
                if let Some(patch_section) = editing_patch.get(section).and_then(Value::as_object)
                    && let Some(current_section) =
                        current_editing.get_mut(key).and_then(Value::as_object_mut)
                {
                    for (field, value) in patch_section {
                        current_section.insert(field.clone(), value.clone());
                    }
                }
            }
        }
        if let Some(design_check) = patch_object.get("designCheck").and_then(Value::as_object)
            && !design_check.is_empty()
            && let Some(current_section) = current
                .get_mut("designCheck")
                .and_then(Value::as_object_mut)
        {
            for (key, value) in design_check {
                current_section.insert(key.clone(), value.clone());
            }
        }
        self.preferences = current;
        Ok(self.read_automation_settings())
    }
}

type Issue = (String, String);

fn js_number_string(value: f64) -> String {
    if value.is_finite() && value.fract() == 0.0 && value.abs() <= 9_007_199_254_740_992.0 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "whole finite number within the safe integer range"
        )]
        let integer = value as i64;
        return integer.to_string();
    }
    format!("{value}")
}

fn received_text(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(value) => value.to_string(),
        Value::Number(number) => {
            if let Some(float) = number.as_f64() {
                js_number_string(float)
            } else {
                number.to_string()
            }
        }
        Value::String(text) => format!("\"{text}\""),
        Value::Array(_) => "Array".into(),
        Value::Object(_) => "Object".into(),
    }
}

fn picklist_message(options: &[String]) -> String {
    let quoted: Vec<String> = options
        .iter()
        .map(|option| format!("\"{option}\""))
        .collect();
    format!("({})", quoted.join(" | "))
}

fn expect_picklist(value: &Value, options: &[&str], path: &str) -> Result<Value, Issue> {
    match value.as_str() {
        Some(text) if options.contains(&text) => Ok(Value::String(text.to_owned())),
        _ => {
            let options: Vec<String> = options.iter().map(|option| (*option).to_owned()).collect();
            Err((
                path.to_owned(),
                format!(
                    "Invalid type: Expected {} but received {}",
                    picklist_message(&options),
                    received_text(value)
                ),
            ))
        }
    }
}

fn expect_bool(value: &Value, path: &str) -> Result<Value, Issue> {
    match value.as_bool() {
        Some(value) => Ok(Value::Bool(value)),
        None => Err((
            path.to_owned(),
            format!(
                "Invalid type: Expected boolean but received {}",
                received_text(value)
            ),
        )),
    }
}

fn expect_integer(value: &Value, min: i64, max: i64, path: &str) -> Result<Value, Issue> {
    let Some(number) = value.as_f64() else {
        return Err((
            path.to_owned(),
            format!(
                "Invalid type: Expected number but received {}",
                received_text(value)
            ),
        ));
    };
    if number.fract() != 0.0 {
        return Err((
            path.to_owned(),
            format!("Invalid integer: Received {}", received_text(value)),
        ));
    }
    if number < min as f64 {
        return Err((
            path.to_owned(),
            format!(
                "Invalid value: Expected >={min} but received {}",
                received_text(value)
            ),
        ));
    }
    if number > max as f64 {
        return Err((
            path.to_owned(),
            format!(
                "Invalid value: Expected <={max} but received {}",
                received_text(value)
            ),
        ));
    }
    #[expect(clippy::cast_possible_truncation, reason = "checked integer range")]
    Ok(json!(number as i64))
}

fn expect_nudge(value: &Value, path: &str) -> Result<Value, Issue> {
    let Some(number) = value.as_f64() else {
        return Err((
            path.to_owned(),
            format!(
                "Invalid type: Expected number but received {}",
                received_text(value)
            ),
        ));
    };
    if number < NUDGE_DISTANCE_MIN {
        return Err((
            path.to_owned(),
            format!(
                "Invalid value: Expected >={NUDGE_DISTANCE_MIN} but received {}",
                received_text(value)
            ),
        ));
    }
    if number > NUDGE_DISTANCE_MAX {
        return Err((
            path.to_owned(),
            format!(
                "Invalid value: Expected <={NUDGE_DISTANCE_MAX} but received {}",
                received_text(value)
            ),
        ));
    }
    Ok(value.clone())
}

fn received_optional(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(value) => received_text(value),
    }
}

fn expect_accent(value: &Value, path: &str) -> Result<Value, Issue> {
    let object = match value {
        Value::Object(map) => map.clone(),
        Value::Array(_) => Map::new(),
        _ => {
            return Err((
                path.to_owned(),
                format!(
                    "Invalid type: Expected Object but received {}",
                    received_text(value)
                ),
            ));
        }
    };
    let kind = object.get("kind").and_then(Value::as_str);
    match kind {
        Some("preset") => {
            let Some(preset) = object.get("preset") else {
                return Err((
                    format!("{path}.preset"),
                    "Invalid key: Expected \"preset\" but received undefined".into(),
                ));
            };
            let preset = expect_picklist(preset, &ACCENT_PRESETS, &format!("{path}.preset"))?;
            let mut map = Map::new();
            map.insert("kind".into(), Value::String("preset".into()));
            map.insert("preset".into(), preset);
            Ok(Value::Object(map))
        }
        Some("custom") => {
            let Some(color) = object.get("color") else {
                return Err((
                    format!("{path}.color"),
                    "Invalid key: Expected \"color\" but received undefined".into(),
                ));
            };
            let Some(text) = color.as_str() else {
                return Err((
                    format!("{path}.color"),
                    format!(
                        "Invalid type: Expected string but received {}",
                        received_text(color)
                    ),
                ));
            };
            let hex = text.strip_prefix('#').is_some_and(|hex| {
                matches!(hex.len(), 3 | 4 | 6 | 8)
                    && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
            });
            if !hex {
                return Err((
                    format!("{path}.color"),
                    format!("Invalid hex color: Received {}", received_text(color)),
                ));
            }
            if text.len() != 7 {
                return Err((
                    format!("{path}.color"),
                    format!("Invalid length: Expected 7 but received {}", text.len()),
                ));
            }
            let mut map = Map::new();
            map.insert("kind".into(), Value::String("custom".into()));
            map.insert("color".into(), Value::String(text.to_ascii_uppercase()));
            Ok(Value::Object(map))
        }
        Some(kind) => Err((
            format!("{path}.kind"),
            format!(
                "Invalid type: Expected (\"preset\" | \"custom\") but received {}",
                received_text(&Value::String(kind.to_owned()))
            ),
        )),
        None => {
            let received = received_optional(object.get("kind"));
            Err((
                format!("{path}.kind"),
                format!("Invalid type: Expected (\"preset\" | \"custom\") but received {received}"),
            ))
        }
    }
}

fn expect_strict_object<'a>(
    value: &'a Value,
    path: &str,
    entries: &[(&str, bool)],
) -> Result<&'a Map<String, Value>, Issue> {
    let Some(object) = value.as_object() else {
        return Err((
            path.to_owned(),
            format!(
                "Invalid type: Expected Object but received {}",
                received_text(value)
            ),
        ));
    };
    let declared: Vec<&str> = entries.iter().map(|(name, _)| *name).collect();
    for (name, required) in entries {
        if *required && !object.contains_key(*name) {
            return Err((
                join_path(path, name),
                "Invalid type: Expected required but received undefined".into(),
            ));
        }
    }
    for key in object.keys() {
        if !declared.contains(&key.as_str()) {
            return Err((
                join_path(path, key),
                format!("Invalid key: Expected never but received {key:?}"),
            ));
        }
    }
    Ok(object)
}

fn join_path(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_owned()
    } else {
        format!("{path}.{key}")
    }
}

fn validate_automation_patch(input: &Value) -> Result<Value, Issue> {
    let empty = Value::Object(Map::new());
    let input = if let Some(items) = input.as_array() {
        if !items.is_empty() {
            return Err((
                "0".to_owned(),
                "Invalid key: Expected never but received \"0\"".to_owned(),
            ));
        }
        &empty
    } else {
        input
    };
    if !input.is_object() {
        return Err((
            String::new(),
            format!(
                "Invalid type: Expected Object but received {}",
                received_text(input)
            ),
        ));
    }
    let root_fields = [
        "appearance",
        "editing",
        "rendering",
        "recovery",
        "chat",
        "designCheck",
    ];
    let root = expect_strict_object(input, "", &root_fields.map(|field| (field, false)))?;
    let mut output = Map::new();
    if let Some(appearance) = root.get("appearance") {
        let object = expect_strict_object(
            appearance,
            "appearance",
            &[
                ("theme", false),
                ("language", false),
                ("animations", false),
                ("accent", false),
            ],
        )?;
        let mut parsed = Map::new();
        if let Some(theme) = object.get("theme") {
            parsed.insert(
                "theme".into(),
                expect_picklist(theme, &APP_THEMES, "appearance.theme")?,
            );
        }
        if let Some(language) = object.get("language") {
            parsed.insert(
                "language".into(),
                expect_picklist(language, &AVAILABLE_LOCALES, "appearance.language")?,
            );
        }
        if let Some(animations) = object.get("animations") {
            parsed.insert(
                "animations".into(),
                expect_picklist(animations, &ANIMATION_PREFERENCES, "appearance.animations")?,
            );
        }
        if let Some(accent) = object.get("accent") {
            parsed.insert("accent".into(), expect_accent(accent, "appearance.accent")?);
        }
        output.insert("appearance".into(), Value::Object(parsed));
    }
    if let Some(editing) = root.get("editing") {
        let object =
            expect_strict_object(editing, "editing", &[("snapping", false), ("nudge", false)])?;
        let mut parsed = Map::new();
        if let Some(snapping) = object.get("snapping") {
            let snapping_obj = expect_strict_object(
                snapping,
                "editing.snapping",
                &[
                    ("geometry", false),
                    ("objects", false),
                    ("pixelGrid", false),
                    ("halfPixel", false),
                ],
            )?;
            let mut snapping_out = Map::new();
            for field in ["geometry", "objects", "pixelGrid", "halfPixel"] {
                if let Some(value) = snapping_obj.get(field) {
                    snapping_out.insert(
                        field.into(),
                        expect_bool(value, &format!("editing.snapping.{field}"))?,
                    );
                }
            }
            parsed.insert("snapping".into(), Value::Object(snapping_out));
        }
        if let Some(nudge) = object.get("nudge") {
            let nudge_obj = expect_strict_object(
                nudge,
                "editing.nudge",
                &[("small", false), ("large", false)],
            )?;
            let mut nudge_out = Map::new();
            for field in ["small", "large"] {
                if let Some(value) = nudge_obj.get(field) {
                    nudge_out.insert(
                        field.into(),
                        expect_nudge(value, &format!("editing.nudge.{field}"))?,
                    );
                }
            }
            parsed.insert("nudge".into(), Value::Object(nudge_out));
        }
        output.insert("editing".into(), Value::Object(parsed));
    }
    if let Some(rendering) = root.get("rendering") {
        let object = expect_strict_object(
            rendering,
            "rendering",
            &[("canvasMode", false), ("ultralight", false)],
        )?;
        let mut parsed = Map::new();
        if let Some(canvas_mode) = object.get("canvasMode") {
            parsed.insert(
                "canvasMode".into(),
                expect_picklist(canvas_mode, &CANVAS_RENDERING_MODES, "rendering.canvasMode")?,
            );
        }
        if let Some(ultralight) = object.get("ultralight") {
            parsed.insert(
                "ultralight".into(),
                expect_bool(ultralight, "rendering.ultralight")?,
            );
        }
        output.insert("rendering".into(), Value::Object(parsed));
    }
    if let Some(recovery) = root.get("recovery") {
        let object = expect_strict_object(recovery, "recovery", &[("enabled", false)])?;
        let mut parsed = Map::new();
        if let Some(enabled) = object.get("enabled") {
            parsed.insert("enabled".into(), expect_bool(enabled, "recovery.enabled")?);
        }
        output.insert("recovery".into(), Value::Object(parsed));
    }
    if let Some(chat) = root.get("chat") {
        let object = expect_strict_object(
            chat,
            "chat",
            &[
                ("reasoningDisplay", false),
                ("maxAgentSteps", false),
                ("changePreviewSize", false),
                ("followAgents", false),
                ("columnOpen", false),
                ("canvasPrompt", false),
                ("animateEdits", false),
                ("alwaysAllow", false),
                ("turnRenders", false),
                ("compactAutomatically", false),
                ("showTokenUsage", false),
            ],
        )?;
        let mut parsed = Map::new();
        if let Some(value) = object.get("reasoningDisplay") {
            parsed.insert(
                "reasoningDisplay".into(),
                expect_picklist(value, &REASONING_DISPLAYS, "chat.reasoningDisplay")?,
            );
        }
        if let Some(value) = object.get("maxAgentSteps") {
            parsed.insert(
                "maxAgentSteps".into(),
                expect_integer(
                    value,
                    AGENT_STEP_LIMIT_MIN,
                    AGENT_STEP_LIMIT_MAX,
                    "chat.maxAgentSteps",
                )?,
            );
        }
        if let Some(value) = object.get("changePreviewSize") {
            parsed.insert(
                "changePreviewSize".into(),
                expect_picklist(value, &CHANGE_PREVIEW_SIZES, "chat.changePreviewSize")?,
            );
        }
        for field in [
            "followAgents",
            "columnOpen",
            "canvasPrompt",
            "animateEdits",
            "turnRenders",
            "compactAutomatically",
            "showTokenUsage",
        ] {
            if let Some(value) = object.get(field) {
                parsed.insert(field.into(), expect_bool(value, &format!("chat.{field}"))?);
            }
        }
        if object.contains_key("alwaysAllow") {
            return Err((
                "chat.alwaysAllow".into(),
                "This can only be changed in Settings inside the app, not through automation."
                    .into(),
            ));
        }
        output.insert("chat".into(), Value::Object(parsed));
    }
    if let Some(design_check) = root.get("designCheck") {
        let object = expect_strict_object(
            design_check,
            "designCheck",
            &[("preset", false), ("disabledRules", false)],
        )?;
        let mut parsed = Map::new();
        if let Some(preset) = object.get("preset") {
            parsed.insert(
                "preset".into(),
                expect_picklist(preset, &DESIGN_CHECK_PRESETS, "designCheck.preset")?,
            );
        }
        if let Some(rules) = object.get("disabledRules") {
            let Some(items) = rules.as_array() else {
                return Err((
                    "designCheck.disabledRules".into(),
                    format!(
                        "Invalid type: Expected Array but received {}",
                        received_text(rules)
                    ),
                ));
            };
            let mut parsed_rules = Vec::with_capacity(items.len());
            for (index, item) in items.iter().enumerate() {
                parsed_rules.push(expect_picklist(
                    item,
                    &LINT_RULES,
                    &format!("designCheck.disabledRules.{index}"),
                )?);
            }
            parsed.insert("disabledRules".into(), Value::Array(parsed_rules));
        }
        output.insert("designCheck".into(), Value::Object(parsed));
    }
    Ok(Value::Object(output))
}

/// `resolveAgentStepLimit` export for other modules.
pub fn resolve_agent_step_limit_value(value: Option<&Value>) -> i64 {
    resolve_agent_step_limit(value)
}

/// `resolveAppTheme`: 'auto' follows the system preference; an unknown value is dark.
pub fn resolve_app_theme(setting: Option<&Value>, prefers_dark: bool) -> &'static str {
    let theme = setting
        .and_then(Value::as_str)
        .filter(|value| APP_THEMES.contains(value))
        .unwrap_or(DEFAULT_THEME);
    match theme {
        "auto" => {
            if prefers_dark {
                "dark"
            } else {
                "light"
            }
        }
        "light" => "light",
        _ => "dark",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_preferences_match_the_schema() {
        let defaults = default_app_preferences();
        assert_eq!(
            defaults,
            read_stored_app_preferences("not json"),
            "invalid JSON reads as defaults"
        );
        assert_eq!(defaults["files"]["recentLimit"], json!(10));
        assert_eq!(defaults["chat"]["maxAgentSteps"], json!(50));
        assert_eq!(
            defaults["toolbar"]["hidden"],
            json!(["SHAPE_WITH_TEXT", "CONNECTOR"])
        );
    }

    #[test]
    fn keeps_unknown_keys_and_drops_removed_ones() {
        let prefs = parse_app_preferences(&json!({
            "sharing": 3,
            "appearance": {"animations": "off", "extra": 2},
            "chat": {"approveActions": true, "maxAgentSteps": 500},
            "workspace": {"propertiesOpen": true, "layersOpen": true},
            "designCheck": {"showOnCanvas": true},
            "foo": 1
        }));
        assert!(prefs.get("sharing").is_none());
        assert!(prefs.get("foo").is_some());
        assert_eq!(prefs["appearance"]["animations"], json!("off"));
        assert_eq!(prefs["appearance"]["extra"], json!(2));
        assert!(prefs["chat"].get("approveActions").is_none());
        assert_eq!(prefs["chat"]["maxAgentSteps"], json!(500));
        assert!(prefs["workspace"].get("propertiesOpen").is_none());
        assert!(prefs["designCheck"].get("showOnCanvas").is_none());
    }

    #[test]
    fn bad_fields_fall_back_independently() {
        let prefs = parse_app_preferences(&json!({
            "appearance": {"animations": "bogus", "accent": {"kind": "custom", "color": "#aabbcc"}},
            "files": {"recentLimit": 1.5},
            "editing": {"nudge": {"small": 0.05, "large": 1001}},
            "toolbar": {"groups": [["SELECT", "BOGUS", "SELECT", "insert-icon", "HAND", "ZOOM"]], "hidden": ["SELECT", "HAND", "nope"], "weird": 7}
        }));
        assert_eq!(prefs["appearance"]["animations"], json!("system"));
        assert_eq!(
            prefs["appearance"]["accent"],
            json!({"kind": "custom", "color": "#AABBCC"})
        );
        assert_eq!(prefs["files"]["recentLimit"], json!(10));
        assert_eq!(prefs["editing"]["nudge"], json!({"small": 1, "large": 10}));
        assert_eq!(prefs["toolbar"]["weird"], json!(7));
        assert_eq!(
            prefs["toolbar"]["hidden"],
            json!(["HAND", "SHAPE_WITH_TEXT", "CONNECTOR"])
        );
    }

    #[test]
    fn automation_settings_validate_and_apply() {
        let mut state = PreferencesState::default();
        let defaults = state.read_automation_settings();
        assert_eq!(defaults["appearance"]["theme"], json!("dark"));
        assert_eq!(defaults["appearance"]["language"], json!("en"));
        let updated = state
            .update_automation_settings(&json!({
                "appearance": {"theme": "light", "language": "id", "accent": {"kind": "custom", "color": "#aabbcc"}},
                "editing": {"snapping": {"pixelGrid": false}, "nudge": {"small": 2.5}}
            }))
            .expect("valid");
        assert_eq!(updated["appearance"]["theme"], json!("light"));
        assert_eq!(updated["appearance"]["accent"]["color"], json!("#AABBCC"));
        assert_eq!(
            updated["editing"]["nudge"],
            json!({"small": 2.5, "large": 10})
        );
        assert_eq!(
            state.update_automation_settings(&json!({"chat": {"alwaysAllow": true}})),
            Err(
                "Invalid settings at \"chat.alwaysAllow\": This can only be changed in Settings inside the app, not through automation."
                    .into()
            )
        );
        assert_eq!(
            state.update_automation_settings(&json!({"bad": 1})),
            Err(
                "Invalid settings at \"bad\": Invalid key: Expected never but received \"bad\""
                    .into()
            )
        );
        assert_eq!(
            state.update_automation_settings(&json!({"chat": {"maxAgentSteps": 1.5}})),
            Err("Invalid settings at \"chat.maxAgentSteps\": Invalid integer: Received 1.5".into())
        );
        assert_eq!(
            state.update_automation_settings(&json!({"appearance": {"theme": "bogus"}})),
            Err(
                "Invalid settings at \"appearance.theme\": Invalid type: Expected (\"dark\" | \"light\" | \"auto\") but received \"bogus\""
                    .into()
            )
        );
        assert!(state.update_automation_settings(&json!([])).is_ok());
    }
}
