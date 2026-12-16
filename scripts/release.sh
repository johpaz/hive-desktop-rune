#!/usr/bin/env bash
# Lanza una versión de la app: pones el número y el script deja TODO con ese número, crea el tag y lo empuja
# (lo que dispara .github/workflows/release.yml y publica los instaladores en el release de GitHub de este repo).
#
# Uso:  scripts/release.sh X.Y.Z [opciones]
#   -n         ensayo: muestra qué cambiaría y deja todo como estaba (no commitea, no crea tag, no empuja)
#   -y         no pide confirmación antes de commitear y empujar
#   -m "texto" mensaje del commit (por defecto: "release vX.Y.Z")
#   --no-push  commitea y crea el tag en local, pero no empuja
#
# El gateway (hive-gateway-rust) es una dependencia de la app: este script NO lo toca. Su versión vive en GATEWAY_VERSION y
# se cambia a mano, con su propio commit, cuando se quiere llevar otra.
#
# Con la versión X.Y.Z esto actualiza:
#   Cargo.toml y Cargo.lock                (única fuente de la versión de la app; el tag debe ser vX.Y.Z)
#   README.md                               (la línea entre <!-- release:start --> y <!-- release:end -->)
#   CHANGELOG.md                            («## Sin publicar» pasa a «## X.Y.Z (fecha)» y queda uno nuevo vacío arriba;
#                                            esa sección es el texto del release de GitHub)
# y después: commit, tag anotado vX.Y.Z y push de la rama y del tag.
set -euo pipefail
cd "$(dirname "$0")/.."

v=""; yes=0; dry=0; push=1; msg=""
while [ $# -gt 0 ]; do
  case "$1" in
    -y) yes=1 ;;
    -n) dry=1 ;;
    --no-push) push=0 ;;
    -m) shift; msg="${1:?falta el mensaje tras -m}" ;;
    -*) echo "opción desconocida: $1" >&2; exit 1 ;;
    *)  v="${1#v}" ;;
  esac
  shift
done
semver='^[0-9]+\.[0-9]+\.[0-9]+$'   # solo x.y.z: el MSI de Windows no admite prerelease
[[ "$v" =~ $semver ]] || { echo "uso: scripts/release.sh X.Y.Z [-n] [-y] [-m mensaje] [--no-push]" >&2; exit 1; }
tag="v$v"
branch="$(git rev-parse --abbrev-ref HEAD)"
msg="${msg:-release $tag}"
today="$(date +%Y-%m-%d)"
current="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"

git rev-parse -q --verify "refs/tags/$tag" >/dev/null && { echo "el tag $tag ya existe en local" >&2; exit 1; }
git ls-remote --exit-code --tags origin "$tag" >/dev/null 2>&1 && { echo "el tag $tag ya existe en origin" >&2; exit 1; }
[ "$v" != "$current" ] || { echo "Cargo.toml ya está en $v: elige una versión nueva" >&2; exit 1; }
# Una versión nueva siempre es mayor que la actual (Cargo.toml es la fuente de verdad): bajarla rompe las actualizaciones.
[ "$(printf '%s\n' "$current" "$v" | sort -V | tail -1)" = "$v" ] \
  || { echo "La versión $v no es mayor que la actual ($current): elige una posterior a $current" >&2; exit 1; }
# Una etiqueta suelta con un número mayor (por ejemplo una que se creó por error) no bloquea, pero se avisa.
higher="$(git tag --list 'v[0-9]*' | sed 's/^v//' | sort -V | tail -1)"
if [ -n "$higher" ] && [ "$(printf '%s\n' "$higher" "$v" | sort -V | tail -1)" != "$v" ]; then
  echo "Aviso: existe la etiqueta v$higher, mayor que $v. No se usa para decidir la versión; si es un error, bórrala (git tag -d v$higher y, si está en origin, git push origin --delete v$higher)." >&2
fi

echo "Rama: $branch · versión: $current → $v"
echo "Cambios pendientes que irán en el mismo commit:"; git status --short | sed 's/^/  /'

files=(Cargo.toml Cargo.lock README.md CHANGELOG.md)
ROOT="$PWD"
if [ "$dry" -eq 1 ]; then
  # Ensayo: todo ocurre en una copia temporal. Tu carpeta no se toca, así que cortarlo a la mitad no deja nada cambiado.
  work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT
  for f in "${files[@]}" GATEWAY_VERSION; do cp "$f" "$work/$f"; done
  cd "$work"
  restore() { :; }
else
  # Copias para poder deshacer si algo falla a medias (también al cortarlo con Ctrl+C).
  backup="$(mktemp -d)"
  for f in "${files[@]}"; do [ ! -f "$f" ] || cp "$f" "$backup/$f"; done
  restore() { for f in "${files[@]}"; do [ ! -f "$backup/$f" ] || cp "$backup/$f" "$f"; done; }
  trap 'rc=$?; [ $rc -eq 0 ] || { restore; echo "Algo falló: se restauraron Cargo.toml, Cargo.lock, README.md y CHANGELOG.md." >&2; }' EXIT
  trap 'exit 130' INT TERM
fi

# 1. Cargo.toml y Cargo.lock alineado.
sed -i "0,/^version = \".*\"/s//version = \"$v\"/" Cargo.toml
if [ "$dry" -eq 1 ]; then   # sin cargo: en la copia solo se reescribe la línea de versión del lock
  sed -i "/^name = \"hive-desktop-rune\"\$/{n;s/^version = \".*\"/version = \"$v\"/}" Cargo.lock
else
  cargo update --offline -w >/dev/null 2>&1 || cargo update -w >/dev/null
fi
grep -q "^version = \"$v\"" Cargo.toml
grep -A1 '^name = "hive-desktop-rune"$' Cargo.lock | grep -q "version = \"$v\"" \
  || { echo "Cargo.lock no quedó en $v" >&2; exit 1; }

# 2. El gateway solo se LEE (para mostrarlo en el README): no se modifica.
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

echo; echo "Cambios del lanzamiento:"
if [ "$dry" -eq 1 ]; then
  for f in "${files[@]}"; do diff -U0 "$ROOT/$f" "$f" | grep -E '^[+-]' | grep -vE '^(\+\+\+|---)' | sed "s|^|  $f: |" | head -12 || true; done
  echo; echo "Ensayo: tu carpeta no cambió. Sin -n se commitearía, se crearía $tag y se empujaría."; exit 0
fi
git --no-pager diff --stat -- "${files[@]}" | sed 's/^/  /'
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
