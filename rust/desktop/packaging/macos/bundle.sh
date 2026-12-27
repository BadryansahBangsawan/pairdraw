#!/bin/sh
# Puts a built native program into "Pairdraw Native.app" with an ad-hoc signature.
#
#   bundle.sh <built program> <output folder>
#
# Build the program with PAIRDRAW_DATA_ID=engineer.badry.pairdraw.native.
# The icon is desktop/icons/icon.icns (`bun run generate:icons --target desktop` writes it);
# PAIRDRAW_ICON names another .icns. Only tools that come with macOS are used.
set -eu

die() {
    printf 'bundle.sh: %s\n' "$1" >&2
    exit 1
}

[ "$#" -eq 2 ] || die 'usage: bundle.sh <built program> <output folder>'
program=$1
output=$2

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
manifest=$here/../../Cargo.toml
template=$here/Info.plist
icon=${PAIRDRAW_ICON:-$here/../../../../desktop/icons/icon.icns}
identifier=engineer.badry.pairdraw.native

[ -f "$program" ] && [ -x "$program" ] || die "not an executable file: $program"
[ -f "$manifest" ] || die "no Cargo.toml at $manifest"
[ -f "$template" ] || die "no Info.plist at $template"
[ -f "$icon" ] || die "no icon at $icon (run: bun run generate:icons --target desktop)"

name=$(basename -- "$program")
case $name in
    *[!A-Za-z0-9._-]*) die "unexpected program name: $name" ;;
esac

version=$(sed -n '/^\[package\]/,/^\[[^p]/s/^version *= *"\([^"]*\)".*/\1/p' "$manifest")
case $version in
    '' | *[!0-9.]*) die "no plain version in $manifest: '$version'" ;;
esac

mkdir -p -- "$output"
output=$(CDPATH='' cd -- "$output" && pwd)
app="$output/Pairdraw Native.app"

# Only a bundle this script made is replaced.
if [ -e "$app" ]; then
    found=$(plutil -extract CFBundleIdentifier raw -o - "$app/Contents/Info.plist" 2>/dev/null || true)
    [ "$found" = "$identifier" ] || die "$app exists and is not this app; move it away"
fi

work=$(mktemp -d "$output/.bundle.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM

# Not named *.app until it is complete, so nothing takes a half-built folder for an app.
contents=$work/bundle/Contents
mkdir -p "$contents/MacOS" "$contents/Resources"
cp -- "$program" "$contents/MacOS/$name"
chmod 755 "$contents/MacOS/$name"
# This app stands beside the released one and must not open that one's settings, drafts and keys.
# An old signature would name the identifier too.
codesign --remove-signature "$contents/MacOS/$name"
LC_ALL=C grep -aqF "$identifier" "$contents/MacOS/$name" ||
    die "$program uses the released app's data: build it with PAIRDRAW_DATA_ID=$identifier"
cp -- "$icon" "$contents/Resources/icon.icns"
chmod 644 "$contents/Resources/icon.icns"
sed -e "s/<string>@EXECUTABLE@</<string>$name</" -e "s/<string>@VERSION@</<string>$version</" \
    "$template" >"$contents/Info.plist"

plutil -lint -s "$contents/Info.plist"
codesign --force --sign - "$work/bundle"
codesign --verify --strict "$work/bundle"

rm -rf -- "$app"
mv -- "$work/bundle" "$app"
printf '%s\n' "$app"
