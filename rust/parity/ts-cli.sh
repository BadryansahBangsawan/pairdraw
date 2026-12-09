#!/bin/sh
# Runs the TypeScript Pairdraw CLI (the reference at 003ed1ce49) for rust-anything recordings.
# Web font providers stay off, and the MCP discovery file and socket point at paths that do not
# exist, so no case reaches the network or the owner's running app. Each run gets a private,
# temporary home folder, so no case reads or writes the owner's settings.
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
export PAIRDRAW_MCP_DISCOVERY_PATH="/nonexistent/pairdraw-recording/mcp.json"
export PAIRDRAW_MCP_SOCKET="/nonexistent/pairdraw-recording/mcp.sock"
export NO_COLOR=1
HOME="$(mktemp -d)"
export HOME
bun --preload "$ROOT/tests/helpers/fonts/offline.ts" "$ROOT/packages/cli/src/index.ts" "$@"
status=$?
rm -rf "$HOME"
exit $status
