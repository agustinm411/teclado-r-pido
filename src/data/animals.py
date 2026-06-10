"""Animal guía para cada letra (modo niños)."""

ANIMALES_POR_LETRA = {
    "a": "Ardilla", "b": "Búho", "c": "Caballo", "d": "Delfín",
    "e": "Elefante", "f": "Foca", "g": "Gato", "h": "Hipopótamo",
    "i": "Iguana", "j": "Jirafa", "k": "Koala", "l": "León",
    "m": "Mono", "n": "Nutria", "ñ": "Ñandú", "o": "Oso",
    "p": "Pato", "q": "Quetzal", "r": "Rana", "s": "Serpiente",
    "t": "Tortuga", "u": "Urraca", "v": "Vaca", "w": "Wapití",
    "x": "Xenops", "y": "Yegua", "z": "Zorro",
}


def animal_de(letra: str) -> str | None:
    return ANIMALES_POR_LETRA.get(letra.lower())
