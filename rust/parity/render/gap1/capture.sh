#!/bin/sh
# Lane GAP1 capture: the shared render capture's isolation (hermetic fonts, no MCP discovery, a
# private HOME) over `gap1/capture.ts`. Usage: sh rust/parity/render/gap1/capture.sh [out-dir] [prefix ...]
# By default the providers serve the real catalogs, which have no Noto Color Emoji subset, so
# the set draws blank emoji and writes no `emoji/` artifacts. Only `PAIRDRAW_COLOUR_EMOJI=1`
# serves the committed full Noto Color Emoji TTF/CSS and records `emoji/` for `gap1c_probe`.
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
