#!/bin/sh
# Lane FIXR capture: the renderer parity recording for the node-edit live shape defect (EVENODD
# regions, per-vertex corner radii). Same isolation as gap2/capture.sh (hermetic fonts, no MCP
# discovery, a private HOME). Usage: sh rust/parity/render/fixr/capture.sh [out-dir] [prefix ...]
ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
export PAIRDRAW_MCP_DISCOVERY_PATH="/nonexistent/pairdraw-recording/mcp.json"
export PAIRDRAW_MCP_SOCKET="/nonexistent/pairdraw-recording/mcp.sock"
export NO_COLOR=1
HOME="$(mktemp -d)"
export HOME
env -u CI bun --preload "$ROOT/rust/parity/render/fonts-hermetic.ts" "$ROOT/rust/parity/render/fixr/capture.ts" "$@"
status=$?
rm -rf "$HOME"
exit $status
