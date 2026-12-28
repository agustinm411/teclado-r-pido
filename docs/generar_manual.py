"""Genera manual-de-usuario.html, que copian los instaladores, a partir del
Markdown. Ejecútelo después de cambiar el manual:

    pip install markdown-it-py==4.0.0
    python docs/generar_manual.py

Con --comprobar no escribe nada: falla si el HTML no está al día.
"""

import re
import sys
from pathlib import Path

from markdown_it import MarkdownIt

FUENTE = Path(__file__).resolve().with_name("manual-de-usuario.md")
SALIDA = FUENTE.with_suffix(".html")
PLANTILLA = """<!DOCTYPE html>
<html lang="es-CL">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{titulo}</title>
<style>
:root {{ color-scheme: light dark; }}
body {{ font: 1.125rem/1.6 system-ui, sans-serif; max-width: 46rem; margin: 0 auto; padding: 1.5rem; }}
h1, h2, h3 {{ line-height: 1.25; }}
h2 {{ margin-top: 2.5rem; }}
li {{ margin: 0.3rem 0; }}
code {{ font-size: 1em; overflow-wrap: anywhere; }}
pre {{ overflow-x: auto; padding: 1rem; border: 1px solid; }}
table {{ border-collapse: collapse; }}
th, td {{ border: 1px solid; padding: 0.4rem 0.6rem; text-align: left; }}
</style>
</head>
<body>
<main>
{cuerpo}</main>
</body>
</html>
"""


def ancla(titulo):
    """El mismo identificador que da GitHub a los encabezados."""
    return re.sub(r"[^\w\- ]", "", titulo.lower()).replace(" ", "-")


def generar():
    md = MarkdownIt("commonmark").enable("table")
    # Los enlaces internos conservan sus tildes, como los identificadores.
    md.normalizeLink = lambda url: url
    piezas = md.parse(FUENTE.read_text(encoding="utf-8"))
    titulo = ""
    for apertura, texto in zip(piezas, piezas[1:]):
        if apertura.type == "heading_open":
            apertura.attrSet("id", ancla(texto.content))
            titulo = titulo or texto.content
        elif apertura.type == "th_open":
            apertura.attrSet("scope", "col")
    return PLANTILLA.format(titulo=titulo, cuerpo=md.renderer.render(piezas, md.options, {}))


if __name__ == "__main__":
    html = generar()
    if "--comprobar" not in sys.argv:
        SALIDA.write_text(html, encoding="utf-8", newline="\n")
    elif not SALIDA.exists() or SALIDA.read_text(encoding="utf-8") != html:
        sys.exit("El manual HTML no está al día: ejecute docs/generar_manual.py")
