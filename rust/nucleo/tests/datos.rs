//! Base de datos (motores, migraciones, importación), preferencias, reserva y
//! cliente de IA, y voz.

mod comun;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex};

use relieve_nucleo::Error;
use relieve_nucleo::modelos::base_datos::{BaseDatos, Opciones, leer_config_de, utc_a_local};
use relieve_nucleo::modelos::cache_ia::ModeloCacheIa;
use relieve_nucleo::modelos::lecciones::ModeloLecciones;
use relieve_nucleo::modelos::preferencias::{ModeloPreferencias, PreferenciasLocales};
use relieve_nucleo::modelos::usuarios::ModeloUsuarios;
use relieve_nucleo::servicios::ia::{
    GeneradorIa, RESERVA_EJERCICIOS, RESERVA_MOTIVACION, ServicioIa, nuevo_id_equipo,
};
use relieve_nucleo::servicios::seguridad;
use relieve_nucleo::servicios::voz::{Ajustes, ServicioVoz};
use relieve_nucleo::valores;
use comun::*;
use serde_json::{Value, json};

const USUARIOS_ANTIGUOS: &str = "CREATE TABLE usuarios (
    id INTEGER PRIMARY KEY AUTOINCREMENT, nombre TEXT NOT NULL UNIQUE, hash_contrasena TEXT NOT NULL,
    salt TEXT NOT NULL, tipo TEXT NOT NULL, modo TEXT, profesor_id INTEGER,
    fecha_creacion TEXT NOT NULL DEFAULT (datetime('now')));";
const LECCIONES_ANTIGUAS: &str = "CREATE TABLE lecciones (
    id INTEGER PRIMARY KEY AUTOINCREMENT, nivel INTEGER NOT NULL, nombre TEXT NOT NULL,
    contenido TEXT NOT NULL, modo TEXT NOT NULL, descripcion TEXT);";

fn crear_antigua(ruta: &Path, resto: &str) {
    let con = rusqlite::Connection::open(ruta).unwrap();
    con.execute_batch(&format!("{USUARIOS_ANTIGUOS}{LECCIONES_ANTIGUAS}{resto}")).unwrap();
}

// --- base de datos -----------------------------------------------------------------

#[test]
fn una_base_sqlite_antigua_se_migra() {
    let carpeta = tempfile::tempdir().unwrap();
    let ruta = carpeta.path().join("vieja.db");
    crear_antigua(
        &ruta,
        "INSERT INTO usuarios (nombre, hash_contrasena, salt, tipo) VALUES ('vieja', 'h', 's', 'autonomo');
         INSERT INTO lecciones (nivel, nombre, contenido, modo)
         VALUES (1, 'l1', 'asdf', 'ambos'), (1, 'inf', 'ma', 'ninos');",
    );
    for _ in 0..2 {
        // Abrirla otra vez no cambia nada.
        let bd = abrir_sqlite(&ruta).unwrap();
        let usuarios = ModeloUsuarios::nuevo(bd.clone());
        let vieja = usuarios.buscar_por_nombre("vieja").unwrap().unwrap();
        assert!(!vieja.motivacion_ia && !vieja.dictado_detallado);
        usuarios.establecer_licencia(vieja.id, "REL-NUEVA").unwrap();
        for tabla in ["usuarios", "lecciones", "sesiones"] {
            assert!(!bd.columnas(tabla).unwrap().contains("modo"));
        }
        let lecciones = ModeloLecciones::nuevo(bd).listar_todas(None).unwrap();
        assert_eq!(lecciones.iter().map(|l| l.nombre.as_str()).collect::<Vec<_>>(), ["l1"]);
    }
}

#[test]
fn ejercicios_antiguos_de_autonomos_quedan_efimeros() {
    let carpeta = tempfile::tempdir().unwrap();
    let ruta = carpeta.path().join("vieja.db");
    crear_antigua(
        &ruta,
        "ALTER TABLE lecciones ADD COLUMN creada_por INTEGER;
         INSERT INTO usuarios (id, nombre, hash_contrasena, salt, tipo)
         VALUES (1, 'profe', 'h', 's', 'profesor'), (2, 'auto', 'h', 's', 'autonomo');
         INSERT INTO lecciones (nivel, nombre, contenido, modo, creada_por)
         VALUES (1, 'del profe', 'a', 'ambos', 1), (1, 'Ejercicio con IA', 'b', 'ambos', 2),
                (1, 'sistema', 'c', 'ambos', NULL);",
    );
    let bd = abrir_sqlite(&ruta).unwrap();
    let filas = bd.conexion.consultar("SELECT nombre, efimera FROM lecciones ORDER BY id", &[]).unwrap();
    let efimeras: Vec<_> = filas.iter().map(|f| (f.texto("nombre"), f.logico("efimera"))).collect();
    assert_eq!(efimeras, [("del profe".into(), false), ("Ejercicio con IA".into(), true), ("sistema".into(), false)]);
}

#[test]
fn errores_claros_al_abrir() {
    let carpeta = tempfile::tempdir().unwrap();
    let ruta = carpeta.path().join("dañada.db");
    std::fs::write(&ruta, b"esto no es una base de datos SQLite".repeat(200)).unwrap();
    assert!(matches!(abrir_sqlite(&ruta), Err(Error::BaseDatos(_))));
    let abrir = |o: Opciones| BaseDatos::abrir_con_config(o, &Default::default()).err().unwrap();
    assert!(matches!(abrir(Opciones { motor: Some("postgres".into()), ..Default::default() }), Error::BaseDatos(_)));
    for puerto in ["abc", "0", "70000"] {
        let opciones =
            Opciones { motor: Some("mariadb".into()), puerto: Some(puerto.into()), ..Default::default() };
        assert!(abrir(opciones).to_string().contains(puerto));
    }
}

#[test]
fn config_ini_en_varias_codificaciones() {
    let carpeta = tempfile::tempdir().unwrap();
    let ruta = carpeta.path().join("config.ini");
    let texto = "; comentario\r\n[base_de_datos]\r\nmotor = mariadb\r\npuerto = 3307\r\ncontrasena = a%ño%\r\n";
    let cp1252: Vec<u8> = texto.chars().map(|c| c as u8).collect();
    for bytes in [texto.as_bytes().to_vec(), format!("\u{feff}{texto}").into_bytes(), cp1252] {
        std::fs::write(&ruta, bytes).unwrap();
        let config = leer_config_de(std::slice::from_ref(&ruta), "base_de_datos");
        assert_eq!(["motor", "puerto", "contrasena"].map(|c| config[c].as_str()), ["mariadb", "3307", "a%ño%"]);
        assert!(leer_config_de(std::slice::from_ref(&ruta), "ia").is_empty());
    }
}

#[test]
fn fechas_utc_a_hora_local() {
    use chrono::{Local, NaiveDate, TimeZone, Utc};
    let utc = NaiveDate::from_ymd_opt(2026, 1, 2).unwrap().and_hms_opt(3, 4, 5).unwrap();
    let local = Utc.from_utc_datetime(&utc).with_timezone(&Local).naive_local();
    assert_eq!(utc_a_local("2026-01-02 03:04:05"), Some(local));
    assert_eq!(utc_a_local("no es fecha"), None);
}

#[test]
fn hash_antiguo_vale_y_se_rehace() {
    let vectores: Value = serde_json::from_str(include_str!("vectores.json")).unwrap();
    let [clave, sal, _, antiguo] = [0, 1, 2, 3].map(|i| vectores["hashes"][0][i].as_str().unwrap().to_string());
    let e = Entorno::nuevo();
    let ana = e.auth.crear_autonomo("ana", &clave).unwrap();
    e.bd.conexion
        .ejecutar(
            "UPDATE usuarios SET hash_contrasena = ?, salt = ? WHERE id = ?",
            valores![antiguo.as_str(), sal.as_str(), ana.id],
        )
        .unwrap();
    assert!(e.usuarios.autenticar("ana", "otra").unwrap().is_none());
    assert!(e.usuarios.autenticar("ana", &clave).unwrap().is_some());
    let fila = e
        .bd
        .conexion
        .consultar_una("SELECT hash_contrasena FROM usuarios WHERE id = ?", valores![ana.id])
        .unwrap()
        .unwrap();
    assert!(seguridad::es_hash_actual(&fila.texto("hash_contrasena")));
    assert!(e.usuarios.autenticar("ana", &clave).unwrap().is_some());
}

#[test]
fn mariadb_importa_la_base_personal() {
    if !con_mariadb() {
        return;
    }
    let carpeta = tempfile::tempdir().unwrap();
    let ruta = carpeta.path().join("vieja.db");
    crear_antigua(
        &ruta,
        "CREATE TABLE preferencias (clave TEXT PRIMARY KEY, valor TEXT NOT NULL);
         INSERT INTO usuarios (nombre, hash_contrasena, salt, tipo, fecha_creacion)
         VALUES ('juan', 'h', 's', 'profesor', '2026-01-02 03:04:05');
         INSERT INTO lecciones (nivel, nombre, contenido, modo, descripcion)
         VALUES (1, 'vieja', 'asdf', 'ambos', 'antigua'), (1, 'infantil', 'ma pa', 'ninos', 'niños');
         INSERT INTO preferencias VALUES ('voz_id', 'v1');",
    );
    let nombre = nombre_unico("importa");
    let base = BaseEfimera(abrir_mariadb(&nombre, Some(ruta)), nombre);
    let usuarios = ModeloUsuarios::nuevo(base.0.clone());
    assert_eq!(usuarios.buscar_por_nombre("juan").unwrap().unwrap().tipo.clave(), "profesor");
    let lecciones = ModeloLecciones::nuevo(base.0.clone()).listar_todas(None).unwrap();
    assert_eq!(lecciones.iter().map(|l| l.nombre.as_str()).collect::<Vec<_>>(), ["vieja"]);
    assert_eq!(ModeloPreferencias::nuevo(base.0.clone()).obtener("voz_id").unwrap().as_deref(), Some("v1"));
}

#[test]
fn una_base_mariadb_antigua_se_migra() {
    if !con_mariadb() {
        return;
    }
    let nombre = nombre_unico("migra");
    let base = BaseEfimera(abrir_mariadb(&nombre, None), nombre.clone());
    for tabla in ["cache_ia", "sesiones", "configuracion_alumno", "logros", "lecciones_ocultas", "lecciones", "usuarios"] {
        base.0.conexion.ejecutar(&format!("DROP TABLE IF EXISTS {tabla}"), &[]).unwrap();
    }
    for sql in [
        "CREATE TABLE usuarios (id INT AUTO_INCREMENT PRIMARY KEY, nombre VARCHAR(190) NOT NULL UNIQUE,
         hash_contrasena TEXT NOT NULL, salt TEXT NOT NULL, tipo VARCHAR(20) NOT NULL, modo VARCHAR(20),
         profesor_id INT NULL, fecha_creacion DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP)",
        "CREATE TABLE lecciones (id INT AUTO_INCREMENT PRIMARY KEY, nivel INT NOT NULL,
         nombre VARCHAR(190) NOT NULL, contenido TEXT NOT NULL, modo VARCHAR(20) NOT NULL, descripcion TEXT)",
        "INSERT INTO usuarios (nombre, hash_contrasena, salt, tipo) VALUES ('vieja', 'h', 's', 'autonomo')",
        "INSERT INTO lecciones (nivel, nombre, contenido, modo) VALUES (1, 'l1', 'asdf', 'ambos'),
         (1, 'inf', 'ma', 'ninos')",
    ] {
        base.0.conexion.ejecutar(sql, &[]).unwrap();
    }
    let bd = abrir_mariadb(&nombre, None);
    assert!(!ModeloUsuarios::nuevo(bd.clone()).buscar_por_nombre("vieja").unwrap().unwrap().motivacion_ia);
    let lecciones = ModeloLecciones::nuevo(bd.clone()).listar_todas(None).unwrap();
    assert_eq!(lecciones.iter().map(|l| l.nombre.as_str()).collect::<Vec<_>>(), ["l1"]);
    for tabla in ["usuarios", "lecciones"] {
        assert!(!bd.columnas(tabla).unwrap().contains("modo"));
    }
}

// --- preferencias y reserva ----------------------------------------------------------

#[test]
fn preferencias_en_la_base_y_locales() {
    let e = Entorno::nuevo();
    let tabla = ModeloPreferencias::nuevo(e.bd.clone());
    assert_eq!(tabla.obtener("voz_id").unwrap(), None);
    for valor in ["voz1", "antigua"] {
        tabla.establecer("voz_id", valor).unwrap();
        assert_eq!(tabla.obtener("voz_id").unwrap().as_deref(), Some(valor));
    }
    let ruta = e.carpeta.path().join("sub").join("preferencias.ini");
    let locales = PreferenciasLocales::cargar(Some(ruta.clone()));
    assert_eq!(locales.obtener("voz_id"), None);
    locales.establecer("voz_id", "voz%1");
    let otra = PreferenciasLocales::cargar(Some(ruta));
    assert_eq!(otra.obtener("voz_id").as_deref(), Some("voz%1"));
    tabla.establecer("voz_tono", "70").unwrap();
    otra.importar_si_falta(&tabla, &["voz_id", "voz_tono", "voz_volumen"]).unwrap();
    assert_eq!(otra.obtener("voz_id").as_deref(), Some("voz%1"));
    assert_eq!(otra.obtener("voz_tono").as_deref(), Some("70"));
    assert_eq!(otra.obtener("voz_volumen"), None);
}

#[test]
fn reserva_de_respuestas() {
    let e = Entorno::nuevo();
    let cache = ModeloCacheIa::nuevo(e.bd.clone());
    assert_eq!((cache.contar("k").unwrap(), cache.aleatorio("k").unwrap()), (0, None));
    for texto in ["viejo", "medio", "medio", "nuevo"] {
        cache.guardar("k", texto, 2).unwrap();
    }
    assert_eq!((cache.contar("k").unwrap(), cache.contar("otra").unwrap()), (2, 0));
    assert!((0..20).all(|_| cache.aleatorio("k").unwrap().unwrap() != "viejo"));
}

#[test]
fn la_reserva_se_usa_desde_varios_hilos() {
    let e = Entorno::nuevo();
    let cache = ModeloCacheIa::nuevo(e.bd.clone());
    std::thread::scope(|s| {
        for hilo in ["a", "b", "c", "d"] {
            let cache = &cache;
            s.spawn(move || {
                for i in 0..30 {
                    cache.guardar(hilo, &format!("{hilo}-{i}"), 30).unwrap();
                    cache.contar(hilo).unwrap();
                }
            });
        }
    });
    assert!(["a", "b", "c", "d"].iter().all(|h| cache.contar(h).unwrap() == 30));
}

// --- cliente de IA --------------------------------------------------------------------

struct Peticion {
    linea: String,
    cabeceras: Vec<String>,
    cuerpo: String,
}

/// Servidor HTTP mínimo que da las respuestas en orden y anota las peticiones.
fn servidor_falso(respuestas: Vec<(u16, String)>) -> (String, Arc<Mutex<Vec<Peticion>>>) {
    let escucha = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", escucha.local_addr().unwrap());
    let recibidas = Arc::new(Mutex::new(Vec::new()));
    let anotar = recibidas.clone();
    std::thread::spawn(move || {
        for (codigo, respuesta) in respuestas {
            let (conexion, _) = escucha.accept().unwrap();
            let mut lector = BufReader::new(conexion);
            let mut lineas = Vec::new();
            loop {
                let mut linea = String::new();
                lector.read_line(&mut linea).unwrap();
                match linea.trim_end() {
                    "" => break,
                    l => lineas.push(l.to_string()),
                }
            }
            let largo = lineas
                .iter()
                .find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|n| n.trim().parse().unwrap()))
                .unwrap_or(0usize);
            let mut cuerpo = vec![0; largo];
            lector.read_exact(&mut cuerpo).unwrap();
            let linea = lineas.remove(0);
            anotar.lock().unwrap().push(Peticion {
                linea,
                cabeceras: lineas.iter().map(|l| l.to_lowercase()).collect(),
                cuerpo: String::from_utf8(cuerpo).unwrap(),
            });
            write!(
                lector.get_mut(),
                "HTTP/1.1 {codigo} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: \
                 close\r\n\r\n{respuesta}",
                respuesta.len()
            )
            .unwrap();
        }
    });
    (url, recibidas)
}

#[test]
fn sin_licencia_no_hay_ia() {
    let ia = ServicioIa::con_url("https://ia.prueba/", None, " abc 123 ");
    assert_eq!(ia.url_servidor(), "https://ia.prueba");
    assert!(ia.motivo_no_disponible().unwrap().contains("Opciones"));
    assert_eq!(ia.generar_ejercicio(1, "", "").unwrap_err().codigo(), "sin_licencia");
    ia.establecer_licencia(Some(" rel-abcde-fgh ij "), None);
    assert!(ia.disponible());
    assert_eq!(ia.licencia().as_deref(), Some("REL-ABCDE-FGHIJ"));
    ia.establecer_licencia(None, Some("Su profesor no tiene licencia."));
    assert_eq!(ia.generar_ejercicio(1, "", "").unwrap_err().to_string(), "Su profesor no tiene licencia.");
    ia.establecer_licencia(Some("   "), None);
    assert!(ia.motivo_no_disponible().unwrap().contains("Opciones"));
    assert_eq!(nuevo_id_equipo().len(), 32);
    assert_ne!(nuevo_id_equipo(), nuevo_id_equipo());
}

#[test]
fn sin_dominio_no_hay_ia() {
    for vacio in ["", "  "] {
        let ia = ServicioIa::con_url(vacio, None, "x");
        ia.establecer_licencia(Some("REL-PRUEBA"), None);
        assert!(!ia.disponible());
        assert!(ia.motivo_no_disponible().unwrap().contains("no están configuradas en este equipo"));
        assert_eq!(ia.generar_ejercicio(1, "", "").unwrap_err().codigo(), "sin_servidor");
        assert_eq!(ia.comprobar_licencia().unwrap_err().codigo(), "sin_servidor");
    }
}

#[test]
fn el_dominio_puede_ir_sin_https() {
    for (escrito, url) in [
        (" ia.prueba.com/ ", "https://ia.prueba.com"),
        ("https://ia.prueba.com", "https://ia.prueba.com"),
        ("http://127.0.0.1:8000", "http://127.0.0.1:8000"),
    ] {
        assert_eq!(ServicioIa::con_url(escrito, None, "x").url_servidor(), url);
    }
}

#[test]
fn peticiones_al_servidor() {
    let (url, recibidas) = servidor_falso(vec![
        (200, json!({"contenido": " \"fj jf 🚀 ffj\" ", "explicacion": "  Practicarás f y j. \n\n"}).to_string()),
        (200, json!({"mensaje": "\"sigue así\""}).to_string()),
        (200, json!({"cliente": "Colegio", "restantes_mes": 3}).to_string()),
        (200, json!({"contenido": "", "explicacion": ""}).to_string()),
    ]);
    let ia = ServicioIa::con_url(&url, None, " abc 123 ");
    ia.establecer_licencia(Some("rel-prueba"), None);
    let e = ia.generar_ejercicio(35, " El mar ", "genera un ejercicio  con solo las letras f y j").unwrap();
    assert_eq!((e.contenido.as_str(), e.explicacion.as_str()), ("fj jf ffj", "Practicarás f y j."));
    assert_eq!(ia.generar_motivacion("Ana", true).unwrap(), "Ana, sigue así");
    let estado = ia.comprobar_licencia().unwrap();
    assert_eq!((estado.cliente.as_str(), estado.restantes_mes), ("Colegio", 3));
    assert_eq!(ia.generar_ejercicio(2, "", "").unwrap_err().codigo(), "ia_error");

    let recibidas = recibidas.lock().unwrap();
    let lineas: Vec<&str> = recibidas.iter().map(|p| p.linea.as_str()).collect();
    assert_eq!(lineas[..3], [
        "POST /v1/ejercicio HTTP/1.1",
        "POST /v1/motivacion HTTP/1.1",
        "GET /v1/licencia HTTP/1.1"
    ]);
    assert_eq!(
        serde_json::from_str::<Value>(&recibidas[0].cuerpo).unwrap(),
        json!({"nivel": 35, "tema": "El mar", "instrucciones": "genera un ejercicio con solo las letras f y j"})
    );
    assert_eq!(serde_json::from_str::<Value>(&recibidas[1].cuerpo).unwrap(), json!({"aprobada": true}));
    for p in recibidas.iter() {
        for esperada in ["x-licencia: rel-prueba", "x-equipo: abc123", "x-equipo-nombre: "] {
            assert!(p.cabeceras.iter().any(|c| c.starts_with(esperada)), "{esperada} en {:?}", p.cabeceras);
        }
    }
}

#[test]
fn errores_del_servidor() {
    let agotada = json!({"error": "cuota_agotada", "mensaje": "Cuota agotada."}).to_string();
    let (url, _) = servidor_falso(vec![(429, agotada), (401, "no json".into()), (500, String::new())]);
    let ia = ServicioIa::con_url(&url, None, "x");
    ia.establecer_licencia(Some("REL-PRUEBA"), None);
    let error = ia.generar_ejercicio(1, "", "").unwrap_err();
    assert_eq!((error.codigo(), error.to_string().as_str()), ("cuota_agotada", "Cuota agotada."));
    assert_eq!(ia.generar_ejercicio(1, "", "").unwrap_err().codigo(), "licencia_invalida");
    assert_eq!(ia.generar_ejercicio(1, "", "").unwrap_err().codigo(), "servidor");
    let ia = ServicioIa::con_url("http://127.0.0.1:1", None, "x");
    ia.establecer_licencia(Some("REL-PRUEBA"), None);
    assert_eq!(ia.generar_ejercicio(1, "", "").unwrap_err().codigo(), "sin_conexion");
}

#[test]
fn la_reserva_llena_ahorra_peticiones() {
    let e = Entorno::nuevo();
    let respuestas: Vec<_> = (0..RESERVA_EJERCICIOS)
        .map(|i| (200, json!({"contenido": format!("texto {}", "a".repeat(i + 1)), "explicacion": "x"}).to_string()))
        .chain((0..RESERVA_MOTIVACION).map(|i| (200, json!({"mensaje": "b".repeat(i + 1)}).to_string())))
        .collect();
    let total = respuestas.len();
    let (url, recibidas) = servidor_falso(respuestas);
    let ia = ServicioIa::con_url(&url, Some(ModeloCacheIa::nuevo(e.bd.clone())), "x");
    ia.establecer_licencia(Some("REL-PRUEBA"), None);
    for _ in 0..RESERVA_EJERCICIOS {
        ia.generar_ejercicio(2, "El Mar", "").unwrap();
    }
    for _ in 0..RESERVA_MOTIVACION {
        ia.generar_motivacion("ali", true).unwrap();
    }
    // El servidor falso ya no atiende: lo siguiente sale de la reserva, incluso
    // sin licencia. El tema se normaliza.
    ia.establecer_licencia(None, None);
    let ejercicio = ia.generar_ejercicio(2, "  el mar ", "").unwrap();
    assert!(ejercicio.contenido.starts_with("texto a") && ejercicio.explicacion == "x");
    assert!(ia.generar_motivacion("ali", true).unwrap().starts_with("ali, b"));
    assert_eq!(recibidas.lock().unwrap().len(), total);
    // Otras claves no comparten reserva, y sin ahorro no se reutiliza.
    assert!(ia.generar_motivacion("ali", false).is_err());
    ia.establecer_ahorro(false);
    assert!(ia.generar_motivacion("ali", true).is_err());
}

// --- voz ----------------------------------------------------------------------------------

#[test]
fn ajustes_de_voz_acotados() {
    let voz = ServicioVoz::muda(Ajustes { velocidad: 9999, volumen: -1, tono: 101, voz_id: None });
    assert_eq!(voz.ajustes(), Ajustes { velocidad: 300, volumen: 0, tono: 100, voz_id: None });
    voz.establecer_ajustes(Ajustes { velocidad: 10, volumen: 150, tono: 70, voz_id: Some("v".into()) });
    assert_eq!(voz.ajustes(), Ajustes { velocidad: 80, volumen: 100, tono: 70, voz_id: Some("v".into()) });
}

#[test]
fn historial_de_voz_acotado() {
    let voz = ServicioVoz::muda(Ajustes::default());
    voz.silenciar();
    for i in 0..510 {
        voz.decir(i.to_string());
    }
    let historial = voz.historial();
    assert_eq!((historial.len(), historial[499].as_str()), (500, "509"));
    voz.error('B', false);
    assert_eq!(voz.historial()[499], "Error. Esperado b mayúscula");
}
