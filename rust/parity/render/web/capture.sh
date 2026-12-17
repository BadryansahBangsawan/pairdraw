#!/bin/sh
# Runs the providers-on web font capture with the shared isolation: the recorded provider bodies
# (Google and Fontsource on, Noto Color Emoji, Geist) and no external request, no MCP
# discovery, a private HOME. Usage: sh rust/parity/render/web/capture.sh [out-dir]
ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
export PAIRDRAW_MCP_DISCOVERY_PATH="/nonexistent/pairdraw-recording/mcp.json"
export PAIRDRAW_MCP_SOCKET="/nonexistent/pairdraw-recording/mcp.sock"
export NO_COLOR=1
HOME="$(mktemp -d)"
export HOME
env -u CI bun --preload "$ROOT/rust/parity/render/fonts-hermetic.ts" "$ROOT/rust/parity/render/web/capture.ts" "$@"
status=$?
rm -rf "$HOME"
exit $status
