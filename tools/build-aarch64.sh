#!/bin/bash
# Cross-builds the app for an aarch64 Linux phone from an x86_64 desktop.
#
#   tools/build-aarch64.sh <sysroot> [cargo build arguments]
#
# <sysroot> is a copy of the phone's /usr/lib and /usr/include, for example:
#   rsync -a phone:/usr/lib phone:/usr/include ~/.cache/phone-sysroot/usr/
#   ln -s usr/lib ~/.cache/phone-sysroot/lib
# Needs clang, and the Rust target: rustup target add aarch64-unknown-linux-gnu
set -euo pipefail

sysroot=$(realpath "$1")
shift
target=aarch64-unknown-linux-gnu
# The lld that ships inside the Rust toolchain, so no system lld is needed.
lld=$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin/gcc-ld/ld.lld
cross="--target=$target --sysroot=$sysroot"

export CC_aarch64_unknown_linux_gnu=clang
export CXX_aarch64_unknown_linux_gnu=clang++
export AR_aarch64_unknown_linux_gnu=llvm-ar
export CFLAGS_aarch64_unknown_linux_gnu="$cross"
export CXXFLAGS_aarch64_unknown_linux_gnu="$cross"
export BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_gnu="$cross"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=clang
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=--target=$target -C link-arg=--sysroot=$sysroot -C link-arg=--ld-path=$lld"
export PKG_CONFIG_ALLOW_CROSS=1
export PKG_CONFIG_SYSROOT_DIR=$sysroot
export PKG_CONFIG_LIBDIR=$sysroot/usr/lib/pkgconfig:$sysroot/usr/share/pkgconfig

exec cargo build --target "$target" -p budprachachon-gpui "$@"
