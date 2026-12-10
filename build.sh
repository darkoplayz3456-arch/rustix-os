#!/usr/bin/env bash
# Builds the Rustix boot image (release profile) and prints its path.
set -euo pipefail
cd "$(dirname "$0")"
cargo bootimage --release
echo "boot image: target/x86_64-rustix/release/bootimage-rustix.bin"
echo "run it with: qemu-system-x86_64 -drive format=raw,file=target/x86_64-rustix/release/bootimage-rustix.bin"
