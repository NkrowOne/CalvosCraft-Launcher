#!/usr/bin/env bash
# Uso: scripts/empaquetar-novedades.sh v1.4.0 interfaz.zip
# Guarda la interfaz ya compilada (dist), sin los archivos que el programa de esa versión ya lleva dentro.
set -euo pipefail
etiqueta=$1
salida=$(realpath -m "$2")
cd "$(dirname "$0")/.."
carpeta=$(mktemp -d)
trap 'rm -rf "$carpeta"' EXIT
cp -r dist/. "$carpeta"
while IFS= read -r -d '' archivo; do
  if git cat-file -e "$etiqueta:public/$archivo" 2> /dev/null && git show "$etiqueta:public/$archivo" | cmp --silent - "dist/$archivo"; then
    rm "$carpeta/$archivo"
  fi
done < <(cd dist && find . -type f -printf '%P\0')
test -f "$carpeta/index.html"
rm -f "$salida"
(cd "$carpeta" && zip --quiet --recurse-paths -X "$salida" .)
