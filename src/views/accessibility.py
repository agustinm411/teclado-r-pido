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


if wx is not None and hasattr(wx, "Accessible"):
    class _AccesibleConNombre(wx.Accessible):
        """Expone un nombre accesible vía MSAA/IAccessible.

        SetName por sí solo no siempre llega a NVDA/JAWS en campos de texto
        y selectores; este objeto garantiza que GetName devuelva la etiqueta.
        """

        def __init__(self, ventana, nombre: str):
            super().__init__(ventana)
            self._nombre = nombre

        def GetName(self, child_id):  # noqa: N802 (API de wx)
            # Solo el control en sí (childId 0) lleva el nombre personalizado.
            # Los hijos (por ejemplo, cada elemento de una lista) deben usar
            # la implementación estándar para que el lector lea su texto.
            if child_id == 0:
                return (wx.ACC_OK, self._nombre)
            return (wx.ACC_NOT_IMPLEMENTED, "")
else:
    _AccesibleConNombre = None


def etiquetar(control, etiqueta: str) -> None:
    """Asigna etiqueta accesible para lectores de pantalla."""
    if wx is None:
        return
    try:
        control.SetName(etiqueta)
        if _AccesibleConNombre is not None and hasattr(control, "SetAccessible"):
            accesible = _AccesibleConNombre(control, etiqueta)
            control.SetAccessible(accesible)
            # wx no retiene el objeto; sin esta referencia lo recolectaría.
            control._accesible = accesible
    except Exception:
        pass
