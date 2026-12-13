#!/bin/sh
# Re-copies the QuickJS bundle of tailwindcss v4's compile (the version in packages/dom-css),
# with its stylesheets as text. Only the third-party compiler is bundled (ADR-019); the tree ->
# DesignDocument step is Rust. License is copied unmodified.
set -eu
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
HERE="$(cd "$(dirname "$0")" && pwd)"
TW="${TAILWIND_DIR:-$ROOT/packages/dom-css/node_modules/tailwindcss}"
VERSION_PINNED=4.3.3
version="$(node -e 'process.stdout.write(String(require(process.argv[1]).version))' "$TW/package.json")"
if [ "$version" != "$VERSION_PINNED" ]; then
  echo "tailwindcss is $version, the pinned version is $VERSION_PINNED" >&2
  exit 1
fi
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
cat > "$TMP/entry.ts" <<ENTRY
import { compile } from "$TW/dist/lib.mjs"
import index from "$TW/index.css"
import theme from "$TW/theme.css"
import preflight from "$TW/preflight.css"
import utilities from "$TW/utilities.css"
const files: Record<string, string> = {
  tailwindcss: index,
  "tailwindcss/index.css": index,
  "tailwindcss/theme.css": theme,
  "tailwindcss/preflight.css": preflight,
  "tailwindcss/utilities.css": utilities
}
globalThis.__tailwind = {
  compile: async (css: string, classes: string[]) => {
    const compiler = await compile(css, {
      loadStylesheet: async (id: string) => {
        const content = files[id]
        if (content === undefined) throw new Error(`Unknown stylesheet: ${id}`)
        return { path: id, base: "", content }
      }
    })
    return compiler.build(classes)
  },
  compileStandalone: async (tokens: string, classes: string[]) => {
    const compiler = await compile(theme + "\n" + tokens + "\n" + utilities, {
      loadStylesheet: async (id: string) => {
        const content = files[id]
        if (content === undefined) throw new Error(`Unknown stylesheet: ${id}`)
        return { path: id, base: "", content }
      }
    })
    return compiler.build(classes)
  }
}
ENTRY
"$ROOT/node_modules/.bin/esbuild" "$TMP/entry.ts" --bundle --format=iife --platform=browser \
  --conditions=bun --loader:.css=text --outfile="$HERE/vendor/tailwind/tailwind.js.txt" --log-level=warning
cp "$TW/LICENSE" "$HERE/vendor/tailwind/tailwind.LICENSE"
echo "tailwindcss $version"
printf 'sha256 '
shasum -a 256 "$HERE/vendor/tailwind/tailwind.js.txt"
