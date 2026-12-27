#!/bin/sh
# cargo in the shared build queue for the checks of a lane, with what `quick.toml` leaves unoptimized. The last
# gates, the bundle, check.sh and anything that is timed use build-slot.sh with the plain release profile.
# Usage: sh rust/tools/cargo-dev.sh test --release --manifest-path rust/desktop/Cargo.toml --test ui5
TOOLS="$(cd "$(dirname "$0")" && pwd)"
exec sh "$TOOLS/build-slot.sh" cargo --config "$TOOLS/quick.toml" "$@"
