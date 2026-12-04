#!/bin/sh
# Builds dist/fireside_<version>_<arch>.deb. Opening that file installs Fireside and
# everything it needs, including the mpv library, with no terminal. It upgrades the
# earlier (1.x) Fireside package.
set -e
umask 022

ROOT="$(cd "$(dirname "$0")" && pwd)"
APP_ID=io.github.webhookstudios.Fireside
PKG=fireside
# 2.0.0-alpha.1 becomes 2.0.0~alpha.1, which sorts before the finished 2.0.0.
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1 | tr - '~')"
ARCH="$(dpkg --print-architecture)"

python3 "$ROOT/tools/licenses.py"
(cd "$ROOT" && cargo build --release -p fireside)
BINARY="$ROOT/target/release/fireside"
# The oldest C library the program will run with.
GLIBC="$(objdump -T "$BINARY" | grep -o 'GLIBC_[0-9.]*' | cut -d_ -f2 | sort -uV | tail -1)"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
chmod 755 "$STAGE"
install -d "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" \
    "$STAGE/usr/share/icons/hicolor/scalable/apps" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BINARY" "$STAGE/usr/bin/$PKG"
install -m 644 "$ROOT/data/$APP_ID.desktop" "$STAGE/usr/share/applications/"
install -m 644 "$ROOT/data/$APP_ID.svg" "$STAGE/usr/share/icons/hicolor/scalable/apps/"
install -m 644 "$ROOT/app/assets/third-party.txt" "$STAGE/usr/share/doc/$PKG/third-party.txt"

cat > "$STAGE/usr/share/doc/$PKG/copyright" <<EOT
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: Fireside
Source: https://github.com/webhookstudios/fireside

Files: *
Copyright: $(date +%Y) webhookstudios
License: GPL-2+
 On Debian systems, the full text of the GNU General Public License
 version 2 can be found in /usr/share/common-licenses/GPL-2.

Files: fonts built into the program
Copyright: 2023 The Young Serif Project Authors; 2015 The Public Sans Project Authors
License: OFL-1.1
 SIL Open Font License, Version 1.1: https://openfontlicense.org
EOT
chmod 644 "$STAGE/usr/share/doc/$PKG/copyright"

# The window and graphics libraries are opened while running, so they're listed by hand.
cat > "$STAGE/DEBIAN/control" <<EOT
Package: $PKG
Version: $VERSION
Architecture: $ARCH
Maintainer: webhookstudios <354619278+webhookstudios@users.noreply.github.com>
Installed-Size: $(du -sk "$STAGE/usr" | cut -f1)
Depends: libc6 (>= $GLIBC), libgcc-s1, libmpv2, libegl1, libgl1, libwayland-client0, libwayland-cursor0, libwayland-egl1, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxrandr2
Recommends: xdg-desktop-portal, xdg-desktop-portal-gnome | xdg-desktop-portal-gtk | xdg-desktop-portal-kde
Conflicts: fireside-next
Replaces: fireside-next
Section: video
Priority: optional
Homepage: https://webhookstudioapps.netlify.app
Description: Media player for videos, music and streams
 Plays videos, music, streams and your own live TV channel lists, with a
 library of video thumbnails, albums and artists.
 .
 Part of the Sedge family of webhookstudios apps.
EOT

mkdir -p "$ROOT/dist"
OUT="$ROOT/dist/${PKG}_${VERSION}_${ARCH}.deb"
dpkg-deb --root-owner-group --build "$STAGE" "$OUT" >/dev/null
echo "Built $OUT"
