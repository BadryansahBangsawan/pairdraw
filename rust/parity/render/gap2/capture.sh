#!/bin/sh
# Runs capture.ts with the isolation the other render captures get: hermetic fonts (no provider on
# any manager, no external request), no MCP discovery, a private HOME.
# Usage: sh rust/parity/render/gap2/capture.sh [out-dir] [name-prefix ...]
ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
export PAIRDRAW_MCP_DISCOVERY_PATH="/nonexistent/pairdraw-recording/mcp.json"
export PAIRDRAW_MCP_SOCKET="/nonexistent/pairdraw-recording/mcp.sock"
export NO_COLOR=1
HOME="$(mktemp -d)"
export HOME
env -u CI bun --preload "$ROOT/rust/parity/render/fonts-hermetic.ts" "$ROOT/rust/parity/render/gap2/capture.ts" "$@"
status=$?
rm -rf "$HOME"
exit $status
