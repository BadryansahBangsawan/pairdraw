#!/bin/sh
# Installs the node TS loader rust-anything's recorder needs for units whose files import types
# without `import type` (node's own type stripping rejects them). Ignored output folder.
# Use: rust-anything record <crate> --from-tests --node-arg="--import=$(sh rust/parity/node-tools.sh)" -- bun test ...
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DIR="$ROOT/rust/target/node-tools"
if [ ! -f "$DIR/node_modules/tsx/dist/loader.mjs" ]; then
  mkdir -p "$DIR"
  printf '{"private":true}\n' > "$DIR/package.json"
  (cd "$DIR" && npm install --silent --no-audit --no-fund tsx@4.23.15 >/dev/null)
fi
printf 'file://%s\n' "$(printf '%s' "$DIR/node_modules/tsx/dist/loader.mjs" | sed 's/ /%20/g')"
