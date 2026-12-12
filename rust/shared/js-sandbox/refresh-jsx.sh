#!/bin/sh
# Re-copies the QuickJS bundle the Design JSX sandbox runs, built from the installed packages.
#
# The bundle is esbuild's IIFE copy of sucrase 3.35.1 and acorn 8.18.0 only, exposed as
# `globalThis.__sucrase = { transform, parse }`; the transform adapter, buildComponent, host
# h/fragment, tree resolution and the authoring helpers are Rust in this crate. Both versions are
# pinned here and must match `bun.lock` and `packages/design-jsx/node_modules`; a mismatch refuses.
# esbuild is the repository's own dev dependency. Licenses are copied unmodified. The same run
# regenerates `src/jsx_baked.rs` with the element bindings, Reka aliases and helper names.
set -eu

PINNED_SUCRASE=3.35.1
PINNED_ACORN=8.18.0

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
HERE="$(cd "$(dirname "$0")" && pwd)"
SUCRASE="${SUCRASE_DIR:-$ROOT/packages/design-jsx/node_modules/sucrase}"
ACORN="${ACORN_DIR:-$ROOT/packages/design-jsx/node_modules/acorn}"
ESBUILD="$ROOT/node_modules/.bin/esbuild"

version_of() {
  node -e 'process.stdout.write(String(require(process.argv[1]).version))' "$1/package.json"
}

sucrase_version="$(version_of "$SUCRASE")"
acorn_version="$(version_of "$ACORN")"
if [ "$sucrase_version" != "$PINNED_SUCRASE" ]; then
  echo "sucrase is $sucrase_version, the pinned version is $PINNED_SUCRASE" >&2
  exit 1
fi
if [ "$acorn_version" != "$PINNED_ACORN" ]; then
  echo "acorn is $acorn_version, the pinned version is $PINNED_ACORN" >&2
  exit 1
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

# The sandbox runs only the transform and the evaluation runtime, never the renderer: sucrase/
# acorn, mini-react, tree resolution and the design helpers. The element bindings and Reka aliases
# are read from the installed sources by bun and baked in as literals, so `elements.ts`, its
# schemas and the own-layer renderers never enter the bundle.
BUN="$(command -v bun || true)"
if [ -z "$BUN" ]; then
  echo "bun is needed to read the element bindings" >&2
  exit 1
fi
"$BUN" -e '
  const fs = require("fs")
  const out = process.argv[1]
  const root = process.cwd()
  const src = root + "/packages/design-jsx/src"
  const { elementBindings } = await import(src + "/elements.ts")
  const { REKA_ELEMENTS } = await import(src + "/behaviours/index.ts")
  const { DESIGN_JSX_HELPERS } = await import(src + "/helpers.ts")
  const reka = Object.entries(REKA_ELEMENTS)
    .map(([namespace, parts]) =>
      "const " + namespace + " = " + JSON.stringify(
        Object.fromEntries(Object.keys(parts).map((part) => [part, namespace + "." + part]))
      )
    )
    .join("\n")
  const helpers = DESIGN_JSX_HELPERS.map(({ name }) => "const " + name + " = __helpers." + name).join("\n")
  fs.writeFileSync(out, JSON.stringify({ elementBindings: elementBindings(), reka, helpers }))
' "$TMP/baked.json"

# The entry names the source files by absolute path, so esbuild bundles the worktree's modules
# and their `bun` condition subpath imports; the JSON escaping keeps the apostrophes in the
# worktree path intact. Only sucrase/acorn and the authoring helpers the render still runs in JS
# stay in the bundle; the transform adapter, buildComponent, h/fragment and tree resolution live
# in Rust. The same script writes the baked element/helper aliases as Rust constants.
node "$HERE/vendor/jsx/build-entry.mjs" "$TMP/entry.ts" "$ROOT" "$TMP"

"$ESBUILD" "$TMP/entry.ts" --bundle --format=iife --platform=browser --conditions=bun \
  --outfile="$TMP/bundle.js" --metafile="$TMP/bundle.meta.json" --log-level=warning
if [ -n "${META_OUT:-}" ]; then
  cp "$TMP/bundle.meta.json" "$META_OUT"
fi

mkdir -p "$HERE/vendor/jsx"
cp "$TMP/bundle.js" "$HERE/vendor/jsx/design-jsx-render.js.txt"
cp "$SUCRASE/LICENSE" "$HERE/vendor/jsx/sucrase.LICENSE"
cp "$ACORN/LICENSE" "$HERE/vendor/jsx/acorn.LICENSE"

echo "sucrase $sucrase_version from $SUCRASE"
echo "acorn $acorn_version from $ACORN"
echo "esbuild $("$ESBUILD" --version) from $ESBUILD"
printf 'sha256 '
sha256sum "$HERE/vendor/jsx/design-jsx-render.js.txt" 2>/dev/null ||
  shasum -a 256 "$HERE/vendor/jsx/design-jsx-render.js.txt"
