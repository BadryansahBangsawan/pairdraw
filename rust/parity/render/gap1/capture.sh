#!/bin/sh
# Lane GAP1 capture: the shared render capture's isolation (hermetic fonts, no MCP discovery, a
# private HOME) over `gap1/capture.ts`. Usage: sh rust/parity/render/gap1/capture.sh [out-dir] [prefix ...]
# Without PAIRDRAW_COLOUR_EMOJI=1 the oracle stays blank (the `gap1` set); with
# PAIRDRAW_COLOUR_EMOJI=1 the recorded Noto Color Emoji file serves the colour set (`gap1c`).
ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
export PAIRDRAW_MCP_DISCOVERY_PATH="/nonexistent/pairdraw-recording/mcp.json"
export PAIRDRAW_MCP_SOCKET="/nonexistent/pairdraw-recording/mcp.sock"
export NO_COLOR=1
HOME="$(mktemp -d)"
export HOME
env -u CI bun --preload "$ROOT/rust/parity/render/fonts-hermetic.ts" "$ROOT/rust/parity/render/gap1/capture.ts" "$@"
status=$?
rm -rf "$HOME"
exit $status
