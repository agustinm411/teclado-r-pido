#!/usr/bin/env python3
"""Prepara lo que se publica con cada versión. Lo usa publicar.yml.

    publicar.py version                      versión de Cargo.toml
    publicar.py novedades                    sus novedades, según CHANGELOG.md
    publicar.py manifiesto WINDOWS LINUX     actualizacion.json con ambos archivos
"""

import hashlib
import json
import re
import sys
from pathlib import Path

RUST = Path(__file__).resolve().parents[1]


def version():
    return re.search(r'^version = "(\d+\.\d+\.\d+)"$', (RUST / "Cargo.toml").read_text("utf-8"), re.M)[1]


def novedades():
    texto = (RUST.parent / "CHANGELOG.md").read_text("utf-8")
    seccion = re.search(rf"^## {re.escape(version())} .*?\n(.*?)(?=^## |\Z)", texto, re.M | re.S)
    if not seccion or not seccion[1].strip():
        sys.exit(f"CHANGELOG.md no tiene novedades de la versión {version()}.")
    return seccion[1].strip()


def para_leer(markdown):
    """Sin marcas de Markdown ni líneas cortadas: lo lee la voz."""
    texto = re.sub(r"\n+### (.*)\n+", r"\n\n\1:\n", "\n" + markdown)
    texto = re.sub(r"\n {2,}", " ", texto)
    return re.sub(r"[`*]", "", texto).strip()


def archivo(ruta):
    datos = Path(ruta).read_bytes()
    return {"nombre": Path(ruta).name, "bytes": len(datos), "sha256": hashlib.sha256(datos).hexdigest()}


def manifiesto(windows, linux):
    return json.dumps(
        {
            "formato": "relieve-actualizacion",
            "version": version(),
            "novedades": para_leer(novedades()),
            "archivos": {"windows-x86_64": archivo(windows), "linux-x86_64": archivo(linux)},
        },
        ensure_ascii=False,
        indent=2,
    )


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["version"]:
            print(version())
        case ["novedades"]:
            print(novedades())
        case ["manifiesto", windows, linux]:
            print(manifiesto(windows, linux))
        case _:
            sys.exit(__doc__)
