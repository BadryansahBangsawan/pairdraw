#!/bin/sh
# Puts the Skia source every crate under rust/ builds with (ADR-013) at rust/target/skia-src/rust-skia:
# rust-skia at the pinned commit, unpatched, with its submodule skia-bindings/skia. A shallow fetch of the
# one commit; cargo's own git fetch would pull Skia's whole history. Does nothing when it is already there,
# and refuses to touch a checkout with changes in it. The first build then syncs Skia's third-party sources
# itself (about 800 MB, from googlesource.com and chrome-infra-packages.appspot.com).
# Usage, from anywhere, on macOS, Linux and Windows (Git Bash): sh rust/tools/fetch-skia.sh
set -eu
COMMIT=c3c2677cb236ce57e5c587fee4544de48d9107c4
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DIR="$ROOT/rust/target/skia-src/rust-skia"
SKIA=skia-bindings/skia

mkdir -p "$DIR"
cd "$DIR"
[ -e .git ] || git init -q
# Skia holds paths longer than the 260 characters Windows takes by default. Set for this checkout only; other
# systems ignore it.
git config core.longpaths true
# Some Windows installs turn line endings around, which would change the sources.
git config core.autocrlf false
if [ -n "$(git status --porcelain --untracked-files=no 2>/dev/null)" ]; then
  echo "fetch-skia: $DIR has changes; Skia must stay unpatched. Undo them or remove the folder." >&2
  exit 1
fi

if [ "$(git rev-parse -q --verify HEAD 2>/dev/null || true)" != "$COMMIT" ]; then
  git fetch -q --depth 1 https://github.com/rust-skia/rust-skia.git "$COMMIT"
  git checkout -q --detach "$COMMIT"
fi
want="$(git ls-tree HEAD "$SKIA" | awk '{ print $3 }')"
if [ "$(git -C "$SKIA" rev-parse -q --verify HEAD 2>/dev/null || true)" != "$want" ] || [ ! -e "$SKIA/.git" ]; then
  git -c core.longpaths=true -c core.autocrlf=false submodule --quiet update --init --depth 1 "$SKIA"
fi

# rust/shared/font-host-sys compiles against Skia's HarfBuzz and cargo may build it before Skia's own build fetches
# that, so it is fetched here, at the commit Skia names.
at=third_party/externals/harfbuzz
source="$(sed -n "s|.*\"$at\" *: *\"\([^\"]*\)\".*|\1|p" "$SKIA/DEPS")"
if [ "$(git -C "$SKIA/$at" rev-parse -q --verify HEAD 2>/dev/null || true)" != "${source##*@}" ]; then
  git init -q "$SKIA/$at"
  git -C "$SKIA/$at" remote add origin "${source%@*}" 2>/dev/null || true
  git -C "$SKIA/$at" fetch -q --depth 1 "${source%@*}" "${source##*@}"
  git -C "$SKIA/$at" checkout -q --detach "${source##*@}"
fi

[ "$(git rev-parse HEAD)" = "$COMMIT" ] && [ "$(git -C "$SKIA" rev-parse HEAD)" = "$want" ] || {
  echo "fetch-skia: the checkout is not at the pinned commit" >&2
  exit 1
}
echo "rust-skia $COMMIT with skia $want in $DIR"
