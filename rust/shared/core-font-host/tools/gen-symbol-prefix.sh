#!/bin/sh
# Regenerates vendor/harfbuzz-15.0.0/symbol_prefix.h from the symbols the vendored HarfBuzz
# 15.0.0 object actually defines.
#
# src/hb1500_shim.cc compiles the amalgam inside `namespace pd_hb1500`, which renames every C++
# symbol. `extern "C"` internals are not mangled, so a namespace cannot rename them; this header
# renames the few that remain (`HB_EXTERN static` already keeps the C API internal).
#
# Run after changing the vendored sources: sh rust/shared/core-font-host/tools/gen-symbol-prefix.sh
set -eu

cd -- "$(dirname -- "$0")/.."
root=$(pwd)
cxx=${CXX:-c++}
header="$root/vendor/harfbuzz-15.0.0/symbol_prefix.h"
work=$(mktemp -d "${TMPDIR:-/tmp}/pd-hb1500.XXXXXX") || exit 1
trap 'rm -rf "$work"' EXIT INT TERM

compile() {
    # -O3 mirrors the release build, so the symbol table is the one that ships.
    "$cxx" -std=c++17 -O3 -w \
        -fno-exceptions -fno-rtti -fno-threadsafe-statics \
        -fvisibility=hidden -fvisibility-inlines-hidden \
        -I "$work/include" \
        -I "$root/vendor/harfbuzz-15.0.0" \
        -I "$root/vendor/harfbuzz-15.0.0/src" \
        -c "$root/src/hb1500_shim.cc" \
        -o "$work/hb1500_shim.o"
}

# Defined global symbols the isolation missed: anything whose mangled or plain name does not carry
# `pd_hb1500`. The platform's C prefix (Mach-O's `_`) is stripped so the header maps source
# identifiers on every OS.
unprefixed() {
    nm -g "$work/hb1500_shim.o" | awk '$2 != "U" && $3 != "" { print $3 }' | sort -u | awk '
        $0 == "_pd_hb1500_static_font_instance" || $0 == "_pd_hb1500_free" { prefixed = 1 }
        { names[NR] = $0 }
        END {
            strip = prefixed ? "^_" : ""
            for (i = 1; i <= NR; i++) {
                name = names[i]
                if (strip != "") { sub(strip, "", name) }
                if (name !~ /pd_hb1500/) { print name }
            }
        }'
}

mkdir -p "$work/include"
: > "$work/renames"

write_header() {
    {
        echo '/* Auto-generated: symbols the vendored HarfBuzz 15.0.0 object defines that a C++'
        echo ' * namespace cannot rename (extern "C" internals). src/hb1500_shim.cc includes this'
        echo ' * after the system headers. Regenerate with tools/gen-symbol-prefix.sh after changing'
        echo ' * the vendored sources. */'
        echo '#ifndef PD_HB1500_SYMBOL_PREFIX_H_'
        echo '#define PD_HB1500_SYMBOL_PREFIX_H_'
        echo
        while read -r name; do
            [ -n "$name" ] || continue
            printf '#define %s pd_hb1500_%s\n' "$name" "$name"
        done < "$work/renames"
        echo
        echo '#endif /* PD_HB1500_SYMBOL_PREFIX_H_ */'
    } > "$work/include/symbol_prefix.h"
}

write_header
for _ in 1 2 3 4; do
    compile
    unprefixed > "$work/remaining"
    if [ ! -s "$work/remaining" ]; then
        break
    fi
    cat "$work/remaining" "$work/renames" | sort -u > "$work/all"
    mv "$work/all" "$work/renames"
    write_header
done

if [ -s "$work/remaining" ]; then
    echo "unprefixed symbols remain:" >&2
    cat "$work/remaining" >&2
    exit 1
fi

if cmp -s "$work/include/symbol_prefix.h" "$header"; then
    echo "symbol_prefix.h unchanged"
else
    cp "$work/include/symbol_prefix.h" "$header"
    echo "wrote $header"
fi
