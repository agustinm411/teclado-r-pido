//! Error común del núcleo. Todos los mensajes están redactados para poder
//! mostrarse o dictarse por voz tal cual.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No se pudo abrir, preparar o consultar la base de datos.
    BaseDatos(String),
    /// Un dato no es válido.
    Valor(String),
    /// El usuario no puede hacer esa operación.
    Permiso(String),
    /// Fallo al pedir algo al servidor de IA. `codigo` identifica la causa:
    /// sin_licencia, licencia_invalida, licencia_revocada, licencia_caducada,
    /// cuota_agotada, demasiadas_peticiones, demasiados_equipos,
    /// equipo_desconocido, ia_error, sin_conexion o servidor.
    Ia { codigo: String, mensaje: String },
}

pub type Resultado<T> = Result<T, Error>;

impl Error {
    pub fn valor(mensaje: impl Into<String>) -> Self {
        Error::Valor(mensaje.into())
    }
    pub fn permiso(mensaje: impl Into<String>) -> Self {
        Error::Permiso(mensaje.into())
    }
    pub fn ia(codigo: impl Into<String>, mensaje: impl Into<String>) -> Self {
        Error::Ia { codigo: codigo.into(), mensaje: mensaje.into() }
    }
    /// Código de un error de IA; vacío en los demás.
    pub fn codigo(&self) -> &str {
        match self {
            Error::Ia { codigo, .. } => codigo,
            _ => "",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::BaseDatos(m) | Error::Valor(m) | Error::Permiso(m) => f.write_str(m),
            Error::Ia { mensaje, .. } => f.write_str(mensaje),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::BaseDatos(e.to_string())
    }
}

impl From<mysql::Error> for Error {
    fn from(e: mysql::Error) -> Self {
        // El texto completo («DriverError { … }») es para depurar; este se dicta.
        Error::BaseDatos(match e {
            mysql::Error::DriverError(e) => e.to_string(),
            mysql::Error::MySqlError(e) => e.message,
            mysql::Error::IoError(e) => e.to_string(),
            otro => otro.to_string(),
        })
    }
}
