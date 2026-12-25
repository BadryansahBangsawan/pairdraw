#!/bin/sh
# A picture of the app with the markup as it is on disk: a changed .slint file shows without compiling Rust.
# Slint reads rust/desktop/ui at run time (feature `live`), on its testing backend: no window opens.
# The app is compiled only when it is missing or a Rust file changed.
# Usage: sh rust/tools/ui-shot.sh <flow, state or component> <out.png> [light|dark] [WxH]
#   flow: a file of rust/parity/flows, as UI04 or F07: the window when its steps are done.
#   state: a state of `pairdraw-desktop --shot`, as topbar, home-recent, settings, set-<page>, palette;
#          the document is rust/parity/fixtures/gold-preview.fig, or UI_SHOT_FILE.
#   component: <file.slint>:<Name>, a file of rust/desktop/ui, as parts/choice.slint:Switch: alone on the panel colour with
#          the real theme; UI_SHOT_PROPS='text: "Save";' sets its properties.
# CARGO_TARGET_DIR is the build folder, by default rust/target/ra. UI_SHOT_BUILD=0 never compiles: with the
# build folder of another worktree its program shows the markup of this one (or of UI_SHOT_ROOT). What this one changed in Rust,
# or a property its Rust sets for the first time, needs its own program.
set -eu
[ $# -ge 2 ] || { sed -n '5,14s/^# //p' "$0" >&2; exit 2; }
ROOT="${UI_SHOT_ROOT:-$(cd "$(dirname "$0")/../.." && pwd)}"
state=$1 out=$2 theme=dark size=1440x900
shift 2
for arg in "$@"; do
  case "$arg" in
    light | dark) theme=$arg ;;
    [0-9]*x[0-9]*) size=$arg ;;
    *) echo "ui-shot: light, dark or WxH, not $arg" >&2; exit 2 ;;
  esac
done
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/rust/target/ra}"
ui="$ROOT/rust/desktop/ui"
markup="$ui/app.slint"
page="" keep="" log="" bin=pairdraw-desktop
clean() {
  [ -z "$page" ] || rm -f "$page"
  [ -z "$log" ] || rm -f "$log"
  [ ! -e "$keep" ] || mv "$keep" "$release/$bin"
}
trap clean EXIT
trap 'exit 130' INT TERM HUP
case "$state" in
  *.slint:*)
    # The component as the last, topmost child of the window, in a copy beside app.slint for its imports.
    page="$ui/.ui-shot-$$.slint"
    {
      echo "import { ${state#*:} as UiShotPart } from \"${state%%:*}\";"
      sed '$d' "$markup"
      echo "    Rectangle { background: Theme.panel; VerticalLayout { alignment: center; HorizontalLayout { alignment: center; UiShotPart { ${UI_SHOT_PROPS:-} } } } }"
      echo "}"
    } > "$page"
    markup="$page"
    state=topbar
    ;;
esac
flow=$(find "$ROOT/rust/parity/flows" -name "$state.yaml" -not -path '*/recordings/*' | head -1)
if [ -n "$flow" ]; then bin=pairdraw-flows-rs crate=rust/parity/flows/rs; else bin=pairdraw-desktop crate=rust/desktop; fi
release="$CARGO_TARGET_DIR/release"
live="$release/$bin-live"
if [ "${UI_SHOT_BUILD:-1}" = 1 ] && { [ ! -x "$live" ] || [ -n "$(find "$ROOT/rust/desktop/src" "$ROOT/rust/desktop/Cargo.toml" \
  "$ROOT/rust/desktop-ui/src" "$ROOT/rust/desktop-ui/build.rs" "$ROOT/rust/desktop-ui/Cargo.toml" "$ROOT/rust/shared" \
  "$ROOT/rust/renderer/src" "$ROOT/rust/mcp" "$ROOT/$crate" -name target -prune -o -type f \( -name '*.rs' -o -name Cargo.toml \) \
  \
  -newer "$live" -print | head -1)" ]; }; then
  # cargo writes the live program over the normal one: that one is put back, so nobody ships the live one.
  keep="$release/$bin.keep-$$"
  [ ! -e "$release/$bin" ] || mv "$release/$bin" "$keep"
  touch "$release/.ui-shot-start"
  (cd "$ROOT" && RUSTUP_TOOLCHAIN=stable sh rust/tools/build-slot.sh cargo build --release --features live --bin "$bin" \
    --manifest-path "$crate/Cargo.toml") >&2
  # Moved, not copied: macOS let a fresh copy of the program hang at its first start.
  mv "$release/$bin" "$live"
  # A Rust file saved while it compiled is newer than the program.
  touch -r "$release/.ui-shot-start" "$live"
fi
[ -x "$live" ] || { echo "ui-shot: no $live" >&2; exit 1; }
export SLINT_ENABLE_EXPERIMENTAL_FEATURES=custom-mouse-cursor PAIRDRAW_UI="$markup"
if [ -n "$flow" ]; then
  set -- "$state" --out "$CARGO_TARGET_DIR/ui-shot" --shot "$out" --theme "$theme" --size "$size"
else
  set -- --shot "$out" "$state" --theme "$theme" --size "$size" "${UI_SHOT_FILE:-$ROOT/rust/parity/fixtures/gold-preview.fig}"
fi
# Slint's notes about bindings that can go are left out; its warnings and errors stay.
log=$(mktemp "${TMPDIR:-/tmp}/ui-shot.XXXXXX")
code=0
"$live" "$@" 2>"$log" || code=$?
awk '/^(info|warning|error|thread|note)/ { hide = /^info/ } !hide' "$log" >&2
exit $code
