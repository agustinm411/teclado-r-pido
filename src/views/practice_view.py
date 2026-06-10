"""Vista de práctica de mecanografía.

La vista solo presenta el estado; toda la lógica está en
ControladorPractica. La voz dicta el ejercicio de forma progresiva
(tecla por tecla, palabra por palabra o frase por frase según la lección),
y cada tecla se verifica en tiempo real con retroalimentación auditiva.
"""
from __future__ import annotations

import wx

from src.controllers.practice_controller import ControladorPractica, EstadoPractica
from src.views.accessibility import (
    aplicar_alto_contraste,
    etiquetar,
    fuente_legible,
    TAMANO_FUENTE_DEFECTO,
    TAMANO_FUENTE_MAX,
    TAMANO_FUENTE_MIN,
)


class VistaPractica(wx.Panel):
    def __init__(
        self,
        parent: wx.Window,
        controlador: ControladorPractica,
        al_terminar,
    ):
        super().__init__(parent)
        self.controlador = controlador
        self.al_terminar = al_terminar
        self._tamano_fuente = TAMANO_FUENTE_DEFECTO
        self._alto_contraste = False
        self._construir()
        self.Bind(wx.EVT_CHAR_HOOK, self._on_tecla)

    def _construir(self) -> None:
        sizer = wx.BoxSizer(wx.VERTICAL)

        self.lbl_titulo = wx.StaticText(self, label="")
        self.lbl_titulo.SetFont(fuente_legible(self._tamano_fuente + 4))
        etiquetar(self.lbl_titulo, "Título de la lección")
        sizer.Add(self.lbl_titulo, 0, wx.ALL, 10)

        self.lbl_instruccion = wx.StaticText(
            self,
            label=(
                "Escuche atentamente. La voz le dictará lo que debe escribir y "
                "esperará a que lo teclee antes de dictar lo siguiente. "
                "Pulse F1 para repetir lo pendiente, F2 para escuchar el siguiente "
                "carácter, Escape para salir."
            ),
        )
        self.lbl_instruccion.SetFont(fuente_legible(self._tamano_fuente - 2))
        self.lbl_instruccion.Wrap(700)
        etiquetar(self.lbl_instruccion, "Instrucciones de la práctica")
        sizer.Add(self.lbl_instruccion, 0, wx.ALL, 10)

        self.txt_objetivo = wx.TextCtrl(
            self,
            style=wx.TE_MULTILINE | wx.TE_READONLY | wx.TE_RICH2 | wx.TE_NO_VSCROLL,
        )
        self.txt_objetivo.SetFont(fuente_legible(self._tamano_fuente))
        etiquetar(self.txt_objetivo, "Texto a escribir")
        sizer.Add(self.txt_objetivo, 1, wx.EXPAND | wx.ALL, 10)

        self.lbl_actual = wx.StaticText(self, label="Siguiente carácter: —")
        self.lbl_actual.SetFont(fuente_legible(self._tamano_fuente + 2))
        etiquetar(self.lbl_actual, "Carácter actual a escribir")
        sizer.Add(self.lbl_actual, 0, wx.ALL, 10)

        self.lbl_metricas = wx.StaticText(self, label="PPM: 0   Precisión: 100%")
        self.lbl_metricas.SetFont(fuente_legible(self._tamano_fuente - 2))
        etiquetar(self.lbl_metricas, "Métricas en tiempo real")
        sizer.Add(self.lbl_metricas, 0, wx.ALL, 10)

        botones = wx.BoxSizer(wx.HORIZONTAL)
        self.btn_aumentar = wx.Button(self, label="A+  (Ctrl++)")
        self.btn_disminuir = wx.Button(self, label="A−  (Ctrl+-)")
        self.btn_contraste = wx.Button(self, label="Alto contraste  (Ctrl+H)")
        self.btn_salir = wx.Button(self, label="Salir  (Esc)")
        etiquetar(self.btn_aumentar, "Aumentar tamaño de fuente")
        etiquetar(self.btn_disminuir, "Disminuir tamaño de fuente")
        etiquetar(self.btn_contraste, "Activar o desactivar alto contraste")
        etiquetar(self.btn_salir, "Salir de la práctica")
        for b in (self.btn_aumentar, self.btn_disminuir, self.btn_contraste, self.btn_salir):
            botones.Add(b, 0, wx.ALL, 5)
        sizer.Add(botones, 0, wx.ALL, 5)

        self.btn_aumentar.Bind(wx.EVT_BUTTON, lambda _e: self._cambiar_fuente(+2))
        self.btn_disminuir.Bind(wx.EVT_BUTTON, lambda _e: self._cambiar_fuente(-2))
        self.btn_contraste.Bind(wx.EVT_BUTTON, lambda _e: self._alternar_contraste())
        self.btn_salir.Bind(wx.EVT_BUTTON, lambda _e: self._salir())

        self.SetSizer(sizer)

    # --- API pública -----------------------------------------------------

    def cargar(self, estado: EstadoPractica) -> None:
        self.lbl_titulo.SetLabel(estado.leccion.nombre)
        self.txt_objetivo.SetValue(estado.leccion.contenido)
        self._refrescar()
        wx.CallAfter(self.SetFocus)

    def SetFocus(self) -> None:  # noqa: N802 (override de wx)
        # El panel debe conservar el foco para que EVT_CHAR_HOOK reciba las teclas
        # sin necesidad de que el usuario haga clic primero.
        self.SetFocusIgnoringChildren()

    # --- eventos ---------------------------------------------------------

    def _on_tecla(self, evento: wx.KeyEvent) -> None:
        codigo = evento.GetKeyCode()
        modificador_ctrl = evento.ControlDown()
        if codigo == wx.WXK_ESCAPE:
            self._salir()
            return
        if codigo == wx.WXK_F1:
            self.controlador.repetir_objetivo()
            return
        if codigo == wx.WXK_F2:
            self.controlador.repetir_siguiente()
            return
        if modificador_ctrl and codigo in (ord("="), ord("+"), wx.WXK_NUMPAD_ADD):
            self._cambiar_fuente(+2)
            return
        if modificador_ctrl and codigo in (ord("-"), wx.WXK_NUMPAD_SUBTRACT):
            self._cambiar_fuente(-2)
            return
        if modificador_ctrl and codigo == ord("H"):
            self._alternar_contraste()
            return

        tecla = evento.GetUnicodeKey()
        if tecla == wx.WXK_NONE:
            evento.Skip()
            return
        if codigo == wx.WXK_RETURN:
            caracter = "\n"
        elif codigo == wx.WXK_TAB:
            caracter = "\t"
        else:
            caracter = chr(tecla)
            if not evento.ShiftDown() and caracter.isalpha():
                caracter = caracter.lower()

        _correcto, terminada = self.controlador.procesar_tecla(caracter)
        self._refrescar()
        if terminada:
            wx.CallLater(300, self.al_terminar, self.controlador.estado)

    def _refrescar(self) -> None:
        estado = self.controlador.estado
        if estado is None:
            return
        # Resaltado del texto objetivo: ya escrito | actual | pendiente
        contenido = estado.leccion.contenido
        pos = estado.posicion
        ctrl = self.txt_objetivo
        ctrl.SetValue(contenido)
        try:
            ctrl.SetStyle(0, pos, wx.TextAttr(wx.Colour(80, 160, 80)))
            if pos < len(contenido):
                ctrl.SetStyle(pos, pos + 1, wx.TextAttr(wx.WHITE, wx.Colour(0, 90, 180)))
        except Exception:
            pass
        siguiente = self.controlador.caracter_esperado()
        if siguiente is None:
            self.lbl_actual.SetLabel("Lección terminada.")
        else:
            visible = repr(siguiente) if siguiente in (" ", "\n", "\t") else siguiente
            self.lbl_actual.SetLabel(f"Siguiente carácter: {visible}")
        self.lbl_metricas.SetLabel(
            f"PPM: {estado.ppm:.0f}   Precisión: {estado.precision_pct:.0f}%   "
            f"Aciertos: {estado.aciertos}   Errores: {estado.errores}"
        )

    def _cambiar_fuente(self, delta: int) -> None:
        nuevo = max(TAMANO_FUENTE_MIN, min(TAMANO_FUENTE_MAX, self._tamano_fuente + delta))
        if nuevo == self._tamano_fuente:
            return
        self._tamano_fuente = nuevo
        self.lbl_titulo.SetFont(fuente_legible(nuevo + 4))
        self.txt_objetivo.SetFont(fuente_legible(nuevo))
        self.lbl_actual.SetFont(fuente_legible(nuevo + 2))
        self.lbl_metricas.SetFont(fuente_legible(nuevo - 2))
        self.lbl_instruccion.SetFont(fuente_legible(nuevo - 2))
        self.Layout()

    def _alternar_contraste(self) -> None:
        self._alto_contraste = not self._alto_contraste
        aplicar_alto_contraste(self, self._alto_contraste)

    def _salir(self) -> None:
        self.al_terminar(self.controlador.estado)
