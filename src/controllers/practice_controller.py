"""Controlador de práctica.

Coordina la vista de práctica, el modelo de sesiones y el servicio de voz.
La voz dicta el ejercicio de forma progresiva: en lecciones de caracteres
anuncia una tecla y espera a que el usuario la pulse antes de dictar la
siguiente; en lecciones de palabras o frases dicta una unidad completa y
espera a que el usuario la escriba para continuar con la próxima.
"""
from __future__ import annotations

import re
import time
from dataclasses import dataclass

from src.models.lesson_model import Leccion
from src.models.session_model import ModeloSesiones
from src.models.config_model import ModeloConfiguracion, ConfiguracionAlumno
from src.services.speech_service import ServicioVoz, nombre_caracter
from src.services.sound_service import ServicioSonido


TIPO_CARACTERES = "caracteres"
TIPO_PALABRAS = "palabras"
TIPO_FRASES = "frases"

_CLAVES_FRASES = ("frase", "cuento", "texto", "examen", "velocidad")

INTRODUCCIONES = {
    TIPO_CARACTERES: "A continuación, escriba las teclas que se le dictan, una por una.",
    TIPO_PALABRAS: "A continuación, escriba las palabras que se le dictan, una por una.",
    TIPO_FRASES: "A continuación, escriba las frases que se le dictan, una por una.",
}


def detectar_tipo_ejercicio(leccion: Leccion) -> str:
    """Clasifica la lección como ejercicio de caracteres, palabras o frases.

    Se apoya en el nombre y la descripción de la lección y, como último
    recurso, en la puntuación de fin de oración del contenido.
    """
    texto = f"{leccion.nombre} {leccion.descripcion or ''}".lower()
    if any(clave in texto for clave in _CLAVES_FRASES):
        return TIPO_FRASES
    if "palabra" in texto:
        return TIPO_PALABRAS
    if re.search(r"[.?!](?:\s|$)", leccion.contenido):
        return TIPO_FRASES
    return TIPO_CARACTERES


def segmentar_contenido(contenido: str, tipo: str) -> list[tuple[int, int]]:
    """Divide el contenido en unidades de dictado como pares (inicio, fin).

    Cada palabra o frase incluye los espacios que la siguen, de modo que la
    siguiente unidad se dicte recién cuando el usuario terminó la anterior
    por completo, separador incluido.
    """
    if tipo == TIPO_CARACTERES:
        return [(i, i + 1) for i in range(len(contenido))]
    if tipo == TIPO_PALABRAS:
        unidades: list[tuple[int, int]] = []
        i, n = 0, len(contenido)
        while i < n:
            j = i
            while j < n and not contenido[j].isspace():
                j += 1
            while j < n and contenido[j].isspace():
                j += 1
            unidades.append((i, j))
            i = j
        return unidades
    unidades = []
    i = 0
    for corte in re.finditer(r"[.?!]+\s*", contenido):
        unidades.append((i, corte.end()))
        i = corte.end()
    if i < len(contenido):
        unidades.append((i, len(contenido)))
    return unidades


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
        self._tipo: str = TIPO_CARACTERES
        self._unidades: list[tuple[int, int]] = []
        self._unidad_actual: int = 0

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
        self._tipo = detectar_tipo_ejercicio(leccion)
        self._unidades = segmentar_contenido(leccion.contenido, self._tipo)
        self._unidad_actual = 0
        self.voz.decir(INTRODUCCIONES[self._tipo])
        self._dictar_unidad_actual()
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
        unidad_completada = False
        if correcto:
            self.estado.aciertos += 1
            self.estado.posicion += 1
            self.sonido.acierto()
            if self.estado.posicion >= self._fin_unidad_actual():
                self._unidad_actual += 1
                unidad_completada = True
        else:
            self.estado.errores += 1
            self.sonido.error()
            self.voz.error(esperado)
        if self.estado.posicion >= self.estado.total:
            self._finalizar()
        elif unidad_completada:
            self._dictar_unidad_actual()
        return correcto, self.estado.terminada

    def _fin_unidad_actual(self) -> int:
        if not self.estado or self._unidad_actual >= len(self._unidades):
            return self.estado.total if self.estado else 0
        return self._unidades[self._unidad_actual][1]

    def _dictar_unidad_actual(self) -> None:
        if not self.estado or self._unidad_actual >= len(self._unidades):
            return
        inicio, fin = self._unidades[self._unidad_actual]
        fragmento = self.estado.leccion.contenido[inicio:fin]
        if self._tipo == TIPO_CARACTERES:
            self.voz.dictar_caracter(fragmento)
        else:
            self.voz.dictar_unidad(fragmento)

    def repetir_siguiente(self) -> None:
        """Vuelve a decir en voz alta el carácter pendiente (atajo de ayuda)."""
        esperado = self.caracter_esperado()
        if esperado is not None:
            self.voz.decir("Siguiente: " + nombre_caracter(esperado))

    def repetir_objetivo(self) -> None:
        """Repite el dictado de la unidad pendiente (tecla, palabra o frase)."""
        self._dictar_unidad_actual()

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
        if self._tipo == TIPO_CARACTERES:
            # En el dictado tecla por tecla el ritmo lo marca la voz, no el
            # alumno, así que solo se evalúa la precisión.
            return self.estado.precision_pct >= prec_min
        return self.estado.ppm >= ppm_min and self.estado.precision_pct >= prec_min
