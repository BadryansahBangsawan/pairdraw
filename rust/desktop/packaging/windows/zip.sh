#!/bin/sh
# Builds the native program and puts it into a .zip that runs from any folder. For Git Bash.
#
#   zip.sh <output folder>
#
# Needs what program.sh needs, and 7z.
set -eu

die() {
    printf 'zip.sh: %s\n' "$1" >&2
    exit 1
}

[ "$#" -eq 1 ] || die 'usage: zip.sh <output folder>'
mkdir -p -- "$1"
output=$(CDPATH='' cd -- "$1" && pwd)
root=$(CDPATH='' cd -- "$(dirname -- "$0")/../../../.." && pwd)
name='Pairdraw Native'

version=$(sh "$root/rust/desktop/packaging/version.sh")
runtime=
for folder in /c/Program\ Files/Microsoft\ Visual\ Studio/*/*/VC/Redist/MSVC/*/x64/Microsoft.VC*.CRT; do
    [ -f "$folder/vcruntime140.dll" ] && runtime=$folder
done
[ -n "$runtime" ] || die 'no Visual C++ runtime in Visual Studio'

work=$(mktemp -d "$output/.zip.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM

program=$(sh "$root/rust/desktop/packaging/windows/program.sh" "$name")

app=$work/$name
mkdir "$app"
cp -- "$program" "$app/$name.exe"
cp -- "$root/LICENSE" "$app/LICENSE.txt"
# A computer without Visual Studio may not have the runtime of the C++ in the program.
cp -- "$runtime/msvcp140.dll" "$runtime/vcruntime140.dll" "$runtime/vcruntime140_1.dll" "$app/"

package=$output/pairdraw-native_${version}_x64.zip
rm -f -- "$package"
(cd "$work" && 7z a -bd -tzip "$(cygpath -w "$package")" "$name" >/dev/null)
printf '%s\n' "$package"
