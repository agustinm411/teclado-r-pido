"""Modelo de sesiones de práctica."""
from __future__ import annotations

from dataclasses import dataclass

from src.models.database import BaseDatos


@dataclass
class Sesion:
    id: int
    usuario_id: int
    leccion_id: int
    fecha: str
    ppm: float
    precision_pct: float
    duracion_seg: float
    aprobada: bool
    modo: str


class ModeloSesiones:
    def __init__(self, bd: BaseDatos):
        self.bd = bd

    def _fila(self, fila) -> Sesion:
        return Sesion(
            id=fila["id"],
            usuario_id=fila["usuario_id"],
            leccion_id=fila["leccion_id"],
            fecha=fila["fecha"],
            ppm=fila["ppm"],
            precision_pct=fila["precision_pct"],
            duracion_seg=fila["duracion_seg"],
            aprobada=bool(fila["aprobada"]),
            modo=fila["modo"],
        )

    def registrar(
        self,
        usuario_id: int,
        leccion_id: int,
        ppm: float,
        precision_pct: float,
        duracion_seg: float,
        aprobada: bool,
        modo: str,
    ) -> Sesion:
        with self.bd.conexion:
            cur = self.bd.conexion.execute(
                """INSERT INTO sesiones
                (usuario_id, leccion_id, ppm, precision_pct, duracion_seg, aprobada, modo)
                VALUES (?, ?, ?, ?, ?, ?, ?)""",
                (usuario_id, leccion_id, ppm, precision_pct, duracion_seg, int(aprobada), modo),
            )
        fila = self.bd.conexion.execute(
            "SELECT * FROM sesiones WHERE id = ?", (cur.lastrowid,)
        ).fetchone()
        return self._fila(fila)

    def historial(self, usuario_id: int, limite: int = 50) -> list[Sesion]:
        filas = self.bd.conexion.execute(
            """SELECT * FROM sesiones WHERE usuario_id = ?
            ORDER BY fecha DESC LIMIT ?""",
            (usuario_id, limite),
        ).fetchall()
        return [self._fila(f) for f in filas]

    def aprobaciones_consecutivas(self, usuario_id: int, leccion_id: int) -> int:
        filas = self.bd.conexion.execute(
            """SELECT aprobada FROM sesiones
            WHERE usuario_id = ? AND leccion_id = ?
            ORDER BY fecha DESC LIMIT 10""",
            (usuario_id, leccion_id),
        ).fetchall()
        cuenta = 0
        for f in filas:
            if f["aprobada"]:
                cuenta += 1
            else:
                break
        return cuenta
