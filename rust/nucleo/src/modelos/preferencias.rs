//! Preferencias de la aplicación (clave/valor). Hay dos almacenes:
//!
//! * [`ModeloPreferencias`]: tabla `preferencias` de la base de datos. En uso
//!   institucional la comparten todos los equipos del aula, así que solo vale
//!   para lo que de verdad es común.
//! * [`PreferenciasLocales`]: archivo `~/.casimiro/preferencias.ini`. Guarda lo
//!   que depende de cada equipo: la voz elegida (sus identificadores son
//!   propios de cada sistema), el volumen, la velocidad y el tono.

use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::Mutex;

use super::base_datos::{carpeta_datos, BaseDatos};
use super::ini::{escribir_seccion, Ini, Seccion};
use crate::error::Resultado;
use crate::valores;

const SECCION: &str = "preferencias";

#[derive(Clone)]
pub struct ModeloPreferencias {
    bd: Arc<BaseDatos>,
}

impl ModeloPreferencias {
    pub fn nuevo(bd: Arc<BaseDatos>) -> Self {
        ModeloPreferencias { bd }
    }

    pub fn obtener(&self, clave: &str) -> Resultado<Option<String>> {
        let fila =
            self.bd.conexion.consultar_una("SELECT valor FROM preferencias WHERE clave = ?", valores![clave])?;
        Ok(fila.map(|f| f.texto("valor")))
    }

    pub fn establecer(&self, clave: &str, valor: &str) -> Resultado<()> {
        // REPLACE INTO existe con la misma sintaxis en SQLite y MariaDB.
        self.bd
            .conexion
            .ejecutar("REPLACE INTO preferencias (clave, valor) VALUES (?, ?)", valores![clave, valor])?;
        Ok(())
    }
}

/// Preferencias propias de este equipo, en un archivo INI local.
pub struct PreferenciasLocales {
    ruta: PathBuf,
    valores: Mutex<Seccion>,
}

impl PreferenciasLocales {
    pub fn cargar(ruta: Option<PathBuf>) -> Self {
        let ruta = ruta.unwrap_or_else(|| carpeta_datos().join("preferencias.ini"));
        let valores = Ini::leer(&ruta).and_then(|i| i.seccion(SECCION).cloned()).unwrap_or_default();
        PreferenciasLocales { ruta, valores: Mutex::new(valores) }
    }

    fn guardar(&self, valores: &Seccion) {
        let escribir = || {
            if let Some(carpeta) = self.ruta.parent() {
                std::fs::create_dir_all(carpeta)?;
            }
            std::fs::write(&self.ruta, escribir_seccion(SECCION, valores))
        };
        if let Err(e) = escribir() {
            // La aplicación sigue funcionando con los valores en memoria.
            eprintln!("Aviso: no se pudieron guardar las preferencias en {}: {e}", self.ruta.display());
        }
    }

    pub fn obtener(&self, clave: &str) -> Option<String> {
        self.valores.lock().get(&clave.to_lowercase()).cloned()
    }

    pub fn establecer(&self, clave: &str, valor: &str) {
        let mut valores = self.valores.lock();
        valores.insert(clave.to_lowercase(), valor.into());
        self.guardar(&valores);
    }

    /// Copia una sola vez, desde la tabla, las claves que aún no tenga.
    /// Conserva los ajustes de voz de instalaciones que los guardaban en la
    /// base de datos.
    pub fn importar_si_falta(&self, origen: &ModeloPreferencias, claves: &[&str]) -> Resultado<()> {
        let mut valores = self.valores.lock();
        let mut cambio = false;
        for clave in claves {
            let clave = clave.to_lowercase();
            if valores.contains_key(&clave) {
                continue;
            }
            if let Some(valor) = origen.obtener(&clave)? {
                valores.insert(clave, valor);
                cambio = true;
            }
        }
        if cambio {
            self.guardar(&valores);
        }
        Ok(())
    }
}
