"""Controlador del panel de alumno y del usuario autónomo."""
from __future__ import annotations

from src.models.user_model import Usuario
from src.models.lesson_model import ModeloLecciones, Leccion
from src.models.config_model import ModeloConfiguracion, ConfiguracionAlumno
from src.models.session_model import ModeloSesiones


class ControladorAlumno:
    def __init__(
        self,
        usuario: Usuario,
        modelo_lecciones: ModeloLecciones,
        modelo_config: ModeloConfiguracion,
        modelo_sesiones: ModeloSesiones,
    ):
        self.usuario = usuario
        self.modelo_lecciones = modelo_lecciones
        self.modelo_config = modelo_config
        self.modelo_sesiones = modelo_sesiones

    def lecciones_disponibles(self) -> list[Leccion]:
        modo = self.usuario.modo or "adultos"
        todas = self.modelo_lecciones.listar_por_modo(modo)
        if self.usuario.tipo == "autonomo":
            return todas
        # Alumno: filtrar por configuración habilitada.
        habilitadas: list[Leccion] = []
        for leccion in todas:
            config = self.modelo_config.obtener_o_crear(self.usuario.id, leccion.id)
            if config.habilitada:
                habilitadas.append(leccion)
        return habilitadas

    def configuracion_de(self, leccion_id: int) -> ConfiguracionAlumno | None:
        if self.usuario.tipo == "autonomo":
            return None
        return self.modelo_config.obtener_o_crear(self.usuario.id, leccion_id)

    def historial(self):
        return self.modelo_sesiones.historial(self.usuario.id)
