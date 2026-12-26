//! The driver of `fig-graph-rs` on its hand-written inputs (`inputs.jsonl`). They are a crate of
//! their own because their results and those of the other recording together pass the 512 MB
//! node can read as one string.

#[path = "../../fig-graph-rs/src/port.rs"]
mod driver;

pub fn run_fig_script(script: String) -> Result<String, String> {
    driver::run_fig_script(script)
}
