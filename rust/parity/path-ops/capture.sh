#!/bin/sh
# Records the path-op cases with the hermetic font state every recording uses (ADR-043: no web
# font provider on any manager, no external request), so two runs give the same bytes.
# Usage: sh rust/parity/path-ops/capture.sh [out.jsonl]
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
exec env -u CI bun --preload "$ROOT/rust/parity/fonts-hermetic.ts" "$ROOT/rust/parity/path-ops/capture.ts" "$@"
