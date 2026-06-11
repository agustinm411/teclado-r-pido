"""Vista del profesor: gestiona alumnos y criterios."""
from __future__ import annotations

import wx

from src.controllers.teacher_controller import ControladorProfesor
from src.views.accessibility import etiquetar, fuente_legible


class VistaProfesor(wx.Panel):
    def __init__(
        self,
        parent: wx.Window,
        controlador: ControladorProfesor,
        al_cerrar_sesion,
        voz=None,
    ):
        super().__init__(parent)
        self.controlador = controlador
        self.al_cerrar_sesion = al_cerrar_sesion
        self.voz = voz
        self._construir()
        self._cargar()
        if self.voz is not None:
            self.voz.decir(
                f"Panel de profesor de {controlador.profesor.nombre}. "
                "Tab para navegar. Botón Crear alumno para añadir uno nuevo."
            )

    def _construir(self) -> None:
        sizer = wx.BoxSizer(wx.VERTICAL)

        titulo = wx.StaticText(
            self, label=f"Panel del profesor: {self.controlador.profesor.nombre}"
        )
        titulo.SetFont(fuente_legible(22))
        etiquetar(titulo, "Título del panel del profesor")
        sizer.Add(titulo, 0, wx.ALL, 10)

        self.lista = wx.ListBox(self)
        self.lista.SetFont(fuente_legible(16))
        etiquetar(self.lista, "Lista de mis alumnos")
        sizer.Add(self.lista, 1, wx.EXPAND | wx.ALL, 10)

        botones = wx.BoxSizer(wx.HORIZONTAL)
        self.btn_crear = wx.Button(self, label="Crear alumno")
        self.btn_restablecer = wx.Button(self, label="Restablecer contraseña")
        self.btn_historial = wx.Button(self, label="Ver historial")
        self.btn_lecciones = wx.Button(self, label="Gestionar lecciones")
        self.btn_eliminar = wx.Button(self, label="Eliminar alumno")
        self.btn_cerrar = wx.Button(self, label="Cerrar sesión")
        etiquetar(self.btn_crear, "Crear un nuevo alumno")
        etiquetar(self.btn_restablecer, "Restablecer la contraseña del alumno seleccionado")
        etiquetar(self.btn_historial, "Ver historial del alumno seleccionado")
        etiquetar(self.btn_lecciones, "Habilitar o deshabilitar lecciones del alumno seleccionado")
        etiquetar(self.btn_eliminar, "Eliminar permanentemente el alumno seleccionado")
        etiquetar(self.btn_cerrar, "Cerrar sesión y volver al inicio")
        for b in (
            self.btn_crear,
            self.btn_restablecer,
            self.btn_historial,
            self.btn_lecciones,
            self.btn_eliminar,
            self.btn_cerrar,
        ):
            b.SetFont(fuente_legible(14))
            botones.Add(b, 0, wx.ALL, 5)
        sizer.Add(botones, 0, wx.ALL, 5)

        self.btn_crear.Bind(wx.EVT_BUTTON, self._on_crear)
        self.btn_restablecer.Bind(wx.EVT_BUTTON, self._on_restablecer)
        self.btn_historial.Bind(wx.EVT_BUTTON, self._on_historial)
        self.btn_lecciones.Bind(wx.EVT_BUTTON, self._on_gestionar_lecciones)
        self.btn_eliminar.Bind(wx.EVT_BUTTON, self._on_eliminar)
        self.btn_cerrar.Bind(wx.EVT_BUTTON, lambda _e: self.al_cerrar_sesion())

        self.SetSizer(sizer)

    def SetFocus(self) -> None:  # noqa: N802 (override de wx)
        # Da foco inicial a la lista de alumnos para habilitar la navegación con Tab.
        self.lista.SetFocus()

    def _cargar(self) -> None:
        self._alumnos = self.controlador.listar_mis_alumnos()
        self.lista.Clear()
        for a in self._alumnos:
            modo = "niños" if a.modo == "ninos" else "adultos"
            self.lista.Append(f"{a.nombre}  ({modo})")
        if self._alumnos:
            self.lista.SetSelection(0)

    def _alumno_seleccionado(self):
        sel = self.lista.GetSelection()
        if sel == wx.NOT_FOUND or sel >= len(self._alumnos):
            return None
        return self._alumnos[sel]

    def _on_crear(self, _evento):
        dialogo = DialogoNuevoAlumno(self)
        try:
            if dialogo.ShowModal() != wx.ID_OK:
                return
            datos = dialogo.datos()
        finally:
            dialogo.Destroy()
        resultado = self.controlador.crear_alumno(**datos)
        if resultado.ok:
            self._cargar()
            self._anunciar(f"Alumno {datos['nombre']} creado.")
        else:
            self._anunciar(resultado.mensaje)

    def _on_restablecer(self, _evento):
        alumno = self._alumno_seleccionado()
        if alumno is None:
            return
        dialogo = wx.TextEntryDialog(
            self, f"Nueva contraseña para {alumno.nombre}:", "Restablecer contraseña"
        )
        try:
            if dialogo.ShowModal() != wx.ID_OK:
                return
            nueva = dialogo.GetValue()
        finally:
            dialogo.Destroy()
        try:
            self.controlador.restablecer_contrasena(alumno.id, nueva)
            self._anunciar("Contraseña restablecida.")
        except Exception as exc:
            self._anunciar(f"Error: {exc}")

    def _on_historial(self, _evento):
        alumno = self._alumno_seleccionado()
        if alumno is None:
            return
        historial = self.controlador.historial_alumno(alumno.id)
        if not historial:
            mensaje = f"{alumno.nombre} todavía no tiene sesiones."
        else:
            lineas = [
                f"{s.fecha}: PPM {s.ppm:.0f}, precisión {s.precision_pct:.0f}%, "
                f"{'aprobada' if s.aprobada else 'no aprobada'}"
                for s in historial[:10]
            ]
            mensaje = "\n".join(lineas)
        wx.MessageBox(mensaje, f"Historial de {alumno.nombre}", wx.OK, self)

    def _on_gestionar_lecciones(self, _evento):
        alumno = self._alumno_seleccionado()
        if alumno is None:
            return
        pares = self.controlador.lecciones_con_config(alumno.id)
        dialogo = DialogoLecciones(self, alumno.nombre, pares)
        try:
            if dialogo.ShowModal() != wx.ID_OK:
                return
            cambios = dialogo.cambios()
        finally:
            dialogo.Destroy()
        for leccion_id, habilitada in cambios:
            self.controlador.bloquear_leccion(alumno.id, leccion_id, bloquear=not habilitada)
        self._anunciar("Lecciones actualizadas.")

    def _on_eliminar(self, _evento):
        alumno = self._alumno_seleccionado()
        if alumno is None:
            return
        confirmacion = wx.MessageBox(
            f"¿Eliminar a {alumno.nombre}? Esta acción no se puede deshacer.",
            "Confirmar eliminación",
            wx.YES_NO | wx.NO_DEFAULT | wx.ICON_WARNING,
            self,
        )
        if confirmacion != wx.YES:
            return
        try:
            self.controlador.eliminar_alumno(alumno.id)
            self._cargar()
            self._anunciar(f"Alumno {alumno.nombre} eliminado.")
        except Exception as exc:
            self._anunciar(f"Error: {exc}")

    def _anunciar(self, mensaje: str) -> None:
        if self.voz is not None:
            self.voz.decir(mensaje)


class DialogoLecciones(wx.Dialog):
    """Lista todas las lecciones del alumno con casilla para habilitar/deshabilitar."""

    def __init__(self, parent, nombre_alumno: str, pares: list):
        super().__init__(
            parent,
            title=f"Lecciones de {nombre_alumno}",
            size=(460, 420),
        )
        self._pares = pares  # [(Leccion, ConfiguracionAlumno), ...]

        sizer = wx.BoxSizer(wx.VERTICAL)

        instruccion = wx.StaticText(
            self, label="Marque las lecciones habilitadas para este alumno:"
        )
        instruccion.SetFont(fuente_legible(13))
        sizer.Add(instruccion, 0, wx.ALL, 10)

        etiquetas = [
            f"Nivel {lec.nivel} — {lec.nombre}" for lec, _cfg in pares
        ]
        self.check_list = wx.CheckListBox(self, choices=etiquetas)
        self.check_list.SetFont(fuente_legible(13))
        etiquetar(self.check_list, "Lista de lecciones. Use espacio para marcar o desmarcar")
        for i, (_lec, cfg) in enumerate(pares):
            self.check_list.Check(i, cfg.habilitada)
        sizer.Add(self.check_list, 1, wx.EXPAND | wx.ALL, 10)

        sizer.Add(self.CreateButtonSizer(wx.OK | wx.CANCEL), 0, wx.ALL | wx.EXPAND, 10)
        self.SetSizer(sizer)

    def cambios(self) -> list[tuple[int, bool]]:
        """Retorna solo las lecciones cuyo estado cambió como (leccion_id, nuevo_habilitada)."""
        resultado = []
        for i, (lec, cfg) in enumerate(self._pares):
            nuevo = self.check_list.IsChecked(i)
            if nuevo != cfg.habilitada:
                resultado.append((lec.id, nuevo))
        return resultado


class DialogoNuevoAlumno(wx.Dialog):
    def __init__(self, parent):
        super().__init__(parent, title="Crear alumno", size=(360, 320))
        sizer = wx.BoxSizer(wx.VERTICAL)
        grid = wx.FlexGridSizer(cols=2, hgap=8, vgap=8)
        self.txt_nombre = wx.TextCtrl(self)
        self.txt_pwd = wx.TextCtrl(self, style=wx.TE_PASSWORD)
        self.cmb_modo = wx.Choice(self, choices=["Niños", "Adultos"])
        self.cmb_modo.SetSelection(0)
        self.spn_nivel = wx.SpinCtrl(self, min=1, max=6, initial=1)
        for label, ctrl in (
            ("Nombre", self.txt_nombre),
            ("Contraseña", self.txt_pwd),
            ("Modo", self.cmb_modo),
            ("Nivel inicial", self.spn_nivel),
        ):
            grid.Add(wx.StaticText(self, label=label), 0, wx.ALIGN_CENTER_VERTICAL)
            grid.Add(ctrl, 1, wx.EXPAND)
        sizer.Add(grid, 1, wx.ALL | wx.EXPAND, 15)
        sizer.Add(self.CreateButtonSizer(wx.OK | wx.CANCEL), 0, wx.ALL | wx.EXPAND, 10)
        self.SetSizer(sizer)

    def datos(self) -> dict:
        return dict(
            nombre=self.txt_nombre.GetValue().strip(),
            contrasena=self.txt_pwd.GetValue(),
            modo="ninos" if self.cmb_modo.GetSelection() == 0 else "adultos",
            nivel_inicial=self.spn_nivel.GetValue(),
        )
