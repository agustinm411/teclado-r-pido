"""Sonidos cortos (acierto / error / aplausos). Degradación silenciosa."""
from __future__ import annotations

try:
    import wx
    import wx.adv  # noqa: F401
except Exception:
    wx = None


class ServicioSonido:
    def __init__(self, activo: bool = True):
        self.activo = activo

    def acierto(self) -> None:
        self._beep(800, 60)

    def error(self) -> None:
        self._beep(220, 120)

    def aplausos(self) -> None:
        self._beep(1000, 80)
        self._beep(1200, 80)

    def _beep(self, frecuencia: int, duracion_ms: int) -> None:
        if not self.activo or wx is None:
            return
        try:
            wx.Bell()
        except Exception:
            pass
