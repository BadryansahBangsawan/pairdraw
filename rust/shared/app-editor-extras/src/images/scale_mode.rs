//! `src/app/editor/images/scale-mode.ts`: how the image fill picker shows and changes a fill's
//! placement mode. A fill is a plain JavaScript object here, as TS holds it: the fields are read
//! and copied the way the TS spreads them, so an unexpected value passes through unchanged.

use serde_json::{Map, Value, json};

/// How the image fill picker offers to place an image (`ImageFillMode`). Stretch is no mode of
/// its own in Figma or `.fig`: it is a crop whose window is the whole image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFillMode {
    Fill,
    Fit,
    Stretch,
    Crop,
    Tile,
}

impl ImageFillMode {
    pub const ALL: [ImageFillMode; 5] = [
        ImageFillMode::Fill,
        ImageFillMode::Fit,
        ImageFillMode::Stretch,
        ImageFillMode::Crop,
        ImageFillMode::Tile,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ImageFillMode::Fill => "FILL",
            ImageFillMode::Fit => "FIT",
            ImageFillMode::Stretch => "STRETCH",
            ImageFillMode::Crop => "CROP",
            ImageFillMode::Tile => "TILE",
        }
    }

    pub fn parse(text: &str) -> Option<ImageFillMode> {
        Self::ALL.into_iter().find(|mode| mode.as_str() == text)
    }
}

/// `IMAGE_FILL_MODES`.
pub fn image_fill_modes() -> Vec<&'static str> {
    ImageFillMode::ALL
        .iter()
        .map(|mode| mode.as_str())
        .collect()
}

/// The crop window that is the whole image (`WHOLE_IMAGE`).
pub fn whole_image() -> Value {
    json!({"m00": 1, "m01": 0, "m02": 0, "m10": 0, "m11": 1, "m12": 0})
}

/// `fill[key]`, as JS reads a member of an object (undefined for a non-object).
fn member<'a>(fill: &'a Value, key: &str) -> Option<&'a Value> {
    fill.as_object().and_then(|object| object.get(key))
}

/// A JS member value as it compares to a string: `null` and `undefined` are nullish.
fn is_nullish(value: Option<&Value>) -> bool {
    matches!(value, None | Some(Value::Null))
}

/// `value ?? fallback`.
fn nullish(value: Option<&Value>, fallback: Value) -> Value {
    match value {
        None | Some(Value::Null) => fallback,
        Some(value) => value.clone(),
    }
}

/// `es-toolkit`'s `isEqual` for the values a fill holds: deep, with `-0` equal to `0` and NaN equal
/// to NaN, maps compared by content whatever their key order.
pub fn is_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => x == y || (x.is_nan() && y.is_nan()),
            _ => x == y,
        },
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| is_equal(x, y))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(key, x)| y.get(key).is_some_and(|y| is_equal(x, y)))
        }
        _ => a == b,
    }
}

/// `{ ...fill, [key]: value }`: an existing key keeps its place, a new one is appended; setting
/// `undefined` leaves the key holding undefined, which JSON output drops.
fn assign(fill: &Value, key: &str, value: Option<Value>) -> Value {
    let mut object = match fill {
        Value::Object(map) => map.clone(),
        _ => Map::new(),
    };
    match value {
        Some(value) => {
            object.insert(key.to_owned(), value);
        }
        None => {
            object.remove(key);
        }
    }
    Value::Object(object)
}

/// The mode a fill shows as (`imageFillMode`). A crop of the whole image draws exactly as Stretch
/// does, and is what a new crop starts as when the layer and image share proportions, so it shows
/// as `picked` when that names Crop and as Stretch otherwise.
pub fn image_fill_mode(fill: &Value, picked: Option<&str>) -> Value {
    let mode = nullish(member(fill, "imageScaleMode"), json!("FILL"));
    let transform = member(fill, "imageTransform");
    if mode != json!("CROP")
        || is_nullish(transform)
        || !is_equal(transform.unwrap_or(&Value::Null), &whole_image())
    {
        return mode;
    }
    if picked == Some("CROP") {
        json!("CROP")
    } else {
        json!("STRETCH")
    }
}

/// The fill placed in `mode` (`withImageFillMode`). Stretch crops to the whole image; a crop
/// starts over from `crop_start`, the Fill framing; the other modes keep a crop's window, which
/// they ignore.
pub fn with_image_fill_mode(
    fill: &Value,
    mode: &str,
    crop_start: impl FnOnce() -> Option<Value>,
) -> Value {
    if mode == "STRETCH" {
        let next = assign(fill, "imageScaleMode", Some(json!("CROP")));
        return assign(&next, "imageTransform", Some(whole_image()));
    }
    let next = assign(fill, "imageScaleMode", Some(json!(mode)));
    if mode == "CROP" {
        return assign(&next, "imageTransform", crop_start());
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_image_crop_shows_as_stretch() {
        let base = json!({"type": "IMAGE", "opacity": 1, "visible": true});
        assert_eq!(image_fill_mode(&base, None), json!("FILL"));
        let crop = json!({"imageScaleMode": "CROP", "imageTransform": whole_image()});
        assert_eq!(image_fill_mode(&crop, None), json!("STRETCH"));
        assert_eq!(image_fill_mode(&crop, Some("CROP")), json!("CROP"));
        let half = json!({"imageScaleMode": "CROP", "imageTransform": {"m00": 0.5}});
        assert_eq!(image_fill_mode(&half, None), json!("CROP"));
        assert_eq!(
            image_fill_mode(&json!({"imageScaleMode": "TILE"}), None),
            json!("TILE")
        );
    }

    #[test]
    fn stretch_sets_the_whole_image_crop() {
        let base = json!({"type": "IMAGE", "opacity": 1});
        let next = with_image_fill_mode(&base, "STRETCH", || None);
        assert_eq!(next["imageScaleMode"], json!("CROP"));
        assert_eq!(next["imageTransform"], whole_image());
        let crop = with_image_fill_mode(&next, "CROP", || Some(json!({"m00": 0.5})));
        assert_eq!(crop["imageTransform"], json!({"m00": 0.5}));
        let fit = with_image_fill_mode(&crop, "FIT", || None);
        assert_eq!(fit["imageScaleMode"], json!("FIT"));
        assert_eq!(fit["imageTransform"], json!({"m00": 0.5}));
    }
}
