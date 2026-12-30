#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
ARCH="x86_64"
SIGNING_KEY="${SIGNING_KEY:-872DB0E66F79E46CE402B5911C8E022CBBD2AF93}"

DEB="dist/deoiindlp_${VERSION}_amd64.deb"
APPIMAGE="dist/deoiinDLP-${VERSION}-${ARCH}.AppImage"

for artifact in "$DEB" "$APPIMAGE"; do
    if [ ! -f "$artifact" ]; then
        echo "Falta el artefacto: $artifact" >&2
        exit 1
    fi
done

if ! gpg --list-secret-keys "$SIGNING_KEY" >/dev/null 2>&1; then
    echo "No se encontró la clave privada de firma: $SIGNING_KEY" >&2
    exit 1
fi

cd dist
sha256sum "$(basename "$DEB")" "$(basename "$APPIMAGE")" > SHA256SUMS

for file in SHA256SUMS "$(basename "$DEB")" "$(basename "$APPIMAGE")"; do
    gpg --batch --yes --armor --detach-sign \
        --local-user "$SIGNING_KEY" \
        --output "${file}.asc" "$file"
done

gpg --batch --yes --armor --export "$SIGNING_KEY" > deoiinDLP-release-key.asc

echo "Firmas creadas en dist/:"
echo "  SHA256SUMS"
echo "  SHA256SUMS.asc"
echo "  $(basename "$DEB").asc"
echo "  $(basename "$APPIMAGE").asc"
echo "  deoiinDLP-release-key.asc"
