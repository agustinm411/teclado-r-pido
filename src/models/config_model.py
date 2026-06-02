"""Modelo de configuración por alumno y lección."""
from __future__ import annotations

from dataclasses import dataclass

from src.models.database import BaseDatos


@dataclass
class ConfiguracionAlumno:
    alumno_id: int
    leccion_id: int
    habilitada: bool
    ppm_minimo: int
    precision_minima: int
    aprobaciones_requeridas: int
    intentos_max: int
    avance_automatico: bool
    nivel_actual: int


CONFIG_POR_DEFECTO = dict(
    habilitada=True,
    ppm_minimo=15,
    precision_minima=85,
    aprobaciones_requeridas=1,
    intentos_max=5,
    avance_automatico=True,
    nivel_actual=1,
)


class ModeloConfiguracion:
    def __init__(self, bd: BaseDatos):
        self.bd = bd

    def _fila(self, fila) -> ConfiguracionAlumno:
        return ConfiguracionAlumno(
            alumno_id=fila["alumno_id"],
            leccion_id=fila["leccion_id"],
            habilitada=bool(fila["habilitada"]),
            ppm_minimo=fila["ppm_minimo"],
            precision_minima=fila["precision_minima"],
            aprobaciones_requeridas=fila["aprobaciones_requeridas"],
            intentos_max=fila["intentos_max"],
            avance_automatico=bool(fila["avance_automatico"]),
            nivel_actual=fila["nivel_actual"],
        )

    def obtener_o_crear(self, alumno_id: int, leccion_id: int) -> ConfiguracionAlumno:
        fila = self.bd.conexion.execute(
            """SELECT * FROM configuracion_alumno
            WHERE alumno_id = ? AND leccion_id = ?""",
            (alumno_id, leccion_id),
        ).fetchone()
        if fila:
            return self._fila(fila)
        with self.bd.conexion:
            self.bd.conexion.execute(
                """INSERT INTO configuracion_alumno
                (alumno_id, leccion_id, habilitada, ppm_minimo, precision_minima,
                 aprobaciones_requeridas, intentos_max, avance_automatico, nivel_actual)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)""",
                (
                    alumno_id,
                    leccion_id,
                    int(CONFIG_POR_DEFECTO["habilitada"]),
                    CONFIG_POR_DEFECTO["ppm_minimo"],
                    CONFIG_POR_DEFECTO["precision_minima"],
                    CONFIG_POR_DEFECTO["aprobaciones_requeridas"],
                    CONFIG_POR_DEFECTO["intentos_max"],
                    int(CONFIG_POR_DEFECTO["avance_automatico"]),
                    CONFIG_POR_DEFECTO["nivel_actual"],
                ),
            )
        return self.obtener_o_crear(alumno_id, leccion_id)

    def actualizar(self, alumno_id: int, leccion_id: int, **campos) -> None:
        if not campos:
            return
        self.obtener_o_crear(alumno_id, leccion_id)
        partes = []
        valores: list = []
        for k, v in campos.items():
            partes.append(f"{k} = ?")
            valores.append(int(v) if isinstance(v, bool) else v)
        valores.extend([alumno_id, leccion_id])
        with self.bd.conexion:
            self.bd.conexion.execute(
                f"""UPDATE configuracion_alumno SET {', '.join(partes)}
                WHERE alumno_id = ? AND leccion_id = ?""",
                valores,
            )

    def listar_alumno(self, alumno_id: int) -> list[ConfiguracionAlumno]:
        filas = self.bd.conexion.execute(
            """SELECT * FROM configuracion_alumno WHERE alumno_id = ?
            ORDER BY leccion_id""",
            (alumno_id,),
        ).fetchall()
        return [self._fila(f) for f in filas]
