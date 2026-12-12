//! `flowchart/styles.ts`: Mermaid's CSS declarations over a layer's paint.

use std::sync::LazyLock;

use scene_graph::types::Color;

/// What Mermaid's CSS declarations set that a layer can show; `None` colours are `none`.
#[derive(Clone, Default)]
pub struct FlowStyle {
    /// `None` when no declaration set it, `Some(None)` for `none` and `transparent`.
    pub fill: Option<Option<Color>>,
    pub stroke: Option<Option<Color>>,
    pub stroke_width: Option<f64>,
    pub dash_pattern: Option<Vec<f64>>,
    /// The label's colour.
    pub color: Option<Color>,
}

fn color(value: &str) -> Option<Option<Color>> {
    if value == "none" || value == "transparent" {
        return Some(None);
    }
    let parsed = sg_color::try_parse_color(value.to_owned(), None).ok()?;
    let parsed = parsed?;
    let channel = |name: &str| parsed.get(name).and_then(serde_json::Value::as_f64);
    Some(Some(Color {
        r: channel("r")?,
        g: channel("g")?,
        b: channel("b")?,
        a: channel("a")?,
    }))
}

/// The first `!important`, case-insensitively, as JS's non-global `/!important/i` replace sees it.
fn important() -> Option<&'static regex::Regex> {
    static IMPORTANT: LazyLock<Option<regex::Regex>> =
        LazyLock::new(|| regex::Regex::new(r"(?i)!important").ok());
    IMPORTANT.as_ref()
}

fn dash_separator() -> Option<&'static regex::Regex> {
    static DASHES: LazyLock<Option<regex::Regex>> =
        LazyLock::new(|| regex::Regex::new(r"[\s,]+").ok());
    DASHES.as_ref()
}

/// Mermaid's `fill:#f96`, `stroke-width:4px`, … declarations, later ones winning. Declarations no
/// layer property stands for, such as `font-family`, are left out.
#[must_use]
pub fn read_style(declarations: &[String]) -> FlowStyle {
    let mut style = FlowStyle::default();
    for declaration in declarations {
        let Some(colon) = declaration.find(':') else {
            continue;
        };
        let property = declaration[..colon].trim().to_lowercase();
        let raw = &declaration[colon + 1..];
        let value = match important() {
            Some(pattern) => pattern.replace(raw, ""),
            None => raw.into(),
        };
        let value = value.trim().to_owned();
        match property.as_str() {
            "fill" | "background" | "background-color" => {
                if let Some(parsed) = color(&value) {
                    style.fill = Some(parsed);
                }
            }
            "stroke" => {
                if let Some(parsed) = color(&value) {
                    style.stroke = Some(parsed);
                }
            }
            "color" => {
                if let Some(Some(parsed)) = color(&value) {
                    style.color = Some(parsed);
                }
            }
            "stroke-width" => {
                if let Ok(Some(width)) = sg_css::parse_css_number(Some(value))
                    && width >= 0.0
                {
                    style.stroke_width = Some(width);
                }
            }
            "stroke-dasharray" => {
                let dashes: Vec<f64> = dash_separator()
                    .map(|split| {
                        split
                            .split(&value)
                            .filter(|part| !part.is_empty())
                            .filter_map(|part| {
                                sg_css::parse_css_number(Some(part.to_owned()))
                                    .ok()
                                    .flatten()
                                    .filter(|dash| *dash >= 0.0)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if !dashes.is_empty() {
                    style.dash_pattern = Some(if dashes.iter().any(|dash| *dash > 0.0) {
                        dashes
                    } else {
                        Vec::new()
                    });
                }
            }
            _ => {}
        }
    }
    style
}

/// The declarations that style a node or subgraph: `classDef default`, then its classes in order,
/// then its own `style` statements.
#[must_use]
pub fn declarations_for(
    class_defs: &[(String, Vec<String>)],
    classes: &[String],
    styles: &[String],
) -> Vec<String> {
    let declared = |name: &str| {
        class_defs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, styles)| styles.clone())
            .unwrap_or_default()
    };
    let mut declarations = declared("default");
    for class in classes {
        declarations.extend(declared(class));
    }
    declarations.extend(styles.iter().cloned());
    declarations
}
