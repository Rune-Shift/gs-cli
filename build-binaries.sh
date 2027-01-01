#!/usr/bin/env bash
# Builds the six distribution binaries into binary/, each suffixed with the
# platform and arch (e.g. gs-mac-arm, gs-linux-x86-64, gs-windows-arm.exe).
# Requirements: zig, cargo-zigbuild, and these rustup targets:
#   x86_64-apple-darwin aarch64-apple-darwin (host)
#   x86_64-unknown-linux-musl aarch64-unknown-linux-musl
#   x86_64-pc-windows-gnu aarch64-pc-windows-gnullvm
#
# Windows uses the gnu-flavored targets on purpose: zig cc has no Windows
# SDK headers for the *-msvc targets when cross-compiling from macOS (ring's
# C code fails on <assert.h>), while the gnu targets compile and link as-is.
set -euo pipefail
cd "$(dirname "$0")"

# macOS — native toolchain, no zig needed
cargo build --release --target aarch64-apple-darwin
cp target/aarch64-apple-darwin/release/gs binary/gs-mac-arm

cargo build --release --target x86_64-apple-darwin
cp target/x86_64-apple-darwin/release/gs binary/gs-mac-x86-64

# Linux — static musl, cross-linked by zig
cargo zigbuild --release --target x86_64-unknown-linux-musl
cp target/x86_64-unknown-linux-musl/release/gs binary/gs-linux-x86-64

cargo zigbuild --release --target aarch64-unknown-linux-musl
cp target/aarch64-unknown-linux-musl/release/gs binary/gs-linux-arm

# Windows — GNU-flavored targets, cross-linked by zig (see note above)
cargo zigbuild --release --target x86_64-pc-windows-gnu
cp target/x86_64-pc-windows-gnu/release/gs.exe binary/gs-windows-x86-64.exe

cargo zigbuild --release --target aarch64-pc-windows-gnullvm
cp target/aarch64-pc-windows-gnullvm/release/gs.exe binary/gs-windows-arm.exe

echo "=== built ==="
file binary/gs-mac-arm binary/gs-mac-x86-64 \
     binary/gs-linux-x86-64 binary/gs-linux-arm \
     binary/gs-windows-x86-64.exe binary/gs-windows-arm.exe