//! Práctica: dictado, evaluación, intentos y motivación.

mod comun;

use relieve_nucleo::controladores::practica::OpcionesPractica;
use relieve_nucleo::modelos::configuracion::{CambiosConfiguracion, Criterios};
use relieve_nucleo::modelos::lecciones::Leccion;
use relieve_nucleo::modelos::usuarios::Usuario;
use comun::*;

fn detallado() -> OpcionesPractica {
    OpcionesPractica { dictado_detallado: true, ..Default::default() }
}

fn con_ana() -> (Entorno, Usuario) {
    let e = Entorno::nuevo();
    let ana = e.auth.crear_autonomo("ana", "secreto").unwrap();
    (e, ana)
}

#[test]
fn dicta_caracter_por_caracter() {
    let (e, ana) = con_ana();
    let mut p = e.practica(&e.crear_leccion("mini", "ola", "test"), ana.id, Default::default());
    assert!(e.voz.historial()[0].contains("escribe las teclas"));
    assert_eq!(e.ultimo_mensaje(), "o");
    p.procesar_tecla('x');
    assert_eq!(e.ultimo_mensaje(), "Error. Esperado o");
    p.procesar_tecla('o');
    assert_eq!(e.ultimo_mensaje(), "l");
    p.silenciar_voz();
    p.repetir_objetivo();
    assert_eq!(e.ultimo_mensaje(), "l");
    p.repetir_siguiente();
    assert_eq!(e.ultimo_mensaje(), "Siguiente: l");
}

#[test]
fn dicta_palabra_por_palabra() {
    let (e, ana) = con_ana();
    let l = e.crear_leccion("Palabras de prueba", "sol mar", "palabras frecuentes");
    let mut p = e.practica(&l, ana.id, Default::default());
    assert_eq!(e.ultimo_mensaje(), "sol, espacio");
    teclear(&mut p, "sol");
    assert_eq!(e.ultimo_mensaje(), "sol, espacio");
    teclear(&mut p, " ");
    assert_eq!(e.ultimo_mensaje(), "mar");
}

#[test]
fn dicta_frase_por_frase() {
    let (e, ana) = con_ana();
    let mut p = e.practica(&e.crear_leccion("Frases", "Hola. Adiós.", ""), ana.id, Default::default());
    assert_eq!(e.ultimo_mensaje(), "Hola., espacio");
    teclear(&mut p, "Hola. ");
    assert_eq!(e.ultimo_mensaje(), "Adiós.");
}

#[test]
fn aciertos_errores_y_registro() {
    let (e, ana) = con_ana();
    let l = e.crear_leccion("mini", "más", "test");
    let mut p = e.practica(&l, ana.id, Default::default());
    assert_eq!(p.caracter_esperado(), Some('m'));
    let r = p.procesar_tecla('m');
    assert!(r.correcto && !r.terminada);
    assert!(!p.procesar_tecla('a').correcto);
    assert!(p.procesar_tecla('á').correcto);
    let r = p.procesar_tecla('s');
    assert!(r.correcto && r.terminada);
    assert_eq!((p.estado().aciertos, p.estado().errores), (3, 1));
    assert_eq!(p.estado().precision_pct(), 75.0);
    // Una tecla de más no cambia nada.
    assert!(p.procesar_tecla('x').terminada);
    assert_eq!(p.estado().errores, 1);
    let historial = e.sesiones.historial(ana.id, 50).unwrap();
    assert_eq!(historial.len(), 1);
    assert_eq!(historial[0].leccion_id, l.id);
    assert_eq!(historial[0].precision_pct, 75.0);
}

#[test]
fn las_instrucciones_son_lo_primero() {
    let (e, ana) = con_ana();
    let mut nueva = ejercicio(1, "mini", "ola", "");
    nueva.instrucciones = "Usa solo la mano izquierda.".into();
    e.practica(&e.lecciones.crear(nueva).unwrap(), ana.id, Default::default());
    assert_eq!(e.voz.historial()[0], "Usa solo la mano izquierda.");
}

#[test]
fn dictado_detallado() {
    let (e, ana) = con_ana();
    let palabras = e.crear_leccion("Palabras", "Árbol mar", "");
    e.practica(&palabras, ana.id, detallado());
    assert_eq!(e.ultimo_mensaje(), "Árbol: a con tilde mayúscula, espacio");
    e.practica(&palabras, ana.id, Default::default());
    assert_eq!(e.ultimo_mensaje(), "Árbol, espacio");
    let mut p = e.practica(&e.crear_leccion("Frases", "Hola\nAdiós.", ""), ana.id, detallado());
    assert_eq!(e.ultimo_mensaje(), "Hola: h mayúscula, salto de línea, pulsa Intro");
    teclear(&mut p, "Hola\n");
    assert_eq!(e.ultimo_mensaje(), "Adiós: a mayúscula, o con tilde, punto");
    let mut p = e.practica(&e.crear_leccion("mini", "a\nb", ""), ana.id, detallado());
    p.procesar_tecla('a');
    assert_eq!(e.ultimo_mensaje(), "salto de línea, pulsa Intro");
}

#[test]
fn lee_la_palabra_actual() {
    let (e, ana) = con_ana();
    let mut p = e.practica(&e.crear_leccion("Frases", "El canción.", ""), ana.id, Default::default());
    teclear(&mut p, "El ca");
    p.leer_palabra();
    assert_eq!(e.ultimo_mensaje(), "Palabra: canción.");
    let mut p = e.practica(&e.crear_leccion("Frases", "sol mar.", ""), ana.id, Default::default());
    teclear(&mut p, "sol");
    p.leer_palabra();
    assert_eq!(e.ultimo_mensaje(), "Palabra: mar.");
    let p = e.practica(&e.crear_leccion("Frases", "¿Cómo?", ""), ana.id, detallado());
    p.leer_palabra();
    assert_eq!(
        e.ultimo_mensaje(),
        "Palabra: abre interrogación, Cómo: c mayúscula, o con tilde, cierra interrogación"
    );
    let mut p = e.practica(&e.crear_leccion("Frases", "a.", ""), ana.id, Default::default());
    teclear(&mut p, "a.");
    let antes = e.voz.historial().len();
    p.leer_palabra();
    assert_eq!(e.voz.historial().len(), antes);
}

#[test]
fn el_cronometro_empieza_con_la_primera_tecla() {
    let (e, ana) = con_ana();
    let mut p = e.practica(&e.crear_leccion("mini", "ab", ""), ana.id, Default::default());
    std::thread::sleep(std::time::Duration::from_millis(30));
    assert!(p.estado().transcurrido().is_zero());
    p.procesar_tecla('a');
    assert!(p.estado().transcurrido().as_millis() < 30);
}

#[test]
fn termina_aunque_no_se_pueda_guardar() {
    let e = Entorno::nuevo();
    // Usuario inexistente: la clave foránea impide guardar la sesión.
    let mut p = e.practica(&e.crear_leccion("mini", "ab", ""), 999_999, Default::default());
    teclear(&mut p, "ab");
    assert!(p.estado().terminada);
    assert!(e.ultimo_mensaje().contains("No se pudo guardar"));
}

// --- aprobaciones, intentos y avance automático ----------------------------------

struct Clase {
    e: Entorno,
    prof: relieve_nucleo::controladores::profesor::ControladorProfesor,
    alumno: Usuario,
    leccion: Leccion,
}

impl Clase {
    fn nueva() -> Self {
        let e = Entorno::nuevo();
        let prof = e.profesor(&e.juan(), None);
        let alumno = prof.crear_alumno("ali", "1234", 1).unwrap();
        let leccion = e.crear_leccion("mini", "ola", "test");
        Clase { e, prof, alumno, leccion }
    }

    fn criterios(&self, cambiar: impl FnOnce(&mut Criterios)) {
        let cambios = CambiosConfiguracion { criterios: Some(criterios(cambiar)), ..Default::default() };
        self.prof.cambiar_criterios(self.alumno.id, self.leccion.id, cambios).unwrap();
    }

    fn practicar(&self, texto: &str) -> relieve_nucleo::controladores::practica::EstadoPractica {
        let opciones = OpcionesPractica {
            config: Some(self.e.config_de(&self.alumno, &self.leccion)),
            bloquear_si_agota: true,
            ..Default::default()
        };
        let mut p = self.e.practica(&self.leccion, self.alumno.id, opciones);
        teclear(&mut p, texto);
        p.estado().clone()
    }
}

#[test]
fn los_criterios_deciden() {
    let c = Clase::nueva();
    c.criterios(|c| c.precision_minima = 100);
    assert!(!c.practicar("xola").aprobada);
    c.criterios(|c| c.precision_minima = 50);
    assert!(c.practicar("xola").aprobada);
}

#[test]
fn aprobaciones_requeridas() {
    let c = Clase::nueva();
    c.criterios(|c| {
        c.aprobaciones_requeridas = 2;
        c.precision_minima = 100;
    });
    let estado = c.practicar("ola");
    assert!(estado.aprobada && !estado.superada);
    assert!(c.e.ultimo_mensaje().contains("Aprobación 1 de 2"));
    c.practicar("xola"); // un fallo reinicia la racha
    assert_eq!(c.practicar("ola").aprobaciones_consecutivas, 1);
    assert!(c.practicar("ola").superada);
    assert!(c.e.ultimo_mensaje().contains("Lección superada: 2 aprobaciones seguidas."));
}

#[test]
fn intentos_agotados_bloquean_al_alumno() {
    let c = Clase::nueva();
    c.criterios(|c| {
        c.intentos_max = 2;
        c.precision_minima = 100;
    });
    assert!(!c.practicar("xola").intentos_agotados);
    let estado = c.practicar("xola");
    assert!(estado.intentos_agotados && estado.bloqueada);
    assert!(c.e.ultimo_mensaje().contains("agotado los 2 intentos"));
    assert!(!c.e.config_de(&c.alumno, &c.leccion).habilitada);
    // Al volver a habilitarla dispone de otros 2 intentos.
    c.prof.bloquear_leccion(c.alumno.id, c.leccion.id, false).unwrap();
    assert!(!c.practicar("xola").bloqueada);
    assert!(c.practicar("xola").bloqueada);
}

#[test]
fn el_autonomo_no_se_bloquea() {
    let (e, ana) = con_ana();
    let l = e.crear_leccion("mini", "ola", "");
    let ctrl = e.alumno(&ana, None);
    let exigentes = criterios(|c| {
        c.intentos_max = 1;
        c.precision_minima = 100;
    });
    // Es una lección del sistema: también está en su lista.
    ctrl.cambiar_mis_criterios(l.id, exigentes, None).unwrap();
    let opciones =
        OpcionesPractica { config: Some(ctrl.configuracion_de(l.id).unwrap()), ..Default::default() };
    let mut p = e.practica(&l, ana.id, opciones);
    teclear(&mut p, "xola");
    assert!(p.estado().intentos_agotados && !p.estado().bloqueada);
    assert!(ctrl.configuracion_de(l.id).unwrap().habilitada);
}

#[test]
fn intentos_agotados_tras_rachas_largas() {
    let c = Clase::nueva();
    c.criterios(|c| {
        c.intentos_max = 3;
        c.precision_minima = 100;
    });
    let agotados: Vec<i32> = (1..=60).filter(|_| c.practicar("xola").intentos_agotados).collect();
    assert_eq!(agotados, (3..=60).step_by(3).collect::<Vec<_>>());
}

#[test]
fn avance_automatico() {
    for avance in [true, false] {
        let c = Clase::nueva();
        let siguiente = c.e.crear_leccion("otra", "sol", "test");
        c.prof.bloquear_leccion(c.alumno.id, siguiente.id, true).unwrap();
        let cambios = CambiosConfiguracion { avance_automatico: Some(avance), ..Default::default() };
        c.prof.cambiar_criterios(c.alumno.id, c.leccion.id, cambios).unwrap();
        let opciones = OpcionesPractica {
            config: Some(c.e.config_de(&c.alumno, &c.leccion)),
            siguiente_leccion: Some(siguiente.clone()),
            ..Default::default()
        };
        let mut p = c.e.practica(&c.leccion, c.alumno.id, opciones);
        teclear(&mut p, "ola");
        assert!(p.estado().superada);
        assert_eq!(p.estado().leccion_desbloqueada, avance.then(|| siguiente.clone()));
        assert_eq!(c.e.ultimo_mensaje().contains("Se ha habilitado la lección otra."), avance);
        assert_eq!(c.e.config_de(&c.alumno, &siguiente).habilitada, avance);
    }
}

// --- motivación ---------------------------------------------------------------------

#[test]
fn mensaje_motivacional() {
    let (e, ana) = con_ana();
    let l = e.crear_leccion("mini", "ola", "");
    for (disponible, activada, esperado) in [(true, true, true), (true, false, false), (false, true, false)] {
        let ia = IaFalsa::nueva(disponible, "");
        let opciones =
            OpcionesPractica { motivacion_ia: activada, nombre_usuario: "ana".into(), ..Default::default() };
        let mut p = e.practica_con_ia(&l, ana.id, opciones, Some(ia.clone()));
        teclear(&mut p, "ola");
        p.esperar_motivacion();
        assert!(p.estado().terminada);
        assert_eq!(e.ultimo_mensaje() == "¡Muy bien, ana! Sigue practicando.", esperado);
        assert_eq!(ia.llamadas.lock().unwrap().len(), usize::from(esperado));
    }
}

#[test]
fn un_ejercicio_antiguo_con_caracteres_raros_se_puede_terminar() {
    let e = Entorno::nuevo();
    let juan = e.juan();
    // Se guarda sin pasar por el controlador, como en versiones anteriores.
    let l = e.crear_leccion("raro", "a…\r\n🚀“b”", "");
    let mut p = e.practica(&l, juan.id, Default::default());
    for c in "a...\n\"b\"".chars() {
        assert!(p.procesar_tecla(c).correcto, "{c:?}");
    }
    assert!(p.estado().terminada);
}
