use std::path::PathBuf;

use pairdraw_mcp_host::{DocumentSource, EditorToolHost};

#[test]
fn a_broken_font_response_config_surfaces_as_a_session_error() {
    // Re-run this test in a child process so setting PAIRDRAW_RUST_FONT_RESPONSES cannot race
    // other tests in this binary (std::env::set_var is unsafe in edition 2024).
    if std::env::var_os("WEB2_FONT_CONFIG_CHILD").is_some() {
        let result = EditorToolHost::new(DocumentSource::Empty);
        let error = result
            .err()
            .expect("a broken font config fails the session");
        assert!(
            error.contains("pairdraw-web2-missing-font-responses"),
            "the manifest error names the configured path: {error}"
        );
        return;
    }
    let missing = PathBuf::from("/nonexistent/pairdraw-web2-missing-font-responses/manifest.json");
    let status = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "--exact",
            "a_broken_font_response_config_surfaces_as_a_session_error",
            "--nocapture",
        ])
        .env("WEB2_FONT_CONFIG_CHILD", "1")
        .env("PAIRDRAW_RUST_FONT_RESPONSES", &missing)
        .status()
        .expect("the child test runs");
    assert!(status.success(), "the child asserted the session error");
}

#[test]
fn configuring_recorded_fonts_without_a_manifest_is_an_error() {
    let error = pairdraw_mcp_host::configure_recorded_web_fonts(
        "/nonexistent/pairdraw-web2-missing-font-responses",
    )
    .expect_err("a missing manifest is refused");
    assert!(error.contains("pairdraw-web2-missing-font-responses"));
}
