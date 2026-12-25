#!/bin/sh
# cargo in the shared build queue for the checks of a lane: the desktop crate and its generated interface
# (rust/desktop-ui) unoptimized, everything they depend on optimized. The interface compiles in 126 s of
# processor time instead of 630, with 8.0 GB of memory instead of 9.4; it looks and answers the same, and a
# frame costs about a tenth more. The last gates, the bundle, check.sh and anything that is timed use
# build-slot.sh with the plain release profile.
# Usage: sh rust/tools/cargo-dev.sh test --release --manifest-path rust/desktop/Cargo.toml --test ui5
exec sh "$(dirname "$0")/build-slot.sh" cargo --config profile.release.package.pairdraw-desktop.opt-level=0 \
  --config profile.release.package.pairdraw-desktop-ui.opt-level=0 "$@"
