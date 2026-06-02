"""Contenido inicial de lecciones, en español neutro.

Cada entrada es una tupla (nivel, nombre, contenido, modo, descripcion).
La función inicializar_lecciones() las inserta en la base de datos si aún
no existen.
"""
from __future__ import annotations

from src.models.lesson_model import ModeloLecciones


LECCIONES_ADULTOS = [
    (1, "Fila base — posición de dedos",
     "asdf jklñ asdf jklñ asdf jklñ fff jjj ddd kkk sss lll aaa ñññ",
     "adultos", "Fila central: A S D F G H J K L Ñ"),
    (1, "Fila base — combinaciones",
     "fas jal das kal sal lañ fal jak ñas fad das lak",
     "adultos", "Combinaciones de la fila base"),
    (2, "Fila superior",
     "qwer tyui op qwer tyui op werty uiop qwerty",
     "adultos", "Fila superior: Q W E R T Y U I O P"),
    (2, "Palabras comunes",
     "perro casa mesa libro silla puerta ventana ciudad",
     "adultos", "Palabras frecuentes en español neutro"),
    (3, "Fila inferior",
     "zxcv bnm zxcv bnm zxcvbnm zxcv bnm",
     "adultos", "Fila inferior: Z X C V B N M"),
    (3, "Frases cotidianas",
     "Buenos días. ¿Cómo está usted? Muchas gracias por su ayuda.",
     "adultos", "Frases de uso diario"),
    (4, "Números y símbolos",
     "1234 5678 90 12,34 56.78 (90) 100% 25 + 75 = 100",
     "adultos", "Uso profesional de números y símbolos"),
    (5, "Texto variado",
     "La lectura abre puertas a mundos nuevos y enriquece el espíritu.",
     "adultos", "Texto continuo de práctica"),
    (6, "Modo examen",
     "La constancia, la paciencia y la práctica diaria construyen al experto.",
     "adultos", "Velocidad y fluidez sin ayudas"),
]


LECCIONES_NINOS = [
    (1, "La fila base con animales",
     "asdf jklñ sal lana ala asa",
     "ninos", "Las teclas mágicas del centro"),
    (2, "Palabras con animales",
     "gato perro pato rana pez oso",
     "ninos", "Animales amigos para escribir"),
    (3, "Frases cortas",
     "mi gato salta. el oso come miel.",
     "ninos", "Frases cortas y divertidas"),
    (4, "Números mágicos",
     "1 2 3 4 5 6 7 8 9 10",
     "ninos", "Cuenta con los dedos"),
    (5, "Cuento corto",
     "la ardilla guarda nueces en el árbol grande del bosque.",
     "ninos", "Un cuento para practicar"),
    (6, "Desafío de velocidad",
     "el búho sabio vuela alto sobre el bosque oscuro.",
     "ninos", "Reto final con estrellas"),
]


def inicializar_lecciones(modelo: ModeloLecciones) -> None:
    if modelo.contar() > 0:
        return
    for nivel, nombre, contenido, modo, descripcion in LECCIONES_ADULTOS + LECCIONES_NINOS:
        modelo.crear(nivel, nombre, contenido, modo, descripcion)
