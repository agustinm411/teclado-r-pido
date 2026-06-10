"""Modelo de preferencias globales de la aplicación (clave/valor)."""
from __future__ import annotations

from src.models.database import BaseDatos


class ModeloPreferencias:
    def __init__(self, bd: BaseDatos):
        self.bd = bd

    def obtener(self, clave: str, por_defecto: str | None = None) -> str | None:
        fila = self.bd.conexion.execute(
            "SELECT valor FROM preferencias WHERE clave = ?", (clave,)
        ).fetchone()
        return fila["valor"] if fila else por_defecto

    def establecer(self, clave: str, valor: str) -> None:
        with self.bd.conexion:
            self.bd.conexion.execute(
                """INSERT INTO preferencias (clave, valor) VALUES (?, ?)
                ON CONFLICT(clave) DO UPDATE SET valor = excluded.valor""",
                (clave, valor),
            )
