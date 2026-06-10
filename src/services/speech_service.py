"""Servicio de síntesis de voz.

Dicta al usuario lo que debe escribir. Cada carácter se traduce a su nombre
fonético para que sea inequívoco en español neutro (por ejemplo "eñe",
"espacio", "punto"). Si pyttsx3 no está disponible, se degrada de forma
silenciosa a una cola en memoria que se puede inspeccionar en pruebas.
"""
from __future__ import annotations

import threading
from queue import Queue, Empty

try:
    import pyttsx3
    _PYTTSX3_DISPONIBLE = True
except Exception:
    pyttsx3 = None
    _PYTTSX3_DISPONIBLE = False


NOMBRES_CARACTERES = {
    " ": "espacio",
    "\n": "nueva línea",
    "\t": "tabulación",
    ".": "punto",
    ",": "coma",
    ";": "punto y coma",
    ":": "dos puntos",
    "?": "interrogación",
    "!": "exclamación",
    "¿": "abre interrogación",
    "¡": "abre exclamación",
    "-": "guion",
    "_": "guion bajo",
    "'": "apóstrofo",
    '"': "comillas",
    "(": "abre paréntesis",
    ")": "cierra paréntesis",
    "/": "barra",
    "\\": "barra invertida",
    "@": "arroba",
    "ñ": "eñe",
    "Ñ": "eñe mayúscula",
}


def nombre_caracter(c: str) -> str:
    if c in NOMBRES_CARACTERES:
        return NOMBRES_CARACTERES[c]
    if c.isdigit():
        return c
    if c.isalpha():
        return c.lower()
    return c


def deletrear(texto: str) -> str:
    """Convierte una cadena en su lectura carácter a carácter."""
    return ", ".join(nombre_caracter(c) for c in texto)


class ServicioVoz:
    """Cola de mensajes hablados en un hilo aparte para no bloquear la UI."""

    def __init__(self, activa: bool = True, velocidad: int = 170):
        self._activa = activa and _PYTTSX3_DISPONIBLE
        self._velocidad = velocidad
        self._cola: Queue[str] = Queue()
        self._historial: list[str] = []
        self._detener = threading.Event()
        self._hilo: threading.Thread | None = None
        self._voz_id: str | None = None
        if self._activa:
            self._voz_id = self._buscar_voz_espanol()
            self._iniciar_hilo()

    def _iniciar_hilo(self) -> None:
        self._hilo = threading.Thread(target=self._bucle, daemon=True)
        self._hilo.start()

    def _buscar_voz_espanol(self) -> str | None:
        try:
            motor = pyttsx3.init()
            try:
                for voz in motor.getProperty("voices"):
                    nombre = (voz.name or "").lower()
                    vid = (voz.id or "").lower()
                    if "spanish" in nombre or "espan" in nombre or "es-" in vid or "es_" in vid:
                        return voz.id
            finally:
                try:
                    motor.stop()
                except Exception:
                    pass
                del motor
        except Exception:
            return None
        return None

    def _bucle(self) -> None:
        # pyttsx3 tiene problemas conocidos al reutilizar el mismo motor para
        # varias locuciones desde un hilo: tras el primer runAndWait, los
        # siguientes suelen terminar inmediatamente sin hablar. Reinicializamos
        # el motor por cada mensaje para garantizar que se escuche todo.
        while not self._detener.is_set():
            try:
                texto = self._cola.get(timeout=0.2)
            except Empty:
                continue
            if texto is None:
                break
            self._hablar(texto)

    def _hablar(self, texto: str) -> None:
        try:
            motor = pyttsx3.init()
        except Exception:
            return
        try:
            motor.setProperty("rate", self._velocidad)
            if self._voz_id is not None:
                try:
                    motor.setProperty("voice", self._voz_id)
                except Exception:
                    pass
            motor.say(texto)
            motor.runAndWait()
        except Exception:
            pass
        finally:
            try:
                motor.stop()
            except Exception:
                pass

    def decir(self, texto: str) -> None:
        if not texto:
            return
        self._historial.append(texto)
        if self._activa:
            self._cola.put(texto)

    def dictar(self, texto: str) -> None:
        """Dicta al usuario lo que debe escribir, carácter por carácter."""
        if not texto:
            return
        self.decir("Escriba: " + deletrear(texto))

    def dictar_caracter(self, caracter: str) -> None:
        """Dicta la tecla que el usuario debe pulsar a continuación."""
        if caracter:
            self.decir(nombre_caracter(caracter))

    def dictar_unidad(self, texto: str) -> None:
        """Dicta una palabra o frase, nombrando los espacios finales.

        Por ejemplo, "sol " se dicta como "sol, espacio" para que el usuario
        sepa que debe pulsar espacio antes de la siguiente unidad.
        """
        if not texto:
            return
        nucleo = texto.rstrip()
        partes = [nucleo] if nucleo else []
        partes.extend(nombre_caracter(c) for c in texto[len(nucleo):])
        self.decir(", ".join(partes))

    def anunciar_objetivo(self, texto: str) -> None:
        """Lee primero el texto natural y luego lo deletrea."""
        if not texto:
            return
        self.decir("A continuación escriba la siguiente frase.")
        self.decir(texto)
        self.decir("Letra por letra: " + deletrear(texto))

    def acierto(self) -> None:
        self.decir("Bien")

    def error(self, esperado: str) -> None:
        self.decir("Error. Esperado " + nombre_caracter(esperado))

    def detener(self) -> None:
        self._detener.set()
        self._cola.put(None)  # type: ignore[arg-type]

    @property
    def historial(self) -> list[str]:
        return list(self._historial)

    @property
    def activa(self) -> bool:
        return self._activa
