#!/bin/sh
# Re-copies the acorn + sucrase bundle the static JSX/TSX reader parses with (ADR-019): only the
# two third-party tools, no Pairdraw modules. The traversal and CodeReport are Rust in
# `rust/shared/dom-css-jsx-source`.
set -eu
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
HERE="$(cd "$(dirname "$0")" && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
cat > "$TMP/entry.ts" <<ENTRY
import { parse } from "$ROOT/packages/design-jsx/node_modules/acorn/dist/acorn.mjs"
import { transform } from "$ROOT/packages/design-jsx/node_modules/sucrase/dist/esm/index.js"
globalThis.__sucrase = { parse, transform }
ENTRY
"$ROOT/node_modules/.bin/esbuild" "$TMP/entry.ts" --bundle --format=iife --platform=browser \
  --conditions=bun --outfile="$HERE/vendor/jsx/acorn-sucrase.js.txt" --log-level=warning
printf 'sha256 '
shasum -a 256 "$HERE/vendor/jsx/acorn-sucrase.js.txt"
