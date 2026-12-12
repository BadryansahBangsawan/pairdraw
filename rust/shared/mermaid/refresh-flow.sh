#!/bin/sh
# Re-copies the QuickJS bundle of mermaid's generated flowchart grammar (flow.js, MIT; see
# vendor/MERMAID-LICENSE.txt) with a JSON callback shim. The builder is Rust; the grammar is the
# pinned third-party generated parser (ADR-019).
set -eu
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
HERE="$(cd "$(dirname "$0")" && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
cat > "$TMP/entry.js" <<ENTRY
import flowParser from "$ROOT/packages/mermaid/src/upstream/flow.js"
const VOID = new Set(['setDirection', 'setAccTitle', 'setAccDescription', 'addVertex', 'addLink',
  'updateLinkInterpolate', 'updateLink', 'addClass', 'setClass', 'setLink', 'setTooltip', 'setClickEvent'])
globalThis.__host_entry = (source) => {
  const call = (name, args) => JSON.parse(__host_call(name, JSON.stringify(args)))
  const yy = {
    lex: { firstGraph: (...args) => call('firstGraph', args) },
    destructLink: (...args) => call('destructLink', args),
    addSubGraph: (...args) => call('addSubGraph', args)
  }
  for (const name of VOID) yy[name] = (...args) => { call(name, args) }
  try {
    const parser = Object.create(flowParser)
    parser.yy = yy
    parser.parse(source)
    return JSON.stringify({ ok: true })
  } catch (error) {
    return JSON.stringify({ error: String(error?.message ?? error) })
  }
}
ENTRY
"$ROOT/node_modules/.bin/esbuild" "$TMP/entry.js" --bundle --format=iife --platform=browser \
  --outfile="$HERE/vendor/flow.bundle.js.txt" --log-level=warning
cp "$ROOT/packages/mermaid/src/upstream/MERMAID-LICENSE.txt" "$HERE/vendor/MERMAID-LICENSE.txt"
printf 'sha256 '
shasum -a 256 "$HERE/vendor/flow.bundle.js.txt"
