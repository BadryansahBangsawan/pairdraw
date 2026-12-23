//! The Export section of the Design panel (`properties/ExportSection.vue`,
//! `packages/vue/src/document/export/helpers.ts`): the settings of the first selected layer, or of
//! the page when nothing is selected.

use scene_graph::types::{ExportSetting, SceneNode};

use super::language::tr_count;
use super::panels::{name_of, number_text, sync_rows};
use super::text_or;
use crate::{App, ExportRowData, Panels};

/// `EXPORT_SCALES`.
pub(super) const EXPORT_SCALES: [f64; 7] = [0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0];
const DEFAULT_QUALITY: f64 = 90.0;

/// The scale typed in the field: its digits read as `parseFloat` does. Nothing for no number.
pub(super) fn typed_scale(text: &str) -> Option<f64> {
    let kept: String = text
        .chars()
        .filter(|letter| letter.is_ascii_digit() || *letter == '.')
        .collect();
    let mut dots = 0;
    let end = kept
        .find(|letter| {
            dots += i32::from(letter == '.');
            dots > 1
        })
        .unwrap_or(kept.len());
    kept[..end].parse().ok().filter(|scale: &f64| *scale > 0.0)
}

fn settings(node: &SceneNode) -> &[ExportSetting] {
    node.export_settings.value().map_or(&[], Vec::as_slice)
}

/// `exportSettingsEqual`: the same formats at the same scales and qualities, in order.
fn same_settings(first: &[ExportSetting], other: &[ExportSetting]) -> bool {
    first.len() == other.len()
        && first.iter().zip(other).all(|(first, other)| {
            first.format == other.format
                && first.scale == other.scale
                && first.quality.value() == other.quality.value()
        })
}

/// Shows the settings of the selection, whose layers may each have their own.
pub(super) fn fill_exports(panels: &Panels<'_>, app: &App, nodes: &[&SceneNode]) {
    let graph = app.document.graph();
    let page = graph.node(&app.editor.state.current_page_id);
    let shown = nodes.first().copied().or(page).map_or(&[][..], settings);
    let mixed = nodes
        .iter()
        .skip(1)
        .any(|node| !same_settings(shown, settings(node)));
    let rows = shown
        .iter()
        .enumerate()
        .map(|(index, setting)| {
            let format = setting.format.as_str();
            let quality = setting.quality.value().copied().unwrap_or(DEFAULT_QUALITY);
            ExportRowData {
                index: index as i32,
                scale: format!("{}x", number_text(setting.scale)).into(),
                format: format.to_uppercase().into(),
                quality: number_text(quality).into(),
                supports_scale: crate::export::format_supports_scale(format),
                supports_quality: crate::export::format_supports_quality(format),
                is_html: format.eq_ignore_ascii_case("html"),
            }
        })
        .collect();
    let is_p3 = String::from_utf16_lossy(&graph.document_color_space.0) == "display-p3";
    let maps_srgb = shown
        .iter()
        .any(|setting| crate::export::format_maps_to_srgb(setting.format.as_str()));
    let pages = nodes.len() > 1
        && shown
            .iter()
            .any(|setting| setting.format.as_str().eq_ignore_ascii_case("pdf"));
    let target = match nodes {
        [] => page.map_or_else(|| "Page".to_owned(), name_of),
        [node] => name_of(node),
        nodes => tr_count(
            "statuses",
            "layerCount",
            nodes.len(),
            "{count} layer",
            "{count} layers",
        ),
    };
    panels.set_export_mixed(
        if mixed {
            text_or("panels", "mixed", "Mixed")
        } else {
            String::new()
        }
        .into(),
    );
    panels.set_export_target_name(target.into());
    panels.set_export_srgb_note(is_p3 && maps_srgb);
    panels.set_export_pdf_pages_note(pages);
    sync_rows(panels.get_exports(), rows, |rows| panels.set_exports(rows));
}

#[cfg(test)]
mod tests {
    use super::typed_scale;

    #[test]
    fn a_typed_scale_reads_as_the_web_field_reads_it() {
        assert_eq!(typed_scale("1.5x"), Some(1.5));
        assert_eq!(typed_scale(" 9 "), Some(9.0));
        assert_eq!(typed_scale("1.2.3x"), Some(1.2));
        assert_eq!(typed_scale("0"), None);
        assert_eq!(typed_scale("x"), None);
        // No sign and no sums: only the digits count.
        assert_eq!(typed_scale("-2"), Some(2.0));
    }
}
