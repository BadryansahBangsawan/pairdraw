#!/bin/sh
# Runs capture.ts with the isolation ts-cli.sh gives the TS CLI: offline fonts, no MCP discovery,
# a private HOME. Usage: sh rust/parity/render/capture.sh [out-dir] [name-prefix ...]
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
export PAIRDRAW_MCP_DISCOVERY_PATH="/nonexistent/pairdraw-recording/mcp.json"
export PAIRDRAW_MCP_SOCKET="/nonexistent/pairdraw-recording/mcp.sock"
export NO_COLOR=1
HOME="$(mktemp -d)"
export HOME
env -u CI bun --preload "$ROOT/tests/helpers/fonts/offline.ts" "$ROOT/rust/parity/render/capture.ts" "$@"
status=$?
rm -rf "$HOME"
exit $status
