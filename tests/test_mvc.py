"""Pruebas básicas de la capa MVC (no requieren wxPython)."""
from __future__ import annotations

import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.abspath(os.path.join(os.path.dirname(__file__), "..")))

from src.controllers.auth_controller import ControladorAuth
from src.controllers.practice_controller import ControladorPractica
from src.controllers.student_controller import ControladorAlumno
from src.controllers.teacher_controller import ControladorProfesor
from src.data.lessons import inicializar_lecciones
from src.models.config_model import ModeloConfiguracion
from src.models.database import BaseDatos
from src.models.lesson_model import ModeloLecciones
from src.models.preferences_model import ModeloPreferencias
from src.models.session_model import ModeloSesiones
from src.models.user_model import ModeloUsuarios
from src.services.sound_service import ServicioSonido
from src.services.speech_service import ServicioVoz, deletrear, nombre_caracter


class EntornoMVC:
    def __init__(self):
        fd, self.ruta = tempfile.mkstemp(suffix=".db")
        os.close(fd)
        self.bd = BaseDatos(self.ruta)
        self.modelo_usuarios = ModeloUsuarios(self.bd)
        self.modelo_lecciones = ModeloLecciones(self.bd)
        self.modelo_sesiones = ModeloSesiones(self.bd)
        self.modelo_config = ModeloConfiguracion(self.bd)
        inicializar_lecciones(self.modelo_lecciones)
        self.auth = ControladorAuth(self.modelo_usuarios)
        self.voz = ServicioVoz(activa=False)
        self.sonido = ServicioSonido(activo=False)

    def cerrar(self):
        self.bd.cerrar()
        os.unlink(self.ruta)


class PruebasSintesisDeVoz(unittest.TestCase):
    def test_caracteres_especiales(self):
        self.assertEqual(nombre_caracter(" "), "espacio")
        self.assertEqual(nombre_caracter("ñ"), "eñe")
        self.assertEqual(nombre_caracter("."), "punto")
        self.assertEqual(nombre_caracter("a"), "a")

    def test_deletrear(self):
        self.assertEqual(deletrear("sa."), "s, a, punto")
        self.assertEqual(deletrear("año"), "a, eñe, o")

    def test_dictado_se_registra(self):
        voz = ServicioVoz(activa=False)
        voz.dictar("hola")
        self.assertTrue(any("Escriba" in m and "h" in m for m in voz.historial))

    def test_anuncio_objetivo_dice_el_texto(self):
        voz = ServicioVoz(activa=False)
        voz.anunciar_objetivo("año")
        # Tres mensajes: introducción, texto natural, deletreo.
        self.assertEqual(len(voz.historial), 3)
        self.assertIn("año", voz.historial[1])
        self.assertIn("eñe", voz.historial[2])


class PruebasCambioDeVoz(unittest.TestCase):
    def test_establecer_voz(self):
        voz = ServicioVoz(activa=False)
        self.assertIsNone(voz.voz_id)
        voz.establecer_voz("sapi5\\voz_de_prueba")
        self.assertEqual(voz.voz_id, "sapi5\\voz_de_prueba")
        voz.establecer_voz(None)
        self.assertIsNone(voz.voz_id)

    def test_listar_voces_devuelve_lista(self):
        voz = ServicioVoz(activa=False)
        self.assertIsInstance(voz.listar_voces(), list)

    def test_voces_32bits_sin_registro_devuelve_lista_vacia(self):
        # Fuera de Windows (o sin winreg) no hay vista WOW6432Node que leer.
        from src.services import speech_service
        if speech_service.winreg is None:
            self.assertEqual(speech_service._voces_sapi_32bits(), [])
        else:
            self.assertIsInstance(speech_service._voces_sapi_32bits(), list)


class PruebasServicioIA(unittest.TestCase):
    def test_limpiar_filtra_caracteres_no_dictables(self):
        from src.services.ai_service import _limpiar
        # Comillas envolventes, saltos de línea y emojis se descartan.
        self.assertEqual(_limpiar('"hola   mundo"'), "hola mundo")
        self.assertEqual(_limpiar("línea1\nlínea2"), "línea1 línea2")
        self.assertEqual(_limpiar("año 🚀 nuevo"), "año nuevo")

    def test_no_disponible_sin_clave(self):
        from src.services.ai_service import ServicioIA
        servicio = ServicioIA(api_key=None)
        # Sin clave (y, en CI, sin variable de entorno) no está disponible.
        if not servicio.disponible:
            with self.assertRaises(RuntimeError):
                servicio.generar_ejercicio("adultos", 1)

    def test_motivo_explica_paquete_o_clave(self):
        from src.services import ai_service
        original = ai_service._GEMINI_DISPONIBLE
        try:
            ai_service._GEMINI_DISPONIBLE = True
            servicio = ai_service.ServicioIA(api_key=None)
            servicio._api_key = None  # ignora GEMINI_API_KEY del entorno
            self.assertIn("clave", servicio.motivo_no_disponible)
            servicio._api_key = "clave-prueba"
            self.assertIsNone(servicio.motivo_no_disponible)
            ai_service._GEMINI_DISPONIBLE = False
            self.assertIn("google-genai", servicio.motivo_no_disponible)
        finally:
            ai_service._GEMINI_DISPONIBLE = original


class PruebasPreferencias(unittest.TestCase):
    def setUp(self):
        self.entorno = EntornoMVC()
        self.modelo = ModeloPreferencias(self.entorno.bd)

    def tearDown(self):
        self.entorno.cerrar()

    def test_clave_inexistente(self):
        self.assertIsNone(self.modelo.obtener("voz_id"))
        self.assertEqual(self.modelo.obtener("voz_id", "x"), "x")

    def test_guardar_y_sobrescribir(self):
        self.modelo.establecer("voz_id", "voz1")
        self.assertEqual(self.modelo.obtener("voz_id"), "voz1")
        self.modelo.establecer("voz_id", "voz2")
        self.assertEqual(self.modelo.obtener("voz_id"), "voz2")


class PruebasAuth(unittest.TestCase):
    def setUp(self):
        self.entorno = EntornoMVC()

    def tearDown(self):
        self.entorno.cerrar()

    def test_crear_autonomo_y_login(self):
        r = self.entorno.auth.crear_autonomo("ana", "secreto", "adultos")
        self.assertTrue(r.ok, r.mensaje)
        r2 = self.entorno.auth.iniciar_sesion("ana", "secreto")
        self.assertTrue(r2.ok)
        self.assertEqual(r2.usuario.nombre, "ana")

    def test_password_corta_rechazada(self):
        r = self.entorno.auth.crear_autonomo("bob", "12", "adultos")
        self.assertFalse(r.ok)

    def test_password_4_caracteres_para_ninos(self):
        prof = self.entorno.auth.crear_profesor("prof1", "claveprof")
        ctrl = ControladorProfesor(
            prof.usuario,
            self.entorno.modelo_usuarios,
            self.entorno.modelo_config,
            self.entorno.modelo_sesiones,
            self.entorno.modelo_lecciones,
            self.entorno.auth,
        )
        r = ctrl.crear_alumno("nene", "1234", "ninos")
        self.assertTrue(r.ok, r.mensaje)

    def test_nombre_duplicado(self):
        self.entorno.auth.crear_autonomo("ana", "secreto", "adultos")
        r = self.entorno.auth.crear_autonomo("ana", "otroclave", "adultos")
        self.assertFalse(r.ok)


class PruebasProfesorAlumno(unittest.TestCase):
    def setUp(self):
        self.entorno = EntornoMVC()
        self.profesor = self.entorno.auth.crear_profesor("juan", "claveprof").usuario
        self.ctrl_prof = ControladorProfesor(
            self.profesor,
            self.entorno.modelo_usuarios,
            self.entorno.modelo_config,
            self.entorno.modelo_sesiones,
            self.entorno.modelo_lecciones,
            self.entorno.auth,
        )

    def tearDown(self):
        self.entorno.cerrar()

    def test_alumnos_de_otro_profesor_invisibles(self):
        otro = self.entorno.auth.crear_profesor("maria", "claveprof").usuario
        ctrl_otro = ControladorProfesor(
            otro,
            self.entorno.modelo_usuarios,
            self.entorno.modelo_config,
            self.entorno.modelo_sesiones,
            self.entorno.modelo_lecciones,
            self.entorno.auth,
        )
        self.ctrl_prof.crear_alumno("alumno1", "1234", "ninos")
        ctrl_otro.crear_alumno("alumno2", "1234", "ninos")
        self.assertEqual([a.nombre for a in self.ctrl_prof.listar_mis_alumnos()], ["alumno1"])
        self.assertEqual([a.nombre for a in ctrl_otro.listar_mis_alumnos()], ["alumno2"])

    def test_profesor_no_puede_tocar_alumno_ajeno(self):
        otro = self.entorno.auth.crear_profesor("maria", "claveprof").usuario
        ctrl_otro = ControladorProfesor(
            otro,
            self.entorno.modelo_usuarios,
            self.entorno.modelo_config,
            self.entorno.modelo_sesiones,
            self.entorno.modelo_lecciones,
            self.entorno.auth,
        )
        ajeno = ctrl_otro.crear_alumno("ajeno", "1234", "ninos").usuario
        with self.assertRaises(PermissionError):
            self.ctrl_prof.restablecer_contrasena(ajeno.id, "nueva")

    def test_lecciones_alumno_respetan_habilitacion(self):
        alumno = self.ctrl_prof.crear_alumno("ali", "1234", "ninos").usuario
        ctrl_alumno = ControladorAlumno(
            alumno,
            self.entorno.modelo_lecciones,
            self.entorno.modelo_config,
            self.entorno.modelo_sesiones,
        )
        disponibles = ctrl_alumno.lecciones_disponibles()
        self.assertTrue(len(disponibles) > 0)
        # Bloquear la primera lección
        a_bloquear = disponibles[0]
        self.ctrl_prof.bloquear_leccion(alumno.id, a_bloquear.id, True)
        nuevas = ctrl_alumno.lecciones_disponibles()
        self.assertNotIn(a_bloquear.id, [l.id for l in nuevas])


class ServicioIAFalso:
    """Doble de prueba: simula el servicio de IA sin tocar la red."""

    def __init__(self, disponible=True, texto="sol mar luz"):
        self._disponible = disponible
        self._texto = texto
        self.llamadas = []

    @property
    def disponible(self):
        return self._disponible

    def generar_ejercicio(self, modo, nivel, tema=""):
        self.llamadas.append((modo, nivel, tema))
        return self._texto


class PruebasEjerciciosProfesor(unittest.TestCase):
    def setUp(self):
        self.entorno = EntornoMVC()
        self.profesor = self.entorno.auth.crear_profesor("juan", "claveprof").usuario
        self.ia = ServicioIAFalso()
        self.ctrl = ControladorProfesor(
            self.profesor,
            self.entorno.modelo_usuarios,
            self.entorno.modelo_config,
            self.entorno.modelo_sesiones,
            self.entorno.modelo_lecciones,
            self.entorno.auth,
            servicio_ia=self.ia,
        )

    def tearDown(self):
        self.entorno.cerrar()

    def test_crear_ejercicio_propio_aparece_en_listado(self):
        lec = self.ctrl.crear_ejercicio(2, "Mío", "asdf jklñ", "adultos", "desc")
        self.assertEqual(lec.creada_por, self.profesor.id)
        nombres = [e.nombre for e in self.ctrl.listar_ejercicios()]
        self.assertIn("Mío", nombres)

    def test_crear_ejercicio_rechaza_vacio(self):
        with self.assertRaises(ValueError):
            self.ctrl.crear_ejercicio(1, "  ", "", "adultos")

    def test_modificar_ejercicio_del_sistema(self):
        sistema = [e for e in self.ctrl.listar_ejercicios() if e.creada_por is None][0]
        self.ctrl.actualizar_ejercicio(sistema.id, contenido="nuevo contenido")
        recargado = self.entorno.modelo_lecciones.buscar(sistema.id)
        self.assertEqual(recargado.contenido, "nuevo contenido")

    def test_eliminar_ejercicio_del_sistema(self):
        sistema = [e for e in self.ctrl.listar_ejercicios() if e.creada_por is None][0]
        self.ctrl.eliminar_ejercicio(sistema.id)
        self.assertIsNone(self.entorno.modelo_lecciones.buscar(sistema.id))

    def test_eliminar_ejercicio_propio(self):
        lec = self.ctrl.crear_ejercicio(1, "Borrable", "asdf", "adultos")
        self.ctrl.eliminar_ejercicio(lec.id)
        self.assertIsNone(self.entorno.modelo_lecciones.buscar(lec.id))

    def test_generar_contenido_ia_usa_servicio(self):
        texto = self.ctrl.generar_contenido_ia("ninos", 1, "animales")
        self.assertEqual(texto, "sol mar luz")
        self.assertEqual(self.ia.llamadas, [("ninos", 1, "animales")])

    def test_ia_no_disponible_sin_servicio(self):
        ctrl = ControladorProfesor(
            self.profesor,
            self.entorno.modelo_usuarios,
            self.entorno.modelo_config,
            self.entorno.modelo_sesiones,
            self.entorno.modelo_lecciones,
            self.entorno.auth,
        )
        self.assertFalse(ctrl.ia_disponible)
        with self.assertRaises(RuntimeError):
            ctrl.generar_contenido_ia("adultos", 1)


class PruebasIAAlumno(unittest.TestCase):
    def setUp(self):
        self.entorno = EntornoMVC()
        self.profesor = self.entorno.auth.crear_profesor("juan", "claveprof").usuario
        self.ctrl_prof = ControladorProfesor(
            self.profesor,
            self.entorno.modelo_usuarios,
            self.entorno.modelo_config,
            self.entorno.modelo_sesiones,
            self.entorno.modelo_lecciones,
            self.entorno.auth,
        )
        self.alumno = self.ctrl_prof.crear_alumno("ali", "1234", "ninos").usuario

    def tearDown(self):
        self.entorno.cerrar()

    def _ctrl_alumno(self, ia=None):
        # Relee el alumno para reflejar cambios de ia_habilitada.
        alumno = self.entorno.modelo_usuarios.buscar_por_id(self.alumno.id)
        return ControladorAlumno(
            alumno,
            self.entorno.modelo_lecciones,
            self.entorno.modelo_config,
            self.entorno.modelo_sesiones,
            servicio_ia=ia,
        )

    def test_alumno_sin_permiso_no_usa_ia(self):
        ctrl = self._ctrl_alumno(ServicioIAFalso())
        self.assertFalse(ctrl.puede_usar_ia)
        with self.assertRaises(PermissionError):
            ctrl.generar_ejercicio_ia()

    def test_profesor_habilita_ia_y_alumno_la_usa(self):
        self.ctrl_prof.habilitar_ia_alumno(self.alumno.id, True)
        ctrl = self._ctrl_alumno(ServicioIAFalso(texto="gato pato"))
        self.assertTrue(ctrl.puede_usar_ia)
        leccion = ctrl.generar_ejercicio_ia("animales")
        self.assertEqual(leccion.contenido, "gato pato")
        self.assertEqual(leccion.creada_por, self.alumno.id)

    def test_ejercicio_de_alumno_no_aparece_en_listados(self):
        self.ctrl_prof.habilitar_ia_alumno(self.alumno.id, True)
        ctrl = self._ctrl_alumno(ServicioIAFalso())
        ctrl.generar_ejercicio_ia()
        # No debe colarse en las lecciones disponibles ni en las del profesor.
        nombres = [l.nombre for l in ctrl.lecciones_disponibles()]
        self.assertNotIn("Ejercicio con IA", nombres)
        self.assertNotIn(
            "Ejercicio con IA",
            [e.nombre for e in self.ctrl_prof.listar_ejercicios()],
        )

    def test_autonomo_usa_ia_si_servicio_disponible(self):
        autonomo = self.entorno.auth.crear_autonomo("leo", "secreto", "adultos").usuario
        ctrl = ControladorAlumno(
            autonomo,
            self.entorno.modelo_lecciones,
            self.entorno.modelo_config,
            self.entorno.modelo_sesiones,
            servicio_ia=ServicioIAFalso(),
        )
        self.assertTrue(ctrl.puede_usar_ia)


class PruebasPractica(unittest.TestCase):
    def setUp(self):
        self.entorno = EntornoMVC()
        self.usuario = self.entorno.auth.crear_autonomo("ana", "secreto", "adultos").usuario
        self.controlador = ControladorPractica(
            self.entorno.modelo_sesiones,
            self.entorno.modelo_config,
            self.entorno.voz,
            self.entorno.sonido,
        )

    def tearDown(self):
        self.entorno.cerrar()

    def _leccion_mini(self):
        return self.entorno.modelo_lecciones.crear(
            1, "mini", "ola", "ambos", "test"
        )

    def test_voz_dicta_caracter_por_caracter(self):
        leccion = self._leccion_mini()
        self.controlador.iniciar(leccion, self.usuario.id, "adultos")
        # Al iniciar solo se dicta el primer carácter, no el texto completo.
        self.assertEqual(self.entorno.voz.historial[-1], "o")
        # Un error no avanza el dictado.
        self.controlador.procesar_tecla("x")
        self.assertIn("Error", self.entorno.voz.historial[-1])
        # Al acertar se dicta el siguiente carácter.
        self.controlador.procesar_tecla("o")
        self.assertEqual(self.entorno.voz.historial[-1], "l")
        self.controlador.procesar_tecla("l")
        self.assertEqual(self.entorno.voz.historial[-1], "a")

    def test_voz_dicta_palabra_por_palabra(self):
        leccion = self.entorno.modelo_lecciones.crear(
            1, "Palabras de prueba", "sol mar", "ambos", "palabras frecuentes"
        )
        self.controlador.iniciar(leccion, self.usuario.id, "adultos")
        # Se dicta la primera palabra con su espacio final.
        self.assertEqual(self.entorno.voz.historial[-1], "sol, espacio")
        # Mientras no se complete la palabra no se dicta la siguiente.
        for tecla in "sol":
            self.controlador.procesar_tecla(tecla)
        self.assertEqual(self.entorno.voz.historial[-1], "sol, espacio")
        self.controlador.procesar_tecla(" ")
        self.assertEqual(self.entorno.voz.historial[-1], "mar")

    def test_voz_dicta_frase_por_frase(self):
        leccion = self.entorno.modelo_lecciones.crear(
            1, "Frases de prueba", "Hola. Adiós.", "ambos", "frases cortas"
        )
        self.controlador.iniciar(leccion, self.usuario.id, "adultos")
        self.assertEqual(self.entorno.voz.historial[-1], "Hola., espacio")
        for tecla in "Hola. ":
            self.controlador.procesar_tecla(tecla)
        self.assertEqual(self.entorno.voz.historial[-1], "Adiós.")

    def test_aciertos_y_errores(self):
        leccion = self._leccion_mini()
        self.controlador.iniciar(leccion, self.usuario.id, "adultos")
        self.assertEqual(self.controlador.caracter_esperado(), "o")
        ok, fin = self.controlador.procesar_tecla("o")
        self.assertTrue(ok)
        self.assertFalse(fin)
        ok, fin = self.controlador.procesar_tecla("x")  # error
        self.assertFalse(ok)
        ok, fin = self.controlador.procesar_tecla("l")
        self.assertTrue(ok)
        ok, fin = self.controlador.procesar_tecla("a")
        self.assertTrue(ok)
        self.assertTrue(fin)
        # La sesión se debe haber registrado.
        hist = self.entorno.modelo_sesiones.historial(self.usuario.id)
        self.assertEqual(len(hist), 1)
        self.assertEqual(hist[0].leccion_id, leccion.id)

    def test_repetir_objetivo_y_siguiente(self):
        leccion = self._leccion_mini()
        self.controlador.iniciar(leccion, self.usuario.id, "adultos")
        antes = len(self.entorno.voz.historial)
        self.controlador.repetir_siguiente()
        self.controlador.repetir_objetivo()
        self.assertGreater(len(self.entorno.voz.historial), antes)


if __name__ == "__main__":
    unittest.main()
