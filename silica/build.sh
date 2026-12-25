#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$(readlink -f "$0")")/.."
export SILICA_WS=${SILICA_WS:-$(cd .. && pwd -P)}
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$PWD/target}
arch=${1:?amd64, aarch64 or host}
shift
tools=$SILICA_WS/os/tools

export RUSTC_WRAPPER=$tools/lib/rustc.sh
export SILICA_PATHS="${CARGO_HOME:-$HOME/.cargo}=/cargo
$SILICA_WS=/silica
$PWD=/silica/cargo
$CARGO_TARGET_DIR=/silica/cache/cargo"

"$tools/patched-crates.sh" silica/Cargo.lock "$CARGO_TARGET_DIR/patched"
build=(build --release --locked
  --config silica/config.toml --config "$CARGO_TARGET_DIR/patched/config.toml"
  --config "patch.crates-io.libc.path='$SILICA_WS/mlibc/crates/libc'"
  --bin cargo)
case "$arch" in
amd64 | aarch64)
  exec "$tools/silica-cargo.sh" "${build[@]}" --target "$arch-projectsilica-silica" "$@" ;;
host)
  host=$("${RUSTC:?the compiler to build with}" -vV | sed -n 's/^host: //p')
  channel=$(sed -n 's/^channel *= *"\([^"]*\)"/\1/p' "$SILICA_WS/system/rust-toolchain.toml")
  export LIBZ_SYS_STATIC=1
  maps=
  while IFS= read -r path; do maps+=" -ffile-prefix-map=$path"; done <<<"$SILICA_PATHS"
  export CFLAGS="${CFLAGS:-}$maps"
  exec cargo "+$channel" "${build[@]}" --target "$host" "$@" ;;
*) echo "error: no Cargo for '$arch'" >&2; exit 2 ;;
esac
