#!/usr/bin/env bash
# Builds dist/Fireside.app and a .dmg on a Mac: one app for Apple and Intel processors.
# Needs micromamba (to fetch the mpv library from conda-forge) and Rust with both Mac
# targets. The app is signed only for itself, so macOS asks before first opening it.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
APP="$ROOT/dist/Fireside.app"
CONDA="$ROOT/target/conda"

# The mpv library and everything under it, for each processor.
rm -rf "$CONDA/arm64" "$CONDA/x86_64"
for pair in arm64:osx-arm64 x86_64:osx-64; do
    micromamba create --yes --quiet --root-prefix "$CONDA/root" --prefix "$CONDA/${pair%%:*}" \
        --platform "${pair##*:}" --channel conda-forge --override-channels mpv
done

for target in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build --release -p fireside --target "$target"
done
rm -rf "$ROOT/dist"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/licenses"
lipo -create -output "$APP/Contents/MacOS/fireside" \
    target/aarch64-apple-darwin/release/fireside target/x86_64-apple-darwin/release/fireside
cp LICENSE "$APP/Contents/Resources/licenses/Fireside-GPL.txt"
cp app/assets/third-party.txt "$APP/Contents/Resources/licenses/rust-libraries.txt"

ICONS="$(mktemp -d)/fireside.iconset"
mkdir -p "$ICONS"
for size in 16 32 128 256 512; do
    sips -z $size $size data/icon-1024.png --out "$ICONS/icon_${size}x${size}.png" >/dev/null
    sips -z $((size * 2)) $((size * 2)) data/icon-1024.png --out "$ICONS/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONS" -o "$APP/Contents/Resources/fireside.icns"

python3 packaging/macos_bundle.py "$APP" "arm64=$CONDA/arm64" "x86_64=$CONDA/x86_64"

# The newest macOS any part of the app insists on is what the whole app needs.
NEEDS="$(for part in "$APP/Contents/MacOS/fireside" "$APP/Contents/Frameworks/"*.dylib; do
    # Newer files say "minos"; older Intel ones carry a "version" of their own kind.
    otool -arch all -l "$part" | awk '
        $1 == "cmd" {kind = $2}
        kind == "LC_BUILD_VERSION" && $1 == "minos" {print $2}
        kind == "LC_VERSION_MIN_MACOSX" && $1 == "version" {print $2}'
done | sort -t. -k1,1n -k2,2n | tail -1)"
[ -n "$NEEDS" ] || { echo "couldn't read which macOS the app needs"; exit 1; }
cat >"$APP/Contents/Info.plist" <<EOT
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Fireside</string>
  <key>CFBundleDisplayName</key><string>Fireside</string>
  <key>CFBundleIdentifier</key><string>io.github.webhookstudios.Fireside</string>
  <key>CFBundleExecutable</key><string>fireside</string>
  <key>CFBundleIconFile</key><string>fireside</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION%%-*}</string>
  <key>CFBundleVersion</key><string>${VERSION%%-*}</string>
  <key>LSMinimumSystemVersion</key><string>$NEEDS</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.video</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key><string>Video, music or playlist</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>LSItemContentTypes</key>
      <array>
        <string>public.movie</string>
        <string>public.audio</string>
        <string>public.m3u-playlist</string>
      </array>
    </dict>
    <dict>
      <key>CFBundleTypeName</key><string>Other media</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>CFBundleTypeExtensions</key>
      <array>
        <string>mkv</string><string>webm</string><string>mka</string><string>ogv</string>
        <string>ogg</string><string>oga</string><string>opus</string><string>flac</string>
        <string>wmv</string><string>wma</string><string>flv</string><string>ts</string>
        <string>m2ts</string><string>ape</string><string>wv</string><string>pls</string>
        <string>m3u8</string>
      </array>
    </dict>
  </array>
  <key>NSLocalNetworkUsageDescription</key><string>Fireside looks for TVs and speakers on your network when you cast.</string>
  <key>NSBonjourServices</key><array><string>_googlecast._tcp</string></array>
</dict></plist>
EOT

codesign --force --sign - "$APP"

DISK="$(mktemp -d)"
cp -R "$APP" "$DISK/"
ln -s /Applications "$DISK/Applications"
hdiutil create -volname Fireside -srcfolder "$DISK" -ov -format UDZO \
    "$ROOT/dist/Fireside-$VERSION-macos-universal.dmg" >/dev/null
echo "Built dist/Fireside-$VERSION-macos-universal.dmg (needs macOS $NEEDS or newer, any processor)"
