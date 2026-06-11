"""Controlador del panel de profesor."""
from __future__ import annotations

from src.controllers.auth_controller import ControladorAuth, ResultadoAuth
from src.models.user_model import ModeloUsuarios, Usuario
from src.models.config_model import ModeloConfiguracion
from src.models.session_model import ModeloSesiones
from src.models.lesson_model import ModeloLecciones


class ControladorProfesor:
    def __init__(
        self,
        profesor: Usuario,
        modelo_usuarios: ModeloUsuarios,
        modelo_config: ModeloConfiguracion,
        modelo_sesiones: ModeloSesiones,
        modelo_lecciones: ModeloLecciones,
        controlador_auth: ControladorAuth,
    ):
        if profesor.tipo != "profesor":
            raise ValueError("El usuario no es profesor.")
        self.profesor = profesor
        self.modelo_usuarios = modelo_usuarios
        self.modelo_config = modelo_config
        self.modelo_sesiones = modelo_sesiones
        self.modelo_lecciones = modelo_lecciones
        self.controlador_auth = controlador_auth

    def listar_mis_alumnos(self) -> list[Usuario]:
        return self.modelo_usuarios.listar_alumnos(self.profesor.id)

    def crear_alumno(
        self,
        nombre: str,
        contrasena: str,
        modo: str,
        nivel_inicial: int = 1,
    ) -> ResultadoAuth:
        resultado = self.controlador_auth.crear_alumno(
            nombre, contrasena, modo, profesor_id=self.profesor.id
        )
        if resultado.ok and resultado.usuario is not None:
            for leccion in self.modelo_lecciones.listar_por_modo(modo):
                self.modelo_config.actualizar(
                    resultado.usuario.id,
                    leccion.id,
                    nivel_actual=nivel_inicial,
                )
        return resultado

    def _verificar_alumno(self, alumno_id: int) -> Usuario:
        alumno = self.modelo_usuarios.buscar_por_id(alumno_id)
        if alumno is None or alumno.profesor_id != self.profesor.id:
            raise PermissionError("Ese alumno no le pertenece.")
        return alumno

    def restablecer_contrasena(self, alumno_id: int, nueva: str) -> None:
        self._verificar_alumno(alumno_id)
        self.modelo_usuarios.restablecer_contrasena(alumno_id, nueva)

    def cambiar_criterios(self, alumno_id: int, leccion_id: int, **campos) -> None:
        self._verificar_alumno(alumno_id)
        self.modelo_config.actualizar(alumno_id, leccion_id, **campos)

    def bloquear_leccion(self, alumno_id: int, leccion_id: int, bloquear: bool = True) -> None:
        self.cambiar_criterios(alumno_id, leccion_id, habilitada=not bloquear)

    def eliminar_alumno(self, alumno_id: int) -> None:
        self._verificar_alumno(alumno_id)
        self.modelo_usuarios.eliminar(alumno_id)

    def lecciones_con_config(self, alumno_id: int):
        alumno = self._verificar_alumno(alumno_id)
        lecciones = self.modelo_lecciones.listar_por_modo(alumno.modo)
        return [
            (lec, self.modelo_config.obtener_o_crear(alumno_id, lec.id))
            for lec in lecciones
        ]

    def historial_alumno(self, alumno_id: int):
        self._verificar_alumno(alumno_id)
        return self.modelo_sesiones.historial(alumno_id)
