#!/bin/sh
# Puts a built native program into a .deb.
#
#   deb.sh <built program> <output folder>
#
# The MCP program is taken from beside the built one (`cargo build --release -p pairdraw-mcp-stdio` in rust/mcp,
# into the same folder); PAIRDRAW_MCP_PROGRAM names another.
# The icons are desktop/icons/*.png (`bun run generate:icons --target desktop` writes them); PAIRDRAW_ICONS names
# another folder. Needs dpkg-dev, and the libraries the program was built with to be installed.
set -eu

die() {
    printf 'deb.sh: %s\n' "$1" >&2
    exit 1
}

[ "$#" -eq 2 ] || die 'usage: deb.sh <built program> <output folder>'
program=$1
output=$2

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
root=$(CDPATH='' cd -- "$here/../../../.." && pwd)
icons=${PAIRDRAW_ICONS:-$root/desktop/icons}
# The Tauri app is `pairdraw`; both can be installed.
name=pairdraw-native
identifier=engineer.badry.pairdraw.native

[ -f "$program" ] && [ -x "$program" ] || die "not an executable file: $program"
# `~` sorts a pre-release before the release it leads to; `-` would sort it after.
mcp=${PAIRDRAW_MCP_PROGRAM:-$(dirname -- "$program")/pairdraw-mcp}
[ -f "$mcp" ] && [ -x "$mcp" ] || die "no MCP program at $mcp (build pairdraw-mcp-stdio)"
# This app stands beside the released one and must not open that one's settings, drafts and keys.
LC_ALL=C grep -aqF "pairdraw-data-id=$identifier;" "$program" ||
    die "$program uses the released app's data: build it with PAIRDRAW_DATA_ID=$identifier"
LC_ALL=C grep -aqF "$identifier" "$mcp" ||
    die "$mcp looks for the released app: build it with PAIRDRAW_DATA_ID=$identifier"
version=$(sh "$here/../version.sh" | sed 's/-beta/~beta/')
architecture=$(dpkg --print-architecture)

mkdir -p -- "$output"
output=$(CDPATH='' cd -- "$output" && pwd)
work=$(mktemp -d "$output/.deb.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM

files=$work/files
install -Dm755 "$program" "$files/usr/bin/$name"
strip --strip-unneeded "$files/usr/bin/$name"
# The released app's package has a `pairdraw-mcp`, so this one's has a name of its own.
install -Dm755 "$mcp" "$files/usr/bin/$name-mcp"
strip --strip-unneeded "$files/usr/bin/$name-mcp"
install -Dm644 "$here/$identifier.desktop" "$files/usr/share/applications/$identifier.desktop"
install -Dm644 "$here/$identifier.xml" "$files/usr/share/mime/packages/$identifier.xml"
install -Dm644 "$root/LICENSE" "$files/usr/share/doc/$name/copyright"
for size in 32x32:32x32 128x128:128x128 128x128@2x:256x256 icon:512x512; do
    source=$icons/${size%%:*}.png
    [ -f "$source" ] || die "no icon at $source (run: bun run generate:icons --target desktop)"
    install -Dm644 "$source" "$files/usr/share/icons/hicolor/${size##*:}/apps/$identifier.png"
done

# What the program is linked with, by the packages that bring it.
mkdir -p "$work/debian"
printf 'Source: %s\n\nPackage: %s\nArchitecture: any\n' "$name" "$name" >"$work/debian/control"
linked=$(cd "$work" && dpkg-shlibdeps --ignore-missing-info -O "files/usr/bin/$name" | sed -n 's/^shlibs:Depends=//p')
[ -n "$linked" ] || die 'found no libraries the program needs'

mkdir -p "$files/DEBIAN"
# The second line of Depends is loaded while the app runs, so nothing finds it in the program.
cat >"$files/DEBIAN/control" <<CONTROL
Package: $name
Version: $version
Architecture: $architecture
Maintainer: Pairdraw <noreply@pairdraw.invalid>
Section: graphics
Priority: optional
Installed-Size: $(du -sk --exclude=DEBIAN "$files" | cut -f1)
Depends: $linked,
 libegl1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon-x11-0, libxrandr2,
 xdg-desktop-portal-gtk | xdg-desktop-portal-backend | zenity
Recommends: libvulkan1, mesa-vulkan-drivers, xdg-desktop-portal, xdg-utils, gnome-keyring | kwalletd6 | kwalletd5
Description: Pairdraw, a design editor
 Opens and edits .fig and .pen design files. This is the native app, which can be installed beside the other one.
CONTROL

package=$output/${name}_${version}_$architecture.deb
dpkg-deb --root-owner-group -Zxz --build "$files" "$package"
