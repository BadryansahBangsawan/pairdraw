#!/bin/sh
# Captures the extra lane-RX raster export cases (trimTransparent, 1x scale, thumbnail, display-p3).
# Usage: sh rust/parity/render/rx/capture.sh [out-dir]
ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
export PAIRDRAW_MCP_DISCOVERY_PATH="/nonexistent/pairdraw-recording/mcp.json"
export PAIRDRAW_MCP_SOCKET="/nonexistent/pairdraw-recording/mcp.sock"
export NO_COLOR=1
HOME="$(mktemp -d)"
export HOME
env -u CI bun --preload "$ROOT/tests/helpers/fonts/offline.ts" "$ROOT/rust/parity/render/rx/capture.ts" "$@"
status=$?
rm -rf "$HOME"
exit $status
