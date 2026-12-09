//! The Rust port of `packages/drawio/src/embedded.ts`.
//!
//! `drawioRoot` stays in TypeScript: it returns an xmldom `Element`.

#![forbid(unsafe_code)]

/// Port of `isDrawIOExportFileName` (`packages/drawio/src/embedded.ts:108`).
pub fn is_draw_io_export_file_name(file_name: String) -> Result<bool, String> {
    let name = file_name.to_lowercase();
    Ok(name.ends_with(".drawio.png") || name.ends_with(".drawio.svg"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_export_names_in_any_case() {
        assert!(is_draw_io_export_file_name("Flow.DrawIO.PNG".into()).unwrap());
        assert!(!is_draw_io_export_file_name("flow.drawio".into()).unwrap());
    }
}
