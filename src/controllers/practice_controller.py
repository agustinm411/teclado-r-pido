"""Controlador de práctica.

Coordina la vista de práctica, el modelo de sesiones y el servicio de voz.
La voz dicta al usuario el texto objetivo y va anunciando cada carácter
correcto o erróneo en tiempo real.
"""
from __future__ import annotations

import time
from dataclasses import dataclass

from src.models.lesson_model import Leccion
from src.models.session_model import ModeloSesiones
from src.models.config_model import ModeloConfiguracion, ConfiguracionAlumno
from src.services.speech_service import ServicioVoz, nombre_caracter
from src.services.sound_service import ServicioSonido


@dataclass
class EstadoPractica:
    leccion: Leccion
    posicion: int = 0
    aciertos: int = 0
    errores: int = 0
    inicio: float = 0.0
    fin: float | None = None
    terminada: bool = False

    @property
    def total(self) -> int:
        return len(self.leccion.contenido)

    @property
    def transcurrido(self) -> float:
        fin = self.fin if self.fin is not None else time.monotonic()
        return max(0.0, fin - self.inicio)

    @property
    def precision_pct(self) -> float:
        total = self.aciertos + self.errores
        return 100.0 * self.aciertos / total if total else 100.0

    @property
    def ppm(self) -> float:
        minutos = self.transcurrido / 60.0
        if minutos <= 0:
            return 0.0
        return (self.aciertos / 5.0) / minutos


class ControladorPractica:
    def __init__(
        self,
        modelo_sesiones: ModeloSesiones,
        modelo_config: ModeloConfiguracion | None,
        voz: ServicioVoz,
        sonido: ServicioSonido,
    ):
        self.modelo_sesiones = modelo_sesiones
        self.modelo_config = modelo_config
        self.voz = voz
        self.sonido = sonido
        self.estado: EstadoPractica | None = None
        self._config: ConfiguracionAlumno | None = None
        self._usuario_id: int | None = None
        self._modo: str = "adultos"

    def iniciar(
        self,
        leccion: Leccion,
        usuario_id: int,
        modo: str,
        config: ConfiguracionAlumno | None = None,
    ) -> EstadoPractica:
        self.estado = EstadoPractica(leccion=leccion, inicio=time.monotonic())
        self._config = config
        self._usuario_id = usuario_id
        self._modo = modo
        self.voz.anunciar_objetivo(leccion.contenido)
        return self.estado

    def caracter_esperado(self) -> str | None:
        if not self.estado or self.estado.terminada:
            return None
        if self.estado.posicion >= self.estado.total:
            return None
        return self.estado.leccion.contenido[self.estado.posicion]

    def procesar_tecla(self, tecla: str) -> tuple[bool, bool]:
        """Devuelve (correcto, terminada)."""
        if not self.estado or self.estado.terminada:
            return False, True
        esperado = self.caracter_esperado()
        if esperado is None:
            return False, True
        correcto = tecla == esperado
        if correcto:
            self.estado.aciertos += 1
            self.estado.posicion += 1
            self.sonido.acierto()
        else:
            self.estado.errores += 1
            self.sonido.error()
            self.voz.error(esperado)
        if self.estado.posicion >= self.estado.total:
            self._finalizar()
        return correcto, self.estado.terminada

    def repetir_siguiente(self) -> None:
        """Vuelve a decir en voz alta el carácter pendiente (atajo de ayuda)."""
        esperado = self.caracter_esperado()
        if esperado is not None:
            self.voz.decir("Siguiente: " + nombre_caracter(esperado))

    def repetir_objetivo(self) -> None:
        if self.estado:
            self.voz.anunciar_objetivo(self.estado.leccion.contenido)

    def _finalizar(self) -> None:
        if not self.estado:
            return
        self.estado.fin = time.monotonic()
        self.estado.terminada = True
        aprobada = self._evaluar_aprobacion()
        if self._usuario_id is not None:
            self.modelo_sesiones.registrar(
                usuario_id=self._usuario_id,
                leccion_id=self.estado.leccion.id,
                ppm=self.estado.ppm,
                precision_pct=self.estado.precision_pct,
                duracion_seg=self.estado.transcurrido,
                aprobada=aprobada,
                modo=self._modo,
            )
        if aprobada:
            self.voz.decir(
                f"Lección aprobada. {int(self.estado.ppm)} palabras por minuto, "
                f"{int(self.estado.precision_pct)} por ciento de precisión."
            )
            self.sonido.aplausos()
        else:
            self.voz.decir(
                f"Lección no aprobada. {int(self.estado.ppm)} palabras por minuto, "
                f"{int(self.estado.precision_pct)} por ciento de precisión."
            )

    def _evaluar_aprobacion(self) -> bool:
        if not self.estado:
            return False
        ppm_min = self._config.ppm_minimo if self._config else 0
        prec_min = self._config.precision_minima if self._config else 0
        return self.estado.ppm >= ppm_min and self.estado.precision_pct >= prec_min
