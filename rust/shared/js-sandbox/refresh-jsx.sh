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
# worktree path intact. The scanner is the copy `render.ts` uses for HTML comments.
node -e '
  const fs = require("fs")
  const [entry, root, tmp] = process.argv.slice(1)
  const src = root + "/packages/design-jsx/src"
  const baked = JSON.parse(fs.readFileSync(tmp + "/baked.json", "utf8"))
  const scanner = fs.readFileSync(root + "/rust/shared/js-sandbox/vendor/jsx/sandbox-scan.ts.txt", "utf8")
  const lines = [
    "import { transformDesignJSXExpression, transformDesignJSXProgram } from " + JSON.stringify(src + "/transform.ts"),
    "import { designJSXHelpers } from " + JSON.stringify(src + "/helpers.ts"),
    "import * as React from " + JSON.stringify(src + "/mini-react.ts"),
    "import { resolveToTree } from " + JSON.stringify(src + "/tree.ts"),
    "const ELEMENT_BINDINGS = " + JSON.stringify(baked.elementBindings),
    "const REKA_ALIASES = " + JSON.stringify(baked.reka),
    "const HELPER_BINDINGS = " + JSON.stringify(baked.helpers),
    scanner,
    "function buildComponent(jsxString: string, warnings: string[] = []) {",
    "  const trimmed = stripHTMLComments(jsxString).trim()",
    "  const aliases = `",
    "    const __h = React.createElement",
    "    const __fragment = \"\"",
    "    ${ELEMENT_BINDINGS}",
    "    const svg = \"svg\"",
    "    ${REKA_ALIASES}",
    "    ${HELPER_BINDINGS}",
    "  `",
    "  const body = transformDesignJSXExpression(trimmed)",
    "  return new Function(\"React\", \"__helpers\", `${aliases}\\nreturn function __render() {\\n${body}\\n}`)(React, designJSXHelpers(warnings))",
    "}",
    "globalThis.__design = { buildComponent, transformDesignJSXExpression, transformDesignJSXProgram, React, resolveToTree }"
  ]
  fs.writeFileSync(entry, lines.join("\n") + "\n")
' "$TMP/entry.ts" "$ROOT" "$TMP"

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
