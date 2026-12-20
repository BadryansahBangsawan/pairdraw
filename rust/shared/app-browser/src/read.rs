//! What a reading of the open page may say (`src/app/browser/read.ts`).
//!
//! The page writes the JSON, so it is checked here and the text is cut. Nothing in it is an
//! instruction, and nothing here inserts HTML or adds a layer.

use serde_json::{Map, Value};

use crate::js::{collapse_space, number_json, parse_json, utf16_len, utf16_slice};

pub const BROWSER_ELEMENT_TEXT_LIMIT: usize = 240;
pub const BROWSER_OUTLINE_TEXT_LIMIT: usize = 80;
pub const BROWSER_OUTLINE_LIMIT: usize = 24;
pub const BROWSER_SELECTOR_LIMIT: usize = 500;

pub const BROWSER_READ_UNREADABLE: &str = "The page returned nothing we can read.";
pub const BROWSER_ELEMENT_MISSING: &str = "The element is not on the page";
pub const BROWSER_SELECTOR_TOO_LONG: &str = "The selector is too long.";

/// A reply longer than this is refused before it is parsed.
const MAX_RAW_LENGTH: usize = 64_000;

/// One element's reading.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ElementReading {
    pub tag: String,
    pub role: String,
    pub text: String,
    pub box_: ElementBox,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OutlineHeading {
    pub text: String,
    pub selector: String,
    pub level: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OutlineLink {
    pub text: String,
    pub selector: String,
    pub href: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OutlineButton {
    pub text: String,
    pub selector: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OutlineInput {
    pub label: String,
    pub input_type: String,
    pub selector: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageOutline {
    pub headings: Vec<OutlineHeading>,
    pub links: Vec<OutlineLink>,
    pub buttons: Vec<OutlineButton>,
    pub inputs: Vec<OutlineInput>,
}

fn is_record(value: &Value) -> bool {
    matches!(value, Value::Object(_))
}

/// `cut(value, limit)`: collapse runs of whitespace to one space, trim, then keep at most `limit`
/// UTF-16 code units.
fn cut(value: Option<&Value>, limit: usize) -> Option<String> {
    let Value::String(text) = value? else {
        return None;
    };
    let flat = collapse_space(text);
    if utf16_len(&flat) > limit {
        Some(utf16_slice(&flat, limit))
    } else {
        Some(flat)
    }
}

/// A link address the model may see. Anything else, including a script address, is dropped.
fn public_href(value: Option<&Value>) -> Option<String> {
    let text = cut(value, BROWSER_OUTLINE_TEXT_LIMIT)?;
    let lower = text.to_lowercase();
    if lower.starts_with("https://")
        || lower.starts_with("http://")
        || text.starts_with('/')
        || text.starts_with('#')
        || text.starts_with('?')
        || text.starts_with("./")
        || text.starts_with("../")
    {
        return Some(text);
    }
    Some(String::new())
}

fn page_value(raw: &str) -> Option<Value> {
    if utf16_len(raw) > MAX_RAW_LENGTH {
        return None;
    }
    parse_json(raw)
}

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_object().and_then(|object| object.get(key))
}

fn finite_number(value: Option<&Value>) -> Option<f64> {
    value
        .and_then(Value::as_f64)
        .filter(|number| number.is_finite())
}

fn element_from(value: &Value) -> Option<ElementReading> {
    if !is_record(value) {
        return None;
    }
    let tag = cut(field(value, "tag"), 40)?;
    let role = cut(field(value, "role"), 40)?;
    let text = cut(field(value, "text"), BROWSER_ELEMENT_TEXT_LIMIT)?;
    let box_value = field(value, "box")?;
    if !is_record(box_value) {
        return None;
    }
    let box_ = ElementBox {
        x: finite_number(field(box_value, "x"))?,
        y: finite_number(field(box_value, "y"))?,
        width: finite_number(field(box_value, "width"))?,
        height: finite_number(field(box_value, "height"))?,
    };
    Some(ElementReading {
        tag,
        role,
        text,
        box_,
    })
}

fn outline_items<T>(
    value: Option<&Value>,
    mut map: impl FnMut(&Value) -> Option<T>,
) -> Option<Vec<T>> {
    let items = value?.as_array()?;
    let mut out = Vec::new();
    for item in items {
        if out.len() >= BROWSER_OUTLINE_LIMIT {
            break;
        }
        if let Some(mapped) = map(item) {
            out.push(mapped);
        }
    }
    Some(out)
}

fn outline_from(value: &Value) -> Option<PageOutline> {
    if !is_record(value) {
        return None;
    }
    let headings = outline_items(field(value, "headings"), |item| {
        if !is_record(item) {
            return None;
        }
        let level = field(item, "level")?.as_f64()?;
        let text = cut(field(item, "text"), BROWSER_OUTLINE_TEXT_LIMIT)?;
        let selector = cut(field(item, "selector"), BROWSER_SELECTOR_LIMIT)?;
        Some(OutlineHeading {
            text,
            selector,
            level,
        })
    })?;
    let links = outline_items(field(value, "links"), |item| {
        if !is_record(item) {
            return None;
        }
        let text = cut(field(item, "text"), BROWSER_OUTLINE_TEXT_LIMIT)?;
        let href = public_href(field(item, "href"))?;
        let selector = cut(field(item, "selector"), BROWSER_SELECTOR_LIMIT)?;
        Some(OutlineLink {
            text,
            selector,
            href,
        })
    })?;
    let buttons = outline_items(field(value, "buttons"), |item| {
        if !is_record(item) {
            return None;
        }
        let text = cut(field(item, "text"), BROWSER_OUTLINE_TEXT_LIMIT)?;
        let selector = cut(field(item, "selector"), BROWSER_SELECTOR_LIMIT)?;
        Some(OutlineButton { text, selector })
    })?;
    let inputs = outline_items(field(value, "inputs"), |item| {
        if !is_record(item) {
            return None;
        }
        let label = cut(field(item, "label"), BROWSER_OUTLINE_TEXT_LIMIT)?;
        let input_type = cut(field(item, "type"), 40)?;
        let selector = cut(field(item, "selector"), BROWSER_SELECTOR_LIMIT)?;
        Some(OutlineInput {
            label,
            input_type,
            selector,
        })
    })?;
    // Valibot's pageOutlineSchema: every heading needs an integer level 1..=6, and the arrays
    // hold at most 24 items (already cut above).
    if headings.iter().any(|heading| {
        !heading.level.is_finite()
            || heading.level.fract() != 0.0
            || !(1.0..=6.0).contains(&heading.level)
    }) {
        return None;
    }
    Some(PageOutline {
        headings,
        links,
        buttons,
        inputs,
    })
}

/// The reading as the JSON object `acceptElementReading` returns, in Valibot's key order:
/// `{ untrustedPageText: true, tag, role, text, box: { x, y, width, height } }`.
pub fn reading_json(reading: &ElementReading) -> Value {
    let mut out = Map::new();
    out.insert("untrustedPageText".into(), Value::Bool(true));
    out.insert("tag".into(), Value::String(reading.tag.clone()));
    out.insert("role".into(), Value::String(reading.role.clone()));
    out.insert("text".into(), Value::String(reading.text.clone()));
    let mut box_map = Map::new();
    box_map.insert("x".into(), number_json(reading.box_.x));
    box_map.insert("y".into(), number_json(reading.box_.y));
    box_map.insert("width".into(), number_json(reading.box_.width));
    box_map.insert("height".into(), number_json(reading.box_.height));
    out.insert("box".into(), Value::Object(box_map));
    Value::Object(out)
}

/// The outline as the JSON object `acceptPageOutline` returns, in Valibot's key order.
pub fn outline_json(outline: &PageOutline) -> Value {
    let mut out = Map::new();
    out.insert("untrustedPageText".into(), Value::Bool(true));
    let headings: Vec<Value> = outline
        .headings
        .iter()
        .map(|heading| {
            let mut item = Map::new();
            // pageOutlineSchema spreads outlineItemSchema ({ text, selector }) before `level`.
            item.insert("text".into(), Value::String(heading.text.clone()));
            item.insert("selector".into(), Value::String(heading.selector.clone()));
            item.insert("level".into(), number_json(heading.level));
            Value::Object(item)
        })
        .collect();
    out.insert("headings".into(), Value::Array(headings));
    let links: Vec<Value> = outline
        .links
        .iter()
        .map(|link| {
            let mut item = Map::new();
            item.insert("text".into(), Value::String(link.text.clone()));
            item.insert("selector".into(), Value::String(link.selector.clone()));
            item.insert("href".into(), Value::String(link.href.clone()));
            Value::Object(item)
        })
        .collect();
    out.insert("links".into(), Value::Array(links));
    let buttons: Vec<Value> = outline
        .buttons
        .iter()
        .map(|button| {
            let mut item = Map::new();
            item.insert("text".into(), Value::String(button.text.clone()));
            item.insert("selector".into(), Value::String(button.selector.clone()));
            Value::Object(item)
        })
        .collect();
    out.insert("buttons".into(), Value::Array(buttons));
    let inputs: Vec<Value> = outline
        .inputs
        .iter()
        .map(|input| {
            let mut item = Map::new();
            item.insert("label".into(), Value::String(input.label.clone()));
            item.insert("type".into(), Value::String(input.input_type.clone()));
            item.insert("selector".into(), Value::String(input.selector.clone()));
            Value::Object(item)
        })
        .collect();
    out.insert("inputs".into(), Value::Array(inputs));
    Value::Object(out)
}

/// One element's reading, or a fixed sentence. A miss is not a layer.
pub fn accept_element_reading(raw: &str) -> Result<Value, String> {
    let value = page_value(raw);
    if value
        .as_ref()
        .and_then(|v| field(v, "missing"))
        .is_some_and(|missing| missing == &Value::Bool(true))
    {
        return Err(BROWSER_ELEMENT_MISSING.to_owned());
    }
    let element = value
        .as_ref()
        .and_then(element_from)
        .ok_or_else(|| BROWSER_READ_UNREADABLE.to_owned())?;
    Ok(reading_json(&element))
}

/// The page outline, or a fixed sentence. Link addresses that are not pages are blank.
pub fn accept_page_outline(raw: &str) -> Result<Value, String> {
    let outline = page_value(raw)
        .as_ref()
        .and_then(outline_from)
        .ok_or_else(|| BROWSER_READ_UNREADABLE.to_owned())?;
    Ok(outline_json(&outline))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_and_a_broken_reading_are_refused() {
        assert_eq!(
            accept_element_reading(r#"{"missing":true}"#),
            Err(BROWSER_ELEMENT_MISSING.to_owned())
        );
        assert_eq!(
            accept_element_reading(r#"{"tag":1}"#),
            Err(BROWSER_READ_UNREADABLE.to_owned())
        );
        assert_eq!(
            accept_page_outline("not json"),
            Err(BROWSER_READ_UNREADABLE.to_owned())
        );
    }

    #[test]
    fn outline_items_are_capped_and_script_links_are_blank() {
        let headings: Vec<Value> = (0..30)
            .map(|index| {
                serde_json::json!({
                    "level": 2,
                    "text": format!("H{index}"),
                    "selector": format!("h2:nth-of-type({})", index + 1)
                })
            })
            .collect();
        let raw = serde_json::json!({
            "headings": headings,
            "links": [{"text": "Bad", "href": "javascript:alert(1)", "selector": "a"}],
            "buttons": [],
            "inputs": [{"label": 1}]
        })
        .to_string();
        let outline = accept_page_outline(&raw).unwrap_or_else(|_| Value::Null);
        assert_eq!(
            outline
                .get("headings")
                .and_then(Value::as_array)
                .map(Vec::len),
            Some(24)
        );
        assert_eq!(
            outline
                .get("links")
                .and_then(Value::as_array)
                .and_then(|links| links.first())
                .and_then(|link| link.get("href"))
                .and_then(Value::as_str),
            Some("")
        );
        assert_eq!(
            outline
                .get("inputs")
                .and_then(Value::as_array)
                .map(Vec::len),
            Some(0)
        );
    }
}
