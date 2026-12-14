#!/bin/sh
# Runs capture.ts with a private HOME, UTC (jsPDF writes the creation date with the local offset)
# and the hermetic font preload of ADR-043. Usage: sh rust/parity/pdf/capture.sh [out-dir] [name-prefix ...]
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
export PAIRDRAW_MCP_DISCOVERY_PATH="/nonexistent/pairdraw-recording/mcp.json"
export PAIRDRAW_MCP_SOCKET="/nonexistent/pairdraw-recording/mcp.sock"
export NO_COLOR=1
export TZ=UTC
HOME="$(mktemp -d)"
export HOME
env -u CI bun --preload "$ROOT/rust/parity/fonts-hermetic.ts" "$ROOT/rust/parity/pdf/capture.ts" "$@"
status=$?
rm -rf "$HOME"
exit $status
