"""Controlador de autenticación y registro."""
from __future__ import annotations

from src.models.user_model import ModeloUsuarios, Usuario
from src.services import security_service


class ResultadoAuth:
    def __init__(self, ok: bool, usuario: Usuario | None = None, mensaje: str = ""):
        self.ok = ok
        self.usuario = usuario
        self.mensaje = mensaje


class ControladorAuth:
    def __init__(self, modelo_usuarios: ModeloUsuarios):
        self.modelo_usuarios = modelo_usuarios

    def iniciar_sesion(self, nombre: str, contrasena: str) -> ResultadoAuth:
        nombre = nombre.strip()
        if not nombre or not contrasena:
            return ResultadoAuth(False, mensaje="Nombre y contraseña son obligatorios.")
        usuario = self.modelo_usuarios.autenticar(nombre, contrasena)
        if usuario is None:
            return ResultadoAuth(False, mensaje="Credenciales incorrectas.")
        return ResultadoAuth(True, usuario=usuario)

    def crear_autonomo(self, nombre: str, contrasena: str, modo: str) -> ResultadoAuth:
        return self._crear(nombre, contrasena, tipo="autonomo", modo=modo)

    def crear_profesor(self, nombre: str, contrasena: str) -> ResultadoAuth:
        return self._crear(nombre, contrasena, tipo="profesor", modo=None)

    def crear_alumno(
        self, nombre: str, contrasena: str, modo: str, profesor_id: int
    ) -> ResultadoAuth:
        return self._crear(
            nombre, contrasena, tipo="alumno", modo=modo, profesor_id=profesor_id
        )

    def _crear(
        self,
        nombre: str,
        contrasena: str,
        tipo: str,
        modo: str | None,
        profesor_id: int | None = None,
    ) -> ResultadoAuth:
        nombre = nombre.strip()
        if not nombre:
            return ResultadoAuth(False, mensaje="El nombre no puede estar vacío.")
        if self.modelo_usuarios.buscar_por_nombre(nombre) is not None:
            return ResultadoAuth(False, mensaje="Ya existe un usuario con ese nombre.")
        ok, msg = security_service.validar_longitud(contrasena, tipo, modo)
        if not ok:
            return ResultadoAuth(False, mensaje=msg)
        usuario = self.modelo_usuarios.crear(nombre, contrasena, tipo, modo, profesor_id)
        return ResultadoAuth(True, usuario=usuario)
