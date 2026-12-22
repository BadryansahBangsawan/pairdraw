#!/bin/sh
# cargo in the shared build queue, with the desktop crate itself unoptimized: it compiles in 51 s instead
# of 125 s, while everything it depends on stays optimized. For the tests you run while you work; the
# final gates, check.sh and anything that is timed use build-slot.sh with the plain release profile.
# Usage: sh rust/tools/cargo-dev.sh test --release --manifest-path rust/desktop/Cargo.toml --test ui5
exec sh "$(dirname "$0")/build-slot.sh" cargo --config profile.release.package.pairdraw-desktop.opt-level=0 "$@"
