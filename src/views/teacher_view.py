"""Vista del profesor: gestiona alumnos, criterios y ejercicios."""
from __future__ import annotations

import threading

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
        self.btn_ia_alumno = wx.Button(self, label="Permitir IA")
        self.btn_ejercicios = wx.Button(self, label="Ejercicios")
        self.btn_eliminar = wx.Button(self, label="Eliminar alumno")
        self.btn_cerrar = wx.Button(self, label="Cerrar sesión")
        etiquetar(self.btn_crear, "Crear un nuevo alumno")
        etiquetar(self.btn_restablecer, "Restablecer la contraseña del alumno seleccionado")
        etiquetar(self.btn_historial, "Ver historial del alumno seleccionado")
        etiquetar(self.btn_lecciones, "Habilitar o deshabilitar lecciones del alumno seleccionado")
        etiquetar(
            self.btn_ia_alumno,
            "Permitir o quitar al alumno seleccionado el uso de ejercicios con IA",
        )
        etiquetar(self.btn_ejercicios, "Crear, modificar o eliminar ejercicios")
        etiquetar(self.btn_eliminar, "Eliminar permanentemente el alumno seleccionado")
        etiquetar(self.btn_cerrar, "Cerrar sesión y volver al inicio")
        for b in (
            self.btn_crear,
            self.btn_restablecer,
            self.btn_historial,
            self.btn_lecciones,
            self.btn_ia_alumno,
            self.btn_ejercicios,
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
        self.btn_ia_alumno.Bind(wx.EVT_BUTTON, self._on_toggle_ia)
        self.btn_ejercicios.Bind(wx.EVT_BUTTON, self._on_ejercicios)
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
            ia = ", IA permitida" if a.ia_habilitada else ""
            self.lista.Append(f"{a.nombre}  ({modo}{ia})")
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

    def _on_toggle_ia(self, _evento):
        alumno = self._alumno_seleccionado()
        if alumno is None:
            return
        nuevo = not alumno.ia_habilitada
        try:
            self.controlador.habilitar_ia_alumno(alumno.id, nuevo)
        except Exception as exc:
            self._anunciar(f"Error: {exc}")
            return
        self._cargar()
        estado = "permitido" if nuevo else "quitado"
        self._anunciar(f"Uso de IA {estado} para {alumno.nombre}.")

    def _on_ejercicios(self, _evento):
        dialogo = DialogoEjercicios(self, self.controlador, self.voz)
        try:
            dialogo.ShowModal()
        finally:
            dialogo.Destroy()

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


class DialogoEjercicios(wx.Dialog):
    """Lista los ejercicios (del sistema y propios) y permite gestionarlos."""

    def __init__(self, parent, controlador: ControladorProfesor, voz=None):
        super().__init__(parent, title="Ejercicios", size=(560, 460))
        self.controlador = controlador
        self.voz = voz

        sizer = wx.BoxSizer(wx.VERTICAL)

        instruccion = wx.StaticText(
            self,
            label="Ejercicios disponibles. Puede crear, modificar y eliminar "
            "tanto los suyos como los del sistema.",
        )
        instruccion.SetFont(fuente_legible(13))
        sizer.Add(instruccion, 0, wx.ALL, 10)

        self.lista = wx.ListBox(self)
        self.lista.SetFont(fuente_legible(13))
        etiquetar(self.lista, "Lista de ejercicios")
        sizer.Add(self.lista, 1, wx.EXPAND | wx.ALL, 10)

        botones = wx.BoxSizer(wx.HORIZONTAL)
        self.btn_nuevo = wx.Button(self, label="Nuevo")
        self.btn_editar = wx.Button(self, label="Modificar")
        self.btn_eliminar = wx.Button(self, label="Eliminar")
        btn_cerrar = wx.Button(self, wx.ID_CLOSE, label="Cerrar")
        etiquetar(self.btn_nuevo, "Crear un ejercicio nuevo, manualmente o con IA")
        etiquetar(self.btn_editar, "Modificar el ejercicio seleccionado")
        etiquetar(self.btn_eliminar, "Eliminar el ejercicio seleccionado")
        for b in (self.btn_nuevo, self.btn_editar, self.btn_eliminar, btn_cerrar):
            b.SetFont(fuente_legible(13))
            botones.Add(b, 0, wx.ALL, 5)
        sizer.Add(botones, 0, wx.ALL, 5)

        self.btn_nuevo.Bind(wx.EVT_BUTTON, self._on_nuevo)
        self.btn_editar.Bind(wx.EVT_BUTTON, self._on_editar)
        self.btn_eliminar.Bind(wx.EVT_BUTTON, self._on_eliminar)
        btn_cerrar.Bind(wx.EVT_BUTTON, lambda _e: self.EndModal(wx.ID_CLOSE))

        self.SetSizer(sizer)
        self._cargar()

    def _cargar(self) -> None:
        self._ejercicios = self.controlador.listar_ejercicios()
        self.lista.Clear()
        for lec in self._ejercicios:
            origen = "sistema" if lec.creada_por is None else "propio"
            modo = {"ninos": "niños", "adultos": "adultos"}.get(lec.modo, "ambos")
            self.lista.Append(f"Nivel {lec.nivel} ({modo}, {origen}) — {lec.nombre}")
        if self._ejercicios:
            self.lista.SetSelection(0)

    def _seleccionado(self):
        sel = self.lista.GetSelection()
        if sel == wx.NOT_FOUND or sel >= len(self._ejercicios):
            return None
        return self._ejercicios[sel]

    def _anunciar(self, mensaje: str) -> None:
        if self.voz is not None:
            self.voz.decir(mensaje)

    def _on_nuevo(self, _evento):
        dialogo = DialogoEditorEjercicio(self, self.controlador)
        try:
            if dialogo.ShowModal() != wx.ID_OK:
                return
            datos = dialogo.datos()
        finally:
            dialogo.Destroy()
        try:
            self.controlador.crear_ejercicio(**datos)
        except Exception as exc:
            wx.MessageBox(str(exc), "Error", wx.OK | wx.ICON_ERROR, self)
            return
        self._cargar()
        self._anunciar(f"Ejercicio {datos['nombre']} creado.")

    def _on_editar(self, _evento):
        leccion = self._seleccionado()
        if leccion is None:
            return
        dialogo = DialogoEditorEjercicio(self, self.controlador, leccion)
        try:
            if dialogo.ShowModal() != wx.ID_OK:
                return
            datos = dialogo.datos()
        finally:
            dialogo.Destroy()
        try:
            self.controlador.actualizar_ejercicio(leccion.id, **datos)
        except Exception as exc:
            wx.MessageBox(str(exc), "Error", wx.OK | wx.ICON_ERROR, self)
            return
        self._cargar()
        self._anunciar(f"Ejercicio {datos['nombre']} actualizado.")

    def _on_eliminar(self, _evento):
        leccion = self._seleccionado()
        if leccion is None:
            return
        confirmacion = wx.MessageBox(
            f"¿Eliminar el ejercicio {leccion.nombre}? "
            "Esta acción no se puede deshacer.",
            "Confirmar eliminación",
            wx.YES_NO | wx.NO_DEFAULT | wx.ICON_WARNING,
            self,
        )
        if confirmacion != wx.YES:
            return
        try:
            self.controlador.eliminar_ejercicio(leccion.id)
        except Exception as exc:
            wx.MessageBox(str(exc), "Error", wx.OK | wx.ICON_ERROR, self)
            return
        self._cargar()
        self._anunciar(f"Ejercicio {leccion.nombre} eliminado.")


class DialogoEditorEjercicio(wx.Dialog):
    """Editor de un ejercicio: campos manuales y generación opcional con IA."""

    MODOS = [("Niños", "ninos"), ("Adultos", "adultos"), ("Ambos", "ambos")]

    def __init__(self, parent, controlador: ControladorProfesor, leccion=None):
        titulo = "Modificar ejercicio" if leccion else "Nuevo ejercicio"
        super().__init__(parent, title=titulo, size=(540, 520))
        self.controlador = controlador

        sizer = wx.BoxSizer(wx.VERTICAL)
        grid = wx.FlexGridSizer(cols=2, hgap=8, vgap=8)
        grid.AddGrowableCol(1)

        # Cada StaticText se crea inmediatamente antes de su control: los
        # lectores de pantalla asocian la etiqueta visual por orden de creación.
        grid.Add(wx.StaticText(self, label="Nombre"), 0, wx.ALIGN_CENTER_VERTICAL)
        self.txt_nombre = wx.TextCtrl(self)
        etiquetar(self.txt_nombre, "Nombre del ejercicio")
        grid.Add(self.txt_nombre, 1, wx.EXPAND)

        grid.Add(wx.StaticText(self, label="Nivel"), 0, wx.ALIGN_CENTER_VERTICAL)
        self.spn_nivel = wx.SpinCtrl(self, min=1, max=6, initial=1)
        etiquetar(self.spn_nivel, "Nivel del ejercicio, de 1 a 6")
        grid.Add(self.spn_nivel, 1, wx.EXPAND)

        grid.Add(wx.StaticText(self, label="Modo"), 0, wx.ALIGN_CENTER_VERTICAL)
        self.cmb_modo = wx.Choice(self, choices=[n for n, _ in self.MODOS])
        self.cmb_modo.SetSelection(0)
        etiquetar(self.cmb_modo, "Modo: niños, adultos o ambos")
        grid.Add(self.cmb_modo, 1, wx.EXPAND)

        grid.Add(wx.StaticText(self, label="Descripción"), 0, wx.ALIGN_CENTER_VERTICAL)
        self.txt_descripcion = wx.TextCtrl(self)
        etiquetar(self.txt_descripcion, "Descripción breve del ejercicio")
        grid.Add(self.txt_descripcion, 1, wx.EXPAND)

        sizer.Add(grid, 0, wx.ALL | wx.EXPAND, 15)

        lbl_contenido = wx.StaticText(self, label="Texto que el alumno escribirá:")
        lbl_contenido.SetFont(fuente_legible(13))
        sizer.Add(lbl_contenido, 0, wx.LEFT | wx.RIGHT, 15)
        self.txt_contenido = wx.TextCtrl(self, style=wx.TE_MULTILINE)
        self.txt_contenido.SetFont(fuente_legible(14))
        etiquetar(self.txt_contenido, "Contenido del ejercicio")
        sizer.Add(self.txt_contenido, 1, wx.EXPAND | wx.ALL, 15)

        fila_ia = wx.BoxSizer(wx.HORIZONTAL)
        lbl_tema = wx.StaticText(self, label="Tema")
        self.txt_tema = wx.TextCtrl(self)
        etiquetar(self.txt_tema, "Tema opcional para la generación con IA")
        self.btn_ia = wx.Button(self, label="Generar con IA")
        etiquetar(
            self.btn_ia,
            "Generar el contenido con inteligencia artificial según nivel, "
            "modo y tema. Revíselo antes de guardar",
        )
        fila_ia.Add(lbl_tema, 0, wx.ALIGN_CENTER_VERTICAL)
        fila_ia.Add(self.txt_tema, 1, wx.EXPAND | wx.LEFT | wx.RIGHT, 8)
        fila_ia.Add(self.btn_ia, 0)
        sizer.Add(fila_ia, 0, wx.EXPAND | wx.LEFT | wx.RIGHT | wx.BOTTOM, 15)
        # El botón queda siempre habilitado: si la IA no está disponible, al
        # pulsarlo se explica el motivo (un botón deshabilitado es invisible
        # para la navegación con Tab del lector de pantalla).
        self.btn_ia.Bind(wx.EVT_BUTTON, self._on_generar_ia)

        sizer.Add(self.CreateButtonSizer(wx.OK | wx.CANCEL), 0, wx.ALL | wx.EXPAND, 10)
        self.Bind(wx.EVT_BUTTON, self._on_aceptar, id=wx.ID_OK)
        self.SetSizer(sizer)

        if leccion is not None:
            self.txt_nombre.SetValue(leccion.nombre)
            self.spn_nivel.SetValue(leccion.nivel)
            for i, (_n, valor) in enumerate(self.MODOS):
                if valor == leccion.modo:
                    self.cmb_modo.SetSelection(i)
                    break
            self.txt_descripcion.SetValue(leccion.descripcion or "")
            self.txt_contenido.SetValue(leccion.contenido)

    def _on_aceptar(self, evento):
        if not self.txt_nombre.GetValue().strip():
            wx.MessageBox("Escriba un nombre.", "Falta el nombre", wx.OK, self)
            self.txt_nombre.SetFocus()
            return
        if not self.txt_contenido.GetValue().strip():
            wx.MessageBox(
                "Escriba el contenido o genérelo con IA.",
                "Falta el contenido", wx.OK, self,
            )
            self.txt_contenido.SetFocus()
            return
        evento.Skip()

    def _on_generar_ia(self, _evento):
        if not self.controlador.ia_disponible:
            wx.MessageBox(
                self.controlador.motivo_ia_no_disponible() or "IA no disponible.",
                "IA no disponible", wx.OK | wx.ICON_INFORMATION, self,
            )
            return
        modo = self.MODOS[self.cmb_modo.GetSelection()][1]
        # Para el prompt, "ambos" se genera con la pauta de adultos.
        modo_ia = "ninos" if modo == "ninos" else "adultos"
        nivel = self.spn_nivel.GetValue()
        tema = self.txt_tema.GetValue()
        self.btn_ia.Disable()
        self.btn_ia.SetLabel("Generando…")

        def trabajo():
            try:
                texto = self.controlador.generar_contenido_ia(modo_ia, nivel, tema)
                wx.CallAfter(self._ia_lista, texto, None)
            except Exception as exc:
                wx.CallAfter(self._ia_lista, None, str(exc))

        threading.Thread(target=trabajo, daemon=True).start()

    def _ia_lista(self, texto, error):
        if not self:  # el diálogo pudo cerrarse durante la generación
            return
        self.btn_ia.Enable()
        self.btn_ia.SetLabel("Generar con IA")
        if error is not None:
            wx.MessageBox(error, "Error de IA", wx.OK | wx.ICON_ERROR, self)
            return
        self.txt_contenido.SetValue(texto)
        self.txt_contenido.SetFocus()

    def datos(self) -> dict:
        return dict(
            nivel=self.spn_nivel.GetValue(),
            nombre=self.txt_nombre.GetValue().strip(),
            contenido=self.txt_contenido.GetValue().strip(),
            modo=self.MODOS[self.cmb_modo.GetSelection()][1],
            descripcion=self.txt_descripcion.GetValue().strip(),
        )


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
