#!/usr/bin/env bash
# Builds dist/Fireside.app and a .dmg on a Mac. Needs Homebrew's mpv (to copy from) and
# Rust. The app is signed only for itself, so macOS asks before first opening it.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
APP="$ROOT/dist/Fireside.app"
ARCH="$(uname -m)"

cargo build --release -p fireside
rm -rf "$ROOT/dist"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/licenses"
cp target/release/fireside "$APP/Contents/MacOS/"
cp LICENSE "$APP/Contents/Resources/licenses/Fireside-GPL.txt"
cp app/assets/third-party.txt "$APP/Contents/Resources/licenses/rust-libraries.txt"

ICONS="$(mktemp -d)/fireside.iconset"
mkdir -p "$ICONS"
for size in 16 32 128 256 512; do
    sips -z $size $size data/icon-1024.png --out "$ICONS/icon_${size}x${size}.png" >/dev/null
    sips -z $((size * 2)) $((size * 2)) data/icon-1024.png --out "$ICONS/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONS" -o "$APP/Contents/Resources/fireside.icns"

python3 packaging/macos_bundle.py "$APP" "$(brew --prefix mpv)/lib/libmpv.2.dylib"

# The newest macOS any part of the app insists on is what the whole app needs.
NEEDS="$(for part in "$APP/Contents/MacOS/fireside" "$APP/Contents/Frameworks/"*.dylib; do
    otool -l "$part" | awk '$1 == "cmd" {build = ($2 == "LC_BUILD_VERSION")} build && $1 == "minos" {print $2}'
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
  <key>NSLocalNetworkUsageDescription</key><string>Fireside looks for TVs and speakers on your network when you cast.</string>
  <key>NSBonjourServices</key><array><string>_googlecast._tcp</string></array>
</dict></plist>
EOT

codesign --force --sign - "$APP"

DISK="$(mktemp -d)"
cp -R "$APP" "$DISK/"
ln -s /Applications "$DISK/Applications"
hdiutil create -volname Fireside -srcfolder "$DISK" -ov -format UDZO \
    "$ROOT/dist/Fireside-$VERSION-macos-$ARCH.dmg" >/dev/null
echo "Built dist/Fireside-$VERSION-macos-$ARCH.dmg (needs macOS $NEEDS or newer)"
