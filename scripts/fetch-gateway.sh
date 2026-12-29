#!/usr/bin/env bash
# Instala el sidecar hive-gateway-rust desde crates.io, en la versión fijada en GATEWAY_VERSION.
# Uso: scripts/fetch-gateway.sh   (imprime la ruta del binario en stdout)
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION="$(tr -d '[:space:]' < GATEWAY_VERSION)"
ROOT="target/gateway"
EXT=""; case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) EXT=".exe" ;; esac
BIN="$ROOT/bin/hive-gateway-rust$EXT"
if [ -x "$BIN" ] && grep -q "\"hive-gateway-rust $VERSION " "$ROOT/.crates2.json" 2>/dev/null; then
  echo "hive-gateway-rust $VERSION ya instalado" >&2
else
  # `whatsapp-qr` va apagada por defecto en el crate hasta la 0.1.11: la app la necesita para vincular WhatsApp por QR.
  cargo install hive-gateway-rust --version "=$VERSION" --locked --features whatsapp-qr --root "$ROOT" >&2
fi
echo "$PWD/$BIN"
