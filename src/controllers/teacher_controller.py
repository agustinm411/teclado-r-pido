"""Controlador del panel de profesor."""
from __future__ import annotations

from src.controllers.auth_controller import ControladorAuth, ResultadoAuth
from src.models.user_model import ModeloUsuarios, Usuario
from src.models.config_model import ModeloConfiguracion
from src.models.session_model import ModeloSesiones
from src.models.lesson_model import ModeloLecciones, Leccion


class ControladorProfesor:
    def __init__(
        self,
        profesor: Usuario,
        modelo_usuarios: ModeloUsuarios,
        modelo_config: ModeloConfiguracion,
        modelo_sesiones: ModeloSesiones,
        modelo_lecciones: ModeloLecciones,
        controlador_auth: ControladorAuth,
        servicio_ia=None,
    ):
        if profesor.tipo != "profesor":
            raise ValueError("El usuario no es profesor.")
        self.profesor = profesor
        self.modelo_usuarios = modelo_usuarios
        self.modelo_config = modelo_config
        self.modelo_sesiones = modelo_sesiones
        self.modelo_lecciones = modelo_lecciones
        self.controlador_auth = controlador_auth
        self.servicio_ia = servicio_ia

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

    # --- ejercicios -------------------------------------------------------

    def listar_ejercicios(self) -> list[Leccion]:
        return self.modelo_lecciones.listar_todas()

    def crear_ejercicio(
        self, nivel: int, nombre: str, contenido: str, modo: str, descripcion: str = ""
    ) -> Leccion:
        if not nombre.strip() or not contenido.strip():
            raise ValueError("El nombre y el contenido no pueden estar vacíos.")
        return self.modelo_lecciones.crear(
            nivel, nombre.strip(), contenido.strip(), modo, descripcion,
            creada_por=self.profesor.id,
        )

    def actualizar_ejercicio(self, leccion_id: int, **campos) -> None:
        """Modifica un ejercicio propio o del sistema."""
        if self.modelo_lecciones.buscar(leccion_id) is None:
            raise ValueError("El ejercicio no existe.")
        nombre = campos.get("nombre")
        contenido = campos.get("contenido")
        if (nombre is not None and not nombre.strip()) or (
            contenido is not None and not contenido.strip()
        ):
            raise ValueError("El nombre y el contenido no pueden estar vacíos.")
        self.modelo_lecciones.actualizar(leccion_id, **campos)

    def eliminar_ejercicio(self, leccion_id: int) -> None:
        """Elimina un ejercicio, sea propio o del sistema."""
        if self.modelo_lecciones.buscar(leccion_id) is None:
            raise ValueError("El ejercicio no existe.")
        self.modelo_lecciones.eliminar(leccion_id)

    # --- inteligencia artificial -------------------------------------------

    @property
    def ia_disponible(self) -> bool:
        return self.servicio_ia is not None and self.servicio_ia.disponible

    def motivo_ia_no_disponible(self) -> str | None:
        if self.ia_disponible:
            return None
        if self.servicio_ia is None:
            return "El servicio de IA no está configurado."
        return getattr(
            self.servicio_ia, "motivo_no_disponible",
            "Funciones de IA no disponibles.",
        )

    def generar_contenido_ia(self, modo: str, nivel: int, tema: str = "") -> str:
        if not self.ia_disponible:
            raise RuntimeError("Funciones de IA no disponibles.")
        return self.servicio_ia.generar_ejercicio(modo, nivel, tema)

    def habilitar_ia_alumno(self, alumno_id: int, habilitar: bool) -> None:
        self._verificar_alumno(alumno_id)
        self.modelo_usuarios.establecer_ia(alumno_id, habilitar)
