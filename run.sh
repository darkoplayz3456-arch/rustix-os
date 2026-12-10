#!/usr/bin/env bash
# Builds the Rustix boot image and boots it in QEMU.
#   ./run.sh                    VGA window + serial to file (if SERIAL=1)
#   SERIAL=1 ./run.sh           serial log mirrored to this terminal
#   ./run.sh --display none     headless (serial only; pair with SERIAL=1)
# Extra arguments are passed through to qemu-system-x86_64.
set -euo pipefail
cd "$(dirname "$0")"

IMG=target/x86_64-rustix/release/bootimage-rustix.bin
if [ ! -f "$IMG" ]; then
  echo "[run.sh] boot image not found; building with cargo bootimage --release ..."
  cargo bootimage --release
fi

ARGS=(qemu-system-x86_64 -drive "format=raw,file=$IMG")
if [ "${SERIAL:-0}" = "1" ]; then
  ARGS+=(-serial stdio)
fi
exec "${ARGS[@]}" "$@"
