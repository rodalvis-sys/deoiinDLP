#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
ARCH="x86_64"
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

APPDIR="$ROOT/dist/deoiinDLP.AppDir"
OUT="$ROOT/dist/deoiinDLP-${VERSION}-${ARCH}.AppImage"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" \
    "$APPDIR/usr/lib/deoiindlp" \
    "$APPDIR/usr/share/applications" \
    "$APPDIR/usr/share/icons/hicolor"

install -m755 target/release/deoiindlp "$APPDIR/usr/bin/deoiindlp"
if [ -n "$ARIA2C" ] && ldd "$ARIA2C" 2>/dev/null | grep -q 'not found'; then
    echo "Aviso: $ARIA2C tiene bibliotecas compartidas sin resolver; no se empaquetará." >&2
    ARIA2C=""
fi
if [ -n "$ARIA2C" ]; then
    install -m755 "$ARIA2C" "$APPDIR/usr/lib/deoiindlp/aria2c"
else
    echo "Aviso: no se encontró aria2c; la AppImage se construirá sin él." >&2
fi

SQLITE_LIB="$(ldconfig -p 2>/dev/null | awk '/libsqlite3\.so\.0 / && /x86-64/ && !found {print $NF; found=1}')"
if [ -n "$SQLITE_LIB" ] && [ -f "$SQLITE_LIB" ]; then
    install -D -m644 "$SQLITE_LIB" "$APPDIR/usr/lib/libsqlite3.so.0"
fi
install -m644 "packaging/$DESKTOP_NAME" "$APPDIR/$DESKTOP_NAME"
install -m644 "packaging/$DESKTOP_NAME" "$APPDIR/usr/share/applications/$DESKTOP_NAME"

for size in 16 32 48 64 128 256 512 1024; do
    dir="$APPDIR/usr/share/icons/hicolor/${size}x${size}/apps"
    mkdir -p "$dir"
    install -m644 "assets/icons/${size}x${size}/apps/deoiindlp.png" "$dir/deoiindlp.png"
done
install -m644 "assets/icons/512x512/apps/deoiindlp.png" "$APPDIR/deoiindlp.png"
ln -sf deoiindlp.png "$APPDIR/.DirIcon"

cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export PATH="$HERE/usr/lib/deoiindlp:$HERE/usr/bin:$PATH"
export XDG_DATA_DIRS="$HERE/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
export LD_LIBRARY_PATH="$HERE/usr/lib:${LD_LIBRARY_PATH:-}"
MISSING_LIBS="$(ldd "$HERE/usr/bin/deoiindlp" 2>/dev/null | grep 'not found' || true)"
if [ -n "$MISSING_LIBS" ]; then
    echo "Faltan bibliotecas del sistema para deoiinDLP (se requiere GTK 4.10+):" >&2
    echo "$MISSING_LIBS" >&2
    if command -v zenity >/dev/null 2>&1; then
        zenity --error --title="deoiinDLP" --text="Faltan bibliotecas del sistema para deoiinDLP (se requiere GTK 4.10+):\n$MISSING_LIBS" >/dev/null 2>&1 || true
    fi
    exit 1
fi
exec "$HERE/usr/bin/deoiindlp" "$@"
EOF
chmod 755 "$APPDIR/AppRun"

APPIMAGETOOL="${APPIMAGETOOL:-}"
if [ -z "$APPIMAGETOOL" ]; then
    for candidate in \
        "$ROOT/tools/appimagetool-x86_64.AppImage" \
        "/tmp/opencode/appimagetool-x86_64.AppImage"; do
        if [ -x "$candidate" ]; then
            APPIMAGETOOL="$candidate"
            break
        fi
    done
fi
if [ -z "$APPIMAGETOOL" ]; then
    mkdir -p /tmp/opencode
    APPIMAGETOOL="/tmp/opencode/appimagetool-x86_64.AppImage"
    echo "Descargando appimagetool..."
    curl -fL --retry 3 -o "$APPIMAGETOOL" \
        "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
    chmod +x "$APPIMAGETOOL"
fi

ARCH="$ARCH" APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGETOOL" "$APPDIR" "$OUT"
echo "AppImage creada: $OUT"
