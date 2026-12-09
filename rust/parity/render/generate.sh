#!/bin/sh
# Regenerates the render-parity reference PNGs from the TypeScript CLI at 003ed1ce49 and writes
# manifest.tsv (fixture, page, scale, file, sha256). Run from anywhere; one export at a time.
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
FIX="$HERE/../fixtures"
CLI="$HERE/../ts-cli.sh"
OUT="$HERE/png"
mkdir -p "$OUT"
printf 'fixture\tpage\tscale\tfile\tsha256\n' > "$HERE/manifest.tsv"
render() { # fixture page-flag-or-empty label scale
  fixture="$1"; page="$2"; label="$3"; scale="$4"
  name="$(basename "$fixture" | tr '.' '_')-$label@$scale.png"
  if [ -n "$page" ]; then "$CLI" export "$FIX/$fixture" -f png -s "$scale" --page "$page" -o "$OUT/$name" >/dev/null
  else "$CLI" export "$FIX/$fixture" -f png -s "$scale" -o "$OUT/$name" >/dev/null; fi
  printf '%s\t%s\t%s\t%s\t%s\n' "$fixture" "${page:-first}" "$scale" "png/$name" "$(shasum -a 256 "$OUT/$name" | cut -d' ' -f1)" >> "$HERE/manifest.tsv"
}
for scale in 1 2; do
  for f in slots.fig variable-override-precedence.fig circle-text.fig gold-preview.fig \
           pencil_simple.pen pencil_button.pen pen-variables.pen pen-layout-defaults.pen pen-imports.pen; do
    render "$f" "" first "$scale"
  done
  render design-system.fig Components components "$scale"
  render design-system.fig Examples examples "$scale"
done
