#!/bin/sh
# Builds the native program with its icon and what Explorer shows of it. For Git Bash.
#
#   program.sh <product name> [target]
#
# The icon is desktop/icons/icon.ico (`bun run generate:icons --target desktop` writes it). Needs LLVM (LLVM_HOME) and
# Visual Studio, as the build itself does. Prints the program's path.
set -eu

die() {
    printf 'program.sh: %s\n' "$1" >&2
    exit 1
}

[ "$#" -eq 1 ] || [ "$#" -eq 2 ] || die 'usage: program.sh <product name> [target]'
product=$1
target=${2:-}
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
root=$(CDPATH='' cd -- "$here/../../../.." && pwd)
icon=$root/desktop/icons/icon.ico
case $product in
    '' | *[!A-Za-z0-9\ ]*) die "unexpected product name: $product" ;;
esac
[ -f "$icon" ] || die "no icon at $icon (run: bun run generate:icons --target desktop)"
version=$(sh "$here/../version.sh")
numbers=$(sh "$here/../version.sh" build | tr . ,)
case $numbers in
    *,*,*,*) ;;
    *) numbers=$numbers,0 ;;
esac

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM

# The icon is the program's first resource; Explorer and the taskbar take that one.
cp -- "$icon" "$work/icon.ico"
cat >"$work/program.rc" <<RESOURCES
1 ICON "icon.ico"
1 VERSIONINFO
FILEVERSION $numbers
PRODUCTVERSION $numbers
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "FileDescription", "$product"
      VALUE "FileVersion", "$version"
      VALUE "ProductName", "$product"
      VALUE "ProductVersion", "$version"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
RESOURCES
(cd "$work" && "$(cygpath -u "$LLVM_HOME")/bin/llvm-rc.exe" -FO program.res program.rc)
(cd "$root/rust/desktop" &&
    cargo rustc --release --locked ${target:+--target "$target"} --bin pairdraw-desktop -- \
        -C "link-arg=$(cygpath -w "$work/program.res")") >&2
folder=$(cygpath -u "${CARGO_TARGET_DIR:-$root/rust/desktop/target}")
printf '%s\n' "$folder/${target:+$target/}release/pairdraw-desktop.exe"
