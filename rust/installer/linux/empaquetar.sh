#!/usr/bin/env bash
# Crea salida/relieve-VERSION-linux-x86_64.tar.gz con el programa, el instalador,
# la licencia y el manual.
#
# Uso: ./empaquetar.sh [EJECUTABLE]    (por defecto, target/release/relieve)
set -euo pipefail

AQUI="$(cd "$(dirname "$0")" && pwd)"
RUST="$(cd "$AQUI/../.." && pwd)"
PROGRAMA="${1:-$RUST/target/release/relieve}"
NOMBRE="relieve-$(python3 "$RUST/installer/publicar.py" version)"
CARPETA="$(mktemp -d)"
trap 'rm -rf "$CARPETA"' EXIT

mkdir -p "$CARPETA/$NOMBRE" "$AQUI/salida"
install -m 755 "$PROGRAMA" "$CARPETA/$NOMBRE/relieve"
install -m 755 "$AQUI/instalar.sh" "$CARPETA/$NOMBRE/"
install -m 644 "$RUST/../LICENSE" "$RUST/../docs/manual-de-usuario.html" "$CARPETA/$NOMBRE/"
tar -C "$CARPETA" --owner=0 --group=0 -czf "$AQUI/salida/$NOMBRE-linux-x86_64.tar.gz" "$NOMBRE"
echo "$AQUI/salida/$NOMBRE-linux-x86_64.tar.gz"
