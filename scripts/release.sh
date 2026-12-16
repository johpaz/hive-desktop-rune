#!/usr/bin/env bash
# Lanza una versión de la app: pones el número y el script deja TODO con ese número, crea el tag y lo empuja
# (lo que dispara .github/workflows/release.yml y publica los instaladores en el release de GitHub de este repo).
#
# Uso:  scripts/release.sh X.Y.Z [opciones]
#   -g X.Y.Z   versión del gateway (crates.io) que llevarán los instaladores; escribe GATEWAY_VERSION.
#              Se comprueba que esa versión esté publicada antes de tocar nada.
#   -n         ensayo: muestra qué cambiaría y deja todo como estaba (no commitea, no crea tag, no empuja)
#   -y         no pide confirmación antes de commitear y empujar
#   -m "texto" mensaje del commit (por defecto: "release vX.Y.Z")
#   --no-push  commitea y crea el tag en local, pero no empuja
#
# Con la versión X.Y.Z esto actualiza:
#   Cargo.toml y Cargo.lock                (única fuente de la versión de la app; el tag debe ser vX.Y.Z)
#   GATEWAY_VERSION                         (solo con -g)
#   README.md                               (la línea entre <!-- release:start --> y <!-- release:end -->)
#   CHANGELOG.md                            («## Sin publicar» pasa a «## X.Y.Z (fecha)» y queda uno nuevo vacío arriba;
#                                            esa sección es el texto del release de GitHub)
# y después: commit, tag anotado vX.Y.Z y push de la rama y del tag.
set -euo pipefail
cd "$(dirname "$0")/.."

v=""; gw=""; yes=0; dry=0; push=1; msg=""
while [ $# -gt 0 ]; do
  case "$1" in
    -y) yes=1 ;;
    -n) dry=1 ;;
    --no-push) push=0 ;;
    -g) shift; gw="${1:?falta la versión del gateway tras -g}"; gw="${gw#v}" ;;
    -m) shift; msg="${1:?falta el mensaje tras -m}" ;;
    -*) echo "opción desconocida: $1" >&2; exit 1 ;;
    *)  v="${1#v}" ;;
  esac
  shift
done
semver='^[0-9]+\.[0-9]+\.[0-9]+$'   # solo x.y.z: el MSI de Windows no admite prerelease
[[ "$v" =~ $semver ]] || { echo "uso: scripts/release.sh X.Y.Z [-g X.Y.Z] [-n] [-y] [-m mensaje] [--no-push]" >&2; exit 1; }
[ -z "$gw" ] || [[ "$gw" =~ $semver ]] || { echo "la versión del gateway debe ser X.Y.Z: $gw" >&2; exit 1; }
tag="v$v"
branch="$(git rev-parse --abbrev-ref HEAD)"
msg="${msg:-release $tag}"
today="$(date +%Y-%m-%d)"
current="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"

git rev-parse -q --verify "refs/tags/$tag" >/dev/null && { echo "el tag $tag ya existe en local" >&2; exit 1; }
git ls-remote --exit-code --tags origin "$tag" >/dev/null 2>&1 && { echo "el tag $tag ya existe en origin" >&2; exit 1; }
[ "$v" != "$current" ] || { echo "Cargo.toml ya está en $v: elige una versión nueva" >&2; exit 1; }
if [ -n "$gw" ]; then
  curl -fsS -m 20 -A "hive-release-script" -o /dev/null "https://crates.io/api/v1/crates/hive-gateway-rust/$gw" \
    || { echo "hive-gateway-rust $gw no está publicado en crates.io: publícalo antes (o no pases -g)" >&2; exit 1; }
fi

echo "Rama: $branch · versión: $current → $v${gw:+ · gateway: $gw}"
echo "Cambios pendientes que irán en el mismo commit:"; git status --short | sed 's/^/  /'

# Copias para poder deshacer (ensayo o fallo a medias).
backup="$(mktemp -d)"; files=(Cargo.toml Cargo.lock README.md CHANGELOG.md GATEWAY_VERSION)
for f in "${files[@]}"; do [ ! -f "$f" ] || cp "$f" "$backup/$f"; done
restore() { for f in "${files[@]}"; do [ ! -f "$backup/$f" ] || cp "$backup/$f" "$f"; done; }
trap 'rc=$?; [ $rc -eq 0 ] || { restore; echo "Algo falló: se restauraron Cargo.toml, Cargo.lock, README.md, CHANGELOG.md y GATEWAY_VERSION." >&2; }' EXIT

# 1. Cargo.toml y Cargo.lock alineado.
sed -i "0,/^version = \".*\"/s//version = \"$v\"/" Cargo.toml
cargo update --offline -w >/dev/null 2>&1 || cargo update -w >/dev/null
grep -q "^version = \"$v\"" Cargo.toml
grep -A1 '^name = "hive-desktop-rune"$' Cargo.lock | grep -q "version = \"$v\"" \
  || { echo "Cargo.lock no quedó en $v" >&2; exit 1; }

# 2. Gateway.
[ -z "$gw" ] || echo "$gw" > GATEWAY_VERSION
gwv="$(tr -d '[:space:]' < GATEWAY_VERSION)"

# 3. README: la línea de versión entre marcadores (se crea al final del primer párrafo si aún no está).
line="**Versión actual: v$v** · gateway \`hive-gateway-rust\` $gwv · [Descargas](https://github.com/johpaz/hive-desktop-rune/releases/tag/$tag)"
python3 - "$line" <<'PY'
import re, sys
line = sys.argv[1]
text = open('README.md', encoding='utf-8').read()
block = f"<!-- release:start -->\n{line}\n<!-- release:end -->"
if '<!-- release:start -->' in text:
    text = re.sub(r'<!-- release:start -->.*?<!-- release:end -->', lambda _: block, text, flags=re.S)
else:
    head, sep, rest = text.partition('\n\n')
    text = f"{head}\n\n{block}\n\n{rest}" if sep else f"{text}\n\n{block}\n"
open('README.md', 'w', encoding='utf-8').write(text)
PY

# 4. CHANGELOG: lo «Sin publicar» pasa a ser esta versión.
python3 - "$v" "$today" <<'PY'
import re, sys
v, today = sys.argv[1:3]
text = open('CHANGELOG.md', encoding='utf-8').read()
m = re.search(r'^## Sin publicar[ \t]*\n(.*?)(?=^## |\Z)', text, flags=re.S | re.M)
if not m or not m.group(1).strip():
    sys.exit('CHANGELOG.md: no hay nada bajo «## Sin publicar». Escribe qué cambia en esta versión antes de lanzarla.')
new = f"## Sin publicar\n\n## {v} ({today})\n{m.group(1).rstrip()}\n\n"
open('CHANGELOG.md', 'w', encoding='utf-8').write(text[:m.start()] + new + text[m.end():])
PY

echo; echo "Cambios del lanzamiento:"; git --no-pager diff --stat -- "${files[@]}" | sed 's/^/  /'
if [ "$dry" -eq 1 ]; then
  git --no-pager diff -U0 -- "${files[@]}" | grep -E '^[+-]' | grep -vE '^(\+\+\+|---)' | head -40
  restore; echo; echo "Ensayo: todo quedó como estaba. Sin -n se commitearía, se crearía $tag y se empujaría."; exit 0
fi
if [ "$yes" -ne 1 ]; then
  what="se crea $tag"; [ "$push" -ne 1 ] || what="$what y se empuja (publica los instaladores)"
  read -r -p "Se commitea todo lo de arriba, $what. ¿Seguir? [s/N] " ok
  [[ "$ok" =~ ^[sSyY]$ ]] || { restore; echo "Cancelado: nada cambió."; exit 1; }
fi

# 5. Commit, tag anotado y push.
git add -A
git diff --cached --quiet || git commit -m "$msg"
git tag -a "$tag" -m "release $tag"
if [ "$push" -eq 1 ]; then
  git push origin "$branch" "$tag"
  echo "Publicado $tag. Sigue el workflow en la pestaña Actions del repo."
else
  echo "Listo en local. Para publicar: git push origin $branch $tag"
fi
