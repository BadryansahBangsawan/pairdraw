//! `import/background-pictures.ts`: the color, gradients, tiles and pictures an element's
//! `background` layers paint, and the layer each picture needs behind the children.

use dom_css_import::StyleMap;
use scene_graph::scene::Graph;
use scene_graph::types::{Fill, ImageScaleMode, JsString, Matrix, Rect, Vector};
use serde_json::Value;

use crate::base64;
use crate::shadows::split_layers;
use crate::style::{TRANSPARENT, color_to_fill, fill_from_json, image_fill, pick};

/// The `Size` a CSS box or picture has (`@pairdraw/scene-graph/primitives`).
#[derive(Clone, Copy)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

const REPEAT_KEYWORDS: [&str; 6] = [
    "repeat",
    "no-repeat",
    "repeat-x",
    "repeat-y",
    "space",
    "round",
];
const BOX_KEYWORDS: [&str; 3] = ["border-box", "padding-box", "content-box"];
const ATTACHMENT_KEYWORDS: [&str; 3] = ["scroll", "fixed", "local"];
const GRADIENT_PREFIXES: [&str; 6] = [
    "linear-gradient(",
    "radial-gradient(",
    "conic-gradient(",
    "repeating-linear-gradient(",
    "repeating-radial-gradient(",
    "repeating-conic-gradient(",
];

fn at(list: &[String], index: usize) -> Option<&String> {
    list.get(index.min(list.len().saturating_sub(1)))
}

/// The value a property list gives layer `index`, repeating its last entry as CSS does.
fn layer_at(list: &[String], index: usize) -> Option<String> {
    match list.is_empty() {
        true => None,
        false => at(list, index).cloned(),
    }
}

/// One CSS background layer as the properties that place its picture (`BackgroundLayer`).
pub struct BackgroundLayer {
    pub image: String,
    pub size: String,
    pub position: String,
    pub repeat: String,
    pub origin: String,
    pub clip: String,
    pub gradient: Option<Fill>,
}

fn contains(list: &[&str], word: &str) -> bool {
    list.contains(&word)
}

/// Splits a value into its `url(...)` and gradient functions and the words around them.
fn split_background_functions(value: &str) -> (String, String) {
    let units: Vec<char> = value.chars().collect();
    let mut depth = 0_i32;
    let mut start = 0_usize;
    let mut end = 0_usize;
    let mut found = false;
    let mut index = 0_usize;
    while index < units.len() {
        let character = units[index];
        if character == '(' {
            if depth == 0 {
                start = index;
            }
            depth += 1;
        } else if character == ')' {
            depth -= 1;
            if depth == 0 {
                end = index;
                found = true;
            }
        } else if depth == 0 && character == ' ' {
            index += 1;
            continue;
        }
        if depth == 0 && found {
            let prefix: String = units[..start].iter().collect();
            let name = prefix
                .split([' ', ',', '\t', '\n', '\r'])
                .next_back()
                .unwrap_or("")
                .to_owned();
            let candidate = format!("{}{}", name, units[start..=end].iter().collect::<String>());
            if name == "url"
                || GRADIENT_PREFIXES
                    .iter()
                    .any(|prefix| candidate.starts_with(prefix))
            {
                let before: Vec<String> = prefix.split_whitespace().map(str::to_owned).collect();
                let after: String = units[end + 1..]
                    .iter()
                    .collect::<String>()
                    .trim()
                    .to_owned();
                let mut rest: Vec<String> = before[..before.len().saturating_sub(1)].to_vec();
                if !after.is_empty() {
                    rest.push(after);
                }
                return (candidate, rest.join(" ").trim().to_owned());
            }
            found = false;
        }
        index += 1;
    }
    (String::new(), value.to_owned())
}

fn shorthand_layer(layer: &str) -> Result<BackgroundLayer, String> {
    let (image, rest) = split_background_functions(layer);
    let (position_part, size_part) = rest.split_once('/').unwrap_or((&rest, ""));
    let words = sg_css::split_css_value(position_part.to_lowercase())?;
    let sizes = sg_css::split_css_value(size_part.to_lowercase())?;
    let mut result = BackgroundLayer {
        image,
        size: "auto".to_owned(),
        position: "0% 0%".to_owned(),
        repeat: "repeat".to_owned(),
        origin: "padding-box".to_owned(),
        clip: "border-box".to_owned(),
        gradient: None,
    };
    let mut places: Vec<String> = Vec::new();
    let mut saw_origin = false;
    let mut saw_clip = false;
    for word in &words {
        if contains(&REPEAT_KEYWORDS, word) {
            result.repeat = word.clone();
        } else if contains(&BOX_KEYWORDS, word) {
            if !saw_origin {
                result.origin = word.clone();
                saw_origin = true;
            } else {
                result.clip = word.clone();
                saw_clip = true;
            }
        } else if contains(&ATTACHMENT_KEYWORDS, word) {
            continue;
        } else if word
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit() || c == '.' || c == '+' || c == '-')
            || ["left", "right", "center", "top", "bottom"].contains(&word.as_str())
        {
            places.push(word.clone());
        }
    }
    let sizing: Vec<&String> = sizes
        .iter()
        .filter(|word| !contains(&REPEAT_KEYWORDS, word) && !contains(&BOX_KEYWORDS, word))
        .collect();
    if !sizing.is_empty() {
        result.size = sizing
            .iter()
            .take(2)
            .map(|word| (*word).clone())
            .collect::<Vec<_>>()
            .join(" ");
    }
    for word in &sizes {
        if contains(&REPEAT_KEYWORDS, word) {
            result.repeat = word.clone();
        } else if contains(&BOX_KEYWORDS, word) {
            if !saw_origin {
                result.origin = word.clone();
                saw_origin = true;
            } else {
                result.clip = word.clone();
                saw_clip = true;
            }
        }
    }
    if !saw_clip && saw_origin {
        result.clip = result.origin.clone();
    }
    if places.len() == 1 {
        result.position = places[0].clone();
    } else if places.len() >= 2 {
        result.position = places[places.len() - 2..].join(" ");
    }
    Ok(result)
}

fn layer_from_json(layer: &Value) -> Option<Fill> {
    let fill = layer.get("fill")?;
    fill_from_json(fill).ok()
}

/// The background layers of an element, top layer first, from the shorthand or the longhands.
pub fn background_layers(
    style: &StyleMap,
    width: f64,
    height: f64,
) -> Result<Vec<BackgroundLayer>, String> {
    let shorthand = split_layers(pick(style, "background").unwrap_or_default().as_str());
    if !shorthand.is_empty() {
        return shorthand
            .iter()
            .map(|layer| shorthand_layer(layer))
            .collect::<Result<Vec<_>, _>>();
    }
    let parsed =
        sg_css::parse_css_background_images(pick(style, "background-image"), width, height)?;
    let sizes = split_layers(pick(style, "background-size").unwrap_or_default().as_str());
    let positions = split_layers(
        pick(style, "background-position")
            .unwrap_or_default()
            .as_str(),
    );
    let repeats = split_layers(
        pick(style, "background-repeat")
            .unwrap_or_default()
            .as_str(),
    );
    let origins = split_layers(
        pick(style, "background-origin")
            .unwrap_or_default()
            .as_str(),
    );
    let clips = split_layers(pick(style, "background-clip").unwrap_or_default().as_str());
    Ok(parsed
        .iter()
        .enumerate()
        .map(|(index, layer)| {
            let kind = layer.get("kind").and_then(Value::as_str);
            let image = match (kind, layer.get("url").and_then(Value::as_str)) {
                (Some("image"), Some(url)) => format!("url({url})"),
                _ => String::new(),
            };
            let gradient = if kind == Some("gradient") {
                layer_from_json(layer)
            } else {
                None
            };
            BackgroundLayer {
                image,
                gradient,
                size: layer_at(&sizes, index).unwrap_or_else(|| "auto".to_owned()),
                position: layer_at(&positions, index).unwrap_or_else(|| "0% 0%".to_owned()),
                repeat: layer_at(&repeats, index).unwrap_or_else(|| "repeat".to_owned()),
                origin: layer_at(&origins, index).unwrap_or_else(|| "padding-box".to_owned()),
                clip: layer_at(&clips, index).unwrap_or_else(|| "border-box".to_owned()),
            }
        })
        .collect())
}

/// `Number.parseFloat` on a plain decimal (the forms `background-size` and `-position` use).
fn parse_number(value: &str) -> f64 {
    let value = value.trim();
    let digits = value.strip_prefix('-').unwrap_or(value);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return f64::NAN;
    }
    value.parse().unwrap_or(f64::NAN)
}

/// A length or percentage of `total`, as one value of `background-size` or `-position` gives.
fn length_of(value: Option<&str>, total: f64) -> Option<f64> {
    let value = value?.trim();
    if let Some(percent) = value.strip_suffix('%') {
        let share = parse_number(percent.trim());
        return share.is_finite().then(|| total * share / 100.0);
    }
    let digits = value.strip_suffix("px").unwrap_or(value);
    if digits.is_empty()
        || !digits
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'.' || b == b'-')
    {
        return None;
    }
    let number: f64 = digits.parse().ok()?;
    number.is_finite().then_some(number)
}

/// Numeric part of `Number.parseFloat` at the start of the value, as `length_of` reads it.
fn picture_size(size: &str, box_size: Size, natural: Size) -> Size {
    let sizing = size.trim().to_lowercase();
    if sizing == "cover" || sizing == "contain" {
        let scale = if sizing == "cover" {
            (box_size.width / natural.width).max(box_size.height / natural.height)
        } else {
            (box_size.width / natural.width).min(box_size.height / natural.height)
        };
        return Size {
            width: natural.width * scale,
            height: natural.height * scale,
        };
    }
    let words = sg_css::split_css_value(sizing).unwrap_or_default();
    let across = words.first().map(String::as_str).unwrap_or("auto");
    let down = words.get(1).map(String::as_str).unwrap_or("auto");
    let width = if across == "auto" {
        None
    } else {
        length_of(Some(across), box_size.width)
    };
    let height = if down == "auto" {
        None
    } else {
        length_of(Some(down), box_size.height)
    };
    match (width, height) {
        (None, None) => natural,
        (None, Some(height)) => Size {
            width: height * natural.width / natural.height,
            height,
        },
        (Some(width), None) => Size {
            width,
            height: width * natural.height / natural.width,
        },
        (Some(width), Some(height)) => Size { width, height },
    }
}

fn position_keyword(value: &str) -> Option<&'static str> {
    match value {
        "left" => Some("0%"),
        "top" => Some("0%"),
        "center" => Some("50%"),
        "right" => Some("100%"),
        "bottom" => Some("100%"),
        _ => None,
    }
}

/// Where `background-position` puts a picture of `size` in `box`.
fn picture_offset(position: &str, box_size: Size, size: Size) -> Vector {
    let values: Vec<String> = sg_css::split_css_value(position.trim().to_lowercase())
        .unwrap_or_default()
        .into_iter()
        .map(|value| position_keyword(&value).map_or(value, str::to_owned))
        .collect();
    let across = values.first().map(String::as_str).unwrap_or("50%");
    let down = values.get(1).map(String::as_str).unwrap_or("50%");
    let along = |value: &str, room: f64, total: f64| {
        if let Some(percent) = value.strip_suffix('%') {
            let number = parse_number(percent);
            return if number.is_finite() {
                room * number / 100.0
            } else {
                room / 2.0
            };
        }
        length_of(Some(value), total).unwrap_or(room / 2.0)
    };
    Vector {
        x: along(across, box_size.width - size.width, box_size.width),
        y: along(down, box_size.height - size.height, box_size.height),
    }
}

fn crop_transform(area: Rect, picture: Rect) -> Matrix {
    Matrix {
        m00: area.width / picture.width,
        m01: 0.0,
        m02: (area.x - picture.x) / picture.width,
        m10: 0.0,
        m11: area.height / picture.height,
        m12: (area.y - picture.y) / picture.height,
    }
}

fn crop_fill(image_hash: &str, image_transform: Matrix) -> Fill {
    image_fill(
        image_hash,
        ImageScaleMode::Crop,
        Some(image_transform),
        TRANSPARENT,
        1.0,
    )
}

fn border_width(style: &StyleMap, side: &str) -> f64 {
    let raw = pick(style, &format!("border-{side}-width")).or_else(|| pick(style, "border-width"));
    length_of(raw.as_deref(), 0.0)
        .filter(|value| *value >= 0.0)
        .unwrap_or(0.0)
}

fn padding_width(style: &StyleMap, side: &str) -> f64 {
    length_of(pick(style, &format!("padding-{side}")).as_deref(), 0.0)
        .filter(|value| *value >= 0.0)
        .unwrap_or(0.0)
}

#[derive(Clone, Copy)]
struct Insets {
    top: f64,
    right: f64,
    bottom: f64,
    left: f64,
}

fn box_insets(origin: &str, style: &StyleMap) -> Insets {
    let border = Insets {
        top: border_width(style, "top"),
        right: border_width(style, "right"),
        bottom: border_width(style, "bottom"),
        left: border_width(style, "left"),
    };
    if origin == "padding-box" {
        return border;
    }
    if origin != "content-box" {
        return Insets {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        };
    }
    Insets {
        top: border.top + padding_width(style, "top"),
        right: border.right + padding_width(style, "right"),
        bottom: border.bottom + padding_width(style, "bottom"),
        left: border.left + padding_width(style, "left"),
    }
}

fn inset_area(node: Size, insets: Insets) -> Rect {
    Rect {
        x: insets.left,
        y: insets.top,
        width: (node.width - insets.left - insets.right).max(0.0),
        height: (node.height - insets.top - insets.bottom).max(0.0),
    }
}

/// One background layer, in the order CSS paints it: the bottom layer first.
pub struct BackgroundLayerPaint {
    pub fill: Fill,
    pub area: Option<Rect>,
    pub picture: bool,
}

pub struct BackgroundPaint {
    pub fills: Vec<Fill>,
    pub layers: Vec<BackgroundLayerPaint>,
}

const TRANSPARENT_FILL_COLOR: scene_graph::types::Color = TRANSPARENT;

fn place_picture(
    graph: &mut Graph,
    node: Size,
    style: &StyleMap,
    layer: &BackgroundLayer,
    stack: &mut Vec<BackgroundLayerPaint>,
) -> Result<(), String> {
    let images =
        sg_css::parse_css_background_images(Some(layer.image.clone()), node.width, node.height)?;
    for image in &images {
        let kind = image.get("kind").and_then(Value::as_str);
        if kind == Some("gradient") {
            if let Some(fill) = layer_from_json(image) {
                stack.push(BackgroundLayerPaint {
                    fill,
                    area: None,
                    picture: false,
                });
            }
            continue;
        }
        let Some(url) = image.get("url").and_then(Value::as_str) else {
            continue;
        };
        let Some(bytes) = background_bytes_from_data_url(url) else {
            continue;
        };
        let Some((_, width, height)) = sg_images::image_header(&bytes) else {
            continue;
        };
        if width <= 0.0 || height <= 0.0 {
            continue;
        }
        let image_hash = sg_images::compute_image_hash(&bytes);
        graph
            .images
            .insert(JsString::from(image_hash.as_str()), bytes);
        let origin = inset_area(node, box_insets(&layer.origin, style));
        let size = picture_size(
            &layer.size,
            Size {
                width: origin.width,
                height: origin.height,
            },
            Size { width, height },
        );
        if size.width <= 0.0 || size.height <= 0.0 {
            continue;
        }
        let clip = inset_area(node, box_insets(&layer.clip, style));
        let tiles = !["no-repeat", "space", "round"].contains(&layer.repeat.as_str())
            && ["auto", "auto auto"].contains(&layer.size.trim());
        if tiles {
            stack.push(BackgroundLayerPaint {
                fill: image_fill(
                    &image_hash,
                    ImageScaleMode::Tile,
                    None,
                    TRANSPARENT_FILL_COLOR,
                    1.0,
                ),
                area: None,
                picture: true,
            });
            continue;
        }
        let offset = picture_offset(
            &layer.position,
            Size {
                width: origin.width,
                height: origin.height,
            },
            size,
        );
        let picture = Rect {
            x: origin.x + offset.x,
            y: origin.y + offset.y,
            width: size.width,
            height: size.height,
        };
        let left = clip.x.max(picture.x);
        let top = clip.y.max(picture.y);
        let right = (clip.x + clip.width).min(picture.x + picture.width);
        let bottom = (clip.y + clip.height).min(picture.y + picture.height);
        if right <= left || bottom <= top {
            continue;
        }
        let area = Rect {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        };
        let fill = crop_fill(&image_hash, crop_transform(area.clone(), picture));
        if area.x <= 0.5
            && area.y <= 0.5
            && area.width >= node.width - 1.0
            && area.height >= node.height - 1.0
        {
            stack.push(BackgroundLayerPaint {
                fill,
                area: None,
                picture: true,
            });
        } else {
            stack.push(BackgroundLayerPaint {
                fill,
                area: Some(area),
                picture: true,
            });
        }
    }
    Ok(())
}

/// `backgroundPaint(graph, style, node)`.
pub fn background_paint(
    graph: &mut Graph,
    style: &StyleMap,
    node: Size,
) -> Result<BackgroundPaint, String> {
    let color = color_to_fill(pick(style, "background-color"))?
        .into_iter()
        .next();
    let layers = background_layers(style, node.width, node.height)?;
    let mut stack: Vec<BackgroundLayerPaint> = Vec::new();
    for layer in layers.iter().rev() {
        if let Some(fill) = &layer.gradient {
            stack.push(BackgroundLayerPaint {
                fill: fill.clone(),
                area: None,
                picture: false,
            });
            continue;
        }
        place_picture(graph, node, style, layer, &mut stack)?;
    }
    if stack.iter().all(|layer| layer.area.is_none()) {
        let mut fills: Vec<Fill> = color.into_iter().collect();
        fills.extend(stack.into_iter().map(|layer| layer.fill));
        return Ok(BackgroundPaint {
            fills,
            layers: Vec::new(),
        });
    }
    Ok(BackgroundPaint {
        fills: color.into_iter().collect(),
        layers: stack,
    })
}

/// The regex `^data:[^,]*;base64,([\s\S]*)$` and `toUint8Array`, which drops a picture it cannot
/// read.
fn background_bytes_from_data_url(value: &str) -> Option<Vec<u8>> {
    let value = value.trim();
    let rest = value.strip_prefix("data:")?;
    let (metadata, body) = rest.split_once(',')?;
    if !metadata.ends_with(";base64") {
        return None;
    }
    base64::to_bytes(body).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shorthand_layers_read_placements() {
        let layer = shorthand_layer("url(a.png) no-repeat 10px 20px / 30px 40px content-box")
            .expect("layer");
        assert_eq!(layer.image, "url(a.png)");
        assert_eq!(layer.repeat, "no-repeat");
        assert_eq!(layer.position, "10px 20px");
        assert_eq!(layer.size, "30px 40px");
        assert_eq!(layer.clip, "content-box");
    }

    #[test]
    fn offsets_use_the_room_left() {
        let offset = picture_offset(
            "center",
            Size {
                width: 100.0,
                height: 100.0,
            },
            Size {
                width: 40.0,
                height: 20.0,
            },
        );
        assert_eq!(offset.x, 30.0);
        assert_eq!(offset.y, 40.0);
    }
}
