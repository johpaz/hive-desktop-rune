#!/usr/bin/env bash
# Empaqueta la app para Linux como UN archivo: un AppImage que se descarga, se marca como ejecutable y se abre.
# Uso: packaging/linux/appimage.sh [carpeta-salida]
# Necesita: cargo y el sidecar hive-gateway-rust (HIVE_GATEWAY_BIN o el de crates.io, versión de GATEWAY_VERSION).
#
# No se empaquetan las bibliotecas del sistema (Wayland, Vulkan, ALSA, D-Bus): se usan las de la distribución, como en el
# .deb. Así el AppImage no arrastra controladores gráficos que no le corresponden. `packaging/linux/package.sh` sigue
# produciendo el .deb y el tar.gz para quien los quiera.
set -euo pipefail
cd "$(dirname "$0")/../.."
OUT="${1:-dist}"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
case "$(uname -m)" in
  x86_64) ARCH=x86_64; TOOL_SHA=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0; RT_SHA=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d ;;
  aarch64 | arm64) ARCH=aarch64; TOOL_SHA=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158; RT_SHA=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444 ;;
  *) echo "Arquitectura no soportada: $(uname -m)" >&2; exit 1 ;;
esac
RT_VERSION=20251108  # runtime del AppImage, fijado igual: appimagetool lo bajaría de la etiqueta móvil «continuous»
TOOL_VERSION=1.9.1   # fijada: ni la etiqueta móvil «continuous» ni una descarga sin comprobar
GATEWAY="${HIVE_GATEWAY_BIN:-$(scripts/fetch-gateway.sh)}"
[ -f "$GATEWAY" ] || { echo "No encuentro el sidecar: $GATEWAY (define HIVE_GATEWAY_BIN)" >&2; exit 1; }

# appimagetool, verificado.
TOOLS="${APPIMAGETOOL_DIR:-target/tools}"
TOOL="$TOOLS/appimagetool-$TOOL_VERSION-$ARCH.AppImage"
if [ ! -x "$TOOL" ]; then
  mkdir -p "$TOOLS"
  curl -fsSL --retry 5 --retry-delay 5 --retry-all-errors -o "$TOOL.part" "https://github.com/AppImage/appimagetool/releases/download/$TOOL_VERSION/appimagetool-$ARCH.AppImage"
  echo "$TOOL_SHA  $TOOL.part" | sha256sum -c - >/dev/null || { echo "appimagetool: la suma SHA-256 no coincide" >&2; rm -f "$TOOL.part"; exit 1; }
  chmod +x "$TOOL.part" && mv "$TOOL.part" "$TOOL"
fi

# Runtime del AppImage, verificado. Sin esto appimagetool lo descarga él mismo desde «continuous» y, si GitHub responde 504,
# la compilación entera falla (pasó en CI). Con reintentos y una versión fija, un fallo puntual de red no la rompe.
RUNTIME="$TOOLS/runtime-$RT_VERSION-$ARCH"
if [ ! -f "$RUNTIME" ]; then
  mkdir -p "$TOOLS"
  curl -fsSL --retry 5 --retry-delay 5 --retry-all-errors -o "$RUNTIME.part" "https://github.com/AppImage/type2-runtime/releases/download/$RT_VERSION/runtime-$ARCH"
  echo "$RT_SHA  $RUNTIME.part" | sha256sum -c - >/dev/null || { echo "runtime: la suma SHA-256 no coincide" >&2; rm -f "$RUNTIME.part"; exit 1; }
  mv "$RUNTIME.part" "$RUNTIME"
fi

cargo build --locked --release --bin hive-desktop-rune
APPDIR="$OUT/Hive_Agents.AppDir"
rm -rf "$APPDIR" && mkdir -p "$APPDIR/usr/bin" "$OUT"

# El sidecar debe estar junto al ejecutable (gateway.rs lo busca ahí; dentro del AppImage «junto» es usr/bin).
install -m755 target/release/hive-desktop-rune "$APPDIR/usr/bin/hive-desktop-rune"
install -m755 "$GATEWAY" "$APPDIR/usr/bin/hive-gateway-rust"
cp assets/logo.png "$APPDIR/hive-agents.png"
ln -s hive-agents.png "$APPDIR/.DirIcon"
cat > "$APPDIR/hive-agents.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Hive Agents
Comment=Cliente nativo de Hive (Rune)
Exec=hive-desktop-rune
Icon=hive-agents
Terminal=false
Categories=Network;
StartupWMClass=hive-agents
DESKTOP
cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/hive-desktop-rune" "$@"
RUN
chmod +x "$APPDIR/AppRun"
desktop-file-validate "$APPDIR/hive-agents.desktop" 2>/dev/null || true

FILE="$OUT/hive-agents-rune_${VERSION}_linux-${ARCH}.AppImage"
# APPIMAGE_EXTRACT_AND_RUN: los runners de CI no traen FUSE.
APPIMAGE_EXTRACT_AND_RUN=1 ARCH="$ARCH" "$TOOL" --no-appstream --runtime-file "$RUNTIME" "$APPDIR" "$FILE" >/dev/null
chmod +x "$FILE"
rm -rf "$APPDIR"
echo "Listo: $FILE"
