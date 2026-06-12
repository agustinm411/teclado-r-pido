"""Vista para alumno y usuario autónomo: lista de lecciones e historial."""
from __future__ import annotations

import threading

import wx

from src.controllers.student_controller import ControladorAlumno
from src.views.accessibility import etiquetar, fuente_legible


class VistaAlumno(wx.Panel):
    def __init__(
        self,
        parent: wx.Window,
        controlador: ControladorAlumno,
        al_iniciar_practica,
        al_cerrar_sesion,
        voz=None,
    ):
        super().__init__(parent)
        self.controlador = controlador
        self.al_iniciar_practica = al_iniciar_practica
        self.al_cerrar_sesion = al_cerrar_sesion
        self.voz = voz
        self._construir()
        self._cargar()

    def _construir(self) -> None:
        sizer = wx.BoxSizer(wx.VERTICAL)

        modo = "TeclaMágica" if self.controlador.usuario.modo == "ninos" else "TeclaExperta"
        titulo = wx.StaticText(
            self,
            label=f"Hola, {self.controlador.usuario.nombre}  ({modo})",
        )
        titulo.SetFont(fuente_legible(22))
        etiquetar(titulo, "Bienvenida del usuario")
        sizer.Add(titulo, 0, wx.ALL, 10)

        lbl_inst = wx.StaticText(
            self,
            label="Use las flechas para elegir una lección y pulse Enter para comenzar.",
        )
        lbl_inst.SetFont(fuente_legible(14))
        etiquetar(lbl_inst, "Instrucciones del panel")
        sizer.Add(lbl_inst, 0, wx.ALL, 10)

        self.lista = wx.ListBox(self)
        self.lista.SetFont(fuente_legible(16))
        etiquetar(self.lista, "Lista de lecciones disponibles")
        sizer.Add(self.lista, 1, wx.EXPAND | wx.ALL, 10)

        botones = wx.BoxSizer(wx.HORIZONTAL)
        self.btn_practicar = wx.Button(self, label="Practicar")
        self.btn_ia = wx.Button(self, label="Ejercicio con IA")
        self.btn_historial = wx.Button(self, label="Ver mi progreso")
        self.btn_cerrar = wx.Button(self, label="Cerrar sesión")
        etiquetar(self.btn_practicar, "Iniciar práctica de la lección seleccionada")
        etiquetar(
            self.btn_ia,
            "Crear un ejercicio nuevo con inteligencia artificial y practicarlo",
        )
        etiquetar(self.btn_historial, "Ver historial de sesiones")
        etiquetar(self.btn_cerrar, "Cerrar sesión y volver al inicio")
        for b in (self.btn_practicar, self.btn_ia, self.btn_historial, self.btn_cerrar):
            b.SetFont(fuente_legible(14))
            botones.Add(b, 0, wx.ALL, 5)
        sizer.Add(botones, 0, wx.ALL, 5)
        if not self.controlador.puede_usar_ia:
            self.btn_ia.Hide()

        self.btn_practicar.Bind(wx.EVT_BUTTON, self._on_practicar)
        self.btn_ia.Bind(wx.EVT_BUTTON, self._on_ejercicio_ia)
        self.btn_historial.Bind(wx.EVT_BUTTON, self._on_historial)
        self.btn_cerrar.Bind(wx.EVT_BUTTON, lambda _e: self.al_cerrar_sesion())
        self.lista.Bind(wx.EVT_LISTBOX_DCLICK, self._on_practicar)

        self.SetSizer(sizer)

    def _cargar(self) -> None:
        self._lecciones = self.controlador.lecciones_disponibles()
        self.lista.Clear()
        for leccion in self._lecciones:
            self.lista.Append(f"Nivel {leccion.nivel} — {leccion.nombre}")
        if self._lecciones:
            self.lista.SetSelection(0)
        if self.voz is not None:
            self.voz.decir(
                f"{len(self._lecciones)} lecciones disponibles. "
                "Use las flechas para elegir y pulse Enter para comenzar."
            )

    def _on_practicar(self, _evento):
        sel = self.lista.GetSelection()
        if sel == wx.NOT_FOUND or sel >= len(self._lecciones):
            return
        self.al_iniciar_practica(self._lecciones[sel])

    def _on_ejercicio_ia(self, _evento):
        dialogo = wx.TextEntryDialog(
            self,
            "¿Sobre qué tema quiere practicar? Puede dejarlo vacío.",
            "Ejercicio con IA",
        )
        try:
            if dialogo.ShowModal() != wx.ID_OK:
                return
            tema = dialogo.GetValue()
        finally:
            dialogo.Destroy()
        self.btn_ia.Disable()
        if self.voz is not None:
            self.voz.decir("Generando ejercicio. Espere un momento.")

        def trabajo():
            try:
                leccion = self.controlador.generar_ejercicio_ia(tema)
                wx.CallAfter(self._ia_lista, leccion, None)
            except Exception as exc:
                wx.CallAfter(self._ia_lista, None, str(exc))

        threading.Thread(target=trabajo, daemon=True).start()

    def _ia_lista(self, leccion, error):
        if not self:  # el panel pudo destruirse mientras se generaba
            return
        self.btn_ia.Enable()
        if error is not None:
            wx.MessageBox(error, "Error de IA", wx.OK | wx.ICON_ERROR, self)
            if self.voz is not None:
                self.voz.decir("No se pudo generar el ejercicio.")
            return
        self.al_iniciar_practica(leccion)

    def _on_historial(self, _evento):
        historial = self.controlador.historial()
        if not historial:
            mensaje = "Todavía no tiene sesiones registradas."
        else:
            lineas = [
                f"{s.fecha}: PPM {s.ppm:.0f}, precisión {s.precision_pct:.0f}%, "
                f"{'aprobada' if s.aprobada else 'no aprobada'}"
                for s in historial[:10]
            ]
            mensaje = "\n".join(lineas)
        wx.MessageBox(mensaje, "Mi progreso", wx.OK | wx.ICON_INFORMATION, self)
        if self.voz is not None:
            self.voz.decir("Mostrando historial de sesiones.")
