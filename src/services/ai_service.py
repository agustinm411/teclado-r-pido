"""Servicio de generación de ejercicios con IA (API de Google Gemini).

Genera textos de práctica de mecanografía adaptados al modo (niños/adultos)
y al nivel. Si el paquete google-genai no está instalado o no hay clave de
API, el servicio se declara no disponible y la interfaz explica el motivo,
igual que hace el servicio de voz cuando falta pyttsx3.

La clave se toma del argumento del constructor (por ejemplo, guardada en
preferencias) o de la variable de entorno GEMINI_API_KEY.
"""
from __future__ import annotations

import os

try:
    from google import genai
    from google.genai import types as genai_types
    _GEMINI_DISPONIBLE = True
except Exception:
    genai = None
    genai_types = None
    _GEMINI_DISPONIBLE = False

from src.services.speech_service import NOMBRES_CARACTERES

# Modelo único de la aplicación. No es configurable por el usuario para
# mantener un coste y un comportamiento predecibles.
MODELO = "gemini-2.5-flash-lite"

_DESCRIPCION_NIVELES = {
    1: "solo letras de la fila base del teclado (a s d f g h j k l ñ), "
       "en sílabas o palabras muy cortas",
    2: "palabras cortas y frecuentes, sin signos de puntuación",
    3: "frases cortas y sencillas con punto final",
    4: "frases que incluyan algunos números",
    5: "un texto corrido de dos o tres oraciones",
    6: "un texto corrido de tres o cuatro oraciones, con puntuación variada",
}


def _limpiar(texto: str) -> str:
    """Deja solo caracteres que la aplicación sabe dictar por voz."""
    texto = texto.strip().strip('"').strip("'")
    filtrado = []
    for c in texto.replace("\n", " "):
        if c.isalpha() or c.isdigit() or c in NOMBRES_CARACTERES:
            filtrado.append(c)
    return " ".join("".join(filtrado).split())


class ServicioIA:
    """Cliente de la API de Google Gemini para generar ejercicios de práctica."""

    def __init__(self, api_key: str | None = None):
        self._api_key = api_key or os.environ.get("GEMINI_API_KEY")
        self._cliente = None

    @property
    def disponible(self) -> bool:
        return _GEMINI_DISPONIBLE and bool(self._api_key)

    @property
    def motivo_no_disponible(self) -> str | None:
        """Explica por qué la IA está desactivada, o None si está disponible."""
        if not _GEMINI_DISPONIBLE:
            return (
                "El paquete google-genai no está instalado. "
                "Instálelo con: pip install google-genai"
            )
        if not self._api_key:
            return (
                "Falta la clave de API de Gemini. Configúrela desde el menú "
                "Opciones, Clave de Gemini."
            )
        return None

    def establecer_clave(self, api_key: str | None) -> None:
        self._api_key = api_key or os.environ.get("GEMINI_API_KEY")
        self._cliente = None

    def _obtener_cliente(self):
        if self._cliente is None:
            self._cliente = genai.Client(api_key=self._api_key)
        return self._cliente

    def generar_ejercicio(self, modo: str, nivel: int, tema: str = "") -> str:
        """Genera el texto de un ejercicio. Lanza RuntimeError si falla.

        La llamada es bloqueante (red); las vistas deben invocarla desde un
        hilo aparte para no congelar la interfaz.
        """
        if not self.disponible:
            raise RuntimeError(
                "Funciones de IA no disponibles: falta el paquete google-genai "
                "o la clave de API de Gemini."
            )
        publico = (
            "niños que están aprendiendo a leer y escribir"
            if modo == "ninos"
            else "adultos"
        )
        dificultad = _DESCRIPCION_NIVELES.get(nivel, _DESCRIPCION_NIVELES[6])
        instrucciones = (
            "Eres un generador de ejercicios para un programa de mecanografía "
            "accesible para personas ciegas, en español neutro. Responde "
            "únicamente con el texto del ejercicio, sin comillas, sin títulos "
            "y sin explicaciones. No uses emojis ni caracteres especiales: "
            "solo letras, números y signos de puntuación básicos."
        )
        pedido = (
            f"Genera un ejercicio de mecanografía para {publico}, "
            f"de nivel {nivel}: {dificultad}."
        )
        if tema.strip():
            pedido += f" El tema debe ser: {tema.strip()}."
        try:
            respuesta = self._obtener_cliente().models.generate_content(
                model=MODELO,
                contents=pedido,
                config=genai_types.GenerateContentConfig(
                    system_instruction=instrucciones,
                    max_output_tokens=200,
                    temperature=0.8,
                ),
            )
            texto = (respuesta.text or "").strip()
        except Exception as exc:
            raise RuntimeError(f"No se pudo generar el ejercicio: {exc}") from exc
        texto = _limpiar(texto)
        if not texto:
            raise RuntimeError("La IA devolvió un texto vacío. Intente de nuevo.")
        return texto
