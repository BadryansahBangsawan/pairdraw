#!/bin/sh
# Runs the TypeScript Pairdraw CLI (the reference at 003ed1ce49) for rust-anything recordings.
# No web font provider is on for any fontManager the process holds, and no external request leaves
# it (fonts-hermetic.ts), so a recording cannot change with what a font CDN serves. The MCP
# discovery file and socket point at paths that do not exist, so no case reaches the owner's
# running app. Each run gets a private, temporary home folder, so no case reads or writes the
# owner's settings.
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
export PAIRDRAW_MCP_DISCOVERY_PATH="/nonexistent/pairdraw-recording/mcp.json"
export PAIRDRAW_MCP_SOCKET="/nonexistent/pairdraw-recording/mcp.sock"
export NO_COLOR=1
HOME="$(mktemp -d)"
export HOME
bun --preload "$ROOT/rust/parity/fonts-hermetic.ts" "$ROOT/packages/cli/src/index.ts" "$@"
status=$?
rm -rf "$HOME"
exit $status
