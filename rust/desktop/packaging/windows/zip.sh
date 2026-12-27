#!/bin/sh
# Builds the native program and puts it into a .zip that runs from any folder. For Git Bash.
#
#   zip.sh <output folder>
#
# The icon is desktop/icons/icon.ico (`bun run generate:icons --target desktop` writes it). Needs LLVM (LLVM_HOME) and
# Visual Studio, as the build itself does, and 7z.
set -eu

die() {
    printf 'zip.sh: %s\n' "$1" >&2
    exit 1
}

[ "$#" -eq 1 ] || die 'usage: zip.sh <output folder>'
mkdir -p -- "$1"
output=$(CDPATH='' cd -- "$1" && pwd)
root=$(CDPATH='' cd -- "$(dirname -- "$0")/../../../.." && pwd)
icon=$root/desktop/icons/icon.ico
name='Pairdraw Native'

[ -f "$icon" ] || die "no icon at $icon (run: bun run generate:icons --target desktop)"
version=$(sed -n '/^\[package\]/,/^\[[^p]/s/^version *= *"\([^"]*\)".*/\1/p' "$root/rust/desktop/Cargo.toml")
case $version in
    '' | *[!0-9.]*) die "no plain version: '$version'" ;;
esac
runtime=
for folder in /c/Program\ Files/Microsoft\ Visual\ Studio/*/*/VC/Redist/MSVC/*/x64/Microsoft.VC*.CRT; do
    [ -f "$folder/vcruntime140.dll" ] && runtime=$folder
done
[ -n "$runtime" ] || die 'no Visual C++ runtime in Visual Studio'

work=$(mktemp -d "$output/.zip.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM

# The icon goes into the program as its first resource; Explorer and the taskbar take that one.
cp -- "$icon" "$work/icon.ico"
printf '1 ICON "icon.ico"\n' >"$work/icon.rc"
(cd "$work" && "$(cygpath -u "$LLVM_HOME")/bin/llvm-rc.exe" -FO icon.res icon.rc)
(cd "$root/rust/desktop" &&
    cargo rustc --release --locked --bin pairdraw-desktop -- -C "link-arg=$(cygpath -w "$work/icon.res")")
target=${CARGO_TARGET_DIR:-$root/rust/desktop/target}

app=$work/$name
mkdir "$app"
cp -- "$(cygpath -u "$target")/release/pairdraw-desktop.exe" "$app/$name.exe"
cp -- "$root/LICENSE" "$app/LICENSE.txt"
# A computer without Visual Studio may not have the runtime of the C++ in the program.
cp -- "$runtime/msvcp140.dll" "$runtime/vcruntime140.dll" "$runtime/vcruntime140_1.dll" "$app/"

package=$output/pairdraw-native_${version}_x64.zip
rm -f -- "$package"
(cd "$work" && 7z a -bd -tzip "$(cygpath -w "$package")" "$name" >/dev/null)
printf '%s\n' "$package"
