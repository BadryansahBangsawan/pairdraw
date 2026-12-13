//! `iconToSVG` (`@iconify/utils`), the box and body `buildIconData`
//! (`packages/core/src/icons/svg.ts:336`) renders before extracting paths: the icon's own
//! `rotate`, `hFlip` and `vFlip` turn the body with a `<g transform>` and, for a quarter turn,
//! swap the box's sides.

use js_value::{JsValue, ops};

/// The rendered icon: the body to extract paths from and the `[x, y, width, height]` viewBox.
pub struct IconifySvg {
    pub body: String,
    pub view_box: [f64; 4],
}

fn member<'a>(icon: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match icon {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

/// `{...defaults, ...icon}` for one number: `undefined` takes the default, `null` reads `0` as JS
/// arithmetic does.
fn number(icon: &JsValue, key: &str, default: f64) -> f64 {
    match member(icon, key) {
        None | Some(JsValue::Undefined) => default,
        Some(JsValue::Number(n)) => *n,
        Some(JsValue::Null) => 0.0,
        Some(JsValue::Bool(b)) => f64::from(u8::from(*b)),
        _ => f64::NAN,
    }
}

fn boolean(icon: &JsValue, key: &str) -> bool {
    matches!(member(icon, key), Some(value) if ops::truthy(value))
}

fn number_text(value: f64) -> String {
    String::from_utf16_lossy(&ops::to_js_string(&JsValue::Number(value)).unwrap_or_default())
}

/// `wrapSVGContent(body, start, end)`: `<defs>` stay in front, everything else is wrapped.
fn wrap_svg_content(body: &str, start: &str, end: &str) -> String {
    let mut defs = String::new();
    let mut content = body.to_owned();
    while let Some(index) = content.find("<defs") {
        let Some(open) = content[index..].find('>').map(|at| index + at) else {
            break;
        };
        let Some(close) = content.find("</defs") else {
            break;
        };
        let Some(close_end) = content[close..].find('>').map(|at| close + at) else {
            break;
        };
        defs.push_str(content[open + 1..close].trim());
        content = format!("{}{}", content[..index].trim(), &content[close_end + 1..]);
    }
    if defs.is_empty() {
        format!("{start}{content}{end}")
    } else {
        format!("<defs>{defs}</defs>{start}{content}{end}")
    }
}

/// `iconToSVG(icon)` with no customisations.
pub fn iconify_svg(icon: &JsValue) -> Result<IconifySvg, String> {
    let JsValue::String(body) = member(icon, "body").cloned().unwrap_or(JsValue::Undefined) else {
        return Err(
            "TypeError: Cannot read properties of undefined (reading 'replace')".to_owned(),
        );
    };
    let mut left = number(icon, "left", 0.0);
    let mut top = number(icon, "top", 0.0);
    let mut width = number(icon, "width", 16.0);
    let mut height = number(icon, "height", 16.0);
    let mut body = String::from_utf16_lossy(&body);
    let h_flip = boolean(icon, "hFlip");
    let v_flip = boolean(icon, "vFlip");
    let mut rotation = number(icon, "rotate", 0.0);
    let mut transformations: Vec<String> = Vec::new();
    if h_flip {
        if v_flip {
            rotation += 2.0;
        } else {
            transformations.push(format!(
                "translate({} {})",
                number_text(width + left),
                number_text(0.0 - top)
            ));
            transformations.push("scale(-1 1)".to_owned());
            top = 0.0;
            left = 0.0;
        }
    } else if v_flip {
        transformations.push(format!(
            "translate({} {})",
            number_text(0.0 - left),
            number_text(height + top)
        ));
        transformations.push("scale(1 -1)".to_owned());
        top = 0.0;
        left = 0.0;
    }
    if rotation < 0.0 {
        rotation -= (rotation / 4.0).floor() * 4.0;
    }
    rotation %= 4.0;
    if rotation == 1.0 {
        let temp = height / 2.0 + top;
        transformations.insert(
            0,
            format!("rotate(90 {} {})", number_text(temp), number_text(temp)),
        );
    } else if rotation == 2.0 {
        transformations.insert(
            0,
            format!(
                "rotate(180 {} {})",
                number_text(width / 2.0 + left),
                number_text(height / 2.0 + top)
            ),
        );
    } else if rotation == 3.0 {
        let temp = width / 2.0 + left;
        transformations.insert(
            0,
            format!("rotate(-90 {} {})", number_text(temp), number_text(temp)),
        );
    }
    if rotation % 2.0 == 1.0 {
        if left != top {
            std::mem::swap(&mut left, &mut top);
        }
        if width != height {
            std::mem::swap(&mut width, &mut height);
        }
    }
    if !transformations.is_empty() {
        body = wrap_svg_content(
            &body,
            &format!("<g transform=\"{}\">", transformations.join(" ")),
            "</g>",
        );
    }
    Ok(IconifySvg {
        body,
        view_box: [left, top, width, height],
    })
}

#[cfg(test)]
mod tests {
    use js_value::JsObject;

    use super::*;

    #[test]
    fn defaults_the_box_and_passes_the_body_through() {
        let mut icon = JsObject::new();
        icon.insert("body", JsValue::string("<path d=\"M0 0 L1 1\"/>"));
        let rendered = iconify_svg(&JsValue::Object(icon)).unwrap();
        assert_eq!(rendered.body, "<path d=\"M0 0 L1 1\"/>");
        assert_eq!(rendered.view_box, [0.0, 0.0, 16.0, 16.0]);
    }

    #[test]
    fn a_quarter_turn_swaps_the_sides_and_wraps_the_body() {
        let mut icon = JsObject::new();
        icon.insert("body", JsValue::string("<path d=\"M0 0 L1 1\"/>"));
        icon.insert("width", JsValue::Number(20.0));
        icon.insert("height", JsValue::Number(10.0));
        icon.insert("rotate", JsValue::Number(1.0));
        let rendered = iconify_svg(&JsValue::Object(icon)).unwrap();
        assert_eq!(rendered.view_box, [0.0, 0.0, 10.0, 20.0]);
        assert_eq!(
            rendered.body,
            "<g transform=\"rotate(90 5 5)\"><path d=\"M0 0 L1 1\"/></g>"
        );
    }
}
