//! Icon names and options of `packages/pen/src/assets.ts`, shared by the reader and
//! `rust/assets-rs`.

/// `ICON_SETS[library]` as JavaScript reads it: the table's own sets, and what a plain object
/// inherits from `Object.prototype`, printed as `${}` prints it.
fn icon_set(library: &str) -> Option<String> {
    let set = match library {
        "lucide" => "lucide",
        "feather" => "feather",
        "phosphor" => "ph",
        "Material Symbols Outlined" => "material-symbols-outlined",
        "Material Symbols Rounded" => "material-symbols-rounded",
        "Material Symbols Sharp" => "material-symbols-sharp",
        _ => return js_object::inherited(library).map(js_object::Inherited::to_js_string),
    };
    Some(set.to_owned())
}

/// `iconName(library, icon)` (`assets.ts:28`).
pub fn icon_name(library: &str, icon: &str) -> Option<String> {
    icon_set(library).map(|set| format!("{set}:{icon}"))
}

/// `iconOptions(library, weight)` (`assets.ts:34`): the `wght` axis value, for Material Symbols.
pub fn icon_weight(library: &str, weight: Option<f64>) -> Option<f64> {
    let weighted = matches!(
        library,
        "Material Symbols Outlined" | "Material Symbols Rounded" | "Material Symbols Sharp"
    );
    weighted.then(|| weight.unwrap_or(200.0))
}

/// `IMPORTED_IMAGE_PREFIX` (`assets.ts:62`).
pub const IMPORTED_IMAGE_PREFIX: &str = "pen-import:";

/// `isDocumentAssetPath(url)` (`assets.ts:51`).
pub fn is_document_asset_path(url: &str) -> bool {
    if url.starts_with('/') || url.starts_with('\\') {
        return false;
    }
    let bytes = url.as_bytes();
    if let Some(&first) = bytes.first()
        && first.is_ascii_alphabetic()
    {
        let mut i = 1;
        while i < bytes.len()
            && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'+' | b'.' | b'-'))
        {
            i += 1;
        }
        if bytes.get(i) == Some(&b':') {
            return false;
        }
    }
    !url.split(['/', '\\']).any(|part| part == "..")
}

/// `isDataURL(url)` (`assets.ts:57`).
pub fn is_data_url(url: &str) -> bool {
    url.get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case("data:"))
}

/// `parseImportedImageURL(url)` (`assets.ts:68`).
pub fn parse_imported_image_url(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix(IMPORTED_IMAGE_PREFIX)?;
    let slash = rest.find('/')?;
    if slash == 0 {
        return None;
    }
    Some((rest[..slash].to_owned(), rest[slash + 1..].to_owned()))
}

struct FoundAssets<'a> {
    doc: &'a js_value::JsValue,
    icons: Vec<(String, js_value::JsValue)>,
    images: Vec<String>,
    shaders: Vec<String>,
    libraries: Vec<String>,
    bare_icons: Vec<String>,
    weights: Vec<Option<f64>>,
}

fn push_unique_str(list: &mut Vec<String>, item: String) {
    if !list.contains(&item) {
        list.push(item);
    }
}

fn push_unique_weight(list: &mut Vec<Option<f64>>, item: Option<f64>) {
    let same = |a: &Option<f64>, b: &Option<f64>| match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => x == y || (x.is_nan() && y.is_nan()),
        _ => false,
    };
    if !list.iter().any(|existing| same(existing, &item)) {
        list.push(item);
    }
}

fn paint_list(paints: Option<&js_value::JsValue>) -> Vec<&js_value::JsValue> {
    match paints {
        None | Some(js_value::JsValue::Undefined) => Vec::new(),
        Some(js_value::JsValue::Array(items)) => items.iter().collect(),
        Some(other) => vec![other],
    }
}

fn add_shader_file(url: &str, shaders: &mut Vec<String>) {
    if is_document_asset_path(url) {
        push_unique_str(shaders, url.to_owned());
    }
}

fn paint_shaders(paints: Option<&js_value::JsValue>, shaders: &mut Vec<String>) {
    for paint in paint_list(paints) {
        if matches!(paint, js_value::JsValue::Object(_))
            && crate::read::js::text_at(paint, "type").as_deref() == Some("shader")
            && let Some(url) = crate::read::js::text_at(paint, "url")
        {
            add_shader_file(&url, shaders);
        }
    }
}

fn effect_shaders(effect: Option<&js_value::JsValue>, shaders: &mut Vec<String>) {
    for item in paint_list(effect) {
        if crate::read::js::text_at(item, "type").as_deref() == Some("shader")
            && let Some(url) = crate::read::js::text_at(item, "url")
        {
            add_shader_file(&url, shaders);
        }
    }
}

fn paint_images(paints: Option<&js_value::JsValue>, images: &mut Vec<String>) {
    for paint in paint_list(paints) {
        if matches!(paint, js_value::JsValue::Object(_))
            && crate::read::js::text_at(paint, "type").as_deref() == Some("image")
            && let Some(url) = crate::read::js::text_at(paint, "url")
            && (is_document_asset_path(&url)
                || is_data_url(&url)
                || parse_imported_image_url(&url).is_some())
        {
            push_unique_str(images, url);
        }
    }
}

fn possible_weights(
    weight: Option<&js_value::JsValue>,
    doc: &js_value::JsValue,
) -> Vec<Option<f64>> {
    match weight {
        None | Some(js_value::JsValue::Undefined) => vec![None],
        Some(js_value::JsValue::Number(v)) => vec![Some(*v)],
        Some(other) => {
            let values: Vec<Option<f64>> = crate::read::vars::possible_values(Some(other), doc)
                .into_iter()
                .map(|val| {
                    let parsed = crate::read::js::number_of_text(&val);
                    parsed.is_finite().then_some(parsed)
                })
                .collect();
            if values.is_empty() {
                vec![None]
            } else {
                values
            }
        }
    }
}

fn add_icons(
    libraries: &[String],
    icons: &[String],
    weights: &[Option<f64>],
    found: &mut FoundAssets<'_>,
) {
    use crate::read::js::{n, obj, s, stringify};
    for library in libraries {
        for icon in icons {
            let name = if icon.is_empty() {
                None
            } else {
                icon_name(library, icon)
            };
            let Some(name) = name else {
                continue;
            };
            for &weight in weights {
                let options = icon_weight(library, weight).map(|w| obj(vec![("wght", n(w))]));
                let key = format!(
                    "{name}\0{}",
                    options
                        .as_ref()
                        .map_or_else(|| "null".to_owned(), stringify)
                );
                let req = obj(vec![
                    ("name", s(&name)),
                    ("options", options.unwrap_or(js_value::JsValue::Undefined)),
                ]);
                match found.icons.iter_mut().find(|(k, _)| k == &key) {
                    Some(entry) => entry.1 = req,
                    None => found.icons.push((key, req)),
                }
            }
        }
    }
}

fn collect_icon(node: &js_value::JsValue, assets: &mut FoundAssets<'_>) {
    use crate::read::js::{get, text_at};
    let icon_val = get(node, "icon").filter(|v| js_value::ops::truthy(v));
    if icon_val.is_none() {
        return;
    }
    let kind = text_at(node, "type");
    if kind.is_some() && kind.as_deref() != Some("icon") {
        return;
    }
    let icons = crate::read::vars::possible_values(icon_val, assets.doc);
    let weights = possible_weights(get(node, "weight"), assets.doc);
    for &w in &weights {
        push_unique_weight(&mut assets.weights, w);
    }
    let lib_val = get(node, "library").filter(|v| js_value::ops::truthy(v));
    if lib_val.is_none() {
        for icon in icons {
            push_unique_str(&mut assets.bare_icons, icon);
        }
        return;
    }
    let libraries = crate::read::vars::possible_values(lib_val, assets.doc);
    for lib in &libraries {
        push_unique_str(&mut assets.libraries, lib.clone());
    }
    add_icons(&libraries, &icons, &weights, assets);
}

fn collect_assets(node: &js_value::JsValue, assets: &mut FoundAssets<'_>) {
    use crate::read::js::{array_at, entries, get};
    collect_icon(node, assets);
    paint_images(get(node, "fill"), &mut assets.images);
    paint_shaders(get(node, "fill"), &mut assets.shaders);
    effect_shaders(get(node, "effect"), &mut assets.shaders);
    let stroke = get(node, "stroke");
    let is_legacy_stroke = match stroke {
        Some(js_value::JsValue::Object(o)) => {
            o.contains_key(&crate::read::js::text_units("thickness"))
        }
        _ => false,
    };
    if !is_legacy_stroke {
        paint_images(stroke, &mut assets.images);
        paint_shaders(stroke, &mut assets.shaders);
    }
    for child in array_at(node, "children").unwrap_or(&[]) {
        collect_assets(child, assets);
    }
    if let Some(descendants) = get(node, "descendants") {
        for (_, override_val) in entries(descendants) {
            collect_assets(override_val, assets);
        }
    }
}

/// `penAssets(doc)` (`assets.ts:207`).
pub fn pen_assets(doc: &js_value::JsValue) -> js_value::JsValue {
    use crate::read::js::{array_at, obj, s};
    let mut found = FoundAssets {
        doc,
        icons: Vec::new(),
        images: Vec::new(),
        shaders: Vec::new(),
        libraries: Vec::new(),
        bare_icons: Vec::new(),
        weights: Vec::new(),
    };
    for node in array_at(doc, "children").unwrap_or(&[]) {
        collect_assets(node, &mut found);
    }
    let libraries = found.libraries.clone();
    let bare_icons = found.bare_icons.clone();
    let weights = found.weights.clone();
    add_icons(&libraries, &bare_icons, &weights, &mut found);
    obj(vec![
        (
            "icons",
            js_value::JsValue::Array(found.icons.into_iter().map(|(_, v)| v).collect()),
        ),
        (
            "images",
            js_value::JsValue::Array(found.images.into_iter().map(|u| s(&u)).collect()),
        ),
        (
            "shaders",
            js_value::JsValue::Array(found.shaders.into_iter().map(|u| s(&u)).collect()),
        ),
    ])
}
