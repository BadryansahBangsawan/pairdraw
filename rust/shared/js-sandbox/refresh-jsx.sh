#!/bin/sh
# Re-copies the QuickJS bundle the Design JSX sandbox runs, built from the installed packages.
#
# The bundle is esbuild's IIFE copy of the design-jsx modules the `render` path needs — transform,
# element bindings, helpers, mini-react, tree resolution and `buildComponent` from render.ts —
# which transitively bundles sucrase 3.35.1 and acorn 8.18.0 exactly as installed. Both versions
# are pinned here and must match `bun.lock` and `packages/design-jsx/node_modules`; a mismatch
# refuses. esbuild is the repository's own dev dependency. Licenses are copied unmodified.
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

# The entry names the source files by absolute path, so esbuild bundles the worktree's modules
# and their `bun` condition subpath imports; the JSON escaping keeps the apostrophes in the
# worktree path intact.
node -e '
  const fs = require("fs")
  const [out, root] = process.argv.slice(1)
  const src = root + "/packages/design-jsx/src"
  fs.writeFileSync(
    out,
    [
      "import { buildComponent } from " + JSON.stringify(src + "/render.ts"),
      "import { transformDesignJSXExpression, transformDesignJSXProgram } from " + JSON.stringify(src + "/transform.ts"),
      "import * as React from " + JSON.stringify(src + "/mini-react.ts"),
      "import { resolveToTree } from " + JSON.stringify(src + "/tree.ts"),
      "globalThis.__design = { buildComponent, transformDesignJSXExpression, transformDesignJSXProgram, React, resolveToTree }"
    ].join("\n") + "\n"
  )
' "$TMP/entry.ts" "$ROOT"

"$ESBUILD" "$TMP/entry.ts" --bundle --format=iife --platform=browser --conditions=bun \
  --outfile="$TMP/bundle.js" --log-level=warning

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
