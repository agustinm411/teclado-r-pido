"""Servicio de síntesis de voz.

Dicta al usuario lo que debe escribir. Cada carácter se traduce a su nombre
fonético para que sea inequívoco en español neutro (por ejemplo "eñe",
"espacio", "punto"). Si pyttsx3 no está disponible, se degrada de forma
silenciosa a una cola en memoria que se puede inspeccionar en pruebas.
"""
from __future__ import annotations

import sys
import threading
from queue import Queue, Empty

try:
    import pyttsx3
    _PYTTSX3_DISPONIBLE = True
except Exception:
    pyttsx3 = None
    _PYTTSX3_DISPONIBLE = False

if sys.platform == "win32":
    try:
        import winreg
    except Exception:
        winreg = None
else:
    winreg = None

# Categoría de voces SAPI 5. En Windows de 64 bits existe en dos vistas del
# registro: la de 64 bits (la única que enumera pyttsx3 desde Python de 64
# bits) y la de 32 bits, que se materializa bajo WOW6432Node.
_RUTA_TOKENS_SAPI = r"SOFTWARE\Microsoft\Speech\Voices\Tokens"
_RAIZ_TOKENS_32BITS = (
    r"HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Speech\Voices\Tokens"
)


def _voces_sapi_32bits() -> list[tuple[str, str]]:
    """Enumera las voces SAPI 5 registradas en la vista de 32 bits del registro.

    pyttsx3 sobre Python de 64 bits solo ve las voces de la vista de 64 bits;
    las instaladas únicamente para aplicaciones de 32 bits viven bajo
    WOW6432Node y hay que leerlas explícitamente. Devuelve pares (id, nombre)
    donde el id es la ruta completa del token, utilizable por SAPI.
    """
    if winreg is None:
        return []
    voces: list[tuple[str, str]] = []
    try:
        clave = winreg.OpenKey(
            winreg.HKEY_LOCAL_MACHINE, _RUTA_TOKENS_SAPI, 0,
            winreg.KEY_READ | winreg.KEY_WOW64_32KEY,
        )
    except OSError:
        return []
    with clave:
        for indice in range(winreg.QueryInfoKey(clave)[0]):
            try:
                nombre_token = winreg.EnumKey(clave, indice)
                try:
                    nombre = winreg.QueryValue(clave, nombre_token)
                except OSError:
                    nombre = ""
                voces.append((
                    _RAIZ_TOKENS_32BITS + "\\" + nombre_token,
                    nombre or nombre_token,
                ))
            except OSError:
                continue
    return voces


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

    def __init__(self, activa: bool = True, velocidad: int = 170,
                 voz_id: str | None = None):
        self._activa = activa and _PYTTSX3_DISPONIBLE
        self._velocidad = velocidad
        self._cola: Queue[str] = Queue()
        self._historial: list[str] = []
        self._detener = threading.Event()
        self._hilo: threading.Thread | None = None
        self._voz_id: str | None = None
        if self._activa:
            self._voz_id = self._elegir_voz_inicial(voz_id)
            self._iniciar_hilo()

    def _iniciar_hilo(self) -> None:
        self._hilo = threading.Thread(target=self._bucle, daemon=True)
        self._hilo.start()

    def listar_voces(self) -> list[tuple[str, str]]:
        """Devuelve las voces instaladas en el sistema como pares (id, nombre).

        En Windows enumera las voces SAPI 5 de 64 y de 32 bits (estas últimas
        leyendo la vista WOW6432Node del registro, invisible para pyttsx3); en
        otras plataformas, las del motor que use pyttsx3. Si pyttsx3 no está
        disponible, lista vacía.
        """
        if not _PYTTSX3_DISPONIBLE:
            return []
        voces: list[tuple[str, str]] = []
        try:
            motor = pyttsx3.init()
            try:
                for voz in motor.getProperty("voices"):
                    if voz.id:
                        voces.append((voz.id, voz.name or voz.id))
            finally:
                try:
                    motor.stop()
                except Exception:
                    pass
                del motor
        except Exception:
            return []
        # Las voces registradas en ambas vistas comparten el nombre del token
        # (último tramo de la ruta); solo añadimos las exclusivas de 32 bits.
        conocidas = {vid.rsplit("\\", 1)[-1].lower() for vid, _ in voces}
        for vid, nombre in _voces_sapi_32bits():
            if vid.rsplit("\\", 1)[-1].lower() not in conocidas:
                voces.append((vid, nombre))
        return voces

    def _elegir_voz_inicial(self, preferida: str | None) -> str | None:
        """Usa la voz preferida si sigue instalada; si no, busca una en español."""
        voces = self.listar_voces()
        if preferida and any(vid == preferida for vid, _ in voces):
            return preferida
        for vid, nombre in voces:
            nombre = nombre.lower()
            vid_min = vid.lower()
            if "spanish" in nombre or "espan" in nombre or "es-" in vid_min or "es_" in vid_min:
                return vid
        return None

    def establecer_voz(self, voz_id: str | None) -> None:
        """Cambia la voz del dictado; surte efecto en el siguiente mensaje."""
        self._voz_id = voz_id

    @property
    def voz_id(self) -> str | None:
        return self._voz_id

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
        if self._voz_id and "wow6432node" in self._voz_id.lower():
            # pyttsx3 no puede seleccionar estos tokens (su GetVoices solo
            # enumera la vista de 64 bits); hablamos con SAPI directamente y,
            # si el motor de la voz no carga, seguimos con la voz por defecto.
            if self._hablar_sapi_32bits(texto):
                return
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

    def _hablar_sapi_32bits(self, texto: str) -> bool:
        """Habla con SAPI usando un token de la vista de 32 bits del registro.

        Devuelve False si la voz no pudo usarse (por ejemplo, si su motor solo
        existe como DLL de 32 bits y no puede cargarse en un proceso de 64
        bits) para que el llamador recurra a la voz por defecto.
        """
        try:
            import comtypes
            from comtypes.client import CreateObject
        except Exception:
            return False
        try:
            comtypes.CoInitialize()
        except Exception:
            pass
        try:
            token = CreateObject("SAPI.SpObjectToken")
            token.SetId(self._voz_id, "", False)
            motor = CreateObject("SAPI.SpVoice")
            motor.Voice = token
            # SAPI usa un rango -10..10; pyttsx3 mapea sus palabras por minuto
            # con (velocidad - 200) / 10, así que replicamos esa conversión.
            motor.Rate = max(-10, min(10, int((self._velocidad - 200) / 10)))
            motor.Speak(texto)
            return True
        except Exception:
            return False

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
