"""Punto de entrada de TeclaExperta / TeclaMágica."""
from __future__ import annotations

import sys


def main() -> int:
    try:
        import wx
    except ImportError:
        print(
            "wxPython no está instalado. Ejecute: pip install -r requirements.txt",
            file=sys.stderr,
        )
        return 1

    from src.views.main_frame import VentanaPrincipal

    app = wx.App(False)
    ventana = VentanaPrincipal()
    ventana.Show()
    app.MainLoop()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
