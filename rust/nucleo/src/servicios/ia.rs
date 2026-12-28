//! Generación de ejercicios con IA a través del servidor de Relieve.
//!
//! La aplicación no habla con Anthropic: habla con el servidor de IA de
//! Relieve, que guarda la clave de la API, los prompts y el modelo. La
//! aplicación se identifica con una **licencia** que tiene una cuota mensual.
//!
//! La licencia es de cada profesor o autónomo; el alumno usa la de su
//! profesor. La ventana principal la fija al iniciar sesión. La variable
//! `RELIEVE_LICENCIA` o la sección `[ia]` de `config.ini` dan una licencia por
//! defecto, que recibe el primer profesor o autónomo que entre sin licencia.
//! La dirección del servidor sale de `RELIEVE_IA_URL` o de `[ia] url` en
//! `config.ini`, que escriben los instaladores. Sin ella, la IA queda
//! desactivada.
//!
//! Ahorro: las respuestas se guardan en una reserva persistente. Cuando una
//! petición equivalente junta suficientes respuestas, se reutiliza una al azar
//! en lugar de llamar al servidor.

use std::time::Duration;

use parking_lot::Mutex;
use serde_json::{json, Value};
use ureq::http::HeaderValue;
use ureq::tls::{RootCerts, TlsConfig};

use super::lectura::es_dictable;
use super::seguridad::id_aleatorio;
use crate::error::{Error, Resultado};
use crate::modelos::base_datos::leer_config;
use crate::modelos::cache_ia::ModeloCacheIa;
use crate::modelos::usuarios;

/// La IA tarda unos segundos en generar.
const TIEMPO_ESPERA: Duration = Duration::from_secs(60);

const MENSAJE_SIN_LICENCIA: &str =
    "Falta la licencia de Relieve. Configúrala desde el menú Opciones, Licencia de Relieve.";

const MENSAJE_SIN_SERVIDOR: &str = "Las funciones de inteligencia artificial no están configuradas en este equipo: \
                                    falta el dominio del servidor.";

/// Tamaño de la reserva por clave: al llenarse, se reutiliza en vez de llamar
/// al servidor. La de motivación es mayor para que no se noten las
/// repeticiones entre práctica y práctica.
pub const RESERVA_EJERCICIOS: usize = 5;
pub const RESERVA_MOTIVACION: usize = 8;

/// Ejercicio generado: el texto que se escribirá y la explicación que se lee
/// al comenzar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EjercicioGenerado {
    pub contenido: String,
    pub explicacion: String,
}

/// Lo que los controladores necesitan de la IA. Las llamadas de generación
/// son bloqueantes (red): las vistas las hacen desde un hilo aparte.
pub trait GeneradorIa: Send + Sync {
    /// Explica por qué la IA está desactivada, o `None` si está disponible.
    fn motivo_no_disponible(&self) -> Option<String>;
    fn disponible(&self) -> bool {
        self.motivo_no_disponible().is_none()
    }
    fn generar_ejercicio(&self, nivel: i64, tema: &str, instrucciones: &str) -> Resultado<EjercicioGenerado>;
    fn generar_motivacion(&self, nombre: &str, aprobada: bool) -> Resultado<String>;
}

/// Estado de una licencia según el servidor.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EstadoLicencia {
    pub cliente: String,
    pub cuota_mensual: i64,
    pub usadas_mes: i64,
    pub restantes_mes: i64,
    pub caduca: Option<String>,
    pub dias_restantes: Option<i64>,
    pub aviso_caducidad: bool,
    pub equipos: Option<i64>,
    pub max_equipos: Option<i64>,
}

impl EstadoLicencia {
    fn de_json(v: &Value) -> Self {
        let texto = |c: &str| v.get(c).and_then(Value::as_str).filter(|t| !t.is_empty()).map(String::from);
        let entero = |c: &str| v.get(c).and_then(Value::as_i64);
        EstadoLicencia {
            cliente: texto("cliente").unwrap_or_default(),
            cuota_mensual: entero("cuota_mensual").unwrap_or(0),
            usadas_mes: entero("usadas_mes").unwrap_or(0),
            restantes_mes: entero("restantes_mes").unwrap_or(0),
            caduca: texto("caduca"),
            dias_restantes: entero("dias_restantes"),
            aviso_caducidad: v.get("aviso_caducidad").and_then(Value::as_bool).unwrap_or(false),
            equipos: entero("equipos"),
            max_equipos: entero("max_equipos"),
        }
    }

    /// Frase dictable sobre la caducidad; vacía si la licencia no caduca.
    pub fn describir_caducidad(&self) -> String {
        let Some(caduca) = &self.caduca else { return String::new() };
        let frase = format!("La licencia caduca el {}", fecha_hablada(caduca));
        match self.dias_restantes {
            None => format!("{frase}."),
            Some(..=-1) => format!("{frase}, ya ha caducado."),
            Some(0) => format!("{frase}, hoy."),
            Some(1) => format!("{frase}, mañana."),
            Some(dias) => format!("{frase}, quedan {dias} días."),
        }
    }

    /// Aviso para dictar si la licencia caduca pronto; si no, vacío. El
    /// servidor decide cuándo avisar.
    pub fn aviso(&self) -> String {
        if !self.aviso_caducidad {
            return String::new();
        }
        format!(
            "Atención: {} Contacta con tu proveedor para renovarla y no perder las funciones de inteligencia \
             artificial.",
            self.describir_caducidad()
        )
    }
}

const MESES: [&str; 12] = [
    "enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre",
    "diciembre",
];

/// «2027-01-15» -> «15 de enero de 2027», para dictarla por voz.
pub fn fecha_hablada(iso: &str) -> String {
    let partes: Option<Vec<usize>> = iso.split('-').map(|p| p.parse().ok()).collect();
    match partes.as_deref() {
        Some([anio, mes @ 1..=12, dia]) => format!("{dia} de {} de {anio}", MESES[mes - 1]),
        _ => iso.into(),
    }
}

/// Identificador aleatorio y estable de esta instalación. Se genera una vez y
/// se guarda en las preferencias locales: el servidor cuenta con él los
/// equipos que usan cada licencia.
pub fn nuevo_id_equipo() -> String {
    id_aleatorio()
}

/// Nombre legible del equipo (solo para reconocerlo al administrar).
fn nombre_equipo() -> String {
    ["COMPUTERNAME", "HOSTNAME"]
        .iter()
        .find_map(|v| std::env::var(v).ok())
        .or_else(|| std::fs::read_to_string("/proc/sys/kernel/hostname").ok())
        .unwrap_or_default()
        .trim()
        .into()
}

/// Quita espacios y pone mayúsculas; `None` si queda vacía.
pub fn normalizar_licencia(licencia: &str) -> Option<String> {
    Some(usuarios::normalizar_licencia(licencia)).filter(|l| !l.is_empty())
}

/// Dirección del servidor a partir de lo escrito en la configuración, que puede
/// ser solo el dominio: sin esquema se usa HTTPS. Vacía si no hay servidor.
fn normalizar_url(texto: &str) -> String {
    let url = texto.trim().trim_end_matches('/');
    if url.is_empty() || url.contains("://") { url.into() } else { format!("https://{url}") }
}

/// Licencia que trae la instalación. No se usa directamente: se asigna al
/// primer profesor o autónomo que inicie sesión sin licencia propia.
pub fn licencia_por_defecto() -> Option<String> {
    std::env::var("RELIEVE_LICENCIA")
        .ok()
        .filter(|l| !l.is_empty())
        .or_else(|| leer_config("ia").remove("licencia"))
        .and_then(|l| normalizar_licencia(&l))
}

fn quitar_comillas(texto: &str) -> &str {
    texto.trim().trim_matches('"').trim_matches('\'')
}

fn unir_espacios(texto: &str) -> String {
    texto.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Deja solo caracteres que la aplicación sabe dictar. El servidor ya limpia
/// el texto; se repite aquí como red de seguridad.
fn limpiar(texto: &str) -> String {
    unir_espacios(&quitar_comillas(texto).replace('\n', " ").chars().filter(|c| es_dictable(*c)).collect::<String>())
}

/// Limpia la explicación conservando los saltos de línea (sin dejar más de una
/// línea en blanco seguida).
fn normalizar_explicacion(texto: &str) -> String {
    let mut lineas: Vec<String> = Vec::new();
    for linea in quitar_comillas(texto).lines().map(unir_espacios) {
        if !linea.is_empty() || lineas.last().is_some_and(|l| !l.is_empty()) {
            lineas.push(linea);
        }
    }
    lineas.join("\n").trim_end().into()
}

/// Interpreta una entrada de la reserva. Si no es JSON (entradas antiguas), se
/// toma entera como contenido.
fn interpretar_reserva(texto: &str) -> EjercicioGenerado {
    match serde_json::from_str::<Value>(texto) {
        Ok(Value::Object(datos)) => {
            let campo = |c: &str| datos.get(c).and_then(Value::as_str).unwrap_or_default().to_string();
            EjercicioGenerado { contenido: campo("contenido"), explicacion: campo("explicacion") }
        }
        _ => EjercicioGenerado { contenido: texto.into(), explicacion: String::new() },
    }
}

fn clave_ejercicio(nivel: i64, tema: &str, instrucciones: &str) -> String {
    // Las instrucciones entran en la clave: un ejercicio generado sin ellas (o
    // con otras) no sirve para reutilizar.
    let mut clave = format!("ejercicio|{nivel}|{}", tema.trim().to_lowercase());
    let instrucciones = unir_espacios(&instrucciones.to_lowercase());
    if !instrucciones.is_empty() {
        clave = format!("{clave}|{instrucciones}");
    }
    clave
}

fn personalizar(nombre: &str, texto: &str) -> String {
    match nombre.trim() {
        "" => texto.into(),
        nombre => format!("{nombre}, {texto}"),
    }
}

struct Licencia {
    clave: Option<String>,
    motivo_falta: String,
}

/// Cliente del servidor de IA de Relieve.
pub struct ServicioIa {
    agente: ureq::Agent,
    /// Vacía si esta instalación no usa la IA.
    url: String,
    equipo_id: String,
    nombre_equipo: String,
    licencia: Mutex<Licencia>,
    cache: Option<ModeloCacheIa>,
    ahorro: Mutex<bool>,
}

impl ServicioIa {
    /// `equipo_id` debe ser el guardado en las preferencias locales: uno nuevo
    /// en cada arranque contaría como otro equipo.
    pub fn nuevo(cache: Option<ModeloCacheIa>, equipo_id: &str) -> Self {
        let url = std::env::var("RELIEVE_IA_URL")
            .ok()
            .filter(|u| !u.trim().is_empty())
            .or_else(|| leer_config("ia").remove("url"))
            .unwrap_or_default();
        Self::con_url(&url, cache, equipo_id)
    }

    pub fn con_url(url: &str, cache: Option<ModeloCacheIa>, equipo_id: &str) -> Self {
        let agente = ureq::Agent::config_builder()
            .timeout_global(Some(TIEMPO_ESPERA))
            .http_status_as_error(false)
            .user_agent("Relieve")
            .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
            .build()
            .into();
        let equipo_id: String = equipo_id.split_whitespace().collect();
        ServicioIa {
            agente,
            url: normalizar_url(url),
            equipo_id: if equipo_id.is_empty() { nuevo_id_equipo() } else { equipo_id },
            nombre_equipo: nombre_equipo(),
            licencia: Mutex::new(Licencia { clave: None, motivo_falta: MENSAJE_SIN_LICENCIA.into() }),
            cache,
            ahorro: Mutex::new(true),
        }
    }

    pub fn url_servidor(&self) -> &str {
        &self.url
    }

    pub fn licencia(&self) -> Option<String> {
        self.licencia.lock().clave.clone()
    }

    /// Fija la licencia con la que trabajar (`None` la quita). `motivo_falta`
    /// personaliza el mensaje cuando no hay: a un alumno se le explica que
    /// depende de la de su profesor.
    pub fn establecer_licencia(&self, licencia: Option<&str>, motivo_falta: Option<&str>) {
        *self.licencia.lock() = Licencia {
            clave: licencia.and_then(normalizar_licencia),
            motivo_falta: motivo_falta.unwrap_or(MENSAJE_SIN_LICENCIA).into(),
        };
    }

    pub fn ahorro_activo(&self) -> bool {
        *self.ahorro.lock()
    }

    /// Activa o desactiva la reutilización de respuestas guardadas.
    pub fn establecer_ahorro(&self, activo: bool) {
        *self.ahorro.lock() = activo;
    }

    /// Respuesta guardada, si la reserva de la clave está llena.
    fn reutilizar(&self, clave: &str, reserva: usize) -> Option<String> {
        let cache = self.cache.as_ref().filter(|_| self.ahorro_activo())?;
        if cache.contar(clave).ok()? < reserva {
            return None;
        }
        cache.aleatorio(clave).ok()?
    }

    fn guardar_en_reserva(&self, clave: &str, texto: &str, reserva: usize) {
        if let Some(cache) = &self.cache {
            // La reserva es un ahorro: si falla, el ejercicio sirve igual.
            let _ = cache.guardar(clave, texto, reserva);
        }
    }

    /// Llama al servidor y devuelve el JSON. `datos` vacío hace un GET.
    fn peticion(&self, ruta: &str, datos: Option<Value>) -> Resultado<Value> {
        if self.url.is_empty() {
            return Err(Error::ia("sin_servidor", MENSAJE_SIN_SERVIDOR));
        }
        let licencia = {
            let l = self.licencia.lock();
            l.clave.clone().ok_or_else(|| Error::ia("sin_licencia", l.motivo_falta.clone()))?
        };
        let url = format!("{}{ruta}", self.url);
        let cabeceras = [
            ("X-Licencia", cabecera(&licencia)),
            ("X-Equipo", cabecera(&self.equipo_id)),
            ("X-Equipo-Nombre", cabecera(&self.nombre_equipo)),
            ("Accept", HeaderValue::from_static("application/json")),
        ];
        let respuesta = match datos {
            None => cabeceras.into_iter().fold(self.agente.get(&url), |p, (n, v)| p.header(n, v)).call(),
            Some(datos) => cabeceras
                .into_iter()
                .fold(self.agente.post(&url), |p, (n, v)| p.header(n, v))
                .content_type("application/json")
                .send(datos.to_string()),
        };
        let sin_conexion = |_| {
            Error::ia(
                "sin_conexion",
                "No se pudo conectar con el servidor de Relieve. Comprueba la conexión a Internet.",
            )
        };
        let mut respuesta = respuesta.map_err(sin_conexion)?;
        let estado = respuesta.status().as_u16();
        let cuerpo = respuesta.body_mut().read_to_vec().map_err(sin_conexion)?;
        let json = serde_json::from_slice::<Value>(&cuerpo);
        if !(200..300).contains(&estado) {
            return Err(error_http(estado, json.unwrap_or(Value::Null)));
        }
        json.map_err(|_| Error::ia("servidor", "El servidor de Relieve devolvió una respuesta ilegible."))
    }

    /// Consulta el estado de la licencia, sin gastar cuota, y registra este
    /// equipo en ella.
    pub fn comprobar_licencia(&self) -> Resultado<EstadoLicencia> {
        Ok(EstadoLicencia::de_json(&self.peticion("/v1/licencia", None)?))
    }
}

/// Las cabeceras HTTP solo admiten Latin-1: se descartan otros caracteres.
fn cabecera(texto: &str) -> HeaderValue {
    let bytes: Vec<u8> =
        texto.chars().filter(|c| !c.is_control()).filter_map(|c| u8::try_from(c).ok()).take(80).collect();
    HeaderValue::from_bytes(&bytes).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn error_http(estado: u16, detalle: Value) -> Error {
    let texto = |c: &str| detalle.get(c).and_then(Value::as_str).filter(|t| !t.is_empty());
    if let (Some(codigo), Some(mensaje)) = (texto("error"), texto("mensaje")) {
        return Error::ia(codigo, mensaje);
    }
    match estado {
        401 | 403 => Error::ia("licencia_invalida", "La licencia de Relieve no es válida."),
        429 => Error::ia("cuota_agotada", "La cuota de la licencia está agotada o hay demasiadas peticiones."),
        _ => Error::ia("servidor", format!("El servidor de Relieve respondió con un error ({estado}).")),
    }
}

impl GeneradorIa for ServicioIa {
    fn motivo_no_disponible(&self) -> Option<String> {
        if self.url.is_empty() {
            return Some(MENSAJE_SIN_SERVIDOR.into());
        }
        let l = self.licencia.lock();
        l.clave.is_none().then(|| l.motivo_falta.clone())
    }

    /// Genera un ejercicio. El servidor aplica las instrucciones del profesor
    /// (que prevalecen sobre el nivel) y las restricciones de letras.
    fn generar_ejercicio(&self, nivel: i64, tema: &str, instrucciones: &str) -> Resultado<EjercicioGenerado> {
        let instrucciones = unir_espacios(instrucciones);
        let clave = clave_ejercicio(nivel, tema, &instrucciones);
        if let Some(texto) = self.reutilizar(&clave, RESERVA_EJERCICIOS) {
            return Ok(interpretar_reserva(&texto));
        }
        let respuesta = self.peticion(
            "/v1/ejercicio",
            Some(json!({"nivel": nivel, "tema": tema.trim(), "instrucciones": instrucciones})),
        )?;
        let campo = |c: &str| respuesta.get(c).and_then(Value::as_str).unwrap_or_default();
        let generado = EjercicioGenerado {
            contenido: limpiar(campo("contenido")),
            explicacion: normalizar_explicacion(campo("explicacion")),
        };
        if generado.contenido.is_empty() {
            return Err(Error::ia("ia_error", "La IA devolvió un texto vacío. Inténtalo de nuevo."));
        }
        let guardado = json!({"contenido": generado.contenido, "explicacion": generado.explicacion});
        self.guardar_en_reserva(&clave, &guardado.to_string(), RESERVA_EJERCICIOS);
        Ok(generado)
    }

    /// Genera un mensaje breve tras terminar una lección. Se pide genérico, sin
    /// el nombre del alumno, que se antepone aquí: así no sale del equipo y los
    /// mensajes guardados sirven para cualquiera.
    fn generar_motivacion(&self, nombre: &str, aprobada: bool) -> Resultado<String> {
        let clave = format!("motivacion|{}", if aprobada { "si" } else { "no" });
        if let Some(texto) = self.reutilizar(&clave, RESERVA_MOTIVACION) {
            return Ok(personalizar(nombre, &texto));
        }
        let respuesta = self.peticion("/v1/motivacion", Some(json!({"aprobada": aprobada})))?;
        let texto =
            unir_espacios(quitar_comillas(respuesta.get("mensaje").and_then(Value::as_str).unwrap_or_default()));
        if texto.is_empty() {
            return Err(Error::ia("ia_error", "La IA devolvió un mensaje vacío."));
        }
        self.guardar_en_reserva(&clave, &texto, RESERVA_MOTIVACION);
        Ok(personalizar(nombre, &texto))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn limpia_y_normaliza() {
        assert_eq!(limpiar("\"Hola,\n mundo • 25 ½\""), "Hola, mundo 25");
        assert_eq!(normalizar_explicacion("  Hola   a\n\n\n todos \n\n"), "Hola a\n\ntodos");
    }

    #[test]
    fn claves_de_reserva() {
        assert_eq!(clave_ejercicio(3, " Animales ", ""), "ejercicio|3|animales");
        assert_eq!(clave_ejercicio(3, "", "Solo  VOCALES"), "ejercicio|3||solo vocales");
    }

    #[test]
    fn reserva_antigua_sin_json() {
        assert_eq!(interpretar_reserva("sal y sol").contenido, "sal y sol");
        let e = interpretar_reserva(r#"{"contenido": "a", "explicacion": "b"}"#);
        assert_eq!((e.contenido.as_str(), e.explicacion.as_str()), ("a", "b"));
    }

    #[test]
    fn frases_de_caducidad() {
        let mut e = EstadoLicencia { caduca: Some("2027-01-15".into()), ..Default::default() };
        assert_eq!(e.describir_caducidad(), "La licencia caduca el 15 de enero de 2027.");
        for (dias, fin) in [(-1, "ya ha caducado."), (0, "hoy."), (1, "mañana."), (9, "quedan 9 días.")] {
            e.dias_restantes = Some(dias);
            assert!(e.describir_caducidad().ends_with(fin));
        }
        assert_eq!(e.aviso(), "");
        e.aviso_caducidad = true;
        assert!(e.aviso().starts_with("Atención: La licencia caduca"));
        assert_eq!(EstadoLicencia::default().describir_caducidad(), "");
    }

    /// Las mismas entradas dan lo mismo que en la versión en Python.
    #[test]
    fn paridad_con_python() {
        let vectores: Value = serde_json::from_str(include_str!("../../tests/vectores.json")).unwrap();
        for caso in vectores["respuestas"].as_array().unwrap() {
            let entrada = caso[0].as_str().unwrap();
            assert_eq!(limpiar(entrada), caso[1].as_str().unwrap(), "limpiar {entrada:?}");
            assert_eq!(normalizar_explicacion(entrada), caso[2].as_str().unwrap(), "explicación {entrada:?}");
            let e = interpretar_reserva(entrada);
            assert_eq!(serde_json::json!([e.contenido, e.explicacion]), caso[3], "reserva {entrada:?}");
        }
    }

    #[test]
    fn cabecera_sin_caracteres_ajenos_a_latin1() {
        assert_eq!(cabecera("Aulá日\n").as_bytes(), b"Aul\xe1");
    }
}
