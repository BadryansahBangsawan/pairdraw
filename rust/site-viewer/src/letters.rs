//! Letters for text a file saved without outlines: shaped and outlined from the viewer's own face
//! (Inter, the one the app falls back to), so nothing is asked of the network or the system.

use harfrust::{FontRef, ShaperData, ShaperInstance, UnicodeBuffer};
use skrifa::MetadataProvider;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::raw::TableProvider;

/// Inter's weight and optical size axes, cut to Latin, Greek and Cyrillic; `assets/OFL.txt`.
static FACE: &[u8] = include_bytes!("../assets/inter-viewer.ttf");

/// How far an italic leans when the face has none of its own.
const SLANT: f64 = 0.17;

/// One shaped glyph, measured in ems.
#[derive(Clone, Debug)]
pub struct Letter {
    pub id: u32,
    /// The byte of the text its first character starts at.
    pub byte: usize,
    pub advance: f64,
    pub offset: (f64, f64),
}

/// The face and what shaping it needs.
pub struct Letters {
    font: FontRef<'static>,
    data: ShaperData,
    pub ascent: f64,
    pub descent: f64,
    upem: f64,
}

struct Pen<'a> {
    out: &'a mut Vec<u8>,
    upem: f64,
    slant: f64,
}

impl Pen<'_> {
    fn write(&mut self, command: u8, points: &[(f32, f32)]) {
        self.out.push(command);
        for (x, y) in points {
            let (x, y) = (f64::from(*x) / self.upem, f64::from(*y) / self.upem);
            self.out
                .extend_from_slice(&((x + y * self.slant) as f32).to_le_bytes());
            self.out.extend_from_slice(&(y as f32).to_le_bytes());
        }
    }
}

impl OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.write(1, &[(x, y)]);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.write(2, &[(x, y)]);
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.write(3, &[(cx, cy), (x, y)]);
    }
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.write(4, &[(ax, ay), (bx, by), (x, y)]);
    }
    fn close(&mut self) {
        self.write(0, &[]);
    }
}

impl Letters {
    /// `None` only if the face built into the viewer cannot be read.
    pub fn new() -> Option<Self> {
        let font = FontRef::new(FACE).ok()?;
        let upem = f64::from(font.head().ok()?.units_per_em());
        let hhea = font.hhea().ok()?;
        Some(Self {
            data: ShaperData::new(&font),
            ascent: f64::from(hhea.ascender().to_i16()) / upem,
            descent: -f64::from(hhea.descender().to_i16()) / upem,
            upem,
            font,
        })
    }

    fn axes(weight: f64, optical: f64) -> [(&'static str, f32); 2] {
        [("wght", weight as f32), ("opsz", optical as f32)]
    }

    /// The glyphs of one line of `text`, in the order they are drawn.
    pub fn shape(&self, text: &str, weight: f64, optical: f64) -> Vec<Letter> {
        let instance = ShaperInstance::from_variations(&self.font, Self::axes(weight, optical));
        let shaper = self
            .data
            .shaper(&self.font)
            .instance(Some(&instance))
            .build();
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        let shaped = shaper.shape(buffer, Default::default());
        shaped
            .glyph_infos()
            .iter()
            .zip(shaped.glyph_positions())
            .map(|(glyph, place)| Letter {
                id: glyph.glyph_id,
                byte: glyph.cluster as usize,
                advance: f64::from(place.x_advance) / self.upem,
                offset: (
                    f64::from(place.x_offset) / self.upem,
                    f64::from(place.y_offset) / self.upem,
                ),
            })
            .collect()
    }

    /// A glyph's outline as a `.fig` saves it: in ems, y up.
    pub fn outline(&self, id: u32, weight: f64, optical: f64, italic: bool) -> Vec<u8> {
        let mut out = Vec::new();
        let location = self.font.axes().location(Self::axes(weight, optical));
        if let Some(glyph) = self.font.outline_glyphs().get(skrifa::GlyphId::new(id)) {
            let settings = DrawSettings::unhinted(Size::unscaled(), LocationRef::from(&location));
            let slant = if italic { SLANT } else { 0.0 };
            let mut pen = Pen {
                out: &mut out,
                upem: self.upem,
                slant,
            };
            if glyph.draw(settings, &mut pen).is_err() {
                return Vec::new();
            }
        }
        out
    }
}
