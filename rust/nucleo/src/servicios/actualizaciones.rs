//! Actualización de la aplicación desde GitHub Releases.
//!
//! Cada versión publica `actualizacion.json` (versión, novedades y, por cada
//! sistema, el nombre, el tamaño y el SHA-256 de su archivo) y su firma
//! Ed25519. La aplicación solo descarga e instala si la firma corresponde a la
//! clave pública que lleva dentro: quien consiguiera cambiar lo publicado, sin
//! la clave privada, no podría instalar nada. La versión va firmada con el
//! resto, así que tampoco se puede ofrecer una antigua como si fuera nueva.
//!
//! La consulta no envía ningún dato: solo descarga esos dos archivos.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use base64::prelude::{Engine, BASE64_STANDARD};
use ring::signature::{UnparsedPublicKey, ED25519};
use serde_json::Value;
use sha2::{Digest, Sha256};
use ureq::tls::{RootCerts, TlsConfig};

use crate::error::{Error, Resultado};
use crate::modelos::base_datos::carpeta_datos;

pub const VERSION_ACTUAL: &str = env!("CARGO_PKG_VERSION");
pub const PAGINA_DESCARGAS: &str = "https://github.com/agustinm411/teclado-r-pido/releases";
const CLAVE_PUBLICA: &str = include_str!("../../../installer/firma/clave-publica.pem");

const SISTEMA: &str = if cfg!(all(windows, target_arch = "x86_64")) {
    "windows-x86_64"
} else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
    "linux-x86_64"
} else {
    ""
};

/// Lo que se puede descargar para este sistema.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Archivo {
    nombre: String,
    bytes: u64,
    sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actualizacion {
    pub version: String,
    pub novedades: String,
    archivo: Option<Archivo>,
}

/// Qué puede hacer esta instalación con una versión nueva.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instalacion {
    /// Se descarga y se instala desde la aplicación.
    Directa,
    /// Linux, instalado para todo el equipo: hace falta un administrador.
    ConAdministrador,
    /// Copia portátil o compilada a mano: solo se abre la página de descargas.
    Manual,
}

/// Avance de una descarga, compartido con la interfaz.
#[derive(Debug, Default)]
pub struct Avance {
    porcentaje: AtomicU64,
    cancelada: AtomicBool,
}

impl Avance {
    pub fn porcentaje(&self) -> i32 {
        self.porcentaje.load(Ordering::Relaxed) as i32
    }
    pub fn cancelar(&self) {
        self.cancelada.store(true, Ordering::Relaxed);
    }
    fn cancelada(&self) -> bool {
        self.cancelada.load(Ordering::Relaxed)
    }
}

fn numeros(version: &str) -> Option<Vec<u64>> {
    let partes: Option<Vec<u64>> = version.split('.').map(|p| p.parse().ok()).collect();
    partes.filter(|p| p.len() == 3)
}

/// Indica si `nueva` es posterior a `actual`. Las dos tienen forma `1.2.3`.
pub fn es_posterior(nueva: &str, actual: &str) -> bool {
    matches!((numeros(nueva), numeros(actual)), (Some(n), Some(a)) if n > a)
}

/// Los 32 bytes de una clave pública Ed25519 en PEM, que van al final.
fn clave_de_pem(pem: &str) -> Option<[u8; 32]> {
    let texto: String = pem.lines().map(str::trim).filter(|l| !l.starts_with("-----")).collect();
    let der = BASE64_STANDARD.decode(texto).ok()?;
    // Una clave Ed25519 en formato SPKI mide siempre 44 bytes.
    (der.len() == 44).then(|| der[12..].try_into().ok())?
}

fn interpretar(datos: &[u8]) -> Option<Actualizacion> {
    let raiz: Value = serde_json::from_slice(datos).ok()?;
    if raiz["formato"] != "relieve-actualizacion" {
        return None;
    }
    let version = raiz["version"].as_str().filter(|v| numeros(v).is_some())?.to_string();
    let a = &raiz["archivos"][SISTEMA];
    let archivo = a["nombre"].as_str().filter(|n| !n.contains(['/', '\\'])).and_then(|nombre| {
        Some(Archivo {
            nombre: nombre.into(),
            bytes: a["bytes"].as_u64()?,
            sha256: a["sha256"].as_str()?.to_lowercase(),
        })
    });
    Some(Actualizacion { version, novedades: raiz["novedades"].as_str().unwrap_or_default().into(), archivo })
}

/// Variable para las pruebas. En la aplicación publicada no tiene efecto.
fn de_pruebas(nombre: &str) -> Option<String> {
    if cfg!(debug_assertions) { std::env::var(nombre).ok() } else { None }
}

pub struct ServicioActualizaciones {
    agente: ureq::Agent,
    url: String,
    clave: Option<[u8; 32]>,
    carpeta: PathBuf,
}

impl Default for ServicioActualizaciones {
    fn default() -> Self {
        let url = de_pruebas("RELIEVE_ACTUALIZACIONES_URL").unwrap_or_else(|| PAGINA_DESCARGAS.into());
        let clave = de_pruebas("RELIEVE_ACTUALIZACIONES_CLAVE").unwrap_or_else(|| CLAVE_PUBLICA.into());
        Self::nuevo(&url, &clave, carpeta_datos().join("actualizacion"))
    }
}

impl ServicioActualizaciones {
    /// `carpeta` se vacía en cada descarga: no debe contener nada más.
    pub fn nuevo(url: &str, clave_pem: &str, carpeta: PathBuf) -> Self {
        let agente = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_recv_body(Some(Duration::from_secs(3600)))
            .https_only(url.starts_with("https://"))
            .http_status_as_error(false)
            .user_agent("Relieve")
            .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
            .build()
            .into();
        ServicioActualizaciones { agente, url: url.into(), clave: clave_de_pem(clave_pem), carpeta }
    }

    /// Respuesta de la dirección, o `None` si no existe.
    fn pedir(&self, ruta: &str) -> Resultado<Option<ureq::Body>> {
        let respuesta = self.agente.get(format!("{}/{ruta}", self.url)).call().map_err(|_| sin_conexion())?;
        match respuesta.status().as_u16() {
            200 => Ok(Some(respuesta.into_body())),
            404 => Ok(None),
            _ => Err(sin_conexion()),
        }
    }

    fn pedir_corto(&self, ruta: &str) -> Resultado<Option<Vec<u8>>> {
        let Some(mut cuerpo) = self.pedir(ruta)? else { return Ok(None) };
        cuerpo.with_config().limit(1_000_000).read_to_vec().map(Some).map_err(|_| sin_conexion())
    }

    /// Versión publicada, si es posterior a la actual.
    pub fn buscar(&self) -> Resultado<Option<Actualizacion>> {
        // La versión sin clave es la que se compila antes de crearla.
        let Some(clave) = &self.clave else {
            return Err(Error::valor("Esta copia de Relieve no puede buscar actualizaciones."));
        };
        let Some(datos) = self.pedir_corto("latest/download/actualizacion.json")? else { return Ok(None) };
        let firma = self.pedir_corto("latest/download/actualizacion.json.sig")?.unwrap_or_default();
        if UnparsedPublicKey::new(&ED25519, clave).verify(&datos, &firma).is_err() {
            return Err(no_autentica());
        }
        let actualizacion = interpretar(&datos).ok_or_else(no_autentica)?;
        if es_posterior(&actualizacion.version, VERSION_ACTUAL) {
            return Ok(Some(actualizacion));
        }
        // Lo descargado para llegar a esta versión ya no hace falta.
        let _ = fs::remove_dir_all(&self.carpeta);
        Ok(None)
    }

    /// Descarga el archivo de este sistema y comprueba que es el publicado.
    pub fn descargar(&self, actualizacion: &Actualizacion, avance: &Avance) -> Resultado<PathBuf> {
        let archivo = actualizacion.archivo.as_ref().ok_or_else(sin_archivo)?;
        let ruta = format!("download/v{}/{}", actualizacion.version, archivo.nombre);
        let mut cuerpo = self.pedir(&ruta)?.ok_or_else(sin_archivo)?;
        let _ = fs::remove_dir_all(&self.carpeta);
        fs::create_dir_all(&self.carpeta).map_err(|e| sin_guardar(&e))?;
        let destino = self.carpeta.join(&archivo.nombre);
        let mut salida = File::create(&destino).map_err(|e| sin_guardar(&e))?;
        let mut resumen = Sha256::new();
        let mut recibidos: u64 = 0;
        let mut lector = cuerpo.as_reader();
        let mut bloque = vec![0u8; 64 * 1024];
        loop {
            let leidos = lector.read(&mut bloque).map_err(|_| sin_conexion())?;
            if avance.cancelada() {
                drop(salida);
                let _ = fs::remove_dir_all(&self.carpeta);
                return Err(Error::valor("Actualización cancelada."));
            }
            recibidos += leidos as u64;
            if leidos == 0 || recibidos > archivo.bytes {
                break;
            }
            resumen.update(&bloque[..leidos]);
            salida.write_all(&bloque[..leidos]).map_err(|e| sin_guardar(&e))?;
            avance.porcentaje.store(recibidos * 100 / archivo.bytes.max(1), Ordering::Relaxed);
        }
        salida.sync_all().map_err(|e| sin_guardar(&e))?;
        drop(salida);
        if recibidos != archivo.bytes || hex::encode(resumen.finalize()) != archivo.sha256 {
            let _ = fs::remove_dir_all(&self.carpeta);
            return Err(no_autentica());
        }
        Ok(destino)
    }
}

impl Actualizacion {
    /// Cómo se puede instalar en esta copia de la aplicación.
    pub fn instalacion(&self) -> Instalacion {
        match carpeta_del_programa() {
            Some(carpeta) if self.archivo.is_some() => instalacion_en(&carpeta),
            _ => Instalacion::Manual,
        }
    }
}

fn carpeta_del_programa() -> Option<PathBuf> {
    // En Linux resuelve el enlace de ~/.local/bin.
    Some(std::env::current_exe().ok()?.parent()?.to_path_buf())
}

/// Reconoce lo que dejan los instaladores en la carpeta del programa.
fn instalacion_en(carpeta: &Path) -> Instalacion {
    if cfg!(windows) {
        // Los permisos de administrador los pide el propio instalador.
        let instalada = carpeta.join("unins000.exe").is_file();
        return if instalada { Instalacion::Directa } else { Instalacion::Manual };
    }
    if !carpeta.join("config.ini").is_file() {
        return Instalacion::Manual;
    }
    let prueba = carpeta.join(".prueba-de-escritura");
    let se_puede = File::create(&prueba).is_ok();
    let _ = fs::remove_file(&prueba);
    if se_puede { Instalacion::Directa } else { Instalacion::ConAdministrador }
}

/// Extrae el paquete de Linux y comprueba que el programa nuevo arranca en este
/// equipo: si le faltara una biblioteca, actualizar dejaría a la persona sin
/// aplicación. Devuelve la orden que lo instala.
pub fn preparar_paquete(paquete: &Path) -> Resultado<OrdenInstalar> {
    let fallo = || Error::valor("No se pudo preparar la actualización. Relieve sigue como estaba.");
    let carpeta = paquete.parent().ok_or_else(fallo)?;
    let extraido = Command::new("tar")
        .args(["--strip-components=1", "-xzf"])
        .arg(paquete)
        .arg("-C")
        .arg(carpeta)
        .status()
        .is_ok_and(|s| s.success());
    if !extraido {
        return Err(fallo());
    }
    if !Command::new(carpeta.join("relieve")).arg("--version").output().is_ok_and(|s| s.status.success()) {
        return Err(Error::valor(
            "La versión nueva no funciona en este sistema: puede que necesite una distribución más reciente. Relieve \
             sigue como estaba.",
        ));
    }
    Ok(OrdenInstalar {
        instalador: carpeta.join("instalar.sh"),
        prefijo: carpeta_del_programa().ok_or_else(fallo)?,
    })
}

/// Orden que instala el paquete de Linux conservando la configuración.
#[derive(Debug, Clone)]
pub struct OrdenInstalar {
    instalador: PathBuf,
    prefijo: PathBuf,
}

impl OrdenInstalar {
    /// Texto para pegar en una terminal como administrador.
    pub fn para_terminal(&self) -> String {
        let entre_comillas = |ruta: &Path| format!("'{}'", ruta.to_string_lossy().replace('\'', r"'\''"));
        format!(
            "sudo bash {} --actualizar --prefijo {}",
            entre_comillas(&self.instalador),
            entre_comillas(&self.prefijo)
        )
    }

    /// Instala y abre la versión nueva. Después hay que cerrar esta.
    pub fn ejecutar(&self) -> Resultado<()> {
        let salida = Command::new("bash")
            .arg(&self.instalador)
            .args(["--actualizar", "--sin-dependencias", "--prefijo"])
            .arg(&self.prefijo)
            .output();
        match salida {
            Ok(s) if s.status.success() => {}
            Ok(s) => {
                let detalle = String::from_utf8_lossy(&s.stderr).trim().to_string();
                return Err(Error::valor(format!("El instalador falló. {detalle}")));
            }
            Err(e) => return Err(Error::valor(format!("No se pudo ejecutar el instalador: {e}"))),
        }
        Command::new(self.prefijo.join("relieve"))
            .spawn()
            .map(drop)
            .map_err(|e| Error::valor(format!("Relieve se actualizó, pero no se pudo abrir: {e}. Ábrelo de nuevo.")))
    }
}

/// Abre el instalador de Windows, que pide permiso de administrador, conserva
/// la configuración y vuelve a abrir Relieve al terminar. Después hay que
/// cerrar esta copia.
#[cfg(windows)]
pub fn abrir_instalador(ruta: &Path) -> Resultado<()> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let ruta = HSTRING::from(ruta.as_os_str());
    let parametros = w!("/SILENT /NORESTART /CLOSEAPPLICATIONS /RELANZAR=1");
    let resultado =
        unsafe { ShellExecuteW(HWND::default(), w!("open"), &ruta, parametros, PCWSTR::null(), SW_SHOWNORMAL) };
    // Hasta 32 son códigos de error; el más común, que se rechazó el permiso.
    if resultado.0 as isize > 32 {
        return Ok(());
    }
    Err(Error::valor("No se instaló la versión nueva: Windows no dio permiso. Relieve sigue como estaba."))
}

fn sin_conexion() -> Error {
    Error::valor("No se pudo conectar para buscar actualizaciones. Revisa tu conexión a Internet.")
}

fn sin_archivo() -> Error {
    Error::valor("La versión nueva no está disponible para este sistema.")
}

fn sin_guardar(e: &std::io::Error) -> Error {
    Error::valor(format!("No se pudo guardar la actualización: {e}"))
}

fn no_autentica() -> Error {
    Error::valor("La actualización no es auténtica o llegó dañada. No se ha instalado nada.")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn compara_versiones_por_numeros() {
        assert!(es_posterior("2.10.0", "2.9.9"));
        assert!(es_posterior("3.0.0", "2.9.9"));
        for (nueva, actual) in [("2.0.0", "2.0.0"), ("1.9.9", "2.0.0"), ("2.1", "2.0.0"), ("v3.0.0", "2.0.0")] {
            assert!(!es_posterior(nueva, actual), "{nueva}");
        }
        assert!(numeros(VERSION_ACTUAL).is_some());
    }

    /// Mientras no se cree la clave, el archivo está vacío.
    #[test]
    fn la_clave_publicada_es_valida() {
        assert!(CLAVE_PUBLICA.trim().is_empty() || clave_de_pem(CLAVE_PUBLICA).is_some());
    }

    #[test]
    fn la_orden_de_terminal_protege_las_rutas() {
        let orden = OrdenInstalar { instalador: "/a b/instalar.sh".into(), prefijo: "/o'x".into() };
        assert_eq!(orden.para_terminal(), r"sudo bash '/a b/instalar.sh' --actualizar --prefijo '/o'\''x'");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn reconoce_la_forma_de_instalar() {
        let carpeta = tempfile::tempdir().unwrap();
        assert_eq!(instalacion_en(carpeta.path()), Instalacion::Manual);
        fs::write(carpeta.path().join("config.ini"), "").unwrap();
        assert_eq!(instalacion_en(carpeta.path()), Instalacion::Directa);
        assert_eq!(fs::read_dir(carpeta.path()).unwrap().count(), 1);
    }
}
