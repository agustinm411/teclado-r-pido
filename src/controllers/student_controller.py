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
        servicio_ia=None,
    ):
        self.usuario = usuario
        self.modelo_lecciones = modelo_lecciones
        self.modelo_config = modelo_config
        self.modelo_sesiones = modelo_sesiones
        self.servicio_ia = servicio_ia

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

    # --- inteligencia artificial -------------------------------------------

    @property
    def puede_usar_ia(self) -> bool:
        """Los autónomos siempre pueden; los alumnos, si el profesor lo habilitó."""
        if self.servicio_ia is None or not self.servicio_ia.disponible:
            return False
        return self.usuario.tipo == "autonomo" or self.usuario.ia_habilitada

    def generar_ejercicio_ia(self, tema: str = "") -> Leccion:
        """Genera un ejercicio con IA y lo guarda como lección personal.

        La lección queda asociada al alumno (creada_por) para que el historial
        de sesiones funcione, pero no aparece en los listados generales.
        """
        if not self.puede_usar_ia:
            raise PermissionError("Las funciones de IA no están habilitadas.")
        disponibles = self.lecciones_disponibles()
        nivel = max((l.nivel for l in disponibles), default=3)
        modo = self.usuario.modo or "adultos"
        contenido = self.servicio_ia.generar_ejercicio(modo, nivel, tema)
        nombre = f"Ejercicio con IA: {tema.strip()}" if tema.strip() else "Ejercicio con IA"
        return self.modelo_lecciones.crear(
            nivel, nombre, contenido, modo,
            descripcion="Ejercicio generado con inteligencia artificial",
            creada_por=self.usuario.id,
        )
