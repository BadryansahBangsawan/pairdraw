#!/bin/sh
# Refreshes the vendored PDF bundle: jsPDF 4.2.1 and svg2pdf.js 2.8.1 (ADR-045), bundled into one
# self-contained IIFE the QuickJS sandbox evaluates. The versions are the ones `bun.lock` pins; the
# script refuses anything else and prints the checksum, as `refresh-elk.sh` does.
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
CORE="$ROOT/packages/core"
JSPDF="$CORE/node_modules/jspdf"
SVG2PDF="$CORE/node_modules/svg2pdf.js"
JSPDF_VERSION="$(node -e 'process.stdout.write(require(process.argv[1] + "/package.json").version)' "$JSPDF")"
SVG2PDF_VERSION="$(node -e 'process.stdout.write(require(process.argv[1] + "/package.json").version)' "$SVG2PDF")"
if [ "$JSPDF_VERSION" != "4.2.1" ]; then
  echo "jspdf is $JSPDF_VERSION, not the pinned 4.2.1 (ADR-045)" >&2
  exit 1
fi
if [ "$SVG2PDF_VERSION" != "2.8.1" ]; then
  echo "svg2pdf.js is $SVG2PDF_VERSION, not the pinned 2.8.1 (ADR-045)" >&2
  exit 1
fi
WORK="$(mktemp -d)"
mkdir -p "$WORK/node_modules"
ln -s "$JSPDF" "$WORK/node_modules/jspdf"
ln -s "$SVG2PDF" "$WORK/node_modules/svg2pdf.js"
cat > "$WORK/entry.mjs" <<'ENTRY'
import { jsPDF } from 'jspdf'
import { svg2pdf } from 'svg2pdf.js'

// The two libraries as the sandbox harness reads them; it builds the DOM and the entry point.
globalThis.__pdf_libs = { jsPDF, svg2pdf }
ENTRY
(cd "$WORK" && bun build entry.mjs --outfile pdf.bundle.js --format=iife --target=browser) >/dev/null
mkdir -p "$HERE/vendor/pdf"
cp "$WORK/pdf.bundle.js" "$HERE/vendor/pdf/pdf.bundle.js.txt"
cp "$JSPDF/LICENSE" "$HERE/vendor/pdf/LICENSE-jspdf.txt" 2>/dev/null || cp "$(dirname "$JSPDF")/LICENSE" "$HERE/vendor/pdf/LICENSE-jspdf.txt"
cp "$SVG2PDF/LICENSE" "$HERE/vendor/pdf/LICENSE-svg2pdf.txt" 2>/dev/null || true
rm -rf "$WORK"
shasum -a 256 "$HERE/vendor/pdf/pdf.bundle.js.txt"
