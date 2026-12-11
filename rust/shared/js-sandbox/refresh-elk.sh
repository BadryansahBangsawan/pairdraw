#!/bin/sh
# Refreshes the vendored elkjs bundle from the installed 0.12.0 package. The engine must run the
# exact file the TS recordings ran (ADR-019), so the copy is byte for byte and the version and
# checksum are printed; `vendor/elk/README.md` records them.
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
RESOLVED="$(cd "$ROOT/packages/core" && node -e 'process.stdout.write(require.resolve("elkjs/lib/elk.bundled.js"))')"
PKG="$(dirname "$(dirname "$RESOLVED")")"
VERSION="$(node -e 'process.stdout.write(require(process.argv[1] + "/package.json").version)' "$PKG")"
if [ "$VERSION" != "0.12.0" ]; then
  echo "elkjs is $VERSION, not the pinned 0.12.0 (ADR-019)" >&2
  exit 1
fi
cp "$RESOLVED" "$HERE/vendor/elk/elk.bundled.js.txt"
cp "$PKG/LICENSE.md" "$HERE/vendor/elk/LICENSE.md"
shasum -a 256 "$HERE/vendor/elk/elk.bundled.js.txt"
