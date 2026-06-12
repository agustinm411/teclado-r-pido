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
    creada_por: int | None = None


# Condición que excluye los ejercicios efímeros generados por alumnos con IA:
# solo se listan las lecciones del sistema (creada_por NULL) o de profesores.
_SOLO_VISIBLES = (
    "(creada_por IS NULL OR creada_por IN "
    "(SELECT id FROM usuarios WHERE tipo = 'profesor'))"
)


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
            creada_por=fila["creada_por"],
        )

    def crear(
        self,
        nivel: int,
        nombre: str,
        contenido: str,
        modo: str,
        descripcion: str = "",
        creada_por: int | None = None,
    ) -> Leccion:
        with self.bd.conexion:
            cur = self.bd.conexion.execute(
                """INSERT INTO lecciones
                (nivel, nombre, contenido, modo, descripcion, creada_por)
                VALUES (?, ?, ?, ?, ?, ?)""",
                (nivel, nombre, contenido, modo, descripcion, creada_por),
            )
        return self.buscar(cur.lastrowid)  # type: ignore[return-value]

    def actualizar(self, lid: int, **campos) -> None:
        permitidos = {"nivel", "nombre", "contenido", "modo", "descripcion"}
        invalidos = set(campos) - permitidos
        if invalidos:
            raise ValueError(f"Campos no editables: {', '.join(sorted(invalidos))}")
        if not campos:
            return
        partes = [f"{k} = ?" for k in campos]
        valores = list(campos.values()) + [lid]
        with self.bd.conexion:
            self.bd.conexion.execute(
                f"UPDATE lecciones SET {', '.join(partes)} WHERE id = ?", valores
            )

    def eliminar(self, lid: int) -> None:
        with self.bd.conexion:
            self.bd.conexion.execute("DELETE FROM lecciones WHERE id = ?", (lid,))

    def buscar(self, lid: int) -> Leccion | None:
        fila = self.bd.conexion.execute(
            "SELECT * FROM lecciones WHERE id = ?", (lid,)
        ).fetchone()
        return self._fila(fila) if fila else None

    def listar_por_modo(self, modo: str) -> list[Leccion]:
        filas = self.bd.conexion.execute(
            f"""SELECT * FROM lecciones
            WHERE (modo = ? OR modo = 'ambos') AND {_SOLO_VISIBLES}
            ORDER BY nivel, id""",
            (modo,),
        ).fetchall()
        return [self._fila(f) for f in filas]

    def listar_todas(self) -> list[Leccion]:
        """Todas las lecciones visibles (del sistema y de profesores)."""
        filas = self.bd.conexion.execute(
            f"""SELECT * FROM lecciones WHERE {_SOLO_VISIBLES}
            ORDER BY modo, nivel, id""",
        ).fetchall()
        return [self._fila(f) for f in filas]

    def contar(self) -> int:
        return self.bd.conexion.execute(
            "SELECT COUNT(*) AS c FROM lecciones"
        ).fetchone()["c"]
