//! Búsqueda y descarga de actualizaciones contra un servidor local.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

use base64::prelude::{Engine, BASE64_STANDARD};
use relieve_nucleo::servicios::actualizaciones::{Avance, ServicioActualizaciones, VERSION_ACTUAL};
use ring::signature::{Ed25519KeyPair, KeyPair};
use sha2::{Digest, Sha256};

const MANIFIESTO: &str = "/latest/download/actualizacion.json";
const FIRMA: &str = "/latest/download/actualizacion.json.sig";
const PAQUETE: &str = "/download/v99.0.0/paquete";

fn servir(archivos: HashMap<&'static str, Vec<u8>>) -> String {
    let oyente = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", oyente.local_addr().unwrap());
    std::thread::spawn(move || {
        for conexion in oyente.incoming() {
            let mut conexion = conexion.unwrap();
            let mut lineas = BufReader::new(conexion.try_clone().unwrap()).lines().map_while(Result::ok);
            let ruta = lineas.next().unwrap_or_default().split(' ').nth(1).unwrap_or_default().to_string();
            lineas.take_while(|l| !l.is_empty()).for_each(drop);
            let (estado, cuerpo) = match archivos.get(ruta.as_str()) {
                Some(c) => ("200 OK", c.clone()),
                None => ("404 Not Found", vec![]),
            };
            let cabecera =
                format!("HTTP/1.1 {estado}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", cuerpo.len());
            let _ = conexion.write_all(&[cabecera.as_bytes(), &cuerpo].concat());
        }
    });
    url
}

fn claves() -> (Ed25519KeyPair, String) {
    let par = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
    let mut der = hex::decode("302a300506032b6570032100").unwrap();
    der.extend(par.public_key().as_ref());
    let pem = format!("-----BEGIN PUBLIC KEY-----\n{}\n-----END PUBLIC KEY-----\n", BASE64_STANDARD.encode(der));
    (par, pem)
}

fn manifiesto(version: &str, contenido: &[u8]) -> Vec<u8> {
    let archivo = serde_json::json!({
        "nombre": "paquete", "bytes": contenido.len(), "sha256": hex::encode(Sha256::digest(contenido)),
    });
    serde_json::json!({
        "formato": "relieve-actualizacion", "version": version, "novedades": "- Algo nuevo.",
        "archivos": {"windows-x86_64": archivo, "linux-x86_64": archivo},
    })
    .to_string()
    .into_bytes()
}

struct Prueba {
    servicio: ServicioActualizaciones,
    carpeta: tempfile::TempDir,
}

/// Publica un manifiesto firmado; `paquete` es lo que se sirve para descargar.
fn publicar(datos: Vec<u8>, firma: Option<Vec<u8>>, paquete: &[u8]) -> Prueba {
    let (par, pem) = claves();
    let firma = firma.unwrap_or_else(|| par.sign(&datos).as_ref().to_vec());
    let url = servir(HashMap::from([(MANIFIESTO, datos), (FIRMA, firma), (PAQUETE, paquete.to_vec())]));
    let carpeta = tempfile::tempdir().unwrap();
    Prueba { servicio: ServicioActualizaciones::nuevo(&url, &pem, carpeta.path().join("nueva")), carpeta }
}

#[test]
fn descarga_la_version_firmada() {
    let contenido = vec![42u8; 300_000];
    let p = publicar(manifiesto("99.0.0", &contenido), None, &contenido);
    let nueva = p.servicio.buscar().unwrap().unwrap();
    assert_eq!((nueva.version.as_str(), nueva.novedades.as_str()), ("99.0.0", "- Algo nuevo."));
    let avance = Avance::default();
    let ruta = p.servicio.descargar(&nueva, &avance).unwrap();
    assert_eq!(std::fs::read(&ruta).unwrap(), contenido);
    assert_eq!(avance.porcentaje(), 100);
}

#[test]
fn no_ofrece_la_misma_version_ni_una_anterior() {
    for version in [VERSION_ACTUAL, "0.9.0"] {
        assert_eq!(publicar(manifiesto(version, b""), None, b"").servicio.buscar().unwrap(), None);
    }
}

#[test]
fn rechaza_lo_que_no_esta_bien_firmado() {
    let datos = manifiesto("99.0.0", b"x");
    let otra = Ed25519KeyPair::from_seed_unchecked(&[8; 32]).unwrap().sign(&datos).as_ref().to_vec();
    let de_otra_version = claves().0.sign(&manifiesto("98.0.0", b"x")).as_ref().to_vec();
    for firma in [vec![], vec![0; 64], otra, de_otra_version] {
        let error = publicar(datos.clone(), Some(firma), b"x").servicio.buscar().unwrap_err().to_string();
        assert!(error.contains("no es auténtica"), "{error}");
    }
}

#[test]
fn rechaza_un_paquete_cambiado() {
    // Mismo tamaño, más corto y más largo que el firmado.
    for servido in [&b"malo!"[..], b"bu", b"bueno y algo mas"] {
        let p = publicar(manifiesto("99.0.0", b"bueno"), None, servido);
        let nueva = p.servicio.buscar().unwrap().unwrap();
        let error = p.servicio.descargar(&nueva, &Avance::default()).unwrap_err().to_string();
        assert!(error.contains("no es auténtica"), "{error}");
        assert_eq!(std::fs::read_dir(p.carpeta.path()).unwrap().count(), 0);
    }
}

#[test]
fn se_puede_cancelar() {
    let p = publicar(manifiesto("99.0.0", b"bueno"), None, b"bueno");
    let nueva = p.servicio.buscar().unwrap().unwrap();
    let avance = Avance::default();
    avance.cancelar();
    assert!(p.servicio.descargar(&nueva, &avance).unwrap_err().to_string().contains("cancelada"));
    assert_eq!(std::fs::read_dir(p.carpeta.path()).unwrap().count(), 0);
}

#[test]
fn sin_versiones_sin_conexion_y_sin_clave() {
    let (_, pem) = claves();
    let carpeta = std::env::temp_dir().join("relieve-no-se-crea");
    let vacio = servir(HashMap::new());
    assert_eq!(ServicioActualizaciones::nuevo(&vacio, &pem, carpeta.clone()).buscar().unwrap(), None);
    assert!(ServicioActualizaciones::nuevo("http://127.0.0.1:1", &pem, carpeta.clone()).buscar().is_err());
    assert!(ServicioActualizaciones::nuevo(&vacio, "", carpeta).buscar().is_err());
}
