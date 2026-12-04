#!/usr/bin/env bash
# Run in an MSYS2 MINGW64 shell after `cargo build --release`: puts Fireside, the mpv
# library and everything that library needs into one folder.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/dist/Fireside"
rm -rf "$OUT"
mkdir -p "$OUT/licenses"

cp "$ROOT/target/release/fireside.exe" "$OUT/"
cp /mingw64/bin/libmpv-2.dll "$OUT/"
# Everything libmpv pulls in from MSYS2; Windows' own libraries stay where they are.
ntldd -R /mingw64/bin/libmpv-2.dll | awk '$2 == "=>" {print $3}' | grep -i 'mingw64' | sort -u |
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
    pacman -Qoq "/mingw64/bin/$(basename "$dll")"
done | sort -u | while read -r package; do
    pacman -Q "$package" >>"$LIST"
    short="${package#mingw-w64-x86_64-}"
    pacman -Qlq "$package" | grep -E '/share/licenses/.+[^/]$' | while read -r file; do
        mkdir -p "$OUT/licenses/$short"
        cp "$file" "$OUT/licenses/$short/"
    done || true
done

echo "Collected $(ls "$OUT"/*.dll | wc -l) libraries into $OUT"
