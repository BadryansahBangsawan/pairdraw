//! `src/app/editor/tokens/feature-label.ts`: the label of one OpenType feature tag, as Figma's
//! type settings name it, from the `panels` messages of `ui-theme`.

use crate::text::ui_message;

/// The panel message each named OpenType feature tag reads.
const FEATURE_LABEL_KEYS: [(&str, &str); 23] = [
    ("LIGA", "standardLigatures"),
    ("CALT", "contextualAlternates"),
    ("DLIG", "discretionaryLigatures"),
    ("HLIG", "historicalLigatures"),
    ("KERN", "kerning"),
    ("LNUM", "liningFigures"),
    ("ONUM", "oldstyleFigures"),
    ("PNUM", "proportionalFigures"),
    ("TNUM", "tabularFigures"),
    ("FRAC", "fractions"),
    ("AFRC", "stackedFractions"),
    ("ORDN", "ordinals"),
    ("ZERO", "slashedZero"),
    ("SMCP", "smallCaps"),
    ("PCAP", "petiteCaps"),
    ("C2SC", "allSmallCaps"),
    ("C2PC", "allPetiteCaps"),
    ("UNIC", "unicase"),
    ("TITL", "titling"),
    ("CASE", "caseSensitiveForms"),
    ("SINF", "scientificInferiors"),
    ("SUBS", "subscript"),
    ("SUPS", "superscript"),
];

/// The digits of a two-digit tag suffix (`SS07`, `CV12`), as `Number(suffix)` reads them.
fn two_digits(tag: &str, prefix: &str) -> Option<f64> {
    let rest = tag.strip_prefix(prefix)?;
    if rest.len() != 2 || !rest.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    rest.parse::<f64>().ok()
}

/// The label of one OpenType feature tag in `locale`.
pub fn feature_label(locale: &str, tag: &str) -> Option<String> {
    if let Some((_, key)) = FEATURE_LABEL_KEYS.iter().find(|(name, _)| *name == tag) {
        return ui_message("panels", key, locale, &[]);
    }
    if let Some(number) = two_digits(tag, "SS") {
        return ui_message(
            "panels",
            "stylisticSet",
            locale,
            &[("number", crate::number_to_string(number))],
        );
    }
    if let Some(number) = two_digits(tag, "CV") {
        return ui_message(
            "panels",
            "characterVariant",
            locale,
            &[("number", crate::number_to_string(number))],
        );
    }
    ui_message(
        "panels",
        "fontFeatureTag",
        locale,
        &[("tag", tag.to_owned())],
    )
}
