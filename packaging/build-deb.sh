#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
ARCH="amd64"
DESKTOP_NAME="io.github.rodalvis_sys.DeoiinDLP.desktop"

cargo build --release

if ldd target/release/deoiindlp 2>&1 | grep -q 'not found'; then
    echo "Error: el binario tiene bibliotecas compartidas sin resolver:" >&2
    ldd target/release/deoiindlp >&2
    exit 1
fi

ARIA2C="${ARIA2C:-}"
if [ -z "$ARIA2C" ]; then
    for candidate in \
        "$ROOT/bin/aria2c" \
        "$(command -v aria2c 2>/dev/null || true)" \
        /var/lib/flatpak/app/org.nickvision.tubeconverter/*/active/files/bin/aria2c; do
        if [ -n "$candidate" ] && [ -x "$candidate" ]; then
            ARIA2C="$candidate"
            break
        fi
    done
fi
if [ -n "$ARIA2C" ] && ldd "$ARIA2C" 2>/dev/null | grep -q 'not found'; then
    echo "Aviso: $ARIA2C tiene bibliotecas compartidas sin resolver; no se empaquetará." >&2
    ARIA2C=""
fi
if [ -z "$ARIA2C" ]; then
    echo "Aviso: no se encontró aria2c; el paquete se construirá sin él." >&2
fi

STAGE="$ROOT/dist/deb-root"
OUT="$ROOT/dist/deoiindlp_${VERSION}_${ARCH}.deb"
rm -rf "$STAGE"
mkdir -p "$STAGE/DEBIAN" \
    "$STAGE/usr/bin" \
    "$STAGE/usr/lib/deoiindlp" \
    "$STAGE/usr/share/applications"

install -m755 target/release/deoiindlp "$STAGE/usr/bin/deoiindlp"
if [ -n "$ARIA2C" ]; then
    install -m755 "$ARIA2C" "$STAGE/usr/lib/deoiindlp/aria2c"
fi
install -m644 "packaging/$DESKTOP_NAME" "$STAGE/usr/share/applications/$DESKTOP_NAME"

for size in 16 32 48 64 128 256 512 1024; do
    dir="$STAGE/usr/share/icons/hicolor/${size}x${size}/apps"
    mkdir -p "$dir"
    install -m644 "assets/icons/${size}x${size}/apps/deoiindlp.png" "$dir/deoiindlp.png"
done

INSTALLED_SIZE="$(du -sk "$STAGE/usr" | cut -f1)"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: deoiindlp
Version: ${VERSION}
Section: video
Priority: optional
Architecture: ${ARCH}
Depends: libc6 (>= 2.39), libgtk-4-1 (>= 4.10), libsqlite3-0, ffmpeg, yt-dlp, ca-certificates, python3-mutagen, python3-secretstorage, xdg-utils
Recommends: aria2, nodejs
Installed-Size: ${INSTALLED_SIZE}
Maintainer: Rodalvis <rodalvis-sys@users.noreply.github.com>
Homepage: https://github.com/rodalvis-sys/deoiinDLP
Description: Descargador de video y audio con yt-dlp
 Interfaz gráfica GTK4 en Rust para yt-dlp con cola de descargas,
 historial en SQLite, cookies desde archivo o navegador, subtítulos,
 metadatos incrustados, miniatura y descarga acelerada con aria2c.
EOF

cat > "$STAGE/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
fi
EOF
cat > "$STAGE/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
fi
EOF
chmod 755 "$STAGE/DEBIAN/postinst" "$STAGE/DEBIAN/postrm"

dpkg-deb --build --root-owner-group "$STAGE" "$OUT"
echo "Paquete creado: $OUT"
