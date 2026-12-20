//! Comments app logic (`src/app/comments/`): the Figma-style Markdown formatting of a comment
//! being written and the stroke geometry of a drawn comment region.

pub mod format;
pub mod region;

use serde_json::{Map, Value};

/// `CommentDraft` (`draft.ts:9`): a comment being written, where its pin goes and the stroke
/// drawn around its area.
#[derive(Clone, Debug, PartialEq)]
pub struct CommentDraft {
    pub page_id: String,
    pub x: f64,
    pub y: f64,
    pub region: Option<Value>,
}

impl CommentDraft {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("pageId".into(), Value::String(self.page_id.clone()));
        map.insert(
            "x".into(),
            serde_json::Number::from_f64(self.x).map_or(Value::Null, Value::Number),
        );
        map.insert(
            "y".into(),
            serde_json::Number::from_f64(self.y).map_or(Value::Null, Value::Number),
        );
        if let Some(region) = &self.region {
            map.insert("region".into(), region.clone());
        }
        Value::Object(map)
    }

    pub fn from_json(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        let page_id = object.get("pageId")?.as_str()?.to_owned();
        let x = object.get("x")?.as_f64()?;
        let y = object.get("y")?.as_f64()?;
        Some(Self {
            page_id,
            x,
            y,
            region: object.get("region").cloned(),
        })
    }
}
