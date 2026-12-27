//! The faces Pairdraw registers for a headless renderer (`canvas/renderer/fonts.ts` `loadFonts`,
//! `text/font/bundled.ts`, `text/font/manager.ts`): a `TypefaceFontProvider` over an empty FreeType
//! font manager, filled from the same files the TS recordings read, so a paragraph falls back only
//! through those faces and never to a system font.
//!
//! Only the faces `loadFonts` registers are loaded at start: Inter's regular face, the emoji
//! metrics face, and the section titles' face. Which faces of a family are loaded decides the
//! style a paragraph asks for and the axes it draws at, so registering the whole bundled catalog
//! would measure bold text as bold where the TS draws it in the regular face.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use bundled_fonts::{
    EMOJI_METRICS, INTER_SEMIBOLD, INTER_VARIABLE, INTER_VARIABLE_ITALIC, NOTO_NASKH_ARABIC,
};
use skia_safe::textlayout::{FontCollection, TypefaceFontProvider};
use skia_safe::{Data, FontMgr, Typeface};

use crate::variation::named_instance_variations;

/// `DEFAULT_FONT_FAMILY` (packages/core/src/constants.ts:61).
pub const DEFAULT_FONT_FAMILY: &str = "Inter";

/// `DEFAULT_FONT_SIZE` (:62).
pub const DEFAULT_FONT_SIZE: f64 = 14.0;

/// `EMOJI_METRICS_FAMILY` (text/emoji.ts:8).
pub const EMOJI_METRICS_FAMILY: &str = "Pairdraw Emoji Metrics";

/// `SECTION_TITLE_FONT_FAMILY` (constants.ts:121).
pub const SECTION_TITLE_FONT_FAMILY: &str = "Pairdraw Section Title";

/// A face the bundled files draw: the family and style key `BUNDLED_FONTS` gives it, and its file.
pub struct BundledFace {
    pub family: &'static str,
    pub style: &'static str,
    pub file: &'static str,
    pub data: &'static [u8],
}

macro_rules! face {
    ($family:expr, $style:expr, $file:expr, $data:expr) => {
        BundledFace {
            family: $family,
            style: $style,
            file: $file,
            data: $data,
        }
    };
}

/// `BUNDLED_FONTS` (bundled.ts:14): every face the bundled files draw, by family and style key.
pub static BUNDLED_FACES: &[BundledFace] = &[
    face!("Inter", "Thin", "InterVariable.ttf", INTER_VARIABLE),
    face!("Inter", "ExtraLight", "InterVariable.ttf", INTER_VARIABLE),
    face!("Inter", "Light", "InterVariable.ttf", INTER_VARIABLE),
    face!("Inter", "Regular", "InterVariable.ttf", INTER_VARIABLE),
    face!("Inter", "Medium", "InterVariable.ttf", INTER_VARIABLE),
    face!("Inter", "SemiBold", "InterVariable.ttf", INTER_VARIABLE),
    face!("Inter", "Bold", "InterVariable.ttf", INTER_VARIABLE),
    face!("Inter", "ExtraBold", "InterVariable.ttf", INTER_VARIABLE),
    face!("Inter", "Black", "InterVariable.ttf", INTER_VARIABLE),
    face!(
        "Inter",
        "Thin Italic",
        "InterVariable-Italic.ttf",
        INTER_VARIABLE_ITALIC
    ),
    face!(
        "Inter",
        "ExtraLight Italic",
        "InterVariable-Italic.ttf",
        INTER_VARIABLE_ITALIC
    ),
    face!(
        "Inter",
        "Light Italic",
        "InterVariable-Italic.ttf",
        INTER_VARIABLE_ITALIC
    ),
    face!(
        "Inter",
        "Regular Italic",
        "InterVariable-Italic.ttf",
        INTER_VARIABLE_ITALIC
    ),
    face!(
        "Inter",
        "Medium Italic",
        "InterVariable-Italic.ttf",
        INTER_VARIABLE_ITALIC
    ),
    face!(
        "Inter",
        "SemiBold Italic",
        "InterVariable-Italic.ttf",
        INTER_VARIABLE_ITALIC
    ),
    face!(
        "Inter",
        "Bold Italic",
        "InterVariable-Italic.ttf",
        INTER_VARIABLE_ITALIC
    ),
    face!(
        "Inter",
        "ExtraBold Italic",
        "InterVariable-Italic.ttf",
        INTER_VARIABLE_ITALIC
    ),
    face!(
        "Inter",
        "Black Italic",
        "InterVariable-Italic.ttf",
        INTER_VARIABLE_ITALIC
    ),
    face!(
        "Pairdraw Section Title",
        "SemiBold",
        "Inter-SemiBold.ttf",
        INTER_SEMIBOLD
    ),
    face!(
        "Noto Naskh Arabic",
        "Regular",
        "NotoNaskhArabic-Regular.ttf",
        NOTO_NASKH_ARABIC
    ),
    face!(
        "Pairdraw Emoji Metrics",
        "Regular",
        "PairdrawEmojiMetrics-Regular.ttf",
        EMOJI_METRICS
    ),
];

/// `BUNDLED_FONTS` as a slice.
pub fn bundled_faces() -> &'static [BundledFace] {
    BUNDLED_FACES
}

/// `fontManager.loadFont`'s bundled source: the file that draws `style` of `family`.
pub fn bundled_data(family: &str, style: &str) -> Option<&'static [u8]> {
    bundled_faces()
        .iter()
        .find(|face| face.family == family && face.style == style)
        .map(|face| face.data)
}

/// The weights CSS font matching tries for `weight` (text/font/style.ts:33).
pub fn weight_match_order(weight: f64) -> Vec<f64> {
    const FONT_WEIGHTS: [f64; 9] = [
        100.0, 200.0, 300.0, 400.0, 500.0, 600.0, 700.0, 800.0, 900.0,
    ];
    let lighter: Vec<f64> = FONT_WEIGHTS
        .iter()
        .copied()
        .filter(|candidate| *candidate < weight)
        .rev()
        .collect();
    let heavier: Vec<f64> = FONT_WEIGHTS
        .iter()
        .copied()
        .filter(|candidate| *candidate > weight)
        .collect();
    let own: Vec<f64> = FONT_WEIGHTS
        .iter()
        .copied()
        .filter(|candidate| *candidate == weight)
        .collect();
    if weight > 500.0 {
        return [own, heavier, lighter].concat();
    }
    if weight < 400.0 {
        return [own, lighter, heavier].concat();
    }
    let up_to_500: Vec<f64> = heavier
        .iter()
        .copied()
        .filter(|candidate| *candidate <= 500.0)
        .collect();
    [
        own,
        up_to_500,
        lighter,
        heavier
            .into_iter()
            .filter(|candidate| *candidate > 500.0)
            .collect(),
    ]
    .concat()
}

/// A loaded face text is drawn in: its weight and slant, and the style key it is loaded under.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoadedFace {
    pub weight: f64,
    pub italic: bool,
}

/// One font file: a bundled one the binary holds, or bytes a download brought.
#[derive(Clone, Debug)]
pub enum FontData {
    Static(&'static [u8]),
    Owned(Arc<[u8]>),
}

impl FontData {
    /// The file's bytes.
    pub fn bytes(&self) -> &[u8] {
        match self {
            FontData::Static(data) => data,
            FontData::Owned(data) => data,
        }
    }

    /// Whether both are the same file object, as CanvasKit keeps one typeface per registration.
    pub fn same_identity(&self, other: &FontData) -> bool {
        match (self, other) {
            (FontData::Static(left), FontData::Static(right)) => std::ptr::eq(*left, *right),
            (FontData::Owned(left), FontData::Owned(right)) => Arc::ptr_eq(left, right),
            _ => false,
        }
    }

    /// `sameFontFile`: equal bytes, however they arrived.
    pub fn same_bytes(&self, other: &FontData) -> bool {
        self.same_identity(other) || self.bytes() == other.bytes()
    }
}

/// A family with at least one loaded face, by style key.
#[derive(Clone, Debug)]
pub struct Family {
    pub name: String,
    /// The style keys loaded for it, with the file that draws each.
    pub styles: Vec<(String, FontData)>,
    /// The typeface made from each file, for the glyph outlines and metrics text drawing reads.
    pub typefaces: Vec<(String, Typeface)>,
}

impl Family {
    /// Whether a style of the family is loaded.
    pub fn is_style_loaded(&self, style: &str) -> bool {
        self.styles.iter().any(|(loaded, _)| loaded == style)
    }

    /// `loadedData(family, style)`.
    fn data(&self, style: &str) -> Option<&FontData> {
        self.styles
            .iter()
            .find(|(loaded, _)| loaded == style)
            .map(|(_, data)| data)
    }

    /// `fontManager.loadedFace(family, weight, italic, style)`: that face, the nearest loaded
    /// weight in the same slant then the other, or `None` when the family has none loaded.
    pub fn loaded_face(&self, weight: f64, italic: bool, style: &str) -> Option<LoadedFace> {
        if self.is_style_loaded(style) {
            return Some(LoadedFace { weight, italic });
        }
        for slant in [italic, !italic] {
            for candidate in weight_match_order(weight) {
                let key = sg_font_style::face_load_key(candidate, slant);
                if self.is_style_loaded(&key) {
                    return Some(LoadedFace {
                        weight: candidate,
                        italic: slant,
                    });
                }
            }
        }
        None
    }

    /// `fontManager.namedInstanceVariations(family, style)`: the axes of the loaded file's named
    /// instance spelled like `style`, or its `wght` axis at the style's weight; `None` when the
    /// style is not loaded or its file is static.
    pub fn named_instance_variations(&self, style: &str) -> Option<Vec<(String, f64)>> {
        let data = self.data(style)?;
        named_instance_variations(data.bytes(), style)
    }

    /// `familyVariation(family, italic)`: the axes and named-instance data of a loaded variable
    /// file, the requested slant first.
    pub fn variation(&self, italic: Option<bool>) -> Option<(&[u8], Vec<crate::variation::Axis>)> {
        let mut other: Option<(&[u8], Vec<crate::variation::Axis>)> = None;
        for (style, data) in &self.styles {
            let Some(axes) = crate::variation::axes_of(data.bytes()) else {
                continue;
            };
            let (_weight, slant) = sg_font_style::parse(style);
            if italic.is_none_or(|wanted| wanted == slant) {
                return Some((data.bytes(), axes));
            }
            other.get_or_insert((data.bytes(), axes));
        }
        other
    }
}

/// The provider and the paragraph collections of one canvas: CanvasKit's
/// `TypefaceFontProvider.Make()` and `FontCollection.Make()`, filled with the loaded faces.
pub struct Faces {
    pub families: Vec<Family>,
    /// Files registered under a name of their own (a family's shards, a style's own file name).
    named: Vec<(String, FontData)>,
    /// Names a paragraph asks CanvasKit for, by `(family, style)` (`renderFamily`).
    render_names: Vec<((String, String), String)>,
    /// Files after the style's own (`renderShardFamilies`).
    shard_names: Vec<((String, String), Vec<String>)>,
    /// Script fallback families the editor loaded, in renderer order.
    letter_fallbacks: Vec<String>,
    cjk_fallbacks: Vec<String>,
    /// Faces font resolution tried and failed to load (`fontResolver` state `failed`/`exhausted`),
    /// which draw and measure in the default family substitute (`canvas/text/index.ts:74-84`).
    exhausted_faces: Vec<(String, String)>,
    /// Paragraph collections: one per half-leading setting, as TS shares one per provider
    /// (`makeParagraphBuilder`) because a collection's paragraph cache ignores half leading.
    normal: FontCollection,
    half_leading: FontCollection,
    /// The provider the collections read; kept so a later face registers into it.
    provider: Rc<RefCell<TypefaceFontProvider>>,
    manager: FontMgr,
}

impl Faces {
    /// Builds an empty provider over an empty FreeType font manager, with no faces registered yet
    /// (the state of TS `fontManager` before `loadFonts` or `resolveFontReadiness` runs).
    pub fn new_empty() -> Result<Self, String> {
        let manager = FontMgr::custom_empty()
            .ok_or_else(|| "A FreeType font manager could not be made".to_owned())?;
        let provider = TypefaceFontProvider::new();
        Ok(Faces {
            families: Vec::new(),
            named: Vec::new(),
            render_names: Vec::new(),
            shard_names: Vec::new(),
            letter_fallbacks: Vec::new(),
            cjk_fallbacks: Vec::new(),
            exhausted_faces: Vec::new(),
            normal: FontCollection::new(),
            half_leading: FontCollection::new(),
            provider: Rc::new(RefCell::new(provider)),
            manager,
        })
    }

    /// Builds the provider from the bundled files through an empty FreeType font manager, the
    /// way CanvasKit's `Typeface.MakeFreeTypeFaceFromData` reads them, and registers what
    /// `loadFonts` registers.
    pub fn new() -> Result<Self, String> {
        let mut faces = Self::new_empty()?;
        faces.register(DEFAULT_FONT_FAMILY, "Regular")?;
        faces.register(EMOJI_METRICS_FAMILY, "Regular")?;
        faces.register_font_data(SECTION_TITLE_FONT_FAMILY, "SemiBold", INTER_SEMIBOLD)?;
        Ok(faces)
    }

    /// `fontManager.loadFont(family, style)` for a bundled face, registering it in the provider.
    /// `false` when the bundled files draw no such face.
    pub fn register(&mut self, family: &str, style: &str) -> Result<bool, String> {
        let Some(data) = bundled_data(family, style) else {
            return Ok(false);
        };
        self.register_font_data(family, style, data)?;
        Ok(true)
    }

    /// Registers a face the caller already has, as `registerFontInCanvasKit` does, and resets the
    /// shared collections (`resetFontCollection`), since a collection keeps the families it has
    /// looked up, the ones it did not find included.
    pub fn register_font_data(
        &mut self,
        family: &str,
        style: &str,
        data: &'static [u8],
    ) -> Result<(), String> {
        self.register_data(family, style, &FontData::Static(data))
    }

    /// Registers bytes a download brought under a family and style key.
    pub fn register_owned(
        &mut self,
        family: &str,
        style: &str,
        data: Arc<[u8]>,
    ) -> Result<(), String> {
        self.register_data(family, style, &FontData::Owned(data))
    }

    /// Registers one file under a name of its own, such as a family's coverage shard or a style's
    /// own file name: CanvasKit draws it as a fallback of that name.
    pub fn register_named(&mut self, name: &str, data: &FontData) {
        let known = self
            .named
            .iter()
            .any(|(held, file)| held == name && file.same_identity(data));
        if known {
            return;
        }
        if let Some(typeface) = self.typeface_from(data) {
            self.provider
                .borrow_mut()
                .register_typeface(typeface, Some(name));
            self.named.push((name.to_owned(), data.clone()));
            self.reset_collections();
        }
    }

    /// One typeface for each font file on a thread: Skia and HarfBuzz keep what they read of a
    /// typeface for as long as the process runs, so a new one for every canvas and every export
    /// would keep one more copy of the file each time.
    fn typeface_from(&self, data: &FontData) -> Option<Typeface> {
        thread_local! {
            static MADE: RefCell<Vec<(FontData, Typeface)>> = const { RefCell::new(Vec::new()) };
        }
        MADE.with(|made| {
            let mut made = made.borrow_mut();
            if let Some((_, typeface)) = made.iter().find(|(file, _)| file.same_identity(data)) {
                return Some(typeface.clone());
            }
            let typeface = self
                .manager
                .new_from_data(Data::new_copy(data.bytes()), None)?;
            made.push((data.clone(), typeface.clone()));
            Some(typeface)
        })
    }

    pub fn register_data(
        &mut self,
        family: &str,
        style: &str,
        data: &FontData,
    ) -> Result<(), String> {
        let typeface = self
            .typeface_from(data)
            .ok_or_else(|| format!("The font for {family} {style} could not be read"))?;
        // One registration per family and file, as CanvasKit keeps one typeface per family and
        // a file registered again replaces nothing.
        let file_known = self
            .families
            .iter()
            .find(|loaded| loaded.name == family)
            .is_some_and(|loaded| {
                loaded
                    .styles
                    .iter()
                    .any(|(_, loaded_data)| loaded_data.same_identity(data))
            });
        if !file_known {
            self.provider
                .borrow_mut()
                .register_typeface(typeface.clone(), Some(family));
        }
        match self
            .families
            .iter_mut()
            .find(|loaded| loaded.name == family)
        {
            Some(loaded) => {
                if let Some(existing) = loaded.styles.iter_mut().find(|(loaded, _)| loaded == style)
                {
                    // `registerAndCache` replaces the style's file (the union face becomes a
                    // supplemental shard, the node's subset the face drawn now).
                    if existing.1.same_bytes(data) {
                        return Ok(());
                    }
                    existing.1 = data.clone();
                    match loaded
                        .typefaces
                        .iter_mut()
                        .find(|(loaded, _)| loaded == style)
                    {
                        Some(existing) => existing.1 = typeface,
                        None => loaded.typefaces.push((style.to_owned(), typeface)),
                    }
                } else {
                    loaded.styles.push((style.to_owned(), data.clone()));
                    loaded.typefaces.push((style.to_owned(), typeface));
                }
            }
            None => self.families.push(Family {
                name: family.to_owned(),
                styles: vec![(style.to_owned(), data.clone())],
                typefaces: vec![(style.to_owned(), typeface)],
            }),
        }
        self.reset_collections();
        Ok(())
    }

    /// `resetFontCollection(provider)`: the next paragraph looks its families up again.
    fn reset_collections(&mut self) {
        let mgr = FontMgr::from(self.provider.borrow().clone());
        let mut normal = FontCollection::new();
        normal.set_default_font_manager(mgr.clone(), None);
        normal.enable_font_fallback();
        let mut half_leading = FontCollection::new();
        half_leading.set_default_font_manager(mgr, None);
        half_leading.enable_font_fallback();
        self.normal = normal;
        self.half_leading = half_leading;
    }

    /// The family `name`, or `None` when no face of it is loaded.
    pub fn family(&self, name: &str) -> Option<&Family> {
        self.families.iter().find(|family| family.name == name)
    }

    /// `loadedFace(family, weight, italic, style)` across the loaded families.
    pub fn loaded_face(
        &self,
        family: &str,
        weight: f64,
        italic: bool,
        style: &str,
    ) -> Option<LoadedFace> {
        self.family(family)?.loaded_face(weight, italic, style)
    }

    /// The style key of `family`'s loaded face that draws `weight` in `italic`, as
    /// `drawnFontVariations` and the glyph outline source read it: the asked style when it is
    /// loaded, else the nearest one, as `loadedFace` picks it.
    pub fn drawn_style_key(&self, family: &str, weight: f64, italic: bool, style: &str) -> String {
        self.loaded_face(family, weight, italic, style).map_or_else(
            || style.to_owned(),
            |loaded| sg_font_style::face_load_key(loaded.weight, loaded.italic),
        )
    }

    /// `namedInstanceVariations(family, style)` across the loaded families.
    pub fn named_instance_variations(
        &self,
        family: &str,
        style: &str,
    ) -> Option<Vec<(String, f64)>> {
        self.family(family)?.named_instance_variations(style)
    }

    /// `loadedData(family, style)`: the bytes of the file that draws the style, when loaded.
    pub fn loaded_bytes(&self, family: &str, style: &str) -> Option<&[u8]> {
        self.family(family)?.data(style).map(FontData::bytes)
    }

    /// The files registered under a name of their own, as `renderShardFamilies` names them.
    pub fn named_files(&self) -> &[(String, FontData)] {
        &self.named
    }

    /// Every loaded face, by family and style key, for a manager that adopts these faces.
    pub fn loaded_faces(&self) -> Vec<(String, String, FontData)> {
        let mut faces = Vec::new();
        for family in &self.families {
            for (style, data) in &family.styles {
                faces.push((family.name.clone(), style.clone(), data.clone()));
            }
        }
        faces
    }

    /// The typeface that draws `family` in `style`, or the family's first file when the style
    /// names no file of its own: the face CanvasKit shapes a loaded family with.
    pub fn typeface(&self, family: &str, style: &str) -> Option<Typeface> {
        let family = self.family(family)?;
        family
            .typefaces
            .iter()
            .find(|(loaded, _)| loaded == style)
            .or_else(|| family.typefaces.first())
            .map(|(_, typeface)| typeface.clone())
    }

    /// The typeface `family` is drawn in at `style`, in the design axes `variations` set: the
    /// file `glyphOutlineSourceSync(family, style, variations)` reads its outlines from.
    pub fn varied_typeface(
        &self,
        family: &str,
        style: &str,
        variations: &[(String, f64)],
    ) -> Option<Typeface> {
        let typeface = self.typeface(family, style)?;
        if variations.is_empty() {
            return Some(typeface);
        }
        let coordinates: Vec<skia_safe::font_arguments::variation_position::Coordinate> =
            variations
                .iter()
                .map(
                    |(axis, value)| skia_safe::font_arguments::variation_position::Coordinate {
                        axis: four_byte_tag(axis),
                        value: *value as f32,
                    },
                )
                .collect();
        let position = skia_safe::font_arguments::VariationPosition {
            coordinates: &coordinates,
        };
        let arguments = skia_safe::FontArguments::new().set_variation_design_position(position);
        Some(
            typeface
                .clone_with_arguments(&arguments)
                .unwrap_or(typeface),
        )
    }

    /// Records the name paragraph building asks CanvasKit for (`renderFamily`).
    pub fn set_render_family(&mut self, family: &str, style: &str, name: String) {
        let key = (family.to_owned(), style.to_owned());
        if let Some((_, held)) = self.render_names.iter_mut().find(|(held, _)| *held == key) {
            *held = name;
        } else {
            self.render_names.push((key, name));
        }
    }

    /// Records the names of the style's coverage shards (`renderShardFamilies`).
    pub fn set_shard_families(&mut self, family: &str, style: &str, names: Vec<String>) {
        let key = (family.to_owned(), style.to_owned());
        if let Some((_, held)) = self.shard_names.iter_mut().find(|(held, _)| *held == key) {
            *held = names;
        } else {
            self.shard_names.push((key, names));
        }
    }

    /// Records the loaded script fallback families, letter scripts then CJK.
    pub fn set_fallback_families(&mut self, letter: Vec<String>, cjk: Vec<String>) {
        self.letter_fallbacks = letter;
        self.cjk_fallbacks = cjk;
    }

    /// The loaded script fallback families, letter scripts then CJK.
    pub fn fallback_families(&self) -> (&[String], &[String]) {
        (&self.letter_fallbacks, &self.cjk_fallbacks)
    }

    /// Records the faces font resolution marked exhausted (`prepare.ts:116`).
    pub fn set_exhausted_faces(&mut self, exhausted: Vec<(String, String)>) {
        self.exhausted_faces = exhausted;
    }

    /// Whether font resolution tried and exhausted `family`/`style` with no loaded file.
    pub fn is_face_exhausted(&self, family: &str, style: &str) -> bool {
        self.exhausted_faces
            .iter()
            .any(|(held_family, held_style)| held_family == family && held_style == style)
    }

    /// Whether the default substitute face (`DEFAULT_FONT_FAMILY`, `Regular`) is loaded.
    pub fn has_default_regular(&self) -> bool {
        self.family(DEFAULT_FONT_FAMILY)
            .is_some_and(|loaded| loaded.is_style_loaded("Regular"))
    }

    /// `renderFamily(family, style)`: the family CanvasKit is asked for.
    pub fn render_family(&self, family: &str, style: &str) -> String {
        self.render_names
            .iter()
            .find(|((held_family, held_style), _)| held_family == family && held_style == style)
            .map(|(_, name)| name.clone())
            .unwrap_or_else(|| family.to_owned())
    }

    /// `renderShardFamilies(family, style)`: the extra files a family's style was split into.
    pub fn render_shard_families(&self, family: &str, style: &str) -> Vec<String> {
        self.shard_names
            .iter()
            .find(|((held_family, held_style), _)| held_family == family && held_style == style)
            .map(|(_, names)| names.clone())
            .unwrap_or_default()
    }

    /// The collection paragraphs of this half-leading setting are built with.
    pub fn collection(&self, half_leading: bool) -> &FontCollection {
        if half_leading {
            &self.half_leading
        } else {
            &self.normal
        }
    }
}

/// A four-character axis tag as Skia reads it.
fn four_byte_tag(axis: &str) -> skia_safe::FourByteTag {
    let bytes = axis.as_bytes();
    let at = |index: usize| char::from(*bytes.get(index).unwrap_or(&b' '));
    skia_safe::FourByteTag::from_chars(at(0), at(1), at(2), at(3))
}

/// `resolveParagraphFontFamilies`: the family in the face it draws the face in, the default
/// family, the script fallbacks (letter scripts then CJK), then the emoji metrics.
pub fn resolve_paragraph_font_families(
    families: &Faces,
    primary: &str,
    style: &str,
) -> Vec<String> {
    let mut resolved = vec![families.render_family(primary, style)];
    resolved.extend(families.render_shard_families(primary, style));
    if primary != DEFAULT_FONT_FAMILY {
        resolved.push(DEFAULT_FONT_FAMILY.to_owned());
    }
    let (letter, cjk) = families.fallback_families();
    for family in letter.iter().chain(cjk.iter()) {
        resolved.push(families.render_family(family, "Regular"));
        resolved.extend(families.render_shard_families(family, "Regular"));
    }
    resolved.push(EMOJI_METRICS_FAMILY.to_owned());
    let mut seen = Vec::new();
    resolved.retain(|family| {
        if seen.contains(family) {
            return false;
        }
        seen.push(family.clone());
        true
    });
    resolved
}
