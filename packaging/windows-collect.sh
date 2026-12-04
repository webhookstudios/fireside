#!/usr/bin/env bash
# Run in an MSYS2 UCRT64 shell after `cargo build --release`: puts Fireside, the mpv
# library and everything that library needs into one folder.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/dist/Fireside"
rm -rf "$OUT"
mkdir -p "$OUT/licenses"

cp "$ROOT/target/release/fireside.exe" "$OUT/"
# MSYS2 names its own folder and package prefix for the shell in use.
BIN="${MINGW_PREFIX:?run this in an MSYS2 MinGW shell}/bin"
cp "$BIN/libmpv-2.dll" "$OUT/"
# Everything libmpv pulls in from MSYS2; Windows' own libraries stay where they are.
ntldd -R "$BIN/libmpv-2.dll" | awk '$2 == "=>" {print $3}' | grep -i "${MINGW_PREFIX#/}" | sort -u |
    while read -r dll; do cp -n "$(cygpath -u "$dll")" "$OUT/"; done

cp "$ROOT/LICENSE" "$OUT/licenses/Fireside-GPL.txt"
cp "$ROOT/app/assets/third-party.txt" "$OUT/licenses/rust-libraries.txt"

LIST="$OUT/licenses/bundled-libraries.txt"
{
    echo "The libraries beside fireside.exe come from the MSYS2 project. Their source code"
    echo "and build recipes, for exactly these versions, are at https://packages.msys2.org"
    echo
} >"$LIST"
for dll in "$OUT"/*.dll; do
    pacman -Qoq "$BIN/$(basename "$dll")"
done | sort -u | while read -r package; do
    pacman -Q "$package" >>"$LIST"
    short="${package#"${MINGW_PACKAGE_PREFIX}-"}"
    pacman -Qlq "$package" | grep -E '/share/licenses/.+[^/]$' | while read -r file; do
        mkdir -p "$OUT/licenses/$short"
        cp "$file" "$OUT/licenses/$short/"
    done || true
done

count="$(ls "$OUT"/*.dll | wc -l)"
# libmpv needs FFmpeg and friends; a handful would mean the search went wrong.
[ "$count" -gt 20 ] || { echo "only $count libraries were found"; exit 1; }
echo "Collected $count libraries into $OUT"
