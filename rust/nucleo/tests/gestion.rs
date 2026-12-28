//! Cuentas, licencias, criterios, ejercicios y panel del autónomo.

mod comun;

use relieve_nucleo::controladores::auth::ControladorAuth;
use relieve_nucleo::controladores::ejercicios::GestionEjercicios;
use relieve_nucleo::controladores::practica::{OpcionesPractica, TipoEjercicio, detectar_tipo};
use relieve_nucleo::modelos::configuracion::{CambiosConfiguracion, Criterios};
use relieve_nucleo::modelos::lecciones::CambiosLeccion;
use comun::*;

// --- cuentas ----------------------------------------------------------------

#[test]
fn autonomo_se_crea_y_entra() {
    let e = Entorno::nuevo();
    e.auth.crear_autonomo("ana", "secreto").unwrap();
    assert_eq!(e.auth.iniciar_sesion(" ana ", "secreto").unwrap().nombre, "ana");
    assert!(e.auth.iniciar_sesion("ana", "otra").is_err());
    assert!(e.auth.iniciar_sesion("ana", "").is_err());
    assert!(e.auth.crear_autonomo("ana", "otroclave").is_err());
    assert!(e.auth.crear_autonomo("bob", "12").is_err());
}

#[test]
fn solo_el_primer_profesor_se_registra_libremente() {
    let e = Entorno::nuevo();
    assert!(!e.auth.registro_profesor_requiere_autorizacion().unwrap());
    e.juan();
    assert!(e.auth.registro_profesor_requiere_autorizacion().unwrap());
    e.auth.crear_autonomo("leo", "secreto").unwrap();
    for autorizante in [None, Some(("juan", "incorrecta")), Some(("leo", "secreto"))] {
        assert!(es_permiso(e.auth.crear_profesor("maria", "claveprof", autorizante)));
    }
    assert!(e.usuarios.buscar_por_nombre("maria").unwrap().is_none());
    assert_eq!(e.maria().tipo.clave(), "profesor");
}

#[test]
fn institucion_sin_autonomos() {
    let e = Entorno::nuevo();
    e.auth.crear_autonomo("ana", "claveauto").unwrap();
    let auth = ControladorAuth::nuevo(e.usuarios.clone(), false);
    assert!(auth.crear_autonomo("eva", "claveauto").unwrap_err().to_string().contains("institucional"));
    assert!(e.usuarios.buscar_por_nombre("eva").unwrap().is_none());
    // Uno que llegó, por ejemplo, al importar: no entra, pero se conserva.
    assert!(auth.iniciar_sesion("ana", "claveauto").unwrap_err().to_string().contains("institucional"));
    let profesor = auth.crear_profesor("juan", "claveprof", None).unwrap();
    auth.crear_alumno("ali", "1234", profesor.id).unwrap();
    auth.iniciar_sesion("juan", "claveprof").unwrap();
    auth.iniciar_sesion("ali", "1234").unwrap();
}

#[test]
fn restablecer_contrasena_valida_longitud() {
    let e = Entorno::nuevo();
    let ctrl = e.profesor(&e.juan(), None);
    let alumno = ctrl.crear_alumno("ali", "1234", 1).unwrap();
    for corta in ["", "12"] {
        assert!(es_valor(ctrl.restablecer_contrasena(alumno.id, corta)));
    }
    e.auth.iniciar_sesion("ali", "1234").unwrap();
    ctrl.restablecer_contrasena(alumno.id, "5678").unwrap();
    e.auth.iniciar_sesion("ali", "5678").unwrap();
}

#[test]
fn cada_profesor_solo_ve_y_toca_a_sus_alumnos() {
    let e = Entorno::nuevo();
    let juan = e.profesor(&e.juan(), None);
    let maria = e.profesor(&e.maria(), None);
    let de_juan = juan.crear_alumno("alumno1", "1234", 1).unwrap();
    maria.crear_alumno("alumno2", "1234", 1).unwrap();
    let nombres = |c: &relieve_nucleo::controladores::profesor::ControladorProfesor| {
        c.listar_mis_alumnos().unwrap().into_iter().map(|a| a.nombre).collect::<Vec<_>>()
    };
    assert_eq!(nombres(&juan), ["alumno1"]);
    assert_eq!(nombres(&maria), ["alumno2"]);
    let id = de_juan.id;
    let leccion = e.lecciones.listar_todas(None).unwrap()[0].id;
    assert!(es_permiso(maria.restablecer_contrasena(id, "nueva")));
    assert!(es_permiso(maria.eliminar_alumno(id)));
    assert!(es_permiso(maria.historial_alumno(id)));
    assert!(es_permiso(maria.cambiar_criterios(id, leccion, CambiosConfiguracion::default())));
    assert!(es_permiso(maria.habilitar_ia_alumno(id, true)));
    assert!(es_permiso(maria.habilitar_motivacion_alumno(id, true)));
    assert!(es_permiso(maria.habilitar_dictado_detallado_alumno(id, true)));
    juan.eliminar_alumno(id).unwrap();
    assert!(nombres(&juan).is_empty());
}

#[test]
fn opciones_del_alumno_se_activan_y_desactivan() {
    let e = Entorno::nuevo();
    let ctrl = e.profesor(&e.juan(), None);
    let alumno = ctrl.crear_alumno("ali", "1234", 1).unwrap();
    for activar in [true, false] {
        ctrl.habilitar_ia_alumno(alumno.id, activar).unwrap();
        ctrl.habilitar_motivacion_alumno(alumno.id, activar).unwrap();
        ctrl.habilitar_dictado_detallado_alumno(alumno.id, activar).unwrap();
        let a = e.releer(&alumno);
        assert_eq!([a.ia_habilitada, a.motivacion_ia, a.dictado_detallado], [activar; 3]);
    }
}

// --- licencias ---------------------------------------------------------------

#[test]
fn el_alumno_usa_la_licencia_de_su_profesor() {
    let e = Entorno::nuevo();
    let juan = e.juan();
    let maria = e.maria();
    let alumno = e.profesor(&juan, None).crear_alumno("ali", "1234", 1).unwrap();
    e.usuarios.establecer_licencia(maria.id, "REL-OTRA").unwrap();
    assert_eq!(e.usuarios.licencia_de(&alumno).unwrap(), None);
    // Una licencia guardada en el propio alumno se ignora.
    e.usuarios.establecer_licencia(alumno.id, "REL-ALUMNO").unwrap();
    assert_eq!(e.usuarios.licencia_de(&e.releer(&alumno)).unwrap(), None);
    e.usuarios.establecer_licencia(juan.id, " rel-aaaaa-bbbbb ").unwrap();
    for u in [&juan, &alumno] {
        assert_eq!(e.usuarios.licencia_de(&e.releer(u)).unwrap().as_deref(), Some("REL-AAAAA-BBBBB"));
    }
    e.usuarios.establecer_licencia(juan.id, "").unwrap();
    assert_eq!(e.releer(&juan).licencia, None);
    assert_eq!(e.usuarios.licencia_de(&alumno).unwrap(), None);
}

// --- criterios y lecciones habilitadas ------------------------------------------

#[test]
fn el_profesor_cambia_criterios() {
    let e = Entorno::nuevo();
    let ctrl = e.profesor(&e.juan(), None);
    let alumno = ctrl.crear_alumno("ali", "1234", 1).unwrap();
    let leccion = e.lecciones.listar_todas(None).unwrap()[0].clone();
    let nuevos = criterios(|c| {
        c.ppm_minimo = 30;
        c.precision_minima = 95;
        c.aprobaciones_requeridas = 2;
    });
    let cambios = CambiosConfiguracion { criterios: Some(nuevos), ..Default::default() };
    ctrl.cambiar_criterios(alumno.id, leccion.id, cambios).unwrap();
    assert_eq!(e.config_de(&alumno, &leccion).criterios(), nuevos);
    ctrl.cambiar_criterios_todas(alumno.id, cambios).unwrap();
    for l in e.lecciones.listar_todas(None).unwrap() {
        assert_eq!(e.config_de(&alumno, &l).criterios(), nuevos);
    }
    for malos in [
        criterios(|c| c.precision_minima = 150),
        criterios(|c| c.ppm_minimo = -1),
        criterios(|c| c.aprobaciones_requeridas = 0),
        criterios(|c| c.intentos_max = 21),
    ] {
        let cambios = CambiosConfiguracion { criterios: Some(malos), ..Default::default() };
        assert!(es_valor(ctrl.cambiar_criterios(alumno.id, leccion.id, cambios)));
    }
    assert_eq!(e.config_de(&alumno, &leccion).criterios(), nuevos);
}

#[test]
fn lecciones_del_alumno_respetan_la_habilitacion() {
    let e = Entorno::nuevo();
    let ctrl = e.profesor(&e.juan(), None);
    let alumno = ctrl.crear_alumno("ali", "1234", 1).unwrap();
    let panel = e.alumno(&alumno, None);
    let primera = panel.lecciones_disponibles().unwrap()[0].id;
    ctrl.bloquear_leccion(alumno.id, primera, true).unwrap();
    assert!(panel.lecciones_disponibles().unwrap().iter().all(|l| l.id != primera));
}

#[test]
fn cada_alumno_ve_lo_del_sistema_y_lo_de_su_profesor() {
    let e = Entorno::nuevo();
    let juan = e.profesor(&e.juan(), None);
    let maria = e.profesor(&e.maria(), None);
    let alumna = maria.crear_alumno("ali", "1234", 1).unwrap();
    let propio = maria.crear_ejercicio(ejercicio(1, "De María", "hola", "")).unwrap();
    let ajeno = juan.crear_ejercicio(ejercicio(1, "De Juan", "chau", "")).unwrap();
    let ids: Vec<i64> = e.alumno(&alumna, None).lecciones_disponibles().unwrap().iter().map(|l| l.id).collect();
    assert!(ids.contains(&propio.id) && !ids.contains(&ajeno.id));
    assert!(maria.listar_ejercicios().unwrap().iter().all(|l| l.id != ajeno.id));
}

#[test]
fn nivel_inicial_y_nivel_para_la_ia() {
    let e = Entorno::nuevo();
    let ctrl = e.profesor(&e.juan(), None);
    let alumno = ctrl.crear_alumno("ali", "1234", 3).unwrap();
    let panel = e.alumno(&alumno, None);
    let baja = ctrl.crear_ejercicio(ejercicio(1, "Baja", "asdf", "")).unwrap();
    let alta = ctrl.crear_ejercicio(ejercicio(4, "Alta", "Hola mundo.", "")).unwrap();
    let disponibles = panel.lecciones_disponibles().unwrap();
    assert!(disponibles.iter().all(|l| l.nivel >= 3 && l.id != baja.id));
    assert!(disponibles.iter().any(|l| l.id == alta.id));
    assert_eq!(panel.nivel_para_ia().unwrap(), 3);
    // Nivel inicial por defecto: 1, estable entre llamadas.
    let bea = e.alumno(&ctrl.crear_alumno("bea", "1234", 1).unwrap(), None);
    assert_eq!([bea.nivel_para_ia().unwrap(), bea.nivel_para_ia().unwrap()], [1, 1]);
    // Sigue el progreso.
    let leo = e.auth.crear_autonomo("leo", "secreto").unwrap();
    let panel = e.alumno(&leo, None);
    let aprobar = |hasta: i64| {
        for l in e.lecciones.listar_todas(None).unwrap().iter().filter(|l| l.nivel <= hasta) {
            e.sesiones.registrar(leo.id, l.id, 30.0, 100.0, 10.0, true).unwrap();
        }
    };
    assert_eq!(panel.nivel_para_ia().unwrap(), 1);
    aprobar(1);
    assert_eq!(panel.nivel_para_ia().unwrap(), 2);
    aprobar(9);
    assert_eq!(panel.nivel_para_ia().unwrap(), 6);
}

#[test]
fn configuracion_desde_varios_hilos() {
    let e = Entorno::nuevo();
    let alumno = e.profesor(&e.juan(), None).crear_alumno("ali", "1234", 1).unwrap();
    let leccion = e.crear_leccion("nueva", "abc", "");
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| e.config.obtener_o_crear(alumno.id, leccion.id).unwrap());
        }
    });
}

// --- ejercicios -------------------------------------------------------------------

#[test]
fn el_profesor_gestiona_sus_ejercicios_y_los_del_sistema() {
    let e = Entorno::nuevo();
    let juan = e.juan();
    let ctrl = e.profesor(&juan, None);
    let mut nuevo = ejercicio(2, " Mío ", " asdf jklñ ", "desc");
    nuevo.instrucciones = "Coloque los dedos en la fila guía.".into();
    let l = ctrl.crear_ejercicio(nuevo).unwrap();
    assert_eq!((l.nombre.as_str(), l.contenido.as_str(), l.creada_por), ("Mío", "asdf jklñ", Some(juan.id)));
    assert_eq!(e.lecciones.buscar(l.id).unwrap().unwrap(), l);
    assert!(ctrl.listar_ejercicios().unwrap().contains(&l));
    let cambios = CambiosLeccion { instrucciones: Some("Nueva guía.".into()), ..Default::default() };
    ctrl.actualizar_ejercicio(l.id, cambios).unwrap();
    assert_eq!(e.lecciones.buscar(l.id).unwrap().unwrap().instrucciones, "Nueva guía.");
    ctrl.eliminar_ejercicio(l.id).unwrap();
    assert!(e.lecciones.buscar(l.id).unwrap().is_none());

    assert!(es_valor(ctrl.crear_ejercicio(ejercicio(1, "  ", "", ""))));
    assert!(es_valor(ctrl.crear_ejercicio(ejercicio(0, "Cero", "asdf", ""))));
    let sistema = ctrl.listar_ejercicios().unwrap().into_iter().find(|l| l.creada_por.is_none()).unwrap();
    assert!(es_valor(
        ctrl.actualizar_ejercicio(sistema.id, CambiosLeccion { nivel: Some(0), ..Default::default() })
    ));
    let cambios = CambiosLeccion { contenido: Some("nuevo contenido".into()), ..Default::default() };
    ctrl.actualizar_ejercicio(sistema.id, cambios).unwrap();
    // El original queda como estaba: el profesor recibe su propia copia.
    assert_eq!(e.lecciones.buscar(sistema.id).unwrap().unwrap(), sistema);
    let copia = ctrl.listar_ejercicios().unwrap().remove(0);
    assert_eq!((copia.contenido.as_str(), copia.creada_por), ("nuevo contenido", Some(juan.id)));
    ctrl.eliminar_ejercicio(copia.id).unwrap();
    assert!(e.lecciones.buscar(copia.id).unwrap().is_none());
}

#[test]
fn no_se_tocan_ejercicios_ajenos() {
    let e = Entorno::nuevo();
    let juan = e.profesor(&e.juan(), None);
    let maria = e.profesor(&e.maria(), None);
    let l = juan.crear_ejercicio(ejercicio(1, "De Juan", "asdf", "")).unwrap();
    assert!(es_permiso(maria.actualizar_ejercicio(l.id, CambiosLeccion::default())));
    assert!(es_permiso(maria.eliminar_ejercicio(l.id)));
    assert!(es_valor(maria.exportar_ejercicios(&e.carpeta.path().join("x.json"), Some(&[l.id]))));
}

#[test]
fn niveles_sin_tope() {
    let e = Entorno::nuevo();
    let juan = e.profesor(&e.juan(), None);
    let maria = e.profesor(&e.maria(), None);
    assert_eq!(juan.nivel_maximo().unwrap(), 6);
    let l = juan.crear_ejercicio(ejercicio(7, "Nivel siete", "texto largo", "")).unwrap();
    assert_eq!((juan.nivel_maximo().unwrap(), maria.nivel_maximo().unwrap()), (7, 6));
    assert_eq!(juan.listar_ejercicios().unwrap().last().unwrap().id, l.id);
    let ana = juan.crear_alumno("ana", "1234", 7).unwrap();
    let pares = juan.lecciones_con_config(ana.id).unwrap();
    let habilitadas: Vec<i64> = pares.iter().filter(|(_, c)| c.habilitada).map(|(l, _)| l.id).collect();
    assert_eq!(habilitadas, [l.id]);
}

#[test]
fn exportar_e_importar() {
    let e = Entorno::nuevo();
    let juan = e.profesor(&e.juan(), None);
    let u_maria = e.maria();
    let maria = e.profesor(&u_maria, None);
    let ruta = e.carpeta.path().join("ejercicios.json");
    let mut nuevo = ejercicio(8, "Compartido", "sol mar", "desc");
    nuevo.instrucciones = "Despacio.".into();
    let l = juan.crear_ejercicio(nuevo).unwrap();
    assert_eq!(juan.exportar_ejercicios(&ruta, Some(&[l.id])).unwrap(), 1);
    let datos: serde_json::Value = serde_json::from_slice(&std::fs::read(&ruta).unwrap()).unwrap();
    assert_eq!(datos["formato"], "relieve-ejercicios");
    assert!(datos["ejercicios"][0].get("id").is_none());
    let copia = maria.importar_ejercicios(&ruta).unwrap().remove(0);
    assert_ne!(copia.id, l.id);
    assert_eq!(copia, relieve_nucleo::modelos::lecciones::Leccion {
        id: copia.id,
        creada_por: Some(u_maria.id),
        ..l
    });
    assert_eq!(maria.nivel_maximo().unwrap(), 8);

    let total = juan.listar_ejercicios().unwrap().len();
    assert_eq!(juan.exportar_ejercicios(&ruta, None).unwrap(), total);
    let antes = e.lecciones.contar().unwrap();
    assert_eq!(maria.importar_ejercicios(&ruta).unwrap().len(), total);
    assert_eq!(e.lecciones.contar().unwrap(), antes + total as i64);
}

#[test]
fn importar_un_archivo_invalido_no_crea_nada() {
    let e = Entorno::nuevo();
    let juan = e.profesor(&e.juan(), None);
    let ruta = e.carpeta.path().join("malo.json");
    let antes = e.lecciones.contar().unwrap();
    for contenido in [
        "no es json",
        "[]",
        r#"{"formato": "otro", "ejercicios": []}"#,
        r#"{"formato": "relieve-ejercicios", "ejercicios": []}"#,
        r#"{"formato": "relieve-ejercicios", "ejercicios": [{"nivel": 1, "nombre": "Bien", "contenido": "asdf"},
            {"nivel": 0, "nombre": "Mal", "contenido": "asdf"}]}"#,
        r#"{"formato": "relieve-ejercicios", "ejercicios": [{"nivel": 1, "nombre": "x", "contenido": " "}]}"#,
    ] {
        std::fs::write(&ruta, contenido).unwrap();
        assert!(es_valor(juan.importar_ejercicios(&ruta)), "{contenido}");
    }
    assert!(es_valor(juan.importar_ejercicios(&e.carpeta.path().join("no_existe.json"))));
    assert_eq!(e.lecciones.contar().unwrap(), antes);
}

// --- inteligencia artificial ----------------------------------------------------------

#[test]
fn generar_contenido_con_ia() {
    let e = Entorno::nuevo();
    let juan = e.juan();
    let ia = IaFalsa::nueva(true, "sol mar luz");
    let generado = e.profesor(&juan, Some(ia.clone())).generar_contenido_ia(1, "animales", "solo f y j").unwrap();
    assert_eq!(generado.contenido, "sol mar luz");
    assert_eq!(generado.explicacion, "Practicarás palabras cortas.");
    assert_eq!(*ia.llamadas.lock().unwrap(), ["ejercicio|1|animales|solo f y j"]);
    let sin_ia = e.profesor(&juan, None);
    assert!(!sin_ia.ia_disponible());
    assert!(sin_ia.generar_contenido_ia(1, "", "").is_err());
}

#[test]
fn el_alumno_usa_la_ia_solo_con_permiso() {
    let e = Entorno::nuevo();
    let prof = e.profesor(&e.juan(), None);
    let alumno = prof.crear_alumno("ali", "1234", 1).unwrap();
    let ia = IaFalsa::nueva(true, "gato pato");
    let panel = e.alumno(&alumno, Some(ia.clone()));
    assert!(!panel.puede_usar_ia());
    assert!(es_permiso(panel.generar_ejercicio_ia("")));
    prof.habilitar_ia_alumno(alumno.id, true).unwrap();
    let panel = e.alumno(&alumno, Some(ia));
    assert!(panel.puede_usar_ia());
    // Desde otro hilo, como hace la vista.
    let l = std::thread::scope(|s| s.spawn(|| panel.generar_ejercicio_ia("texto con frases")).join().unwrap()).unwrap();
    assert_eq!((l.contenido.as_str(), l.creada_por, l.efimera), ("gato pato", Some(alumno.id), true));
    // El tema no cambia el tipo de dictado, pero se lee al comenzar.
    assert_eq!(detectar_tipo(&l), TipoEjercicio::Caracteres);
    assert_eq!(l.instrucciones, "Tema: texto con frases.");
    assert!(panel.lecciones_disponibles().unwrap().iter().all(|x| x.id != l.id));
    assert!(prof.listar_ejercicios().unwrap().iter().all(|x| x.id != l.id));
}

// --- panel del autónomo ------------------------------------------------------------------

#[test]
fn el_autonomo_es_su_propio_profesor() {
    let e = Entorno::nuevo();
    let prof = e.profesor(&e.juan(), None);
    let leo = e.auth.crear_autonomo("leo", "secreto").unwrap();
    let ia = IaFalsa::nueva(true, "sol mar luz");
    let ctrl = e.alumno(&leo, Some(ia));
    assert!(ctrl.es_autonomo() && ctrl.puede_usar_ia());
    let propio = ctrl.crear_ejercicio(ejercicio(2, "Mío", "sol mar", "desc")).unwrap();
    assert_eq!(propio.creada_por, Some(leo.id));
    assert!(ctrl.lecciones_disponibles().unwrap().contains(&propio));
    assert!(ctrl.lecciones_con_config().unwrap().iter().any(|(l, _)| *l == propio));
    // Ni ve los del profesor ni el profesor los suyos.
    let ajeno = prof.crear_ejercicio(ejercicio(1, "Del profe", "ola", "")).unwrap();
    assert!(!ctrl.listar_ejercicios().unwrap().contains(&ajeno));
    assert!(!prof.listar_ejercicios().unwrap().contains(&propio));
    assert!(es_permiso(ctrl.eliminar_ejercicio(ajeno.id)));
    assert!(es_permiso(prof.eliminar_ejercicio(propio.id)));
    // Habilitar y deshabilitar.
    ctrl.habilitar_mi_leccion(propio.id, false).unwrap();
    assert!(!ctrl.lecciones_disponibles().unwrap().contains(&propio));
    assert!(ctrl.lecciones_con_config().unwrap().iter().any(|(l, _)| *l == propio));
    ctrl.habilitar_mi_leccion(propio.id, true).unwrap();
    assert!(es_valor(ctrl.habilitar_mi_leccion(ajeno.id, false)));
    // Criterios y avance automático.
    ctrl.cambiar_mis_criterios(propio.id, criterios(|c| c.precision_minima = 98), Some(false)).unwrap();
    let config = ctrl.configuracion_de(propio.id).unwrap();
    assert_eq!((config.precision_minima, config.avance_automatico), (98, false));
    ctrl.cambiar_mis_criterios_todas(criterios(|c| c.ppm_minimo = 10), Some(true)).unwrap();
    for (_, c) in ctrl.lecciones_con_config().unwrap() {
        assert_eq!((c.ppm_minimo, c.avance_automatico), (10, true));
    }
    // Opciones de IA y voz: en la base y en memoria.
    ctrl.cambiar_mi_motivacion(true).unwrap();
    ctrl.cambiar_mi_dictado_detallado(true).unwrap();
    for u in [ctrl.usuario(), e.releer(&leo)] {
        assert!(u.motivacion_ia && u.dictado_detallado);
    }
    // El ejercicio rápido con IA no se gestiona.
    let rapido = ctrl.generar_ejercicio_ia("animales").unwrap();
    assert!(!ctrl.listar_ejercicios().unwrap().contains(&rapido));
    assert!(es_permiso(ctrl.eliminar_ejercicio(rapido.id)));
}

#[test]
fn el_alumno_no_gestiona_nada() {
    let e = Entorno::nuevo();
    let alumno = e.profesor(&e.juan(), None).crear_alumno("ali", "1234", 1).unwrap();
    let ctrl = e.alumno(&alumno, Some(IaFalsa::nueva(true, "x")));
    let l = ctrl.lecciones_disponibles().unwrap()[0].id;
    let ruta = e.carpeta.path().join("no_importa.json");
    assert!(es_permiso(ctrl.listar_ejercicios()));
    assert!(es_permiso(ctrl.nivel_maximo()));
    assert!(es_permiso(ctrl.crear_ejercicio(ejercicio(1, "x", "y", ""))));
    assert!(es_permiso(ctrl.actualizar_ejercicio(l, CambiosLeccion::default())));
    assert!(es_permiso(ctrl.eliminar_ejercicio(l)));
    assert!(es_permiso(ctrl.exportar_ejercicios(&ruta, None)));
    assert!(es_permiso(ctrl.importar_ejercicios(&ruta)));
    assert!(es_permiso(ctrl.generar_contenido_ia(1, "", "")));
    assert!(es_permiso(ctrl.lecciones_con_config()));
    assert!(es_permiso(ctrl.habilitar_mi_leccion(l, false)));
    assert!(es_permiso(ctrl.cambiar_mis_criterios(l, criterios(|_| ()), None)));
    assert!(es_permiso(ctrl.cambiar_mis_criterios_todas(criterios(|_| ()), None)));
    assert!(es_permiso(ctrl.cambiar_mi_motivacion(true)));
    assert!(es_permiso(ctrl.cambiar_mi_dictado_detallado(true)));
    assert!(!e.releer(&alumno).motivacion_ia);
}

#[test]
fn el_avance_del_autonomo_sigue_su_lista() {
    let e = Entorno::nuevo();
    let leo = e.auth.crear_autonomo("leo", "secreto").unwrap();
    let ctrl = e.alumno(&leo, None);
    let primera = ctrl.crear_ejercicio(ejercicio(50, "primera", "ola", "")).unwrap();
    let segunda = ctrl.crear_ejercicio(ejercicio(50, "segunda", "sol", "")).unwrap();
    ctrl.habilitar_mi_leccion(segunda.id, false).unwrap();
    let siguiente = ctrl.siguiente_leccion(primera.id).unwrap();
    assert_eq!(siguiente.as_ref(), Some(&segunda));
    let opciones = OpcionesPractica {
        config: Some(ctrl.configuracion_de(primera.id).unwrap()),
        siguiente_leccion: siguiente,
        ..Default::default()
    };
    let mut p = e.practica(&primera, leo.id, opciones);
    teclear(&mut p, "ola");
    assert!(p.estado().superada);
    assert!(ctrl.lecciones_disponibles().unwrap().contains(&segunda));
}

// --- ejercicios comunes: lo que cambia un profesor no afecta a los demás ---------------

#[test]
fn cambiar_un_ejercicio_comun_solo_afecta_a_quien_lo_cambia() {
    let e = Entorno::nuevo();
    let (juan, maria) = (e.juan(), e.maria());
    let (ctrl, otra) = (e.profesor(&juan, None), e.profesor(&maria, None));
    let beto = ctrl.crear_alumno("beto", "1234", 1).unwrap();
    let lia = otra.crear_alumno("lia", "1234", 1).unwrap();
    let antes = otra.listar_ejercicios().unwrap();
    let comun = antes[1].clone();
    for alumno in [&beto, &lia] {
        e.sesiones.registrar(alumno.id, comun.id, 20.0, 95.0, 10.0, true).unwrap();
    }
    let criterios = Criterios { ppm_minimo: 33, ..Default::default() };
    let cambios = CambiosConfiguracion { criterios: Some(criterios), ..Default::default() };
    ctrl.cambiar_criterios(beto.id, comun.id, cambios).unwrap();

    // Aceptar el editor sin cambiar nada no crea una copia.
    let iguales = CambiosLeccion { nombre: Some(comun.nombre.clone()), ..Default::default() };
    ctrl.actualizar_ejercicio(comun.id, iguales).unwrap();
    assert_eq!(ctrl.listar_ejercicios().unwrap(), antes);

    let cambios = CambiosLeccion { nombre: Some("Mi versión".into()), ..Default::default() };
    ctrl.actualizar_ejercicio(comun.id, cambios).unwrap();
    let mios = ctrl.listar_ejercicios().unwrap();
    // La copia ocupa el sitio del original.
    assert_eq!((mios.len(), mios[1].nombre.as_str()), (antes.len(), "Mi versión"));
    assert_eq!((mios[1].creada_por, mios[1].contenido.as_str()), (Some(juan.id), comun.contenido.as_str()));
    assert_eq!(otra.listar_ejercicios().unwrap(), antes);

    // El alumno sigue con su progreso y sus criterios; la alumna de la otra
    // profesora, con el original.
    let nombres = |l: Vec<relieve_nucleo::modelos::lecciones::Leccion>| l.into_iter().map(|l| l.nombre).collect::<Vec<_>>();
    assert!(nombres(e.alumno(&beto, None).lecciones_disponibles().unwrap()).contains(&"Mi versión".to_string()));
    assert_eq!(e.alumno(&lia, None).lecciones_disponibles().unwrap(), antes);
    assert_eq!(e.config.obtener_o_crear(beto.id, mios[1].id).unwrap().ppm_minimo, 33);
    assert!(e.sesiones.ha_aprobado(beto.id, mios[1].id).unwrap());
    assert!(e.sesiones.ha_aprobado(lia.id, comun.id).unwrap());

    // Eliminar la copia no devuelve el original ni afecta a la otra profesora.
    ctrl.eliminar_ejercicio(mios[1].id).unwrap();
    assert_eq!(ctrl.listar_ejercicios().unwrap().len(), antes.len() - 1);
    assert_eq!(otra.listar_ejercicios().unwrap(), antes);
}

#[test]
fn quitar_un_ejercicio_comun_solo_lo_oculta_a_quien_lo_quita() {
    let e = Entorno::nuevo();
    let (juan, maria) = (e.juan(), e.maria());
    let (ctrl, otra) = (e.profesor(&juan, None), e.profesor(&maria, None));
    let (beto, lia) = (ctrl.crear_alumno("beto", "1234", 1).unwrap(), otra.crear_alumno("lia", "1234", 1).unwrap());
    let comunes = otra.listar_ejercicios().unwrap();
    for alumno in [&beto, &lia] {
        e.sesiones.registrar(alumno.id, comunes[0].id, 20.0, 95.0, 10.0, true).unwrap();
    }
    ctrl.eliminar_ejercicio(comunes[0].id).unwrap();
    assert_eq!(ctrl.listar_ejercicios().unwrap(), comunes[1..]);
    assert_eq!(e.alumno(&beto, None).lecciones_disponibles().unwrap(), comunes[1..]);
    assert_eq!(otra.listar_ejercicios().unwrap(), comunes);
    assert_eq!(e.alumno(&lia, None).lecciones_disponibles().unwrap(), comunes);
    // Nadie pierde su historial.
    assert_eq!(e.sesiones.historial(beto.id, 9).unwrap().len(), 1);
    assert_eq!(e.sesiones.historial(lia.id, 9).unwrap().len(), 1);
    // Aunque los quite todos, no se vuelven a crear.
    for l in ctrl.listar_ejercicios().unwrap() {
        ctrl.eliminar_ejercicio(l.id).unwrap();
    }
    e.lecciones.inicializar().unwrap();
    assert!(ctrl.listar_ejercicios().unwrap().is_empty());
    assert_eq!(otra.listar_ejercicios().unwrap(), comunes);
}

// --- texto que se puede escribir ------------------------------------------------------

#[test]
fn el_texto_pegado_se_adapta_al_teclado() {
    let e = Entorno::nuevo();
    let ctrl = e.profesor(&e.juan(), None);
    let pegado = "\u{feff}“Hola”\u{a0}–\u{200b} l’a…\r\nn\u{303}u [5 €]";
    let limpio = "\"Hola\" - l'a...\nñu [5 €]";
    let l = ctrl.crear_ejercicio(ejercicio(1, "Pegado", pegado, "")).unwrap();
    assert_eq!(l.contenido, limpio);
    let cambios = CambiosLeccion { contenido: Some(pegado.into()), ..Default::default() };
    ctrl.actualizar_ejercicio(l.id, cambios).unwrap();
    assert_eq!(e.lecciones.buscar(l.id).unwrap().unwrap().contenido, limpio);

    let error = ctrl.crear_ejercicio(ejercicio(1, "Emoji", "hola 🚀 ☺ 🚀", "")).unwrap_err().to_string();
    assert!(error.contains("teclado: 🚀 ☺."), "{error}");
    let ruta = e.carpeta.path().join("raro.json");
    let total = ctrl.listar_ejercicios().unwrap().len();
    let datos = r#"{"formato": "relieve-ejercicios", "ejercicios": [{"nivel": 1, "nombre": "Bien", "contenido": "sol"},
                   {"nivel": 1, "nombre": "Mal", "contenido": "a ☺"}]}"#;
    std::fs::write(&ruta, datos).unwrap();
    let error = ctrl.importar_ejercicios(&ruta).unwrap_err().to_string();
    assert!(error.starts_with("Ejercicio 2, «Mal»"), "{error}");
    assert_eq!(ctrl.listar_ejercicios().unwrap().len(), total);
}

// --- contraseñas ----------------------------------------------------------------------

#[test]
fn profesor_y_autonomo_cambian_su_contrasena() {
    let e = Entorno::nuevo();
    let juan = e.juan();
    assert!(es_valor(e.auth.cambiar_contrasena(&juan, "mala", "nuevaclave")));
    assert!(es_valor(e.auth.cambiar_contrasena(&juan, "claveprof", "corta")));
    e.auth.cambiar_contrasena(&juan, "claveprof", "nuevaclave").unwrap();
    assert!(e.auth.iniciar_sesion("juan", "claveprof").is_err());
    e.auth.iniciar_sesion("juan", "nuevaclave").unwrap();
    let beto = e.profesor(&juan, None).crear_alumno("beto", "1234", 1).unwrap();
    assert!(es_permiso(e.auth.cambiar_contrasena(&beto, "1234", "nuevaclave")));
    assert!(es_permiso(e.auth.crear_codigo_recuperacion(&beto, "1234")));
}

#[test]
fn la_cuenta_se_recupera_con_el_codigo_una_sola_vez() {
    let e = Entorno::nuevo();
    let juan = e.juan();
    // Sin código creado, ninguno vale.
    assert!(es_valor(e.auth.recuperar_cuenta("juan", "", "nuevaclave")));
    assert!(es_valor(e.auth.crear_codigo_recuperacion(&juan, "mala")));
    let viejo = e.auth.crear_codigo_recuperacion(&juan, "claveprof").unwrap();
    let codigo = e.auth.crear_codigo_recuperacion(&juan, "claveprof").unwrap();
    assert_eq!(codigo.len(), 19);
    assert!(es_valor(e.auth.recuperar_cuenta("juan", &viejo, "nuevaclave")));
    assert!(es_valor(e.auth.recuperar_cuenta("otro", &codigo, "nuevaclave")));
    // Una contraseña corta no gasta el código.
    assert!(es_valor(e.auth.recuperar_cuenta("juan", &codigo, "abc")));
    let escrito = codigo.replace('-', " ").to_lowercase();
    let (usuario, siguiente) = e.auth.recuperar_cuenta(" juan ", &escrito, "nuevaclave").unwrap();
    assert_eq!(usuario.id, juan.id);
    e.auth.iniciar_sesion("juan", "nuevaclave").unwrap();
    assert!(es_valor(e.auth.recuperar_cuenta("juan", &codigo, "otraclave")));
    e.auth.recuperar_cuenta("juan", &siguiente, "otraclave").unwrap();
}
