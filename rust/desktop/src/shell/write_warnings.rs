//! What a save could not put in its file (`src/app/document/io/write/warnings.ts`): the writer's facts in one toast, in
//! a fixed order, with the surplus counted.

use js_value::JsValue;

use super::language::{fill, tr, tr_count};

/// Most sentences one toast shows.
const SHOWN_SENTENCES: usize = 3;

const NAMESPACE: &str = "notifications";

/// The kinds that only carry how many of something were left out, in the order they are told.
const COUNTED: [(&str, &str); 11] = [
    ("library-definitions", "penLibraryDefinitions"),
    ("missing-image-fills", "penMissingImageFills"),
    ("flattened-image-tiles", "penFlattenedImageTiles"),
    ("dropped-constraints", "penDroppedConstraints"),
    ("dropped-effects", "penDroppedEffects"),
    ("dropped-filters", "penDroppedFilters"),
    ("dropped-scroll", "penDroppedScroll"),
    ("dropped-font-features", "penDroppedFontFeatures"),
    ("dropped-layout-grids", "penDroppedLayoutGrids"),
    ("dropped-overrides", "penDroppedOverrides"),
    ("flattened-swaps", "penFlattenedSwaps"),
];

fn text(warning: &JsValue, key: &str) -> Option<String> {
    let JsValue::Object(fields) = warning else {
        return None;
    };
    match fields.get(key)? {
        JsValue::String(units) => Some(String::from_utf16_lossy(units)),
        JsValue::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// Its place in the order and its sentence (`messageOf`). `None` for a kind this list does not know.
fn sentence(warning: &JsValue) -> Option<(usize, String)> {
    let number = |key: &str| text(warning, key).and_then(|number| number.parse::<usize>().ok());
    match text(warning, "kind")?.as_str() {
        "merged-pages" => {
            let pages = tr_count(
                NAMESPACE,
                "pagesCount",
                number("pages")?,
                "{count} page",
                "{count} pages",
            );
            let name = text(warning, "name").unwrap_or_default();
            let template = tr(
                NAMESPACE,
                "penMergedPages",
                "Pencil.dev files hold one page; {pages} were merged into “{name}”.",
            );
            Some((0, fill(template, &[("pages", &pages), ("name", &name)])))
        }
        "display-p3-colors" => {
            let english = "Colours are written as sRGB hex, the only form a Pencil.dev file holds; a Display P3 colour outside sRGB is written as the nearest sRGB colour.";
            Some((1, tr(NAMESPACE, "penColorsToSRGB", english).to_owned()))
        }
        kind => {
            let at = COUNTED.iter().position(|(known, _)| *known == kind)?;
            let count = number("count")? as f64;
            let told = app_design_extras::text::ui_count(
                NAMESPACE,
                COUNTED[at].1,
                &super::locale(),
                count,
            );
            Some((at + 2, told?))
        }
    }
}

/// The toast after a write; `None` when the file holds everything.
pub(super) fn told(warnings: &[JsValue]) -> Option<String> {
    let mut sentences: Vec<(usize, String)> = warnings.iter().filter_map(sentence).collect();
    sentences.sort_by_key(|(place, _)| *place);
    let rest = sentences.len().saturating_sub(SHOWN_SENTENCES);
    let mut shown: Vec<String> = sentences.into_iter().map(|(_, text)| text).collect();
    shown.truncate(SHOWN_SENTENCES);
    if rest > 0 {
        let more = tr(
            NAMESPACE,
            "writeWarningsMore",
            "and {count} more could not be saved.",
        );
        shown.push(fill(more, &[("count", &rest.to_string())]));
    }
    (!shown.is_empty()).then(|| shown.join(" "))
}

#[cfg(test)]
mod tests {
    use js_value::{JsObject, JsValue};

    fn counted(kind: &str, count: f64) -> JsValue {
        let mut fields = JsObject::new();
        fields.insert("kind", JsValue::string(kind));
        fields.insert("count", JsValue::Number(count));
        JsValue::Object(fields)
    }

    #[test]
    fn tells_three_losses_in_order_and_counts_the_rest() {
        assert_eq!(super::told(&[]), None);
        let told = super::told(&[
            counted("flattened-swaps", 1.0),
            counted("dropped-scroll", 2.0),
            counted("dropped-constraints", 1.0),
            counted("dropped-effects", 1.0),
            counted("missing-image-fills", 1.0),
        ])
        .expect("a toast");
        let at = |words: &str| {
            told.find(words)
                .unwrap_or_else(|| panic!("{words}: {told}"))
        };
        assert!(at("image fill") < at("resize constraints"));
        assert!(at("resize constraints") < at("noise or texture"));
        assert!(told.ends_with("and 2 more could not be saved."), "{told}");
    }

    #[test]
    fn every_kind_has_words() {
        for (kind, _) in super::COUNTED {
            let told = super::told(&[counted(kind, 3.0)]);
            assert!(told.is_some_and(|told| !told.is_empty()), "{kind}");
        }
    }
}
