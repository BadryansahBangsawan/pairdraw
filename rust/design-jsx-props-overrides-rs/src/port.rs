//! The Rust port of `normalizeStyleProps` in `packages/design-jsx/src/props-overrides.ts`.
//!
//! `applySizeOverrides`, `shapeOverrides` and `propsToOverrides` stay in TypeScript because
//! their types reference `SceneNode`.

#![forbid(unsafe_code)]

use crate::js;
use js_value::{JsObject, JsValue as Jv, ops};

struct StyleRule {
    name: &'static str,
    aliases: &'static [&'static str],
    style_keys: &'static [&'static str],
    px: bool,
}

const STYLE_RULES: [StyleRule; 10] = [
    StyleRule {
        name: "bg",
        aliases: &["bg", "fill", "background", "backgroundColor"],
        style_keys: &["background", "backgroundColor"],
        px: false,
    },
    StyleRule {
        name: "color",
        aliases: &["color"],
        style_keys: &["color"],
        px: false,
    },
    StyleRule {
        name: "stroke",
        aliases: &["stroke", "border", "borderColor"],
        style_keys: &["borderColor"],
        px: false,
    },
    StyleRule {
        name: "strokeWidth",
        aliases: &["strokeWidth"],
        style_keys: &["borderWidth"],
        px: true,
    },
    StyleRule {
        name: "rounded",
        aliases: &["rounded", "cornerRadius", "borderRadius"],
        style_keys: &["borderRadius"],
        px: true,
    },
    StyleRule {
        name: "size",
        aliases: &["size", "fontSize"],
        style_keys: &["fontSize"],
        px: true,
    },
    StyleRule {
        name: "weight",
        aliases: &["weight", "fontWeight"],
        style_keys: &["fontWeight"],
        px: false,
    },
    StyleRule {
        name: "w",
        aliases: &["w", "width"],
        style_keys: &["width"],
        px: true,
    },
    StyleRule {
        name: "h",
        aliases: &["h", "height"],
        style_keys: &["height"],
        px: true,
    },
    StyleRule {
        name: "opacity",
        aliases: &["opacity"],
        style_keys: &["opacity"],
        px: false,
    },
];

fn spread_js(value: &Jv) -> JsObject {
    let mut out = JsObject::new();
    match value {
        Jv::Object(o) => {
            for (k, v) in o.iter() {
                out.insert(k, v.clone());
            }
        }
        Jv::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                out.insert(&i.to_string(), item.clone());
            }
        }
        Jv::String(units) => {
            for (i, &unit) in units.iter().enumerate() {
                out.insert(&i.to_string(), Jv::String(vec![unit]));
            }
        }
        Jv::Bytes(bytes) | Jv::Buffer(bytes) => {
            for (i, &b) in bytes.iter().enumerate() {
                out.insert(&i.to_string(), Jv::Number(f64::from(b)));
            }
        }
        _ => {}
    }
    out
}

fn is_style_object(value: &Jv) -> bool {
    matches!(
        value,
        Jv::Object(_) | Jv::Map(_) | Jv::Set(_) | Jv::Date(_) | Jv::Bytes(_) | Jv::Buffer(_)
    )
}

fn has_prop(props: &JsObject, aliases: &[&str]) -> bool {
    aliases
        .iter()
        .any(|key| props.get(*key).is_some_and(|v| !ops::nullish(v)))
}

fn number_from_px(value: &Jv) -> Result<Jv, String> {
    Ok(match value {
        Jv::Number(n) => Jv::Number(*n),
        Jv::String(units) => match sg_css::parse_css_number(Some(String::from_utf16_lossy(units)))?
        {
            Some(n) => Jv::Number(n),
            None => Jv::Undefined,
        },
        _ => Jv::Undefined,
    })
}

/// Port of `normalizeStyleProps` (`packages/design-jsx/src/props-overrides.ts:49`).
pub fn normalize_style_props(props: serde_json::Value) -> Result<serde_json::Value, String> {
    let js_props = js_value::from_marker_json(&props.to_string())?;
    let style = ops::get(&js_props, "style")?;
    if !is_style_object(&style) {
        return Ok(props);
    }
    let mut normalized = spread_js(&js_props);
    for rule in &STYLE_RULES {
        if has_prop(&normalized, rule.aliases) {
            continue;
        }
        for key in rule.style_keys {
            let val = ops::get(&style, key)?;
            if val != Jv::Undefined {
                let value = if rule.px { number_from_px(&val)? } else { val };
                normalized.insert(rule.name, value);
                break;
            }
        }
    }
    js::from_json(&js_value::to_marker_json(&Jv::Object(normalized)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_style_keys_unless_props_set_alias() {
        let out = normalize_style_props(json!({
            "width": 100,
            "style": { "width": "200px", "height": "50px", "borderRadius": "1.5rem", "backgroundColor": "#fff" }
        }))
        .unwrap();
        assert_eq!(out["width"], 100);
        assert!(out.get("w").is_none());
        assert_eq!(out["h"], 50);
        assert_eq!(out["rounded"], 24);
        assert_eq!(out["bg"], "#fff");
    }

    #[test]
    fn leaves_props_when_style_missing_or_array() {
        let input = json!({ "style": [1, 2] });
        assert_eq!(normalize_style_props(input.clone()).unwrap(), input);
        assert!(normalize_style_props(serde_json::Value::Null).is_err());
    }
}
