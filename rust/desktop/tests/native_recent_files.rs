//! Native acceptance: `tests/e2e/native/recent-files.spec.ts` — Home's recent `.fig` entries read
//! the file's preview thumbnail. Rust Home lists and opens recent files
//! (`rust/desktop/tests/workspace.rs:191`) but its grid card draws a static placeholder icon, so
//! the thumbnail case stays ignored until Home renders the `.fig` preview.

#[test]
#[ignore = "missing: Home recent-file .fig thumbnail preview (rust/desktop/ui/app.slint DocumentEntry draws a file-image placeholder, no image from the archive)"]
fn home_recent_entries_show_fig_thumbnails() {
    // TS `recent-files.spec.ts` reads the `.fig` zip header through the thumbnail loader; the
    // Rust Home entry needs a preview image bound to the file's stored thumbnail.
    panic!("Home recent-file thumbnails are not implemented");
}
