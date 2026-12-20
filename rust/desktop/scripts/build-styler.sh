#!/bin/sh
# Builds the browser DOM/CSS/Tailwind styler bundle embedded by pairdraw-desktop's hidden wry
# WKWebView. With --check, rebuilds into a temp file and fails if the committed bundle is stale.
set -eu
DESKTOP_DIR="$(cd "$(dirname "$0")/.." && pwd)"
REPO_ROOT="$(cd "$DESKTOP_DIR/../.." && pwd)"
OUT="$DESKTOP_DIR/assets/styler.bundle.js"
BUILD_SCRIPT="$DESKTOP_DIR/styler/build.ts"

cd "$REPO_ROOT"
if [ "${1:-}" = "--check" ]; then
  TMP="$(mktemp "${TMPDIR:-/tmp}/pairdraw-styler.XXXXXX.js")"
  trap 'rm -f "$TMP"' EXIT
  bun run "$BUILD_SCRIPT" "$TMP"
  if [ ! -f "$OUT" ] || ! cmp -s "$TMP" "$OUT"; then
    echo "styler bundle is stale: run sh rust/desktop/scripts/build-styler.sh" >&2
    exit 1
  fi
  echo "pass  styler.bundle.js ($(wc -c < "$OUT" | tr -d ' ') bytes)"
  exit 0
fi

mkdir -p "$(dirname "$OUT")"
bun run "$BUILD_SCRIPT" "$OUT"
echo "built $OUT ($(wc -c < "$OUT" | tr -d ' ') bytes)"
