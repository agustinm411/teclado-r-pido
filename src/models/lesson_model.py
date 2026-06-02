"""Modelo de lecciones."""
from __future__ import annotations

from dataclasses import dataclass

from src.models.database import BaseDatos


@dataclass
class Leccion:
    id: int
    nivel: int
    nombre: str
    contenido: str
    modo: str
    descripcion: str | None


class ModeloLecciones:
    def __init__(self, bd: BaseDatos):
        self.bd = bd

    def _fila(self, fila) -> Leccion:
        return Leccion(
            id=fila["id"],
            nivel=fila["nivel"],
            nombre=fila["nombre"],
            contenido=fila["contenido"],
            modo=fila["modo"],
            descripcion=fila["descripcion"],
        )

    def crear(
        self, nivel: int, nombre: str, contenido: str, modo: str, descripcion: str = ""
    ) -> Leccion:
        with self.bd.conexion:
            cur = self.bd.conexion.execute(
                """INSERT INTO lecciones (nivel, nombre, contenido, modo, descripcion)
                VALUES (?, ?, ?, ?, ?)""",
                (nivel, nombre, contenido, modo, descripcion),
            )
        return self.buscar(cur.lastrowid)  # type: ignore[return-value]

    def buscar(self, lid: int) -> Leccion | None:
        fila = self.bd.conexion.execute(
            "SELECT * FROM lecciones WHERE id = ?", (lid,)
        ).fetchone()
        return self._fila(fila) if fila else None

    def listar_por_modo(self, modo: str) -> list[Leccion]:
        filas = self.bd.conexion.execute(
            """SELECT * FROM lecciones
            WHERE modo = ? OR modo = 'ambos'
            ORDER BY nivel, id""",
            (modo,),
        ).fetchall()
        return [self._fila(f) for f in filas]

    def contar(self) -> int:
        return self.bd.conexion.execute(
            "SELECT COUNT(*) AS c FROM lecciones"
        ).fetchone()["c"]
