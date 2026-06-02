"""Utilidades de accesibilidad compartidas por las vistas."""
from __future__ import annotations

try:
    import wx
except Exception:
    wx = None


TAMANO_FUENTE_MIN = 12
TAMANO_FUENTE_MAX = 48
TAMANO_FUENTE_DEFECTO = 18


def aplicar_alto_contraste(ventana, activo: bool) -> None:
    if wx is None:
        return
    if activo:
        ventana.SetBackgroundColour(wx.BLACK)
        ventana.SetForegroundColour(wx.YELLOW)
    else:
        ventana.SetBackgroundColour(wx.NullColour)
        ventana.SetForegroundColour(wx.NullColour)
    for hijo in ventana.GetChildren():
        if activo:
            hijo.SetBackgroundColour(wx.BLACK)
            hijo.SetForegroundColour(wx.YELLOW)
        else:
            hijo.SetBackgroundColour(wx.NullColour)
            hijo.SetForegroundColour(wx.NullColour)
        hijo.Refresh()
    ventana.Refresh()


def fuente_legible(tamano: int = TAMANO_FUENTE_DEFECTO):
    if wx is None:
        return None
    return wx.Font(
        tamano,
        wx.FONTFAMILY_DEFAULT,
        wx.FONTSTYLE_NORMAL,
        wx.FONTWEIGHT_NORMAL,
    )


def etiquetar(control, etiqueta: str) -> None:
    """Asigna etiqueta accesible para lectores de pantalla."""
    if wx is None:
        return
    try:
        control.SetName(etiqueta)
        if hasattr(control, "SetLabel"):
            pass  # SetName basta para NVDA/JAWS/Narrator.
    except Exception:
        pass
