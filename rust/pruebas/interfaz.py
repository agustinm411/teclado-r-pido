"""Prueba de la interfaz en Linux, como la usaría una persona ciega: solo con el
teclado (xdotool) y leyendo la pantalla con la API de los lectores (AT-SPI).

Comprueba también lo que dice la voz, con un `espeak-ng` de imitación, y las
funciones de IA, con el servidor real y una API de Anthropic de imitación.

    sudo apt install xvfb openbox xdotool xclip at-spi2-core gir1.2-atspi-2.0 python3-gi
    cargo build
    dbus-run-session -- xvfb-run -a -s "-screen 0 1280x1000x24" python3 pruebas/interfaz.py

Los datos van a una carpeta temporal: no toca los del usuario.
"""

import json
import os
import re
import socket
import sqlite3
import subprocess
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi  # noqa: E402

BINARIOS = Path(os.environ.get("CARGO_TARGET_DIR", Path(__file__).resolve().parents[1] / "target")) / "debug"
CASA = Path(tempfile.mkdtemp(prefix="relieve-prueba-"))
VOZ = CASA / "voz.log"
BASE = CASA / ".relieve" / "datos.db"
ESTADO = Atspi.StateType
fallos = 0


# --- utilidades ------------------------------------------------------------------


def comprobar(nombre, valor):
    global fallos
    fallos += not valor
    print(f"{'bien ' if valor else 'FALLO'}  {nombre}", flush=True)


def esperar(funcion, segundos=8):
    limite = time.time() + segundos
    while time.time() < limite:
        try:
            if valor := funcion():
                return valor
        except Exception:  # un control puede desaparecer mientras se lee
            pass
        time.sleep(0.1)
    raise AssertionError(f"No llegó lo esperado. En pantalla: {[c.get_name() for c in visibles()]}")


def tecla(*nombres):
    for nombre in nombres:
        subprocess.run(["xdotool", "key", nombre], check=True)
        time.sleep(0.12)


def escribir(texto):
    subprocess.run(["xdotool", "type", "--delay", "50", texto], check=True)
    time.sleep(0.25)


def controles(objeto=None):
    if objeto is None:
        escritorio = Atspi.get_desktop(0)
        apps = [escritorio.get_child_at_index(i) for i in range(escritorio.get_child_count())]
        for app in apps:
            if app and "relieve" in (app.get_name() or "").lower():
                yield from controles(app)
        return
    for i in range(objeto.get_child_count()):
        if hijo := objeto.get_child_at_index(i):
            yield hijo
            yield from controles(hijo)


def con_estado(estado):
    return [c for c in controles() if c.get_state_set().contains(estado)]


def visibles():
    return con_estado(ESTADO.SHOWING)


def buscar(nombre, rol=None):
    return [c for c in visibles() if nombre in (c.get_name() or "") and rol in (None, c.get_role_name())]


def contenido(control):
    return Atspi.Text.get_text(control, 0, -1)


def tiene_foco(nombre):
    return any(nombre in (c.get_name() or "") for c in con_estado(ESTADO.FOCUSED))


def elementos(nombre=None):
    """Textos de las filas de la lista indicada (o de todas las visibles)."""
    listas = [c for c in visibles() if c.get_role_name() == "table" and (nombre is None or nombre in c.get_name())]
    return [t for lista in listas for i in range(lista.get_child_count())
            if (t := lista.get_child_at_index(i).get_name())]


def enfocar(nombre, rol=None):
    def enfocables():
        return [c for c in buscar(nombre, rol) if c.get_state_set().contains(ESTADO.FOCUSABLE)]

    esperar(enfocables)[0].get_component_iface().grab_focus()
    time.sleep(0.2)


def pulsar(nombre, rol="push button"):
    enfocar(nombre, rol)
    tecla("space")
    time.sleep(0.3)


def rellenar(nombre, valor):
    enfocar(nombre)
    tecla("ctrl+a")
    escribir(valor)


def dicho():
    return VOZ.read_text() if VOZ.exists() else ""


def dice(frase):
    try:
        return esperar(lambda: frase in dicho(), 4)
    except AssertionError:
        return False


def consulta(sql):
    with sqlite3.connect(BASE) as base:
        return base.execute(sql).fetchall()


# --- entorno -----------------------------------------------------------------------


class AnthropicDeImitacion(BaseHTTPRequestHandler):
    def do_POST(self):
        peticion = json.loads(self.rfile.read(int(self.headers["content-length"])))
        texto = "Vas muy bien."
        if "format" in peticion["output_config"]:
            texto = json.dumps({"contenido": "la casa del mar", "explicacion": "Vas a escribir sobre el mar."})
        cuerpo = json.dumps({"content": [{"type": "text", "text": texto}], "stop_reason": "end_turn"}).encode()
        self.send_response(200)
        self.send_header("content-length", str(len(cuerpo)))
        self.end_headers()
        self.wfile.write(cuerpo)

    def log_message(self, *_):
        pass


def preparar():
    """Deja en marcha el servidor de IA y devuelve su proceso, el entorno y una
    licencia."""
    imitacion = CASA / "bin" / "espeak-ng"
    imitacion.parent.mkdir()
    imitacion.write_text(
        "#!/bin/sh\n"
        'case "$1" in --version) ;;\n'
        "--voices) printf 'Pty\\n 5 en --/M English gmw/en\\n 5 es --/M Spanish_(Spain) roa/es\\n"
        " 5 es-419 --/M Spanish_(Latin_America) roa/es-419\\n' ;;\n"
        f'*) echo "[$*] $(cat)" >> {VOZ} ;; esac\n'
    )
    imitacion.chmod(0o755)
    api = HTTPServer(("127.0.0.1", 0), AnthropicDeImitacion)
    threading.Thread(target=api.serve_forever, daemon=True).start()
    with socket.create_server(("127.0.0.1", 0)) as libre:
        puerto = libre.getsockname()[1]
    entorno = {k: v for k, v in os.environ.items() if not k.startswith("RELIEVE_")} | {
        "HOME": str(CASA),
        "PATH": f"{imitacion.parent}:{os.environ['PATH']}",
        "GTK_MODULES": "gail:atk-bridge",
        "LANG": "C.UTF-8",
        "ANTHROPIC_API_KEY": "prueba",
        "ANTHROPIC_BASE_URL": f"http://127.0.0.1:{api.server_port}",
        "RELIEVE_LICENCIAS_BD": str(CASA / "licencias.db"),
        "RELIEVE_IA_URL": f"http://127.0.0.1:{puerto}",
        "RELIEVE_ACTUALIZACIONES_URL": "http://127.0.0.1:9",  # cerrado: no sale a Internet
    }
    orden = [BINARIOS / "admin", "crear", "--cliente", "Escuela Ñandú", "--cuota", "50", "--equipos", "2", "--plan", "3m"]
    alta = subprocess.run(orden, env=entorno, capture_output=True, text=True, check=True).stdout
    servidor = subprocess.Popen([BINARIOS / "relieve-ia", "--host", "127.0.0.1", "--port", str(puerto)], env=entorno,
                                stdout=subprocess.DEVNULL)
    return servidor, entorno, re.search(r"REL-\S+", alta)[0]


def abrir(entorno):
    app = subprocess.Popen([BINARIOS / "relieve"], env=entorno, stderr=subprocess.DEVNULL)
    esperar(lambda: tiene_foco("Nombre de usuario"), 15)
    return app


# --- recorridos ----------------------------------------------------------------------


def autonomo(licencia):
    comprobar("la bienvenida se dicta", dice("Te damos la bienvenida a Relieve"))
    escribir("Ana")
    tecla("Tab")
    comprobar("Tab pasa a la contraseña", tiene_foco("Contraseña"))
    escribir("clave1")
    pulsar("Crear un nuevo perfil autónomo")
    esperar(lambda: buscar("Perfil autónomo creado"))
    codigo = contenido(buscar("Código de recuperación", "text")[0])
    comprobar("al crear la cuenta se da un código y se deletrea", re.fullmatch(r"(\w{4}-){3}\w{4}", codigo)
              and dice("Código: " + ", ".join(codigo[:4].lower())))
    tecla("Return")
    esperar(lambda: tiene_foco("Lista de lecciones disponibles"))
    comprobar("el foco empieza en la lista de lecciones", True)

    def pestana():
        return next(c.get_name() for c in con_estado(ESTADO.SELECTED) if c.get_role_name() == "page tab")

    for atajo, titulo in (("ctrl+Tab", "Configuración"), ("ctrl+3", "Ejercicios"), ("ctrl+Tab", "Practicar"),
                          ("ctrl+shift+Tab", "Ejercicios"), ("ctrl+1", "Practicar")):
        tecla(atajo)
        time.sleep(0.4)
        comprobar(f"{atajo} abre {titulo} y lo dicta", pestana() == titulo and dice(f"Pestaña {titulo}."))

    # Licencia, por el menú
    tecla("F10", "Down", "Down", "Down")
    tecla("Return")
    esperar(lambda: tiene_foco("Escribe tu licencia"))
    escribir(licencia)
    tecla("Return")
    esperar(lambda: buscar("Licencia válida, a nombre de Escuela Ñandú"))
    comprobar("la licencia se valida con el servidor", True)
    tecla("Return")
    time.sleep(0.3)

    # Práctica
    enfocar("Lista de lecciones disponibles", "table")
    tecla("Return")
    esperar(lambda: tiene_foco("Escribe aquí"))
    objetivo = contenido(buscar("Texto a escribir", "text")[0])

    def metricas():
        return buscar("PPM:")[0].get_name()

    escribir("x" + objetivo[:3])
    comprobar("cuenta aciertos y errores", "Aciertos: 3   Errores: 1" in metricas() and dice("Error. Esperado a"))
    subprocess.run(["xclip", "-selection", "clipboard"], input=objetivo.encode(), check=True)
    tecla("ctrl+v")
    time.sleep(0.3)
    comprobar("lo pegado se descarta", "Aciertos: 3   Errores: 1" in metricas()
              and contenido(buscar("Escribe aquí", "text")[0]) == "")
    tecla("F2", "F3")
    comprobar("F2 y F3 dictan", dice("Siguiente: f") and dice("Palabra: asdf"))
    tecla("ctrl+h", "ctrl+plus")
    comprobar("tras el alto contraste se sigue escribiendo", tiene_foco("Escribe aquí"))
    pulsar("Aumentar tamaño")
    escribir(objetivo[3])  # con el foco en un botón: vuelve al campo
    comprobar("teclear devuelve el foco al campo", tiene_foco("Escribe aquí"))
    escribir(objetivo[3 if "Aciertos: 3" in metricas() else 4:])
    esperar(lambda: tiene_foco("Lista de lecciones disponibles"))
    comprobar("al terminar se dicta el resultado", dice("Lección aprobada."))
    comprobar("letra y contraste se guardan", ("20 1",) in consulta("SELECT valor FROM preferencias"))
    pulsar("Ver historial")
    comprobar("el historial muestra la sesión", esperar(lambda: buscar("precisión")))
    tecla("Return")

    # Configuración
    tecla("ctrl+2")
    time.sleep(0.4)
    rellenar("Palabras por minuto mínimas para aprobar", "22")
    pulsar("Guardar mis criterios")
    comprobar("los criterios se guardan", dice("Criterios de aprobación guardados")
              and (22,) in consulta("SELECT ppm_minimo FROM configuracion_alumno"))
    enfocar("Mis lecciones", "table")
    tecla("Down", "space")
    comprobar("Espacio deshabilita una lección", dice("deshabilitada."))
    pulsar("Leer un mensaje", "check box")
    comprobar("los mensajes motivacionales se activan", dice("Mensajes motivacionales activados."))
    pulsar("La voz indica mayúsculas", "check box")
    comprobar("el dictado detallado se activa", dice("Dictado detallado activado."))

    # Ejercicios
    tecla("ctrl+3")
    time.sleep(0.4)
    comprobar("un solo botón crea ejercicios", len(buscar("Crear un ejercicio nuevo")) == 1
              and not buscar("Generar"))
    pulsar("Crear un ejercicio nuevo")
    esperar(lambda: tiene_foco("Nombre del ejercicio"))
    tecla("Return")
    comprobar("sin nombre, avisa", esperar(lambda: buscar("Escribe un nombre.")))
    tecla("Return")
    rellenar("Nombre del ejercicio", "Tildes")
    rellenar("Contenido del ejercicio", "¿él, año @? ☺")
    pulsar("Aceptar")
    comprobar("avisa de lo que no se puede escribir", esperar(lambda: buscar("no se pueden escribir con el teclado: ☺")))
    tecla("Return")
    comprobar("y no pierde lo escrito", contenido(buscar("Nombre del ejercicio", "text")[0]) == "Tildes")
    rellenar("Contenido del ejercicio", "¿él, año @?")
    pulsar("Aceptar")
    comprobar("se crea un ejercicio", esperar(lambda: "Nivel 1 — Tildes" in elementos("Lista de ejercicios")))
    pulsar("Crear un ejercicio nuevo")
    esperar(lambda: tiene_foco("Nombre del ejercicio"))
    pulsar("Generar el contenido")
    esperar(lambda: tiene_foco("Contenido del ejercicio"))
    comprobar("la IA rellena el editor", contenido(buscar("Contenido del ejercicio", "text")[0]) == "la casa del mar")
    rellenar("Nombre del ejercicio", "Mar")
    pulsar("Aceptar")
    comprobar("se crea un ejercicio con IA", esperar(lambda: "Nivel 1 — Mar" in elementos("Lista de ejercicios")))

    archivo = CASA / "ejercicios.json"
    pulsar("Guardar el ejercicio seleccionado o todos")
    esperar(lambda: tiene_foco("¿Qué ejercicios quieres exportar?"))
    tecla("Down", "Return")
    time.sleep(1)
    tecla("ctrl+a")
    escribir(str(CASA / "ejercicios"))
    tecla("Return")
    comprobar("se exportan todos", esperar(archivo.exists) and len(json.loads(archivo.read_text())["ejercicios"]) == 11)
    pulsar("Añadir los ejercicios")
    time.sleep(1)
    escribir(str(archivo))
    time.sleep(0.5)
    tecla("Return")
    comprobar("se importan", dice("11 ejercicios importados."))
    enfocar("Lista de ejercicios", "table")
    tecla("End")
    ultimo = elementos("Lista de ejercicios")[-1]
    pulsar("Modificar el ejercicio")
    esperar(lambda: tiene_foco("Nombre del ejercicio"))
    rellenar("Nombre del ejercicio", "Final")
    tecla("Return")
    comprobar("se modifica", ultimo != "Nivel 6 — Final"
              and esperar(lambda: "Nivel 6 — Final" in elementos("Lista de ejercicios")))
    enfocar("Lista de ejercicios", "table")
    tecla("End")
    ultimo = elementos("Lista de ejercicios")[-1].split(" — ", 1)[1]
    pulsar("Eliminar el ejercicio")
    comprobar("al eliminar, la respuesta por defecto es No", esperar(lambda: tiene_foco("No")))
    tecla("Tab", "Return")
    comprobar("se elimina", dice(f"Ejercicio {ultimo} eliminado."))

    # Caracteres con tilde y AltGr en la práctica
    tecla("ctrl+1")
    time.sleep(0.4)
    enfocar("Lista de lecciones disponibles", "table")
    tecla("Home", *["Down"] * elementos("Lista de lecciones disponibles").index("Nivel 1 — Tildes"), "Return")
    esperar(lambda: tiene_foco("Escribe aquí"))
    escribir("¿él, año @")
    comprobar("acepta tildes, eñe y arroba", "Aciertos: 10   Errores: 0" in metricas())
    tecla("Escape")
    esperar(lambda: tiene_foco("Lista de lecciones disponibles"))
    comprobar("Escape sale de la práctica", True)

    pulsar("Crear un ejercicio nuevo con inteligencia artificial")
    esperar(lambda: tiene_foco("¿Sobre qué tema"))
    tecla("Return")
    esperar(lambda: tiene_foco("Escribe aquí"))
    escribir("la casa del mar")
    comprobar("ejercicio rápido con IA y mensaje motivacional", dice("Vas muy bien."))
    esperar(lambda: tiene_foco("Lista de lecciones disponibles"))

    # Voz
    tecla("ctrl+shift+a")
    esperar(lambda: tiene_foco("Volumen de la voz"))
    tecla("Left", "Tab", "Right", "Return")
    comprobar("se ajustan volumen y velocidad", dice("-s 171 -a 99"))
    tecla("ctrl+shift+v")
    esperar(lambda: tiene_foco("Elige la voz"))
    tecla("Down", "Return")
    comprobar("se cambia de voz", dice("Esta es la nueva voz: Spanish (Latin America)"))
    preferencias = (CASA / ".relieve" / "preferencias.ini").read_text()
    comprobar("la voz queda guardada", "voz_id = roa/es-419" in preferencias and "voz_velocidad = 171" in preferencias)

    # Contraseña y recuperación
    tecla("F10", *["Down"] * 5)
    tecla("Return")
    esperar(lambda: tiene_foco("Contraseña actual"))
    for valor in ("mala", "clave2", "clave2"):
        escribir(valor)
        tecla("Tab")
    pulsar("Aceptar")
    comprobar("la contraseña actual es obligatoria", esperar(lambda: buscar("La contraseña actual no es correcta.")))
    tecla("Return")
    rellenar("Contraseña actual", "clave1")
    tecla("Return")
    comprobar("se cambia la contraseña", dice("Contraseña cambiada."))
    tecla("F10", "Right", "Down")
    tecla("Return")
    comprobar("el menú Ayuda busca el manual", esperar(lambda: buscar("No se pudo abrir el manual")))
    tecla("Return")
    pulsar("Cerrar sesión")
    esperar(lambda: tiene_foco("Nombre de usuario"))
    pulsar("Recuperar la cuenta")
    esperar(lambda: tiene_foco("Nombre de la cuenta"))
    for valor in ("Ana", codigo.lower(), "clave3", "clave3"):
        escribir(valor)
        tecla("Tab")
    pulsar("Aceptar")
    esperar(lambda: buscar("El código que usaste"))
    tecla("Return")
    comprobar("con el código se recupera la cuenta", esperar(lambda: tiene_foco("Lista de lecciones disponibles")))
    pulsar("Cerrar sesión")
    esperar(lambda: tiene_foco("Nombre de usuario"))


def profesor():
    escribir("Prof")
    tecla("Tab")
    escribir("clave1")
    pulsar("Crear una cuenta de profesor")
    esperar(lambda: buscar("Cuenta de profesor creada"))
    tecla("Return")
    esperar(lambda: tiene_foco("Lista de mis alumnos"))
    comprobar("el panel del profesor se dicta", dice("Panel de profesor de Prof. Tres pestañas"))
    for nombre, subir in (("Beto", 0), ("Lía", 2)):
        pulsar("Crear un nuevo alumno")
        esperar(lambda: tiene_foco("Nombre del alumno"))
        escribir(nombre)
        tecla("Tab")
        escribir("clave1")
        tecla("Tab", *["Up"] * subir, "Return")
        dice(f"Alumno {nombre} creado.")
    comprobar("se crean alumnos", esperar(lambda: elementos("Lista de mis alumnos") == ["Beto", "Lía"]))
    habilitadas = consulta("SELECT COUNT(*) FROM configuracion_alumno c JOIN usuarios u ON u.id = c.alumno_id "
                           "JOIN lecciones l ON l.id = c.leccion_id WHERE u.nombre = 'Lía' AND l.nivel < 3 AND habilitada")
    comprobar("el nivel inicial deshabilita los inferiores", habilitadas == [(0,)])

    tecla("ctrl+2")
    time.sleep(0.4)
    pulsar("Permitir al alumno crear", "check box")
    comprobar("la opción se guarda para el alumno elegido", dice("Ejercicios con IA permitidos para Lía."))
    rellenar("Porcentaje mínimo", "70")
    pulsar("Guardar estos criterios en todas")
    comprobar("los criterios se aplican a todas", dice("Criterios de Lía aplicados a todas las lecciones.")
              and consulta("SELECT DISTINCT precision_minima FROM configuracion_alumno c JOIN usuarios u "
                           "ON u.id = c.alumno_id WHERE u.nombre = 'Lía'") == [(70,)])
    enfocar("Lecciones del alumno", "table")
    tecla("Home", "space")
    comprobar("una lección se habilita al marcarla", dice(" habilitada."))
    tecla("ctrl+1")
    time.sleep(0.4)
    comprobar("la lista muestra las opciones", "Lía  (IA permitida)" in elementos("Lista de mis alumnos"))
    enfocar("Lista de mis alumnos", "table")
    tecla("Home")
    pulsar("Ir a la pestaña de configuración")
    time.sleep(0.4)
    comprobar("la configuración sigue al alumno elegido",
              not buscar("Permitir al alumno crear")[0].get_state_set().contains(ESTADO.CHECKED))
    tecla("ctrl+1")
    time.sleep(0.4)
    pulsar("Restablecer la contraseña")
    esperar(lambda: tiene_foco("Nueva contraseña para Beto"))
    escribir("nueva1")
    tecla("Return")
    comprobar("se restablece la contraseña", dice("Contraseña restablecida."))
    enfocar("Lista de mis alumnos", "table")
    tecla("End")
    pulsar("Eliminar permanentemente")
    esperar(lambda: tiene_foco("No"))
    tecla("Tab", "Return")
    comprobar("se elimina un alumno", esperar(lambda: elementos("Lista de mis alumnos") == ["Beto"]))
    pulsar("Cerrar sesión")
    esperar(lambda: tiene_foco("Nombre de usuario"))

    # Otro profesor necesita la autorización de uno existente
    escribir("Otro")
    tecla("Tab")
    escribir("clave2")
    pulsar("Crear una cuenta de profesor")
    esperar(lambda: tiene_foco("Nombre del profesor que autoriza"))
    escribir("Prof")
    tecla("Tab")
    escribir("mala")
    tecla("Return")
    comprobar("sin autorización válida no se crea", esperar(lambda: buscar("no son correctas")))
    tecla("Return")


def alumno():
    rellenar("Nombre de usuario", "Beto")
    rellenar("Contraseña", "nueva1")
    tecla("Return")
    esperar(lambda: tiene_foco("Lista de lecciones disponibles"))
    comprobar("el alumno entra con Enter y no tiene pestañas", not [c for c in visibles() if "page tab" in c.get_role_name()])
    tecla("F10", *["Down"] * 5)
    tecla("Return", "Escape", "Escape")
    comprobar("el alumno no cambia su contraseña", not buscar("Contraseña actual"))
    comprobar("sin permiso no ve el ejercicio con IA", not buscar("Crear un ejercicio nuevo con"))


def cerrar(app):
    tecla("alt+F4")
    try:
        comprobar("la ventana se cierra sin errores", app.wait(5) == 0)
    except subprocess.TimeoutExpired:
        comprobar("la ventana se cierra sin errores", False)


def main():
    gestor = subprocess.Popen(["openbox"], stderr=subprocess.DEVNULL)
    servidor, entorno, licencia = preparar()
    app = abrir(entorno)
    try:
        autonomo(licencia)
        profesor()
        alumno()
        cerrar(app)
    finally:
        for proceso in (app, servidor, gestor):
            proceso.kill()
    print(f"\n{'Todo bien' if not fallos else f'{fallos} fallos'}. Datos de la prueba: {CASA}")
    raise SystemExit(bool(fallos))


if __name__ == "__main__":
    main()
