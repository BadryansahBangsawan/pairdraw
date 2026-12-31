#!/bin/sh
# What a package offers the app to open: .fig and .pen, and draw.io diagrams under "Open with" only, never as their
# default; HTML pages not at all.
#
#   check-types.sh macos <app>
#   check-types.sh linux <unpacked package>
#   check-types.sh windows <HKCU|HKLM> <product name>     after the installer, on the machine it installed to
set -eu

die() {
    printf 'check-types.sh: %s\n' "$1" >&2
    exit 1
}

case ${1:-} in
    macos)
        [ "$#" -eq 2 ] || die 'usage: check-types.sh macos <app>'
        plutil -convert json -o - "$2/Contents/Info.plist" | node -e '
            const types = JSON.parse(require("fs").readFileSync(0, "utf8")).CFBundleDocumentTypes ?? []
            const of = (ext) => types.filter((type) => type.CFBundleTypeExtensions?.includes(ext))
            const wrong = []
            for (const ext of ["fig", "pen"]) if (!of(ext).length) wrong.push(`${ext} is not declared`)
            for (const ext of ["drawio", "dio"]) {
              if (!of(ext).length) wrong.push(`${ext} is not declared`)
              if (of(ext).some((type) => type.LSHandlerRank !== "Alternate")) wrong.push(`${ext} is not Alternate`)
            }
            for (const ext of ["html", "htm", "xhtml"]) if (of(ext).length) wrong.push(`${ext} is declared`)
            if (wrong.length) throw new Error(wrong.join(", "))
        ' || die "wrong document types in $2"
        ;;
    linux)
        [ "$#" -eq 2 ] || die 'usage: check-types.sh linux <unpacked package>'
        types=$(cat "$2"/usr/share/applications/*.desktop | sed -n 's/^MimeType=//p' | tr ';' '\n')
        for type in application/x-figma application/x-pencil-pen application/vnd.jgraph.mxfile; do
            printf '%s\n' "$types" | grep -qxF "$type" || die "the desktop entry does not name $type"
        done
        ! printf '%s\n' "$types" | grep -q html || die 'the desktop entry offers HTML'
        for ending in fig pen drawio dio; do
            grep -qF "<glob pattern=\"*.$ending\"" "$2"/usr/share/mime/packages/*.xml || die "no type for *.$ending"
        done
        ;;
    windows)
        [ "$#" -eq 3 ] || die 'usage: check-types.sh windows <HKCU|HKLM> <product name>'
        classes="$2\\Software\\Classes"
        progid="$3.drawio"
        # Git Bash would take `/v` for a path.
        export MSYS2_ARG_CONV_EXCL='*'
        reg query "$classes\\$progid\\shell\\open\\command" /ve | grep -qF '"%1"' || die "no command for $progid"
        for ending in drawio dio; do
            reg query "$classes\\.$ending\\OpenWithProgids" /v "$progid" >/dev/null || die "not offered for .$ending"
            ! reg query "$classes\\.$ending" /ve 2>/dev/null | grep -qF "$3" || die "the default of .$ending"
        done
        ! reg query "$classes\\.html\\OpenWithProgids" 2>/dev/null | grep -qF "$3" || die 'offered for .html'
        ;;
    *) die 'usage: check-types.sh <macos|linux|windows> ...' ;;
esac
echo "document types: right"
