"""Prueba completa de la actualización en Linux: instala Relieve, publica una
versión nueva firmada en un servidor local y la instala desde la aplicación.

Se ejecuta como interfaz.py, y además necesita `openssl`:

    dbus-run-session -- xvfb-run -a -s "-screen 0 1280x1000x24" python3 pruebas/actualizacion.py
"""

import hashlib
import json
import subprocess
import sys
import threading
import time
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer

import interfaz as i
from interfaz import CASA, buscar, comprobar, contenido, dice, dicho, escribir, esperar, pulsar, tecla, tiene_foco

INSTALADOR = i.BINARIOS.parents[1] / "installer" / "linux"
APP = CASA / "app"
WEB = CASA / "web"


class Silencioso(SimpleHTTPRequestHandler):
    pedidos = []
    responder = threading.Event()

    def do_GET(self):
        self.pedidos.append(self.path)
        self.responder.wait(30)
        super().do_GET()

    def log_message(self, *_):
        pass


def publicar(version):
    """Paquete con el mismo programa y una marca para reconocerlo."""
    carpeta = CASA / "paquete" / "relieve-nueva"
    carpeta.mkdir(parents=True, exist_ok=True)
    (carpeta / "relieve").write_bytes((i.BINARIOS / "relieve").read_bytes() + b"NUEVA")
    (carpeta / "relieve").chmod(0o755)
    (carpeta / "instalar.sh").write_bytes((INSTALADOR / "instalar.sh").read_bytes())
    destino = WEB / "download" / f"v{version}" / "relieve.tar.gz"
    destino.parent.mkdir(parents=True)
    subprocess.run(["tar", "-C", carpeta.parent, "-czf", destino, carpeta.name], check=True)
    datos = destino.read_bytes()
    archivo = {"nombre": destino.name, "bytes": len(datos), "sha256": hashlib.sha256(datos).hexdigest()}
    manifiesto = WEB / "latest" / "download" / "actualizacion.json"
    manifiesto.parent.mkdir(parents=True, exist_ok=True)
    manifiesto.write_text(json.dumps({"formato": "relieve-actualizacion", "version": version,
                                      "novedades": "- Todo es más rápido.", "archivos": {"linux-x86_64": archivo}}))
    subprocess.run(["openssl", "pkeyutl", "-sign", "-rawin", "-inkey", CASA / "clave.pem", "-in", manifiesto,
                    "-out", f"{manifiesto}.sig"], check=True)


def procesos():
    return subprocess.run(["pgrep", "-f", f"^{APP}/relieve"], capture_output=True, text=True).stdout.split()


def main():
    entorno_base = CASA / "bin"
    servidor_ia, entorno, _ = i.preparar()
    # Como una cuenta normal, aunque la prueba corra como root: así el
    # instalador escribe en la carpeta personal, que es la de la prueba.
    (entorno_base / "id").write_text("#!/bin/sh\necho 1000\n")
    (entorno_base / "id").chmod(0o755)
    subprocess.run(["openssl", "genpkey", "-algorithm", "ed25519", "-out", CASA / "clave.pem"], check=True)
    publica = subprocess.run(["openssl", "pkey", "-in", CASA / "clave.pem", "-pubout"], check=True,
                             capture_output=True, text=True).stdout
    WEB.mkdir()
    web = ThreadingHTTPServer(("127.0.0.1", 0), partial(Silencioso, directory=str(WEB)))
    threading.Thread(target=web.serve_forever, daemon=True).start()
    entorno |= {"RELIEVE_ACTUALIZACIONES_URL": f"http://127.0.0.1:{web.server_port}",
                "RELIEVE_ACTUALIZACIONES_CLAVE": publica}
    subprocess.run(["bash", INSTALADOR / "instalar.sh", "--aceptar-licencia", "--uso", "personal", "--prefijo", APP,
                    "--programa", i.BINARIOS / "relieve", "--sin-dependencias", "--url-ia", "ia.ejemplo.com"],
                   env=entorno, check=True, stdout=subprocess.DEVNULL)
    gestor = subprocess.Popen(["openbox"], stderr=subprocess.DEVNULL)
    app = subprocess.Popen([APP / "relieve"], env=entorno, stderr=(CASA / "errores.log").open("w"))
    try:
        esperar(lambda: tiene_foco("Nombre de usuario"), 15)
        comprobar("sin sesión no se busca nada", not Silencioso.pedidos)
        publicar("99.0.0")
        escribir("Ana")
        tecla("Tab")
        escribir("clave1")
        pulsar("Crear un nuevo perfil autónomo")
        esperar(lambda: buscar("Perfil autónomo creado"))
        tecla("Return")
        esperar(lambda: tiene_foco("Lista de lecciones disponibles"))
        comprobar("al entrar se busca", esperar(lambda: Silencioso.pedidos))

        # La respuesta llega con la práctica empezada
        tecla("Return")
        esperar(lambda: tiene_foco("Escribe aquí"))
        Silencioso.responder.set()
        time.sleep(1.5)
        comprobar("no interrumpe la práctica", len(Silencioso.pedidos) == 2 and not buscar("Hay una versión nueva")
                  and "Hay una versión nueva" not in dicho())
        tecla("Escape")
        esperar(lambda: tiene_foco("Actualizar"))
        comprobar("al salir la ofrece y dice las novedades", dice("Hay una versión nueva de Relieve: la 99.0.0")
                  and dice("Todo es más rápido."))
        novedades = buscar("Novedades de la versión nueva", "text")
        comprobar("las novedades se pueden leer", novedades and contenido(novedades[0]) == "- Todo es más rápido.")
        tecla("Tab")
        comprobar("Tab pasa a Más tarde", tiene_foco("Más tarde"))
        tecla("Return")
        esperar(lambda: tiene_foco("Lista de lecciones disponibles"))
        pedidos = len(Silencioso.pedidos)
        pulsar("Cerrar sesión")
        esperar(lambda: tiene_foco("Nombre de usuario"))
        escribir("Ana")
        tecla("Tab")
        escribir("clave1")
        tecla("Return")
        esperar(lambda: tiene_foco("Lista de lecciones disponibles"))
        time.sleep(1)
        comprobar("no vuelve a buscar el mismo día", len(Silencioso.pedidos) == pedidos)

        def buscar_en_ayuda():
            tecla("F10", "Right", "Down", "Down")
            subprocess.run(["xdotool", "key", "Return"], check=True)

        manifiesto = WEB / "latest" / "download" / "actualizacion.json"
        manifiesto.rename(WEB / "guardado")
        buscar_en_ayuda()
        comprobar("dice que está al día", esperar(lambda: buscar("Tienes la última versión de Relieve")))
        tecla("Return")
        (WEB / "guardado").rename(manifiesto)

        # Instalar
        (APP / "config.ini").write_text((APP / "config.ini").read_text() + "; marca\n")
        buscar_en_ayuda()
        esperar(lambda: tiene_foco("Actualizar"))
        tecla("Return")
        comprobar("la aplicación se cierra", app.wait(20) == 0)
        esperar(lambda: tiene_foco("Nombre de usuario"), 15)
        comprobar("se abre la versión nueva", len(procesos()) == 1
                  and (APP / "relieve").read_bytes().endswith(b"NUEVA"))
        config = (APP / "config.ini").read_text()
        comprobar("conserva la configuración", "motor = sqlite" in config and "https://ia.ejemplo.com" in config
                  and "; marca" in (APP / "config.ini.anterior").read_text())
        escribir("Ana")
        tecla("Tab")
        escribir("clave1")
        tecla("Return")
        comprobar("y los usuarios", esperar(lambda: tiene_foco("Lista de lecciones disponibles")))
        comprobar("no dice errores", "Error" not in dicho())
    finally:
        for proceso in (app, servidor_ia, gestor):
            proceso.kill()
        for pid in procesos():
            subprocess.run(["kill", pid])
    print(f"\n{'Todo bien' if not i.fallos else f'{i.fallos} fallos'}. Datos de la prueba: {CASA}")
    sys.exit(bool(i.fallos))


if __name__ == "__main__":
    main()
