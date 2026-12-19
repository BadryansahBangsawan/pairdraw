//! Fails when the committed Slint global (`ui/theme.slint`) differs from what the crate's token
//! tables generate.

use std::path::Path;

#[test]
fn slint_global_is_up_to_date() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(ui_theme::slint_gen::SLINT_FILE);
    let committed = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let generated = ui_theme::slint_gen::slint_source();
    assert!(
        committed == generated,
        "ui/theme.slint is stale: regenerate with `cargo run --manifest-path rust/shared/ui-theme/Cargo.toml --example gen_slint`"
    );
}

#[test]
fn every_color_token_is_emitted() {
    let source = ui_theme::slint_gen::slint_source();
    let mut count = 0;
    for tokens in [
        ui_theme::tokens_data::DARK_TOKENS,
        ui_theme::tokens_data::LIGHT_TOKENS,
    ] {
        for (key, _) in tokens {
            if let Some(name) = key.strip_prefix("--color-") {
                count += 1;
                let needle = format!("<color> color-{name}: #");
                assert!(
                    source.contains(&needle),
                    "color token {key} is missing from ui/theme.slint"
                );
            }
        }
    }
    assert_eq!(source.matches("<color> ").count(), count);
}
