//! The headless font manager the E10 tool layer runs on (`text/font/manager.ts`,
//! `figma-api/fonts/load.ts`, `text/font/names.ts`, `figma-api/fonts/variations.ts`) and the
//! `measureTextWithFont` glyph advance measurement (`text/font/glyphs.ts:128`). Pure sfnt table
//! reads over the bundled font files, with no Skia and no network: only the bundled faces can
//! load, and the provider catalog is empty as an offline host's.

use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::{Arc, LazyLock, Mutex};

use bundled_fonts::{EMOJI_METRICS, INTER_VARIABLE, INTER_VARIABLE_ITALIC, NOTO_NASKH_ARABIC};
use scene_graph::scene::shared_styles::range_font_style;
use scene_graph::types::{CharacterStyleOverride, Field, FontVariation, SceneNode};
use sg_font_style::{
    face_load_key, names_weight, names_width, parse, spelling, standard_name, style_spelling,
};

use crate::e8::value::{V, obj, s, units};

const DEFAULT_FONT_FAMILY: &str = "Inter";

/// `BUNDLED_FONTS` (`packages/core/src/text/font/bundled.ts`).
static BUNDLED: &[(&str, &str, &[u8])] = &[
    ("Inter", "Thin", INTER_VARIABLE),
    ("Inter", "ExtraLight", INTER_VARIABLE),
    ("Inter", "Light", INTER_VARIABLE),
    ("Inter", "Regular", INTER_VARIABLE),
    ("Inter", "Medium", INTER_VARIABLE),
    ("Inter", "SemiBold", INTER_VARIABLE),
    ("Inter", "Bold", INTER_VARIABLE),
    ("Inter", "ExtraBold", INTER_VARIABLE),
    ("Inter", "Black", INTER_VARIABLE),
    ("Inter", "Thin Italic", INTER_VARIABLE_ITALIC),
    ("Inter", "ExtraLight Italic", INTER_VARIABLE_ITALIC),
    ("Inter", "Light Italic", INTER_VARIABLE_ITALIC),
    ("Inter", "Regular Italic", INTER_VARIABLE_ITALIC),
    ("Inter", "Medium Italic", INTER_VARIABLE_ITALIC),
    ("Inter", "SemiBold Italic", INTER_VARIABLE_ITALIC),
    ("Inter", "Bold Italic", INTER_VARIABLE_ITALIC),
    ("Inter", "ExtraBold Italic", INTER_VARIABLE_ITALIC),
    ("Inter", "Black Italic", INTER_VARIABLE_ITALIC),
    ("Noto Naskh Arabic", "Regular", NOTO_NASKH_ARABIC),
    ("Pairdraw Emoji Metrics", "Regular", EMOJI_METRICS),
];

/// The file that draws a bundled face.
pub fn bundled_data(family: &str, style: &str) -> Option<&'static [u8]> {
    BUNDLED
        .iter()
        .find(|(f, st, _)| *f == family && *st == style)
        .map(|(_, _, data)| *data)
}

/// `BundledFonts.styles(family)`.
fn bundled_styles(family: &str) -> Vec<&'static str> {
    BUNDLED
        .iter()
        .filter(|(f, _, _)| *f == family)
        .map(|(_, style, _)| *style)
        .collect()
}

/// A font file: a bundled one.
#[derive(Clone)]
pub enum FontData {
    Static(&'static [u8]),
    Owned(Arc<[u8]>),
}

impl FontData {
    pub fn bytes(&self) -> &[u8] {
        match self {
            FontData::Static(data) => data,
            FontData::Owned(data) => data,
        }
    }

    /// Whether both are the same file handle, as `parsedFontCache` compares `bytes === bytes`.
    fn same_identity(&self, other: &FontData) -> bool {
        match (self, other) {
            (FontData::Static(left), FontData::Static(right)) => std::ptr::eq(*left, *right),
            (FontData::Owned(left), FontData::Owned(right)) => Arc::ptr_eq(left, right),
            _ => false,
        }
    }
}

/// A face loaded through a session's font host: the file's bytes and its source
/// (`bundled`, `google`, `fontsource`, `registered`, ...).
pub type HostFontLoader = Rc<dyn Fn(&str, &str) -> Option<(Vec<u8>, Option<String>)>>;

/// Reads one face the process font host has loaded now, as TS's module `fontManager`
/// (`manager.ts:1125`) serves `loadedData` to every estimate in the process.
pub type ProcessFaceSource = dyn Fn(&str, &str) -> Option<FontData> + Send + Sync;

static PROCESS_FACE_SOURCE: std::sync::OnceLock<Box<ProcessFaceSource>> =
    std::sync::OnceLock::new();

/// Registers the process's one face source (each binary registers it at start): the faces
/// the process font host has loaded when an estimate reads them. A later call is ignored.
pub fn set_process_face_source(
    source: impl Fn(&str, &str) -> Option<FontData> + Send + Sync + 'static,
) {
    let _ = PROCESS_FACE_SOURCE.set(Box::new(source));
}

/// The registered process face source, when the binary registered one.
pub(crate) fn process_face_source() -> Option<&'static ProcessFaceSource> {
    PROCESS_FACE_SOURCE.get().map(|source| source.as_ref())
}

fn loaded_key(family: &str, style: &str) -> String {
    format!("{family}|{style}")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GenericFontClass {
    SansSerif,
    Serif,
    Monospace,
}

/// `genericFontFamilyClass(family)` (`scene-graph/src/css/text.ts:166`).
fn generic_font_family_class(family: &str) -> Option<GenericFontClass> {
    let trimmed = family.trim().to_lowercase();
    match trimmed.as_str() {
        "sans-serif" | "ui-sans-serif" | "system-ui" | "-apple-system" | "blinkmacsystemfont" => {
            Some(GenericFontClass::SansSerif)
        }
        "serif" | "ui-serif" => Some(GenericFontClass::Serif),
        "monospace" | "ui-monospace" => Some(GenericFontClass::Monospace),
        _ => None,
    }
}

/// `GENERIC_FONT_FAMILIES_BY_CLASS` (`scene-graph/src/css/text.ts:150`): the bundled candidates.
fn generic_font_families(class: GenericFontClass) -> &'static [&'static str] {
    match class {
        GenericFontClass::SansSerif => &["Inter"],
        GenericFontClass::Serif => &[],
        GenericFontClass::Monospace => &[],
    }
}

impl fmt::Debug for FontData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FontData({} bytes)", self.bytes().len())
    }
}

/// `FamilyFace` (`text/font/faces.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct FontFace {
    pub weight: f64,
    pub italic: bool,
    pub style: String,
}

/// One variable font axis (`text/font/variation.ts` `FontAxis`).
#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    pub tag: String,
    pub min: f64,
    pub default: f64,
    pub max: f64,
}

/// One named instance (`text/font/variation.ts` `NamedInstance`).
#[derive(Clone, Debug, PartialEq)]
pub struct NamedInstance {
    pub name: String,
    pub variations: Vec<(String, f64)>,
}

/// `fontManager.familyVariation(family, italic)`: `undefined` (not loaded), `null` (static), or
/// the loaded variable file's axes and named instances.
#[derive(Clone, Debug)]
pub enum FamilyVariation {
    NotLoaded,
    Static,
    Variable {
        data: FontData,
        axes: Vec<Axis>,
        instances: Vec<NamedInstance>,
    },
}

/// The cross-thread half of a shared manager: loaded faces, their sources and hosted families
/// (no session loader callback, which belongs to one host/thread).
#[derive(Clone, Default)]
pub struct SharedFontData {
    loaded: Vec<(String, String, FontData)>,
    sources: HashMap<String, String>,
    host_families: Option<Vec<String>>,
}

impl SharedFontData {
    /// The shared handle of a loaded face, as `fontManager.loadedData` gives it.
    pub(crate) fn loaded_data(&self, family: &str, style: &str) -> Option<FontData> {
        let wanted = loaded_key(family, style);
        self.loaded
            .iter()
            .find(|(f, st, _)| loaded_key(f, st) == wanted)
            .map(|(_, _, data)| data.clone())
    }
}

#[derive(Clone, Default)]
pub struct FontManager {
    /// Loaded faces in load order: `(family, style key, data)`.
    loaded: Vec<(String, String, FontData)>,
    /// Where each loaded face came from (`FontLoadedSource`).
    sources: HashMap<String, String>,
    /// The session host a face not in the bundle loads from (`FontManager.loadFont`).
    host_loader: Option<HostFontLoader>,
    /// `fontManager.listFamilies()` from the session host (`list_available_fonts`).
    host_families: Option<Vec<String>>,
}

impl fmt::Debug for FontManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FontManager")
            .field("loaded", &self.loaded.len())
            .finish()
    }
}

fn u16_at(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn i16_at(data: &[u8], offset: usize) -> Option<i16> {
    u16_at(data, offset).map(|value| value as i16)
}

fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn i32_at(data: &[u8], offset: usize) -> Option<i32> {
    u32_at(data, offset).map(|value| value as i32)
}

/// A table's offset and length.
#[derive(Clone, Copy)]
struct TableRange {
    offset: usize,
    length: usize,
}

fn sfnt_table(data: &[u8], tag: &str) -> Option<TableRange> {
    if data.len() < 12 {
        return None;
    }
    let num_tables = usize::from(u16_at(data, 4)?);
    let wanted = tag.as_bytes();
    for index in 0..num_tables {
        let record = 12 + index * 16;
        if record + 16 > data.len() {
            return None;
        }
        if data.get(record..record + 4)? != wanted {
            continue;
        }
        let offset = usize::try_from(u32_at(data, record + 8)?).ok()?;
        let length = usize::try_from(u32_at(data, record + 12)?).ok()?;
        return (offset.checked_add(length)? <= data.len())
            .then_some(TableRange { offset, length });
    }
    None
}

pub fn table_bytes<'a>(data: &'a [u8], tag: &str) -> Option<&'a [u8]> {
    let range = sfnt_table(data, tag)?;
    data.get(range.offset..range.offset + range.length)
}

const NAME_HEADER_SIZE: usize = 6;
const NAME_RECORD_SIZE: usize = 12;
const FVAR_HEADER_SIZE: usize = 16;
const AXIS_RECORD_SIZE: usize = 20;
const WINDOWS_PLATFORM: u16 = 3;
const MAC_PLATFORM: u16 = 1;
const ENGLISH_US: u16 = 0x409;

fn fixed(data: &[u8], offset: usize) -> Option<f64> {
    i32_at(data, offset).map(|value| f64::from(value) / 65536.0)
}

fn font_name(data: &[u8], name: TableRange, name_id: u16) -> Option<String> {
    let end = name.offset.checked_add(name.length)?;
    if name.length < NAME_HEADER_SIZE {
        return None;
    }
    let count = usize::from(u16_at(data, name.offset + 2)?);
    let strings = name
        .offset
        .checked_add(usize::from(u16_at(data, name.offset + 4)?))?;
    if name.offset + NAME_HEADER_SIZE + count * NAME_RECORD_SIZE > end {
        return None;
    }
    let mut fallback: Option<String> = None;
    for index in 0..count {
        let record = name.offset + NAME_HEADER_SIZE + index * NAME_RECORD_SIZE;
        if u16_at(data, record + 6)? != name_id {
            continue;
        }
        let platform = u16_at(data, record)?;
        let language = u16_at(data, record + 4)?;
        let length = usize::from(u16_at(data, record + 8)?);
        let start = strings.checked_add(usize::from(u16_at(data, record + 10)?))?;
        if start + length > end {
            continue;
        }
        let bytes = data.get(start..start + length)?;
        if platform == WINDOWS_PLATFORM {
            let mut value = String::new();
            let mut index = 0;
            while index + 1 < length {
                value.push(
                    char::from_u32(u32::from(u16::from_be_bytes([
                        bytes[index],
                        bytes[index + 1],
                    ])))
                    .unwrap_or('\u{fffd}'),
                );
                index += 2;
            }
            if language == ENGLISH_US {
                return Some(value);
            }
            fallback.get_or_insert(value);
        } else if platform == MAC_PLATFORM {
            fallback.get_or_insert_with(|| bytes.iter().map(|byte| char::from(*byte)).collect());
        }
    }
    fallback
}

struct VariationTable {
    axes: Vec<Axis>,
    instances: Vec<usize>,
    name: Option<TableRange>,
}

fn variation_table(data: &[u8]) -> Option<VariationTable> {
    let fvar = sfnt_table(data, "fvar")?;
    if fvar.length < FVAR_HEADER_SIZE {
        return None;
    }
    let axes_offset = fvar
        .offset
        .checked_add(usize::from(u16_at(data, fvar.offset + 4)?))?;
    let axis_count = usize::from(u16_at(data, fvar.offset + 8)?);
    let axis_size = usize::from(u16_at(data, fvar.offset + 10)?);
    let instance_count = usize::from(u16_at(data, fvar.offset + 12)?);
    let instance_size = usize::from(u16_at(data, fvar.offset + 14)?);
    if axis_size < AXIS_RECORD_SIZE || instance_size < 4 + axis_count * 4 {
        return None;
    }
    let end = fvar.offset.checked_add(fvar.length)?;
    if axes_offset + axis_count * axis_size + instance_count * instance_size > end {
        return None;
    }
    let name = sfnt_table(data, "name");
    let mut axes = Vec::with_capacity(axis_count);
    for index in 0..axis_count {
        let axis = axes_offset + index * axis_size;
        let tag = String::from_utf8(data.get(axis..axis + 4)?.to_vec()).ok()?;
        axes.push(Axis {
            tag,
            min: fixed(data, axis + 4)?,
            default: fixed(data, axis + 8)?,
            max: fixed(data, axis + 12)?,
        });
    }
    let instances_offset = axes_offset + axis_count * axis_size;
    let instances = (0..instance_count)
        .map(|index| instances_offset + index * instance_size)
        .collect();
    Some(VariationTable {
        axes,
        instances,
        name,
    })
}

/// `axesOf(data)`: a variable font's axes.
pub fn axes_of(data: &[u8]) -> Option<Vec<Axis>> {
    Some(variation_table(data)?.axes)
}

fn instance_variations(data: &[u8], instance: usize) -> Option<Vec<(String, f64)>> {
    let table = variation_table(data)?;
    let mut out = Vec::with_capacity(table.axes.len());
    for (index, axis) in table.axes.iter().enumerate() {
        out.push((axis.tag.clone(), fixed(data, instance + 4 + index * 4)?));
    }
    Some(out)
}

/// `namedInstanceVariations(data, style)` (`text/font/variation.ts`).
pub fn named_instance_variations(data: &[u8], style: &str) -> Option<Vec<(String, f64)>> {
    let table = variation_table(data)?;
    let requested = style_spelling(style);
    if let Some(name) = table.name {
        for instance in &table.instances {
            if let Some(instance_name) = font_name(data, name, u16_at(data, *instance)?)
                && style_spelling(&instance_name) == requested
            {
                let mut out = Vec::with_capacity(table.axes.len());
                for (index, axis) in table.axes.iter().enumerate() {
                    out.push((axis.tag.clone(), fixed(data, *instance + 4 + index * 4)?));
                }
                return Some(out);
            }
        }
    }
    let Some(weight) = table.axes.iter().find(|axis| axis.tag == "wght") else {
        return Some(Vec::new());
    };
    let value = sg_font_style::style_to_weight(style);
    Some(vec![(
        "wght".to_owned(),
        value.min(weight.max).max(weight.min),
    )])
}

/// `hasNamedInstance(data, style)`.
pub fn has_named_instance(data: &[u8], style: &str) -> bool {
    let Some(table) = variation_table(data) else {
        return false;
    };
    let Some(name) = table.name else {
        return false;
    };
    let requested = style_spelling(style);
    table.instances.iter().any(|instance| {
        u16_at(data, *instance)
            .and_then(|id| font_name(data, name, id))
            .is_some_and(|instance_name| style_spelling(&instance_name) == requested)
    })
}

fn named_instances(data: &[u8]) -> Vec<NamedInstance> {
    let Some(table) = variation_table(data) else {
        return Vec::new();
    };
    let Some(name_range) = table.name else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for instance in &table.instances {
        let Some(id) = u16_at(data, *instance) else {
            continue;
        };
        let Some(name) = font_name(data, name_range, id) else {
            continue;
        };
        let Some(variations) = instance_variations(data, *instance) else {
            continue;
        };
        out.push(NamedInstance { name, variations });
    }
    out
}

/// `faceStyleKey` (`scene-graph/src/font-style.ts`).
pub fn face_style_key(weight: f64, italic: bool, font_style: Option<&str>) -> String {
    let key = face_load_key(weight, italic);
    let Some(style) = font_style.filter(|style| !style.is_empty()) else {
        return key;
    };
    let spelled = spelling(style);
    let weight_names = [key.clone(), standard_name(weight, italic)];
    if weight_names.iter().any(|name| spelling(name) == spelled) {
        key
    } else {
        style.to_owned()
    }
}

impl FontManager {
    /// Whether no face has been loaded yet.
    pub fn is_empty(&self) -> bool {
        self.loaded.is_empty()
    }

    /// Synchronizes with faces another host marked loaded in the session.
    pub fn sync_loaded(&mut self, pairs: &[(String, String)]) {
        for (family, style) in pairs {
            if !self.is_style_loaded(family, style) {
                self.load_font(family, style);
            }
        }
    }

    pub fn is_style_loaded(&self, family: &str, style: &str) -> bool {
        self.loaded
            .iter()
            .any(|(f, st, _)| f == family && st == style)
    }

    pub fn is_family_loaded(&self, family: &str) -> bool {
        self.loaded.iter().any(|(f, _, _)| f == family)
    }

    /// The style keys loaded for a family, in load order.
    pub fn loaded_styles(&self, family: &str) -> Vec<String> {
        self.loaded
            .iter()
            .filter(|(f, _, _)| f == family)
            .map(|(_, style, _)| style.clone())
            .collect()
    }

    pub fn loaded_data(&self, family: &str, style: &str) -> Option<&FontData> {
        self.loaded
            .iter()
            .find(|(f, st, _)| f == family && st == style)
            .map(|(_, _, data)| data)
    }

    /// `fontManager.loadFont(family, style)` for a bundled face (`false` for any other).
    pub fn load_bundled(&mut self, family: &str, style: &str) -> bool {
        if self.is_style_loaded(family, style) {
            return true;
        }
        let Some(data) = bundled_data(family, style) else {
            return false;
        };
        self.loaded
            .push((family.to_owned(), style.to_owned(), FontData::Static(data)));
        self.sources
            .insert(loaded_key(family, style), "bundled".to_owned());
        true
    }

    /// `fontManager.loadFont(family, style)`: a CSS generic keyword draws the bundled face of
    /// its class and registers under the keyword (`manager.ts:522,546`); other families load
    /// from the bundle or the session's font host (web, installed, registered).
    pub fn load_font(&mut self, family: &str, style: &str) -> bool {
        if self.is_style_loaded(family, style) {
            return true;
        }
        if let Some(kind) = generic_font_family_class(family) {
            for candidate in generic_font_families(kind) {
                if bundled_data(candidate, style).is_some() {
                    return self.load_local_face(family, style);
                }
            }
        }
        if bundled_data(family, style).is_some() {
            return self.load_local_face(family, style);
        }
        let Some(loader) = self.host_loader.clone() else {
            return false;
        };
        let Some((bytes, source)) = loader(family, style) else {
            return false;
        };
        self.mark_host_loaded(family, style, FontData::Owned(Arc::from(bytes)), source);
        true
    }

    /// Loads a bundled or generic face and tells the session's font host, so the process host's
    /// state learns it too (`manager.ts` has one `fontManager` for every load).
    fn load_local_face(&mut self, family: &str, style: &str) -> bool {
        if let Some(loader) = self.host_loader.clone()
            && let Some((bytes, source)) = loader(family, style)
        {
            self.mark_host_loaded(family, style, FontData::Owned(Arc::from(bytes)), source);
            return true;
        }
        if let Some(kind) = generic_font_family_class(family) {
            for candidate in generic_font_families(kind) {
                if let Some(data) = bundled_data(candidate, style) {
                    self.loaded
                        .push((family.to_owned(), style.to_owned(), FontData::Static(data)));
                    self.sources
                        .insert(loaded_key(family, style), "bundled".to_owned());
                    return true;
                }
            }
        }
        self.load_bundled(family, style)
    }

    /// Installs the session font host a face loads through.
    pub fn set_host_loader(&mut self, loader: HostFontLoader) {
        self.host_loader = Some(loader);
    }

    /// Records the session host's available families (`listFamilyOptions`).
    pub fn set_host_families(&mut self, families: Vec<String>) {
        self.host_families = Some(families);
    }

    /// The session host's available families, when one is installed.
    pub fn hosted_families(&self) -> Option<Vec<String>> {
        self.host_families.clone()
    }

    /// Marks a face the session's font host loaded, from its bytes and source.
    pub fn mark_host_face(
        &mut self,
        family: &str,
        style: &str,
        bytes: Vec<u8>,
        source: Option<String>,
    ) {
        self.mark_host_loaded(family, style, FontData::Owned(Arc::from(bytes)), source);
    }

    /// Marks a face the font host loaded (or had already loaded), with its source.
    pub fn mark_host_loaded(
        &mut self,
        family: &str,
        style: &str,
        data: FontData,
        source: Option<String>,
    ) {
        if let Some(entry) = self
            .loaded
            .iter_mut()
            .find(|(f, st, _)| f == family && st == style)
        {
            entry.2 = data;
        } else {
            self.loaded
                .push((family.to_owned(), style.to_owned(), data));
        }
        if let Some(source) = source {
            self.sources.insert(loaded_key(family, style), source);
        }
    }

    /// `fontManager.loadedFontSource(family, style)`.
    pub fn loaded_source(&self, family: &str, style: &str) -> Option<&str> {
        self.sources
            .get(&loaded_key(family, style))
            .map(String::as_str)
    }

    /// The shared half of this manager, for the process-wide recorder state.
    pub fn shared_snapshot(&self) -> SharedFontData {
        SharedFontData {
            loaded: self.loaded.clone(),
            sources: self.sources.clone(),
            host_families: self.host_families.clone(),
        }
    }

    /// A manager holding a shared snapshot's faces (no session loader).
    pub fn from_shared(data: &SharedFontData) -> Self {
        let mut manager = FontManager::default();
        manager.apply_shared(data);
        manager
    }

    /// Merges a shared snapshot's faces, keeping this manager's existing order.
    pub fn apply_shared(&mut self, data: &SharedFontData) {
        for (family, style, font_data) in &data.loaded {
            if !self.is_style_loaded(family, style) {
                self.loaded
                    .push((family.clone(), style.clone(), font_data.clone()));
            }
        }
        for (key, source) in &data.sources {
            self.sources
                .entry(key.clone())
                .or_insert_with(|| source.clone());
        }
        if data.host_families.is_some() {
            self.host_families = data.host_families.clone();
        }
    }

    /// `fontManager.familyFacesSync(family)`: the faces the family is known to have.
    pub fn family_faces(&self, family: &str) -> Option<Vec<FontFace>> {
        let bundled = bundled_styles(family);
        if !bundled.is_empty() {
            // `standardFaces`: the first face per weight and slant, named as Google Fonts does.
            let parsed: Vec<FontFace> = bundled
                .into_iter()
                .map(|style| {
                    let (weight, italic) = parse(style);
                    FontFace {
                        weight,
                        italic,
                        style: style.to_owned(),
                    }
                })
                .collect();
            let mut ordered: Vec<FontFace> = parsed
                .iter()
                .filter(|face| !names_width(&face.style))
                .cloned()
                .collect();
            ordered.extend(parsed.into_iter().filter(|face| names_width(&face.style)));
            let mut seen: Vec<(f64, bool)> = Vec::new();
            let mut faces = Vec::new();
            for face in ordered {
                if seen
                    .iter()
                    .any(|(weight, italic)| *weight == face.weight && *italic == face.italic)
                {
                    continue;
                }
                seen.push((face.weight, face.italic));
                faces.push(FontFace {
                    weight: face.weight,
                    italic: face.italic,
                    style: standard_name(face.weight, face.italic),
                });
            }
            return Some(faces);
        }
        let loaded: Vec<String> = self
            .loaded
            .iter()
            .filter(|(f, _, _)| f == family)
            .map(|(_, st, _)| st.clone())
            .collect();
        if loaded.is_empty() {
            return None;
        }
        Some(
            loaded
                .into_iter()
                .map(|style| {
                    let (weight, italic) = parse(&style);
                    FontFace {
                        weight,
                        italic,
                        style,
                    }
                })
                .collect(),
        )
    }

    /// `fontManager.familyVariation(family, italic)`.
    pub fn family_variation(&self, family: &str, italic: Option<bool>) -> FamilyVariation {
        let mut loaded_any = false;
        let mut other: Option<(FontData, Vec<Axis>, Vec<NamedInstance>)> = None;
        for (f, style, data) in &self.loaded {
            if f != family {
                continue;
            }
            loaded_any = true;
            let Some(axes) = axes_of(data.bytes()) else {
                continue;
            };
            let (_weight, slant) = parse(style);
            let instances = named_instances(data.bytes());
            if italic.is_none_or(|wanted| wanted == slant) {
                return FamilyVariation::Variable {
                    data: data.clone(),
                    axes,
                    instances,
                };
            }
            if other.is_none() {
                other = Some((data.clone(), axes, instances));
            }
        }
        if !loaded_any {
            return FamilyVariation::NotLoaded;
        }
        match other {
            Some((data, axes, instances)) => FamilyVariation::Variable {
                data,
                axes,
                instances,
            },
            None => FamilyVariation::Static,
        }
    }

    /// `fontManager.namedInstanceVariations(family, style)`.
    pub fn named_instance_variations(
        &self,
        family: &str,
        style: &str,
    ) -> Option<Vec<(String, f64)>> {
        let data = self.loaded_data(family, style)?;
        named_instance_variations(data.bytes(), style)
    }

    /// `readVariationSettings(family, style, variations, opticalSizeFromFontSize)`.
    pub fn read_variation_settings(
        &self,
        family: &str,
        style: &str,
        variations: &[FontVariation],
        optical_size_from_font_size: bool,
    ) -> Option<Vec<(String, f64)>> {
        let (_weight, italic) = parse(style);
        let FamilyVariation::Variable { data, axes, .. } =
            self.family_variation(family, Some(italic))
        else {
            return None;
        };
        let named = self
            .named_instance_variations(family, style)
            .or_else(|| named_instance_variations(data.bytes(), style))
            .unwrap_or_default();
        let mut values: Vec<(String, f64)> = axes
            .iter()
            .map(|axis| (axis.tag.clone(), axis.default))
            .collect();
        let set: Vec<(String, f64)> = variations
            .iter()
            .filter(|entry| {
                !(optical_size_from_font_size && String::from_utf16_lossy(&entry.axis.0) == "opsz")
            })
            .map(|entry| (String::from_utf16_lossy(&entry.axis.0), entry.value))
            .collect();
        for (axis, value) in named.into_iter().chain(set) {
            if let Some(slot) = values.iter_mut().find(|(tag, _)| *tag == axis) {
                slot.1 = value;
            }
        }
        values.sort_by(|a, b| a.0.cmp(&b.0));
        Some(values)
    }

    /// `faceForStyle(family, style, italic)` (`text/font/names.ts`).
    pub fn face_for_style(&self, family: &str, style: &str, slanted: Option<bool>) -> FontFace {
        let named = self.family_faces(family).unwrap_or_default();
        let matching: Vec<&FontFace> = named
            .iter()
            .filter(|candidate| style_spelling(&candidate.style) == style_spelling(style))
            .collect();
        let exact = matching
            .iter()
            .find(|candidate| slanted.is_some_and(|italic| candidate.italic == italic))
            .or_else(|| matching.iter().find(|candidate| candidate.style == style))
            .or_else(|| matching.first());
        if let Some(face) = exact {
            return (*face).clone();
        }
        for italic in [false, true] {
            if let FamilyVariation::Variable { instances, .. } =
                self.family_variation(family, Some(italic))
                && let Some(instance) = instances
                    .iter()
                    .find(|candidate| style_spelling(&candidate.name) == style_spelling(style))
                && let Some(weight) = instance
                    .variations
                    .iter()
                    .find(|(axis, _)| axis == "wght")
                    .map(|(_, value)| *value)
            {
                return FontFace {
                    weight,
                    italic,
                    style: instance.name.clone(),
                };
            }
        }
        let (weight, italic) = parse(style);
        FontFace {
            weight,
            italic,
            style: style.to_owned(),
        }
    }

    fn family_has_face(
        &self,
        family: &str,
        style: &str,
        key: &str,
        faces: Option<&[FontFace]>,
    ) -> bool {
        let Some(faces) = faces else {
            return true;
        };
        if faces
            .iter()
            .any(|face| style_spelling(&face.style) == style_spelling(style))
        {
            return true;
        }
        self.loaded_data(family, key)
            .is_some_and(|data| has_named_instance(data.bytes(), style))
    }

    /// `loadFigmaFont({ family, style })` (`figma-api/fonts/load.ts`).
    pub fn load_figma_font(&mut self, family: &str, style: Option<&str>) -> Result<(), String> {
        let faces = self.family_faces(family);
        if let Some(style) = style {
            let face = self.face_for_style(family, style, None);
            let key = face_style_key(face.weight, face.italic, Some(&face.style));
            self.load_font(family, &key);
            if !self.is_style_loaded(family, &key)
                || !self.family_has_face(family, style, &key, faces.as_deref())
            {
                return Err(format!("The font \"{family} {style}\" could not be loaded"));
            }
            return Ok(());
        }
        let listed = faces.unwrap_or_else(|| {
            vec![FontFace {
                weight: 400.0,
                italic: false,
                style: "Regular".to_owned(),
            }]
        });
        let mut firsts: Vec<FontFace> = Vec::new();
        for face in &listed {
            if !firsts.iter().any(|first| first.italic == face.italic) {
                firsts.push(face.clone());
            }
        }
        for face in &firsts {
            let key = face_style_key(face.weight, face.italic, Some(&face.style));
            self.load_font(family, &key);
        }
        for face in &listed {
            if !firsts.contains(face) {
                let key = face_style_key(face.weight, face.italic, Some(&face.style));
                self.load_font(family, &key);
            }
        }
        if !self.is_family_loaded(family) {
            return Err(format!("The font \"{family} Regular\" could not be loaded"));
        }
        let mut named_keys: Vec<String> = Vec::new();
        for italic in [false, true] {
            if let FamilyVariation::Variable { instances, .. } =
                self.family_variation(family, Some(italic))
            {
                for instance in instances {
                    let weight = instance
                        .variations
                        .iter()
                        .find(|(axis, _)| axis == "wght")
                        .map_or(400.0, |(_, value)| *value);
                    let style_name = if names_weight(&instance.name) {
                        None
                    } else {
                        Some(instance.name.as_str())
                    };
                    let key = face_style_key(weight, italic, style_name);
                    if !named_keys.contains(&key) {
                        named_keys.push(key);
                    }
                }
            }
        }
        for key in named_keys {
            self.load_font(family, &key);
        }
        Ok(())
    }

    /// `textStyleName({ fontFamily, fontWeight, italic, fontStyle })` (`text/font/names.ts`).
    pub fn text_style_name(
        &self,
        family: &str,
        weight: f64,
        italic: bool,
        font_style: Option<&str>,
    ) -> String {
        if let Some(style) = font_style {
            return style.to_owned();
        }
        if let Some(faces) = self.family_faces(family)
            && let Some(face) = faces
                .iter()
                .find(|candidate| candidate.weight == weight && candidate.italic == italic)
        {
            return face.style.clone();
        }
        standard_name(weight, italic)
    }
}

/// `estimateTextSize` reading `source`'s faces (TS's one module `fontManager`).
pub(crate) fn estimate_text_size_with(
    node: &SceneNode,
    max_width: Option<f64>,
    source: &ProcessFaceSource,
) -> Option<(f64, f64)> {
    if crate::kind(node) != "TEXT" {
        return None;
    }
    let raw_size = node.font_size.value().copied().unwrap_or(f64::NAN);
    let font_size = if raw_size == 0.0 || raw_size.is_nan() {
        14.0
    } else {
        raw_size
    };
    let family = match &node.font_family {
        Field::Value(family) if !family.0.is_empty() => String::from_utf16_lossy(&family.0),
        _ => DEFAULT_FONT_FAMILY.to_owned(),
    };
    let weight = match node.font_weight {
        Field::Value(weight) if weight != 0.0 && !weight.is_nan() => weight,
        _ => 400.0,
    };
    let italic = node.italic.value().copied().unwrap_or(false);
    let named = range_font_style(node, &CharacterStyleOverride::default());
    let named_text = named
        .value()
        .and_then(Option::as_ref)
        .map(|name| String::from_utf16_lossy(&name.0));
    let style = face_style_key(weight, italic, named_text.as_deref());
    let text = node
        .text
        .value()
        .map_or_else(String::new, |text| String::from_utf16_lossy(&text.0));
    let own = match node.line_height.value() {
        Some(Some(length)) if length.unit.as_str() == "PIXELS" => length.value,
        Some(Some(length)) => {
            let value = length.value / 100.0 * font_size;
            let floor = value.floor();
            if value - floor >= 0.5 {
                floor + 1.0
            } else {
                floor
            }
        }
        _ => 0.0,
    };
    let explicit = (own > 0.0).then_some(own);
    measure_text_with_font(
        &text, font_size, &family, &style, max_width, explicit, source,
    )
}

/// `measureTextWithFont` (`text/font/glyphs.ts:128`) over the process face's glyph advances.
fn measure_text_with_font(
    text: &str,
    font_size: f64,
    family: &str,
    style: &str,
    max_width: Option<f64>,
    line_height: Option<f64>,
    source: &ProcessFaceSource,
) -> Option<(f64, f64)> {
    let face = parsed_font(family, style, source)?;
    let scale = font_size / f64::from(face.upem);
    let line_h = line_height.unwrap_or_else(|| {
        (f64::from(i32::from(face.ascender) - i32::from(face.descender) + i32::from(face.line_gap))
            * scale)
            .ceil()
    });
    let mut units = 0.0_f64;
    for ch in text.chars() {
        let gid = face.cmap.glyph(ch);
        let advance = face.advance(gid)?;
        units += f64::from(advance);
    }
    let single_line_width = units * scale;
    if let Some(max) = max_width
        && max > 0.0
        && single_line_width > max
    {
        let lines = (single_line_width / max).ceil();
        return Some((max, (lines * line_h).ceil()));
    }
    Some((single_line_width.ceil(), line_h))
}

/// The parsed sfnt tables `measureTextWithFont` reads, cached per family and style as TS's
/// `parsedFontCache` (`text/font/glyphs.ts:33`) caches the parsed HarfBuzz font.
struct ParsedFace {
    upem: u16,
    ascender: i16,
    descender: i16,
    line_gap: i16,
    num_h_metrics: usize,
    hmtx: Vec<u8>,
    cmap: ParsedCmap,
}

impl ParsedFace {
    fn parse(data: &[u8]) -> Option<Self> {
        let head = table_bytes(data, "head")?;
        let upem = u16_at(head, 18)?;
        if upem == 0 {
            return None;
        }
        let hhea = table_bytes(data, "hhea")?;
        let (ascender, descender) = if hhea.len() >= 8 {
            (i16_at(hhea, 4)?, i16_at(hhea, 6)?)
        } else {
            (0, 0)
        };
        let num_h_metrics = usize::from(u16_at(hhea, 34)?);
        if num_h_metrics == 0 {
            return None;
        }
        let line_gap = table_bytes(data, "OS/2")
            .filter(|table| table.len() >= 74)
            .and_then(|table| i16_at(table, 72))
            .unwrap_or(0);
        let hmtx = table_bytes(data, "hmtx")?.to_vec();
        let cmap = ParsedCmap::parse(data)?;
        Some(ParsedFace {
            upem,
            ascender,
            descender,
            line_gap,
            num_h_metrics,
            hmtx,
            cmap,
        })
    }

    fn advance(&self, glyph: usize) -> Option<u16> {
        let index = if glyph < self.num_h_metrics {
            glyph
        } else {
            self.num_h_metrics - 1
        };
        u16_at(&self.hmtx, index.checked_mul(4)?)
    }
}

struct ParsedFontEntry {
    bytes: FontData,
    font: Option<Arc<ParsedFace>>,
}

static PARSED_FONT_CACHE: LazyLock<Mutex<HashMap<String, ParsedFontEntry>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Clears the parsed faces; `reset_process_fonts` calls it, so a fresh process starts empty as
/// TS's module `parsedFontCache` does.
pub(crate) fn reset_parsed_font_cache() {
    PARSED_FONT_CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
}

/// `getParsedFont` (`text/font/glyphs.ts:52`): the parsed face for `${family}|${style}`, reparsed
/// when the loaded face is a different file handle.
fn parsed_font(family: &str, style: &str, source: &ProcessFaceSource) -> Option<Arc<ParsedFace>> {
    let bytes = source(family, style)?;
    let key = loaded_key(family, style);
    {
        let cache = PARSED_FONT_CACHE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(entry) = cache.get(&key)
            && entry.bytes.same_identity(&bytes)
        {
            return entry.font.clone();
        }
    }
    let font = ParsedFace::parse(bytes.bytes()).map(Arc::new);
    let mut cache = PARSED_FONT_CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    cache.insert(
        key,
        ParsedFontEntry {
            bytes,
            font: font.clone(),
        },
    );
    font
}

/// A `cmap` subtable: Unicode code point to glyph id.
struct ParsedCmap {
    data: Vec<u8>,
    offset: usize,
    format: u16,
}

impl ParsedCmap {
    fn parse(data: &[u8]) -> Option<Self> {
        let cmap = table_bytes(data, "cmap")?;
        let count = usize::from(u16_at(cmap, 2)?);
        let mut best: Option<(usize, usize, u16)> = None;
        for index in 0..count {
            let record = 4 + index * 8;
            let platform = u16_at(cmap, record)?;
            let encoding = u16_at(cmap, record + 2)?;
            let offset = usize::try_from(u32_at(cmap, record + 4)?).ok()?;
            let format = u16_at(cmap, offset)?;
            if !matches!(format, 0 | 4 | 6 | 12) {
                continue;
            }
            let score = match (platform, encoding, format) {
                (3, 10, 12) => 5,
                (0, _, 12) => 4,
                (3, 1, 4) => 3,
                (0, _, 4) => 2,
                (0, _, 6) => 1,
                (3, 1, 6) => 1,
                (0, _, 0) => 0,
                _ => continue,
            };
            if best.as_ref().is_none_or(|(prior, _, _)| score > *prior) {
                best = Some((score, offset, format));
            }
        }
        let (_, offset, format) = best?;
        Some(ParsedCmap {
            data: cmap.to_vec(),
            offset,
            format,
        })
    }

    fn glyph(&self, ch: char) -> usize {
        let data: &[u8] = &self.data;
        let at = self.offset;
        let code = u32::from(ch);
        match self.format {
            12 => {
                let Some(groups) = u32_at(data, at + 12) else {
                    return 0;
                };
                for index in 0..groups {
                    let group = at + 16 + index as usize * 12;
                    let (Some(start), Some(end), Some(glyph)) = (
                        u32_at(data, group),
                        u32_at(data, group + 4),
                        u32_at(data, group + 8),
                    ) else {
                        return 0;
                    };
                    if code >= start && code <= end {
                        return glyph
                            .checked_add(code - start)
                            .map_or(0, |value| value as usize);
                    }
                }
                0
            }
            4 => {
                let Some(seg_count) = u16_at(data, at + 6).map(|n| usize::from(n) / 2) else {
                    return 0;
                };
                if code > 0xffff {
                    return 0;
                }
                let code = code as u16;
                let ends = at + 14;
                let starts = ends + seg_count * 2 + 2;
                let deltas = starts + seg_count * 2;
                let ranges = deltas + seg_count * 2;
                for index in 0..seg_count {
                    let Some(end) = u16_at(data, ends + index * 2) else {
                        return 0;
                    };
                    if code > end {
                        continue;
                    }
                    let Some(start) = u16_at(data, starts + index * 2) else {
                        return 0;
                    };
                    if code < start {
                        return 0;
                    }
                    let Some(delta) = u16_at(data, deltas + index * 2) else {
                        return 0;
                    };
                    let Some(range_offset) = u16_at(data, ranges + index * 2) else {
                        return 0;
                    };
                    if range_offset == 0 {
                        return usize::from(code.wrapping_add(delta));
                    }
                    let glyph_at = ranges
                        + index * 2
                        + usize::from(range_offset)
                        + 2 * usize::from(code - start);
                    let Some(glyph) = u16_at(data, glyph_at) else {
                        return 0;
                    };
                    if glyph == 0 {
                        return 0;
                    }
                    return usize::from(glyph.wrapping_add(delta));
                }
                0
            }
            6 => {
                let Some(first) = u16_at(data, at + 6) else {
                    return 0;
                };
                let Some(count) = u16_at(data, at + 8) else {
                    return 0;
                };
                if code < u32::from(first) || code >= u32::from(first) + u32::from(count) {
                    return 0;
                }
                u16_at(data, at + 10 + (code as usize - usize::from(first)) * 2)
                    .map_or(0, usize::from)
            }
            0 => {
                if code > 255 {
                    return 0;
                }
                data.get(at + 6 + code as usize)
                    .map_or(0, |byte| usize::from(*byte))
            }
            _ => 0,
        }
    }
}

/// A face a text node draws in, keyed as it loads (`text/requirements/collect.ts`).
pub fn text_font_face(node: &SceneNode, style: &CharacterStyleOverride) -> (String, String) {
    let weight = match style.font_weight {
        Field::Value(weight) => weight,
        _ => match node.font_weight {
            Field::Value(weight) if weight != 0.0 && !weight.is_nan() => weight,
            _ => 400.0,
        },
    };
    let italic = match style.italic {
        Field::Value(italic) => italic,
        _ => node.italic.value().copied().unwrap_or(false),
    };
    // `style.fontFamily ?? (node.fontFamily || DEFAULT_FONT_FAMILY)`: an explicit empty string is
    // present and kept.
    let family = match &style.font_family {
        Field::Value(family) => String::from_utf16_lossy(&family.0),
        _ => match &node.font_family {
            Field::Value(family) if !family.0.is_empty() => String::from_utf16_lossy(&family.0),
            _ => DEFAULT_FONT_FAMILY.to_owned(),
        },
    };
    let named = range_font_style(node, style);
    let named = named.value().and_then(Option::as_ref);
    let named_text = named.map(|name| String::from_utf16_lossy(&name.0));
    (
        family,
        face_style_key(weight, italic, named_text.as_deref()),
    )
}

/// `collectNodeFontFaces(node)` (`text/requirements/collect.ts:30`).
pub fn collect_node_font_faces(node: &SceneNode) -> Vec<(String, String)> {
    if crate::kind(node) != "TEXT" {
        return Vec::new();
    }
    let none = CharacterStyleOverride::default();
    let runs = node.style_runs.value().map_or(&[][..], Vec::as_slice);
    let mut faces: Vec<(String, String)> = Vec::new();
    for style in std::iter::once(&none).chain(runs.iter().map(|run| &run.style)) {
        let face = text_font_face(node, style);
        if !faces.contains(&face) {
            faces.push(face);
        }
    }
    faces
}

/// The `fontName` Figma reads for one character's style (`figma-api/text/style.ts:99`), with the
/// variable font's axis values when its family is loaded.
pub fn font_name_value(fonts: &FontManager, node: &SceneNode, style: &CharacterStyleOverride) -> V {
    let (family, _load) = text_font_face(node, style);
    let weight = match style.font_weight {
        Field::Value(weight) => weight,
        _ => match node.font_weight {
            Field::Value(weight) if weight != 0.0 && !weight.is_nan() => weight,
            _ => 400.0,
        },
    };
    let italic = match style.italic {
        Field::Value(italic) => italic,
        _ => node.italic.value().copied().unwrap_or(false),
    };
    let font_style = range_font_style(node, style);
    let font_style = font_style.value().and_then(Option::as_ref);
    let font_style_text = font_style.map(|name| String::from_utf16_lossy(&name.0));
    let name = fonts.text_style_name(&family, weight, italic, font_style_text.as_deref());
    let variations = match &style.font_variations {
        Field::Value(list) => list.clone(),
        _ => node.font_variations.value().cloned().unwrap_or_default(),
    };
    let optical = match style.optical_size_from_font_size {
        Field::Value(value) => value,
        _ => node
            .optical_size_from_font_size
            .value()
            .copied()
            .unwrap_or(false),
    };
    if let Some(settings) = fonts.read_variation_settings(&family, &name, &variations, optical) {
        let values: Vec<(Vec<u16>, V)> = settings
            .into_iter()
            .map(|(tag, value)| (units(&tag), V::Num(value)))
            .collect();
        obj(vec![
            ("family", s(&family)),
            ("style", s(&name)),
            ("variationSettings", V::Obj(values)),
        ])
    } else {
        obj(vec![("family", s(&family)), ("style", s(&name))])
    }
}

/// `textStyleName` for a node style.
pub fn node_text_style_name(
    fonts: &FontManager,
    node: &SceneNode,
    style: &CharacterStyleOverride,
) -> String {
    let (family, _) = text_font_face(node, style);
    let weight = match style.font_weight {
        Field::Value(weight) => weight,
        _ => match node.font_weight {
            Field::Value(weight) if weight != 0.0 && !weight.is_nan() => weight,
            _ => 400.0,
        },
    };
    let italic = match style.italic {
        Field::Value(italic) => italic,
        _ => node.italic.value().copied().unwrap_or(false),
    };
    let font_style = range_font_style(node, style);
    let font_style = font_style.value().and_then(Option::as_ref);
    let font_style_text = font_style.map(|name| String::from_utf16_lossy(&name.0));
    fonts.text_style_name(&family, weight, italic, font_style_text.as_deref())
}

#[cfg(test)]
pub(crate) mod test_source {
    use super::{FontData, bundled_data};

    thread_local! {
        static FACES: std::cell::RefCell<Vec<(String, String, FontData)>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    /// Installs the test process face source once and adds a bundled face on this test thread.
    pub(crate) fn load_bundled(family: &str, style: &str) {
        super::set_process_face_source(|family, style| {
            FACES.with(|faces| {
                faces
                    .borrow()
                    .iter()
                    .find(|(f, st, _)| f == family && st == style)
                    .map(|(_, _, data)| data.clone())
            })
        });
        let Some(data) = bundled_data(family, style) else {
            return;
        };
        FACES.with(|faces| {
            let mut faces = faces.borrow_mut();
            if !faces.iter().any(|(f, st, _)| f == family && st == style) {
                faces.push((family.to_owned(), style.to_owned(), FontData::Static(data)));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sfnt_with_fvar() -> Vec<u8> {
        let mut data = vec![0u8; 28];
        data[0..4].copy_from_slice(&[0, 1, 0, 0]);
        data[4..6].copy_from_slice(&1u16.to_be_bytes());
        data[12..16].copy_from_slice(b"fvar");
        data[20..24].copy_from_slice(&28u32.to_be_bytes());
        data[24..28].copy_from_slice(&44u32.to_be_bytes());
        for value in [1u16, 0, 16, 2, 1, 20, 1, 8] {
            data.extend_from_slice(&value.to_be_bytes());
        }
        data.extend_from_slice(b"wdth");
        for value in [0i32, 65536, 131072] {
            data.extend_from_slice(&value.to_be_bytes());
        }
        data.extend_from_slice(&0u16.to_be_bytes());
        data.extend_from_slice(&256u16.to_be_bytes());
        data.extend_from_slice(&257u16.to_be_bytes());
        data.extend_from_slice(&0u16.to_be_bytes());
        data.extend_from_slice(&65536i32.to_be_bytes());
        data
    }

    #[test]
    fn variable_font_without_wght_axis_lists_no_weight_setting() {
        let data = sfnt_with_fvar();
        assert_eq!(
            named_instance_variations(&data, "Regular"),
            Some(Vec::new())
        );
        assert!(named_instances(&data).is_empty());
    }

    #[test]
    fn load_font_informs_the_host_for_bundled_and_generic_faces() {
        use std::cell::RefCell;
        use std::rc::Rc;

        let calls: Rc<RefCell<Vec<(String, String)>>> = Rc::new(RefCell::new(Vec::new()));
        let recorded = calls.clone();
        let mut manager = FontManager::default();
        manager.set_host_loader(Rc::new(move |family: &str, style: &str| {
            recorded
                .borrow_mut()
                .push((family.to_owned(), style.to_owned()));
            let candidate = if generic_font_family_class(family).is_some() {
                "Inter"
            } else {
                family
            };
            let data = bundled_data(candidate, style)?;
            Some((data.to_vec(), Some("bundled".to_owned())))
        }));
        assert!(manager.load_font("Inter", "Regular"));
        assert!(manager.load_font("sans-serif", "Regular"));
        assert_eq!(
            *calls.borrow(),
            vec![
                ("Inter".to_owned(), "Regular".to_owned()),
                ("sans-serif".to_owned(), "Regular".to_owned())
            ],
            "bundled and generic loads both tell the session host, as TS's one manager does"
        );
        assert_eq!(manager.loaded_source("Inter", "Regular"), Some("bundled"));
        assert_eq!(
            manager.loaded_source("sans-serif", "Regular"),
            Some("bundled")
        );
        assert!(manager.is_style_loaded("Inter", "Regular"));
        assert!(manager.is_style_loaded("sans-serif", "Regular"));
    }

    #[test]
    fn cmap_format_12_glyph_ids_do_not_overflow() {
        let mut data = vec![0u8; 28];
        data[0..2].copy_from_slice(&12u16.to_be_bytes());
        data[4..8].copy_from_slice(&28u32.to_be_bytes());
        data[12..16].copy_from_slice(&1u32.to_be_bytes());
        data[16..20].copy_from_slice(&0u32.to_be_bytes());
        data[20..24].copy_from_slice(&u32::MAX.to_be_bytes());
        data[24..28].copy_from_slice(&u32::MAX.to_be_bytes());
        let cmap = ParsedCmap {
            data,
            offset: 0,
            format: 12,
        };
        assert_eq!(cmap.glyph('a'), 0);
    }
}
