//! `packages/scene-graph/src/text/direction.ts`: the direction a text reads in.

use icu_properties::CodePointMapData;
use icu_properties::props::Script;

/// `detectTextDirection(text)`: the first strongly directional character decides, else `LTR`.
///
/// `\p{Script=...}` reads Rust's Unicode tables, which may differ from Node's.
#[must_use]
pub fn detect_text_direction(text: &[u16]) -> &'static str {
    let scripts = CodePointMapData::<Script>::new();
    for item in char::decode_utf16(text.iter().copied()) {
        let Ok(c) = item else { continue };
        let script = scripts.get(c);
        if [
            Script::Arabic,
            Script::Hebrew,
            Script::Syriac,
            Script::Thaana,
            Script::Nko,
            Script::Adlam,
        ]
        .contains(&script)
        {
            return "RTL";
        }
        if [Script::Latin, Script::Cyrillic, Script::Greek].contains(&script) {
            return "LTR";
        }
    }
    "LTR"
}
