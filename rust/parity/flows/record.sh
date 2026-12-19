#!/bin/sh
# Records TS flow recordings (doc-N.json, canvas-N.png, files/) for one flow or all.
# Usage: sh rust/parity/flows/record.sh [flow-id ...] [--out DIR] [--port PORT] [--mcp-port PORT] [--reuse]
# A flow id is `core/F01` or just `F01`. Without --port the first free port from 1420 is used.
# --reuse (or PAIRDRAW_FLOWS_REUSE_SERVER=1) runs against a dev server already listening on the port,
# already warmed (see rust/parity/flows/SCHEMA.md, "Running the recordings").
set -e
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
cd "$ROOT"
OUT="$ROOT/rust/parity/flows/recordings"
PORT="${PAIRDRAW_FLOWS_PORT:-}"
MCP_PORT="${PAIRDRAW_FLOWS_MCP_PORT:-}"
REUSE="${PAIRDRAW_FLOWS_REUSE_SERVER:-0}"
FLOWS=""
port_free() {
  if command -v lsof >/dev/null 2>&1; then
    ! lsof -nP -iTCP:"$1" -sTCP:LISTEN >/dev/null 2>&1
  else
    return 0
  fi
}
while [ $# -gt 0 ]; do
  case "$1" in
    --out)
      OUT="$2"
      shift 2
      ;;
    --port)
      PORT="$2"
      shift 2
      ;;
    --mcp-port)
      MCP_PORT="$2"
      shift 2
      ;;
    --reuse)
      REUSE=1
      shift
      ;;
    -h|--help)
      echo "usage: sh rust/parity/flows/record.sh [flow-id ...] [--out DIR] [--port PORT] [--mcp-port PORT] [--reuse]"
      exit 0
      ;;
    *)
      FLOWS="${FLOWS:+$FLOWS,}$1"
      shift
      ;;
  esac
done
if [ -z "$PORT" ]; then
  PORT=1420
  while ! port_free "$PORT"; do
    PORT=$((PORT + 1))
  done
fi
if [ -z "$MCP_PORT" ]; then
  MCP_PORT=7611
  while [ "$MCP_PORT" = "$PORT" ] || [ "$MCP_PORT" = 6017 ] || ! port_free "$MCP_PORT"; do
    MCP_PORT=$((MCP_PORT + 1))
  done
fi
PLAYWRIGHT="$ROOT/node_modules/.bin/playwright"
if [ ! -x "$PLAYWRIGHT" ]; then
  echo "record.sh: $PLAYWRIGHT not found; run bun install first" >&2
  exit 1
fi
env -u CI \
  PAIRDRAW_FLOWS="$FLOWS" \
  PAIRDRAW_FLOWS_OUT="$OUT" \
  PAIRDRAW_FLOWS_PORT="$PORT" \
  PAIRDRAW_FLOWS_MCP_PORT="$MCP_PORT" \
  PAIRDRAW_FLOWS_REUSE_SERVER="$REUSE" \
  "$PLAYWRIGHT" test --config "$ROOT/rust/parity/flows/ts/playwright.config.ts" --reporter=list
