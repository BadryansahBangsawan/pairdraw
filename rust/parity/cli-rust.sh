#!/bin/sh
# Runs the Rust Pairdraw CLI (`rust/app`) the way `ts-cli.sh` runs the TS original, for
# `rust-anything app replay`: the MCP discovery file and socket point at paths that do not exist,
# colors are off, and each run gets a private, temporary home folder.
# Replay: sh rust/ra.sh app replay . --build "sh rust/parity/cli-canon.sh sh rust/parity/cli-rust.sh"
# PAIRDRAW_RUST_ONLY=1 makes commands not ported yet fail (exit 70) instead of running the original.
# Build first: CARGO_TARGET_DIR=rust/target/cli cargo build --release --manifest-path rust/app/Cargo.toml
# (release: the debug build opens the large .fig fixtures slower than the 120 s case timeout)
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
export PAIRDRAW_MCP_DISCOVERY_PATH="/nonexistent/pairdraw-recording/mcp.json"
export PAIRDRAW_MCP_SOCKET="/nonexistent/pairdraw-recording/mcp.sock"
export PAIRDRAW_RUST_FONT_RESPONSES="$ROOT/rust/parity/fonts/responses"
export NO_COLOR=1
HOME="$(mktemp -d)"
export HOME
"${PAIRDRAW_RUST_BIN:-$ROOT/rust/target/cli/release/pairdraw}" "$@"
status=$?
rm -rf "$HOME"
exit $status
