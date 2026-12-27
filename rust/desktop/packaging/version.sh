#!/bin/sh
# Prints the native app's version, from rust/desktop/Cargo.toml.
#
#   version.sh           1.0.0-beta.2, or 1.0.0
#   version.sh plain     1.0.0      for fields that take only the three numbers
#   version.sh build     1.0.0.2    for fields that take only numbers and compare builds; 1.0.0 for a release
#
# `bun run version:set` writes the version, here and everywhere else.
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
manifest=$here/../Cargo.toml
version=$(sed -n '/^\[package\]/,/^\[[^p]/s/^version *= *"\([^"]*\)".*/\1/p' "$manifest")
printf '%s\n' "$version" | grep -Eqx '[0-9]+\.[0-9]+\.[0-9]+(-beta\.[0-9]+)?' || {
    printf 'version.sh: no version x.y.z or x.y.z-beta.N in %s: %s\n' "$manifest" "'$version'" >&2
    exit 1
}
case ${1:-full} in
    full) printf '%s\n' "$version" ;;
    plain) printf '%s\n' "${version%-beta.*}" ;;
    build) printf '%s\n' "$version" | sed 's/-beta//' ;;
    *)
        printf 'usage: version.sh [plain|build]\n' >&2
        exit 2
        ;;
esac
