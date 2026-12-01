#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:?Usage: build-deb.sh <version> <binary-path> <out-dir>}"
BINARY="${2:?Usage: build-deb.sh <version> <binary-path> <out-dir>}"
OUT_DIR="${3:?Usage: build-deb.sh <version> <binary-path> <out-dir>}"

ARCH="$(dpkg --print-architecture 2>/dev/null || echo amd64)"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
chmod 0755 "$STAGE"

mkdir -p \
  "$STAGE/DEBIAN" \
  "$STAGE/usr/bin" \
  "$STAGE/usr/share/applications" \
  "$STAGE/usr/share/doc/dictator"

install -m 0755 "$BINARY" "$STAGE/usr/bin/dictator"
install -m 0644 packaging/linux/dictator.desktop "$STAGE/usr/share/applications/io.github.dictator.desktop.desktop"
install -m 0644 LICENSE "$STAGE/usr/share/doc/dictator/copyright"

for SIZE in 16 24 32 48 64 128 256 512; do
  ICON_SRC="packaging/linux/icons/hicolor/${SIZE}x${SIZE}/apps/dictator.png"
  if [[ -f "$ICON_SRC" ]]; then
    mkdir -p "$STAGE/usr/share/icons/hicolor/${SIZE}x${SIZE}/apps"
    install -m 0644 "$ICON_SRC" "$STAGE/usr/share/icons/hicolor/${SIZE}x${SIZE}/apps/io.github.dictator.desktop.png"
  fi
done

install -m 0755 packaging/linux/refresh-desktop.sh "$STAGE/DEBIAN/postinst"
install -m 0755 packaging/linux/refresh-desktop.sh "$STAGE/DEBIAN/postrm"

cat > "$STAGE/DEBIAN/control" <<EOF
Package: dictator
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Maintainer: Furqan Ahmad Rao <iamfurqanahmadrao@gmail.com>
Homepage: https://github.com/furqanahmadrao/dictator
Depends: libc6 (>= 2.36), libgcc-s1, libstdc++6 (>= 12), libasound2t64 | libasound2, libssl3t64 | libssl3, libvulkan1, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libxcb1, libxcursor1, libxi6, libwayland-client0
Recommends: mesa-vulkan-drivers, wl-clipboard, wtype, xdg-utils
Description: Fast cross-platform remote-only voice dictation desktop app
 Lightweight native desktop app for voice dictation via OpenAI-compatible
 speech-to-text APIs (Groq, OpenAI, or custom endpoints) with a GPU voice
 HUD, customizable hotkeys, audio feedback, and searchable history.
EOF

mkdir -p "$OUT_DIR"
dpkg-deb --build --root-owner-group "$STAGE" "$OUT_DIR/dictator-linux-${ARCH}.deb"
