"""Vista de inicio de sesión y creación de perfil."""
from __future__ import annotations

import wx

from src.controllers.auth_controller import ControladorAuth
from src.views.accessibility import etiquetar, fuente_legible


class VistaLogin(wx.Panel):
    def __init__(
        self,
        parent: wx.Window,
        controlador_auth: ControladorAuth,
        al_iniciar_sesion,
        voz=None,
    ):
        super().__init__(parent)
        self.controlador_auth = controlador_auth
        self.al_iniciar_sesion = al_iniciar_sesion
        self.voz = voz
        self._construir()
        if self.voz is not None:
            self.voz.decir(
                "Bienvenido a Tecla Experta y Tecla Mágica. "
                "Use Tab para navegar entre los campos. "
                "Pulse Enter para iniciar sesión."
            )

    def _construir(self) -> None:
        sizer = wx.BoxSizer(wx.VERTICAL)

        titulo = wx.StaticText(self, label="TeclaExperta / TeclaMágica")
        titulo.SetFont(fuente_legible(28))
        etiquetar(titulo, "Título de la aplicación")
        sizer.Add(titulo, 0, wx.ALL | wx.CENTER, 15)

        # Inicio de sesión
        formulario = wx.FlexGridSizer(cols=2, hgap=10, vgap=10)
        lbl_nombre = wx.StaticText(self, label="Nombre:")
        self.txt_nombre = wx.TextCtrl(self)
        etiquetar(self.txt_nombre, "Nombre de usuario")
        lbl_pwd = wx.StaticText(self, label="Contraseña:")
        self.txt_pwd = wx.TextCtrl(self, style=wx.TE_PASSWORD | wx.TE_PROCESS_ENTER)
        etiquetar(self.txt_pwd, "Contraseña")
        for c in (lbl_nombre, self.txt_nombre, lbl_pwd, self.txt_pwd):
            c.SetFont(fuente_legible(16))
            formulario.Add(c, 0, wx.EXPAND)
        sizer.Add(formulario, 0, wx.ALL | wx.EXPAND, 20)

        botones = wx.BoxSizer(wx.HORIZONTAL)
        self.btn_entrar = wx.Button(self, label="Iniciar sesión")
        self.btn_autonomo = wx.Button(self, label="Crear perfil autónomo")
        self.btn_profesor = wx.Button(self, label="Crear cuenta de profesor")
        etiquetar(self.btn_entrar, "Iniciar sesión con las credenciales escritas")
        etiquetar(self.btn_autonomo, "Crear un nuevo perfil autónomo")
        etiquetar(self.btn_profesor, "Crear una cuenta de profesor")
        for b in (self.btn_entrar, self.btn_autonomo, self.btn_profesor):
            b.SetFont(fuente_legible(14))
            botones.Add(b, 0, wx.ALL, 5)
        sizer.Add(botones, 0, wx.ALL | wx.CENTER, 10)

        self.lbl_estado = wx.StaticText(self, label="")
        self.lbl_estado.SetFont(fuente_legible(14))
        etiquetar(self.lbl_estado, "Mensajes de estado")
        sizer.Add(self.lbl_estado, 0, wx.ALL | wx.CENTER, 10)

        self.btn_entrar.Bind(wx.EVT_BUTTON, self._on_entrar)
        self.txt_pwd.Bind(wx.EVT_TEXT_ENTER, self._on_entrar)
        self.btn_autonomo.Bind(wx.EVT_BUTTON, self._on_crear_autonomo)
        self.btn_profesor.Bind(wx.EVT_BUTTON, self._on_crear_profesor)

        self.SetSizer(sizer)

    def _on_entrar(self, _evento):
        resultado = self.controlador_auth.iniciar_sesion(
            self.txt_nombre.GetValue(), self.txt_pwd.GetValue()
        )
        if not resultado.ok:
            self._anunciar(resultado.mensaje)
            return
        self.al_iniciar_sesion(resultado.usuario)

    def _on_crear_autonomo(self, _evento):
        nombre = self.txt_nombre.GetValue().strip()
        pwd = self.txt_pwd.GetValue()
        if not nombre or not pwd:
            self._anunciar("Escriba nombre y contraseña antes de crear el perfil.")
            return
        modo = self._pedir_modo()
        if modo is None:
            return
        resultado = self.controlador_auth.crear_autonomo(nombre, pwd, modo)
        if not resultado.ok:
            self._anunciar(resultado.mensaje)
            return
        self._anunciar("Perfil autónomo creado. Iniciando sesión.")
        self.al_iniciar_sesion(resultado.usuario)

    def _on_crear_profesor(self, _evento):
        nombre = self.txt_nombre.GetValue().strip()
        pwd = self.txt_pwd.GetValue()
        if not nombre or not pwd:
            self._anunciar("Escriba nombre y contraseña antes de crear la cuenta.")
            return
        resultado = self.controlador_auth.crear_profesor(nombre, pwd)
        if not resultado.ok:
            self._anunciar(resultado.mensaje)
            return
        self._anunciar("Cuenta de profesor creada. Iniciando sesión.")
        self.al_iniciar_sesion(resultado.usuario)

    def _pedir_modo(self) -> str | None:
        dialogo = wx.SingleChoiceDialog(
            self, "Elija el modo de uso:", "Modo", ["Niños (TeclaMágica)", "Adultos (TeclaExperta)"]
        )
        try:
            if dialogo.ShowModal() != wx.ID_OK:
                return None
            return "ninos" if dialogo.GetSelection() == 0 else "adultos"
        finally:
            dialogo.Destroy()

    def _anunciar(self, mensaje: str) -> None:
        self.lbl_estado.SetLabel(mensaje)
        if self.voz is not None:
            self.voz.decir(mensaje)
