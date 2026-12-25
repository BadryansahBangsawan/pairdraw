//! The small SVG picture a choice may show. It comes from outside, so only plain drawing is let
//! through: no script, no styles, no text, and nothing that points outside the picture.

/// The longest SVG accepted.
pub const MAX_SVG_BYTES: usize = 20_000;
/// More elements than this are not a small picture.
const MAX_ELEMENTS: usize = 500;

const ELEMENTS: [&str; 14] = [
    "svg",
    "g",
    "defs",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "linearGradient",
    "radialGradient",
    "stop",
    "clipPath",
];

const ATTRIBUTES: [&str; 47] = [
    "xmlns",
    "viewBox",
    "preserveAspectRatio",
    "width",
    "height",
    "id",
    "x",
    "y",
    "x1",
    "y1",
    "x2",
    "y2",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "fx",
    "fy",
    "d",
    "points",
    "transform",
    "fill",
    "fill-rule",
    "fill-opacity",
    "stroke",
    "stroke-width",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-opacity",
    "opacity",
    "color",
    "clip-path",
    "clip-rule",
    "clipPathUnits",
    "gradientUnits",
    "gradientTransform",
    "spreadMethod",
    "offset",
    "stop-color",
    "stop-opacity",
    "vector-effect",
    "pathLength",
    "display",
];

/// Whether `svg` is a small plain drawing. The error says what is not allowed, for the agent that
/// sent it.
pub fn check_svg(svg: &str) -> Result<(), String> {
    if svg.len() > MAX_SVG_BYTES {
        return Err(format!("the SVG is longer than {MAX_SVG_BYTES} bytes"));
    }
    let mut rest = svg.trim();
    let mut open: Vec<&str> = Vec::new();
    let mut count = 0;
    while let Some(at) = rest.find('<') {
        if !rest[..at].trim().is_empty() {
            return Err("text is not allowed in the SVG".to_owned());
        }
        rest = &rest[at + 1..];
        if count > 0 && open.is_empty() {
            return Err("the SVG must have one <svg> element around everything".to_owned());
        }
        if let Some(closing) = rest.strip_prefix('/') {
            let end = closing.find('>').ok_or("the SVG is cut off")?;
            if open.pop() != Some(closing[..end].trim()) {
                return Err("the SVG's elements do not close in order".to_owned());
            }
            rest = &closing[end + 1..];
            continue;
        }
        let end = rest
            .find(|c: char| !c.is_ascii_alphanumeric())
            .ok_or("the SVG is cut off")?;
        let name = &rest[..end];
        if !ELEMENTS.contains(&name) {
            return Err(format!(
                "only plain shapes are allowed in the SVG, not <{}>",
                name.chars().take(30).collect::<String>()
            ));
        }
        if (name == "svg") != (count == 0) {
            return Err("the SVG must have one <svg> element around everything".to_owned());
        }
        count += 1;
        if count > MAX_ELEMENTS {
            return Err(format!("the SVG has more than {MAX_ELEMENTS} elements"));
        }
        let (after, closed) = attributes(&rest[end..])?;
        rest = after;
        if !closed {
            open.push(name);
        }
    }
    if count == 0 || !open.is_empty() || !rest.trim().is_empty() {
        return Err("the SVG is not one complete <svg> element".to_owned());
    }
    Ok(())
}

/// Reads the attributes up to the end of a tag: what follows it, and whether it closes itself.
fn attributes(mut rest: &str) -> Result<(&str, bool), String> {
    loop {
        let trimmed = rest.trim_start();
        if let Some(after) = trimmed.strip_prefix("/>") {
            return Ok((after, true));
        }
        if let Some(after) = trimmed.strip_prefix('>') {
            return Ok((after, false));
        }
        if trimmed.len() == rest.len() {
            return Err("the SVG has a broken tag".to_owned());
        }
        let equals = trimmed.find('=').ok_or("the SVG has a broken tag")?;
        let name = trimmed[..equals].trim();
        if !ATTRIBUTES.contains(&name) {
            return Err(format!(
                "the attribute \"{}\" is not allowed in the SVG",
                name.chars().take(30).collect::<String>()
            ));
        }
        let value = trimmed[equals + 1..].trim_start();
        let quote = value
            .chars()
            .next()
            .filter(|c| matches!(c, '"' | '\''))
            .ok_or("the SVG has an attribute without quotes")?;
        let value = &value[1..];
        let end = value.find(quote).ok_or("the SVG is cut off")?;
        check_value(name, &value[..end])?;
        rest = &value[end + 1..];
    }
}

/// A value may point inside the picture (`url(#id)`) and nowhere else. Entities and escapes could
/// spell something else, so they are not allowed at all.
fn check_value(name: &str, value: &str) -> Result<(), String> {
    if name == "xmlns" {
        return if value == "http://www.w3.org/2000/svg" {
            Ok(())
        } else {
            Err("the SVG has an unknown namespace".to_owned())
        };
    }
    let lower = value.to_ascii_lowercase();
    let points_out = lower
        .match_indices("url(")
        .any(|(at, _)| !lower[at + 4..].starts_with('#'));
    if points_out || value.contains(['&', '\\', '<', ':', '@']) {
        return Err(format!("the value of \"{name}\" is not allowed in the SVG"));
    }
    Ok(())
}
