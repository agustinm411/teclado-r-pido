"""Modelo de usuarios: profesor, alumno y autónomo."""
from __future__ import annotations

from dataclasses import dataclass

from src.models.database import BaseDatos
from src.services import security_service


@dataclass
class Usuario:
    id: int
    nombre: str
    tipo: str
    modo: str | None
    profesor_id: int | None
    fecha_creacion: str
    ia_habilitada: bool = False


class ModeloUsuarios:
    def __init__(self, bd: BaseDatos):
        self.bd = bd

    def _fila_a_usuario(self, fila) -> Usuario:
        return Usuario(
            id=fila["id"],
            nombre=fila["nombre"],
            tipo=fila["tipo"],
            modo=fila["modo"],
            profesor_id=fila["profesor_id"],
            fecha_creacion=fila["fecha_creacion"],
            ia_habilitada=bool(fila["ia_habilitada"]),
        )

    def crear(
        self,
        nombre: str,
        contrasena: str,
        tipo: str,
        modo: str | None = None,
        profesor_id: int | None = None,
    ) -> Usuario:
        salt = security_service.generar_salt()
        h = security_service.hash_contrasena(contrasena, salt)
        with self.bd.conexion:
            cur = self.bd.conexion.execute(
                """INSERT INTO usuarios
                (nombre, hash_contrasena, salt, tipo, modo, profesor_id)
                VALUES (?, ?, ?, ?, ?, ?)""",
                (nombre, h, salt, tipo, modo, profesor_id),
            )
        return self.buscar_por_id(cur.lastrowid)  # type: ignore[return-value]

    def buscar_por_id(self, uid: int) -> Usuario | None:
        fila = self.bd.conexion.execute(
            "SELECT * FROM usuarios WHERE id = ?", (uid,)
        ).fetchone()
        return self._fila_a_usuario(fila) if fila else None

    def buscar_por_nombre(self, nombre: str) -> Usuario | None:
        fila = self.bd.conexion.execute(
            "SELECT * FROM usuarios WHERE nombre = ?", (nombre,)
        ).fetchone()
        return self._fila_a_usuario(fila) if fila else None

    def autenticar(self, nombre: str, contrasena: str) -> Usuario | None:
        fila = self.bd.conexion.execute(
            "SELECT * FROM usuarios WHERE nombre = ?", (nombre,)
        ).fetchone()
        if fila is None:
            return None
        if security_service.verificar(contrasena, fila["salt"], fila["hash_contrasena"]):
            return self._fila_a_usuario(fila)
        return None

    def listar_alumnos(self, profesor_id: int) -> list[Usuario]:
        filas = self.bd.conexion.execute(
            "SELECT * FROM usuarios WHERE profesor_id = ? ORDER BY nombre",
            (profesor_id,),
        ).fetchall()
        return [self._fila_a_usuario(f) for f in filas]

    def restablecer_contrasena(self, uid: int, nueva: str) -> None:
        salt = security_service.generar_salt()
        h = security_service.hash_contrasena(nueva, salt)
        with self.bd.conexion:
            self.bd.conexion.execute(
                "UPDATE usuarios SET hash_contrasena = ?, salt = ? WHERE id = ?",
                (h, salt, uid),
            )

    def establecer_ia(self, uid: int, habilitada: bool) -> None:
        with self.bd.conexion:
            self.bd.conexion.execute(
                "UPDATE usuarios SET ia_habilitada = ? WHERE id = ?",
                (int(habilitada), uid),
            )

    def cambiar_modo(self, uid: int, modo: str) -> None:
        with self.bd.conexion:
            self.bd.conexion.execute(
                "UPDATE usuarios SET modo = ? WHERE id = ?", (modo, uid)
            )

    def eliminar(self, uid: int) -> None:
        with self.bd.conexion:
            self.bd.conexion.execute("DELETE FROM usuarios WHERE id = ?", (uid,))
