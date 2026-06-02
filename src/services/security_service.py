"""Hashing de contraseñas con SHA-256 + salt."""
import hashlib
import os


SALT_BYTES = 16


def generar_salt() -> str:
    return os.urandom(SALT_BYTES).hex()


def hash_contrasena(contrasena: str, salt: str) -> str:
    h = hashlib.sha256()
    h.update(salt.encode("utf-8"))
    h.update(contrasena.encode("utf-8"))
    return h.hexdigest()


def verificar(contrasena: str, salt: str, hash_guardado: str) -> bool:
    return hash_contrasena(contrasena, salt) == hash_guardado


def validar_longitud(contrasena: str, tipo: str, modo: str | None) -> tuple[bool, str]:
    """Devuelve (ok, mensaje)."""
    if tipo == "alumno" and modo == "ninos":
        minimo = 4
    else:
        minimo = 6
    if len(contrasena) < minimo:
        return False, f"La contraseña debe tener al menos {minimo} caracteres."
    return True, ""
