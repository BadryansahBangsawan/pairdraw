#!/bin/sh
# Re-vendors the QuickJS bundle that runs `parseJSXAttributes`'s parser.
#
# `packages/design-jsx/src/attributes.ts` parses `<Frame ${source} />` with
# `@lezer/javascript` configured for the JSX dialect and the SingleExpression top node. The exact
# recovery of that LR parser cannot be re-derived by hand, so the sandbox runs the real, pinned
# package: @lezer/javascript 1.5.4 with @lezer/lr 1.4.10 and @lezer/common 1.5.2 as installed
# under `packages/design-jsx/node_modules` and pinned by `bun.lock`. The bundle exposes
# `globalThis.__lezer_jsx`, the configured parser; the wrapper that turns its tree into
# attributes is Rust in `src/port.rs`, as `parseSource`'s JS half is in `js-sandbox`.
#
# Versions are checked here and must match bun.lock; a mismatch refuses. esbuild is the
# repository's own dev dependency. Licenses are copied unmodified.
set -eu

PINNED_JAVASCRIPT=1.5.4
PINNED_LR=1.4.10
PINNED_COMMON=1.5.2

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
HERE="$(cd "$(dirname "$0")" && pwd)"
JAVASCRIPT="$ROOT/packages/design-jsx/node_modules/@lezer/javascript"
ESBUILD="$ROOT/node_modules/.bin/esbuild"

# bun links each package beside its own dependants; resolve from the parser package's folder.
dep_dir() {
  node -e 'const fs = require("fs"), path = require("path"); const parser = fs.realpathSync(process.argv[1]); process.stdout.write(fs.realpathSync(path.join(path.dirname(path.dirname(parser)), process.argv[2])))' "$JAVASCRIPT" "$1"
}
LR="$(dep_dir @lezer/lr)"
COMMON="$(dep_dir @lezer/common)"

version_of() {
  node -e 'process.stdout.write(String(require(process.argv[1]).version))' "$1/package.json"
}

for pair in "javascript:$JAVASCRIPT:$PINNED_JAVASCRIPT" "lr:$LR:$PINNED_LR" "common:$COMMON:$PINNED_COMMON"; do
  name="${pair%%:*}"
  rest="${pair#*:}"
  dir="${rest%%:*}"
  want="${rest##*:}"
  got="$(version_of "$dir")"
  if [ "$got" != "$want" ]; then
    echo "@lezer/$name is $got, the pinned version is $want" >&2
    exit 1
  fi
done

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

# The entry names the installed ESM build by absolute path so esbuild bundles this worktree's
# copy; the JSON escaping keeps the apostrophes in the worktree path intact.
# The entry goes through stdin with a fixed source name: esbuild prints the entry's path into a
# comment, and a temp path would make the vendored bytes differ on every run.
printf '%s\n' \
  "import { parser } from \"$JAVASCRIPT/dist/index.js\"" \
  'globalThis.__lezer_jsx = parser.configure({ dialect: "jsx", top: "SingleExpression" })' \
  | "$ESBUILD" --bundle --format=iife --platform=browser --conditions=bun --loader=js \
      --sourcefile=lezer-entry.mjs --outfile="$TMP/bundle.js" --log-level=warning

mkdir -p "$HERE/../js-sandbox/vendor/lezer"
cp "$TMP/bundle.js" "$HERE/../js-sandbox/vendor/lezer/lezer-jsx.js.txt"
cp "$JAVASCRIPT/LICENSE" "$HERE/../js-sandbox/vendor/lezer/javascript.LICENSE"
cp "$LR/LICENSE" "$HERE/../js-sandbox/vendor/lezer/lr.LICENSE"
cp "$COMMON/LICENSE" "$HERE/../js-sandbox/vendor/lezer/common.LICENSE"
sha256sum "$HERE/../js-sandbox/vendor/lezer/lezer-jsx.js.txt"
