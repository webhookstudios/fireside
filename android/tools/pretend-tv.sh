#!/bin/sh
# Runs the pretend TV (rust/examples/tv.rs) on a connected emulator, next to the app, because an
# emulator can't see the TVs on your own network. Then pick "Living Room" in Fireside.
# Usage: tools/pretend-tv.sh [seconds everything lasts]     Stop it with Ctrl+C.
set -eu
cd "$(dirname "$0")/../rust"
SDK="${ANDROID_HOME:-$HOME/Android/Sdk}"
NDK="${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* | sort -V | tail -1)}"
BIN="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
export AR_x86_64_linux_android="$BIN/llvm-ar" CC_x86_64_linux_android="$BIN/x86_64-linux-android26-clang"
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$CC_x86_64_linux_android"
cargo build -q --release --example tv --target x86_64-linux-android
adb -e push target/x86_64-linux-android/release/examples/tv /data/local/tmp/tv >/dev/null
exec adb -e shell -t "chmod 755 /data/local/tmp/tv && /data/local/tmp/tv ${1:-90}"
