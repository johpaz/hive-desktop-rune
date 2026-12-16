#!/usr/bin/env bash
# Empaqueta la app para Windows (se ejecuta con Git Bash en el runner): instalador .exe (NSIS), instalador .msi (WiX v5) y paquete .msix (Hive.Agents_x64.msix).
# Uso: packaging/windows/package.sh <carpeta-salida>
# Necesita: HIVE_GATEWAY_BIN (hive-gateway-rust.exe), cargo, makensis, wix (`dotnet tool install --global wix --version 5.0.2`)
# python (para generar el .ico) y pwsh con el Windows SDK (makeappx) para el .msix.
set -euo pipefail
cd "$(dirname "$0")/../.."
OUT="${1:-dist}"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
[ -f "${HIVE_GATEWAY_BIN:-}" ] || { echo "Define HIVE_GATEWAY_BIN con hive-gateway-rust.exe" >&2; exit 1; }

cargo build --locked --release --bin hive-desktop-rune
STAGE="$OUT/stage"; rm -rf "$STAGE" && mkdir -p "$STAGE"
cp target/release/hive-desktop-rune.exe "$STAGE/"
cp "$HIVE_GATEWAY_BIN" "$STAGE/hive-gateway-rust.exe"
# .ico a partir del PNG (un .ico admite PNG embebido).
python - "$STAGE/hive-agents.ico" <<'PY'
import struct, sys
png = open('assets/logo.png', 'rb').read()
w, h = struct.unpack('>II', png[16:24])
w, h = (0 if w >= 256 else w), (0 if h >= 256 else h)
open(sys.argv[1], 'wb').write(struct.pack('<HHH', 0, 1, 1) + struct.pack('<BBBBHHII', w, h, 0, 0, 1, 32, len(png), 22) + png)
PY

abs() { cygpath -w "$(realpath "$1")" 2>/dev/null || realpath "$1"; }
# -D y no /D: Git Bash convertiría un argumento que empieza por «/» en una ruta de Windows.
makensis -V2 "-DVERSION=$VERSION" "-DSTAGE=$(abs "$STAGE")" "-DOUT=$(abs "$OUT")\\hive-agents-rune_${VERSION}_windows-x64-setup.exe" "$(abs packaging/windows/installer.nsi)"

# MSI: la versión debe ser numérica (x.y.z); una prerelease como 0.1.0-rc1 no cabe en el formato de Windows Installer.
case "$VERSION" in *[!0-9.]*) echo "La versión $VERSION no es numérica: el MSI no la admite" >&2; exit 1 ;; esac
wix build -arch x64 -d "Version=$VERSION" -d "Stage=$(abs "$STAGE")" \
  -o "$(abs "$OUT")\\hive-agents-rune_${VERSION}_windows-x64.msi" "$(abs packaging/windows/hive-agents.wxs)"

# MSIX: sin firmar salvo que haya MSIX_SIGN_PFX_BASE64 (ver packaging/windows/msix/build-msix.ps1).
pwsh -NoProfile -File "$(abs packaging/windows/msix/build-msix.ps1)" -Version "$VERSION" -StageDir "$(abs "$STAGE")" -OutDir "$(abs "$OUT")"

rm -rf "$STAGE" "$OUT"/*.wixpdb
echo "Listo en $OUT:"; ls -1 "$OUT"
