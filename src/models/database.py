"""Conexión SQLite y creación del esquema."""
from __future__ import annotations

import os
import sqlite3
from pathlib import Path


RUTA_BD_POR_DEFECTO = Path.home() / ".teclaexperta" / "datos.db"


ESQUEMA = """
CREATE TABLE IF NOT EXISTS usuarios (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre TEXT NOT NULL UNIQUE,
    hash_contrasena TEXT NOT NULL,
    salt TEXT NOT NULL,
    tipo TEXT NOT NULL CHECK (tipo IN ('profesor','alumno','autonomo')),
    modo TEXT CHECK (modo IN ('ninos','adultos')),
    profesor_id INTEGER,
    ia_habilitada INTEGER NOT NULL DEFAULT 0,
    fecha_creacion TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY (profesor_id) REFERENCES usuarios(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS lecciones (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nivel INTEGER NOT NULL,
    nombre TEXT NOT NULL,
    contenido TEXT NOT NULL,
    modo TEXT NOT NULL CHECK (modo IN ('ninos','adultos','ambos')),
    descripcion TEXT,
    creada_por INTEGER REFERENCES usuarios(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS configuracion_alumno (
    alumno_id INTEGER NOT NULL,
    leccion_id INTEGER NOT NULL,
    habilitada INTEGER NOT NULL DEFAULT 1,
    ppm_minimo INTEGER NOT NULL DEFAULT 15,
    precision_minima INTEGER NOT NULL DEFAULT 85,
    aprobaciones_requeridas INTEGER NOT NULL DEFAULT 1,
    intentos_max INTEGER NOT NULL DEFAULT 5,
    avance_automatico INTEGER NOT NULL DEFAULT 1,
    nivel_actual INTEGER NOT NULL DEFAULT 1,
    PRIMARY KEY (alumno_id, leccion_id),
    FOREIGN KEY (alumno_id) REFERENCES usuarios(id) ON DELETE CASCADE,
    FOREIGN KEY (leccion_id) REFERENCES lecciones(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS sesiones (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    usuario_id INTEGER NOT NULL,
    leccion_id INTEGER NOT NULL,
    fecha TEXT NOT NULL DEFAULT (datetime('now')),
    ppm REAL NOT NULL,
    precision_pct REAL NOT NULL,
    duracion_seg REAL NOT NULL,
    aprobada INTEGER NOT NULL,
    modo TEXT NOT NULL,
    FOREIGN KEY (usuario_id) REFERENCES usuarios(id) ON DELETE CASCADE,
    FOREIGN KEY (leccion_id) REFERENCES lecciones(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS preferencias (
    clave TEXT PRIMARY KEY,
    valor TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS logros (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    usuario_id INTEGER NOT NULL,
    nombre_logro TEXT NOT NULL,
    descripcion TEXT,
    fecha_obtenido TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY (usuario_id) REFERENCES usuarios(id) ON DELETE CASCADE
);
"""


class BaseDatos:
    def __init__(self, ruta: Path | str | None = None):
        self.ruta = Path(ruta) if ruta else RUTA_BD_POR_DEFECTO
        os.makedirs(self.ruta.parent, exist_ok=True)
        self.conexion = sqlite3.connect(str(self.ruta))
        self.conexion.row_factory = sqlite3.Row
        self.conexion.execute("PRAGMA foreign_keys = ON")
        self._crear_esquema()

    def _crear_esquema(self) -> None:
        with self.conexion:
            self.conexion.executescript(ESQUEMA)
        self._migrar()

    def _migrar(self) -> None:
        """Añade columnas nuevas a bases de datos creadas con esquemas previos."""
        migraciones = [
            ("usuarios", "ia_habilitada",
             "ALTER TABLE usuarios ADD COLUMN ia_habilitada INTEGER NOT NULL DEFAULT 0"),
            ("lecciones", "creada_por",
             "ALTER TABLE lecciones ADD COLUMN creada_por INTEGER "
             "REFERENCES usuarios(id) ON DELETE CASCADE"),
        ]
        for tabla, columna, sentencia in migraciones:
            existentes = {
                fila["name"]
                for fila in self.conexion.execute(f"PRAGMA table_info({tabla})")
            }
            if columna not in existentes:
                with self.conexion:
                    self.conexion.execute(sentencia)

    def cerrar(self) -> None:
        self.conexion.close()
