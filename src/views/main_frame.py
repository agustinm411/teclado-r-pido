"""Ventana principal: gestiona la navegación entre paneles."""
from __future__ import annotations

import wx

from src.controllers.auth_controller import ControladorAuth
from src.controllers.practice_controller import ControladorPractica
from src.controllers.student_controller import ControladorAlumno
from src.controllers.teacher_controller import ControladorProfesor
from src.models.config_model import ModeloConfiguracion
from src.models.database import BaseDatos
from src.models.lesson_model import ModeloLecciones
from src.models.preferences_model import ModeloPreferencias
from src.models.session_model import ModeloSesiones
from src.models.user_model import ModeloUsuarios, Usuario
from src.services.ai_service import ServicioIA
from src.services.sound_service import ServicioSonido
from src.services.speech_service import ServicioVoz
from src.views.login_view import VistaLogin
from src.views.practice_view import VistaPractica
from src.views.student_view import VistaAlumno
from src.views.teacher_view import VistaProfesor


class VentanaPrincipal(wx.Frame):
    def __init__(self):
        super().__init__(None, title="TeclaExperta / TeclaMágica", size=(960, 640))

        self.bd = BaseDatos()
        self.modelo_usuarios = ModeloUsuarios(self.bd)
        self.modelo_lecciones = ModeloLecciones(self.bd)
        self.modelo_sesiones = ModeloSesiones(self.bd)
        self.modelo_config = ModeloConfiguracion(self.bd)
        self.modelo_preferencias = ModeloPreferencias(self.bd)

        from src.data.lessons import inicializar_lecciones
        inicializar_lecciones(self.modelo_lecciones)

        self.voz = ServicioVoz(
            activa=True, voz_id=self.modelo_preferencias.obtener("voz_id")
        )
        self.sonido = ServicioSonido(activo=True)
        self.servicio_ia = ServicioIA(
            api_key=self.modelo_preferencias.obtener("openai_api_key")
        )
        self._crear_menu()

        self.controlador_auth = ControladorAuth(self.modelo_usuarios)
        self._panel_actual: wx.Window | None = None
        self.usuario: Usuario | None = None

        self.Bind(wx.EVT_CLOSE, self._on_cerrar)
        self.mostrar_login()
        self.Centre()

    # --- menú -------------------------------------------------------------

    def _crear_menu(self) -> None:
        menu_opciones = wx.Menu()
        item_voz = menu_opciones.Append(
            wx.ID_ANY, "Cambiar &voz…\tCtrl+Shift+V",
            "Elegir la voz usada para el dictado"
        )
        item_ia = menu_opciones.Append(
            wx.ID_ANY, "Clave de &OpenAI…",
            "Configurar la clave de API para los ejercicios con IA"
        )
        barra = wx.MenuBar()
        barra.Append(menu_opciones, "&Opciones")
        self.SetMenuBar(barra)
        self.Bind(wx.EVT_MENU, self._on_cambiar_voz, item_voz)
        self.Bind(wx.EVT_MENU, self._on_clave_openai, item_ia)

    def _on_clave_openai(self, _evento) -> None:
        dialogo = wx.TextEntryDialog(
            self,
            "Pegue la clave de API de OpenAI (en blanco para usar la variable "
            "de entorno OPENAI_API_KEY):",
            "Clave de OpenAI",
            self.modelo_preferencias.obtener("openai_api_key") or "",
        )
        if dialogo.ShowModal() == wx.ID_OK:
            clave = dialogo.GetValue().strip()
            self.modelo_preferencias.establecer("openai_api_key", clave)
            self.servicio_ia.establecer_clave(clave or None)
            if self.servicio_ia.disponible:
                self.voz.decir("Funciones de inteligencia artificial activadas.")
            else:
                motivo = self.servicio_ia.motivo_no_disponible or ""
                self.voz.decir(
                    "Funciones de inteligencia artificial desactivadas. " + motivo
                )
                wx.MessageBox(
                    motivo, "IA no disponible", wx.OK | wx.ICON_INFORMATION, self
                )
        dialogo.Destroy()

    def _on_cambiar_voz(self, _evento) -> None:
        voces = self.voz.listar_voces()
        if not voces:
            wx.MessageBox(
                "No se encontraron voces instaladas en este equipo.",
                "Cambiar voz", wx.OK | wx.ICON_INFORMATION, self,
            )
            return
        dialogo = wx.SingleChoiceDialog(
            self, "Elija la voz para el dictado:", "Cambiar voz",
            [nombre for _, nombre in voces],
        )
        for indice, (vid, _) in enumerate(voces):
            if vid == self.voz.voz_id:
                dialogo.SetSelection(indice)
                break
        if dialogo.ShowModal() == wx.ID_OK:
            vid, nombre = voces[dialogo.GetSelection()]
            self.voz.establecer_voz(vid)
            self.modelo_preferencias.establecer("voz_id", vid)
            self.voz.decir("Esta es la nueva voz: " + nombre)
        dialogo.Destroy()

    # --- navegación ------------------------------------------------------

    def _reemplazar(self, panel: wx.Window) -> None:
        if self._panel_actual is not None:
            self._panel_actual.Destroy()
        self._panel_actual = panel
        sizer = wx.BoxSizer(wx.VERTICAL)
        sizer.Add(panel, 1, wx.EXPAND)
        self.SetSizer(sizer, deleteOld=True)
        self.Layout()
        # Sin un widget con foco, Tab no funciona hasta que el usuario hace clic.
        wx.CallAfter(panel.SetFocus)

    def mostrar_login(self) -> None:
        self.usuario = None
        panel = VistaLogin(
            self,
            self.controlador_auth,
            al_iniciar_sesion=self._tras_iniciar_sesion,
            voz=self.voz,
        )
        self._reemplazar(panel)

    def _tras_iniciar_sesion(self, usuario: Usuario) -> None:
        self.usuario = usuario
        if usuario.tipo == "profesor":
            controlador = ControladorProfesor(
                usuario,
                self.modelo_usuarios,
                self.modelo_config,
                self.modelo_sesiones,
                self.modelo_lecciones,
                self.controlador_auth,
                servicio_ia=self.servicio_ia,
            )
            panel = VistaProfesor(
                self, controlador, al_cerrar_sesion=self.mostrar_login, voz=self.voz
            )
        else:
            controlador = ControladorAlumno(
                usuario,
                self.modelo_lecciones,
                self.modelo_config,
                self.modelo_sesiones,
                servicio_ia=self.servicio_ia,
            )
            panel = VistaAlumno(
                self,
                controlador,
                al_iniciar_practica=self._iniciar_practica,
                al_cerrar_sesion=self.mostrar_login,
                voz=self.voz,
            )
        self._reemplazar(panel)

    def _iniciar_practica(self, leccion) -> None:
        assert self.usuario is not None
        modo = self.usuario.modo or "adultos"
        config = None
        if self.usuario.tipo == "alumno":
            config = self.modelo_config.obtener_o_crear(self.usuario.id, leccion.id)
        controlador = ControladorPractica(
            self.modelo_sesiones, self.modelo_config, self.voz, self.sonido
        )
        controlador.iniciar(leccion, self.usuario.id, modo, config)
        panel = VistaPractica(self, controlador, al_terminar=self._tras_practica)
        panel.cargar(controlador.estado)  # type: ignore[arg-type]
        self._reemplazar(panel)

    def _tras_practica(self, _estado) -> None:
        if self.usuario is not None:
            self._tras_iniciar_sesion(self.usuario)

    def _on_cerrar(self, evento) -> None:
        try:
            self.voz.detener()
        except Exception:
            pass
        try:
            self.bd.cerrar()
        except Exception:
            pass
        evento.Skip()
