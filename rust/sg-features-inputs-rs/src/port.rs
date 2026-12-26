//! The driver of `sg-features-rs` on its hand-written inputs (`../parity/scene-graph/features/inputs.jsonl`).
//! They are a crate of their own because their results and those of the other recording together
//! pass the 512 MB node can read as one string.

#[path = "../../sg-features-rs/src/port.rs"]
mod driver;

pub fn run_features_script(script: String) -> Result<String, String> {
    driver::run_features_script(script)
}
