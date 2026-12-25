#!/usr/bin/env bash
# Cargo for Silica, from a workshop that has built its toolchain:
#
#   silica/build.sh [amd64|aarch64] [cargo build arguments]
#
# The program is $CARGO_TARGET_DIR/<arch>-projectsilica-silica/release/cargo.
# The published crates it needs changed are the workshop's (os/crates).
set -euo pipefail

cd "$(dirname "$(readlink -f "$0")")/.."
export SILICA_WS=${SILICA_WS:-$(cd .. && pwd -P)}
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$PWD/target}
arch=${1:-amd64}
[ $# = 0 ] || shift

"$SILICA_WS/os/tools/patched-crates.sh" silica/Cargo.lock "$CARGO_TARGET_DIR/patched"
exec "$SILICA_WS/os/tools/silica-cargo.sh" build --release --locked \
  --config silica/config.toml --config "$CARGO_TARGET_DIR/patched/config.toml" \
  --config "patch.crates-io.libc.path='$SILICA_WS/mlibc/crates/libc'" \
  --target "$arch-projectsilica-silica" --bin cargo "$@"
