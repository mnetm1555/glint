#!/bin/sh
# Builds dist/Glint.exe for 64-bit Windows. Runs on macOS or Linux and needs Zig, cargo-zigbuild
# and Rust's Windows files (rustup target add x86_64-pc-windows-gnu).
set -e
cd "$(dirname "$0")"
# Keeps this computer's folder names, and with them the user's name, out of the program.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$HOME=/build"
ulimit -n 4096
target=x86_64-pc-windows-gnu
cargo zigbuild --release --target $target
mkdir -p dist
cp target/$target/release/glint.exe dist/Glint.exe
echo "Built dist/Glint.exe"
