//! Configuración por alumno y lección.

use std::sync::Arc;

use super::base_datos::BaseDatos;
use super::conexion::{Fila, Valor};
use crate::error::{Error, Resultado};
use crate::valores;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfiguracionAlumno {
    pub alumno_id: i64,
    pub leccion_id: i64,
    pub habilitada: bool,
    pub ppm_minimo: i64,
    pub precision_minima: i64,
    pub aprobaciones_requeridas: i64,
    pub intentos_max: i64,
    pub avance_automatico: bool,
    pub nivel_actual: i64,
}

/// Criterios de aprobación de una lección.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Criterios {
    pub ppm_minimo: i64,
    pub precision_minima: i64,
    pub aprobaciones_requeridas: i64,
    pub intentos_max: i64,
}

impl Default for Criterios {
    fn default() -> Self {
        Criterios { ppm_minimo: 15, precision_minima: 85, aprobaciones_requeridas: 1, intentos_max: 5 }
    }
}

/// Rangos permitidos: ppm, precisión, aprobaciones e intentos.
pub const RANGO_PPM: (i64, i64) = (0, 200);
pub const RANGO_PRECISION: (i64, i64) = (0, 100);
pub const RANGO_APROBACIONES: (i64, i64) = (1, 10);
pub const RANGO_INTENTOS: (i64, i64) = (1, 20);

impl Criterios {
    /// Comprueba los rangos; el mensaje de error es apto para dictarse.
    pub fn validar(&self) -> Resultado<()> {
        for (descripcion, valor, (minimo, maximo)) in [
            ("Las palabras por minuto mínimas", self.ppm_minimo, RANGO_PPM),
            ("La precisión mínima", self.precision_minima, RANGO_PRECISION),
            ("Las aprobaciones requeridas", self.aprobaciones_requeridas, RANGO_APROBACIONES),
            ("Los intentos máximos", self.intentos_max, RANGO_INTENTOS),
        ] {
            if !(minimo..=maximo).contains(&valor) {
                return Err(Error::valor(format!("{descripcion} deben estar entre {minimo} y {maximo}.")));
            }
        }
        Ok(())
    }
}

impl ConfiguracionAlumno {
    pub fn criterios(&self) -> Criterios {
        Criterios {
            ppm_minimo: self.ppm_minimo,
            precision_minima: self.precision_minima,
            aprobaciones_requeridas: self.aprobaciones_requeridas,
            intentos_max: self.intentos_max,
        }
    }
}

/// Campos que se cambian con [`ModeloConfiguracion::actualizar`].
#[derive(Debug, Default, Clone, Copy)]
pub struct CambiosConfiguracion {
    pub habilitada: Option<bool>,
    pub criterios: Option<Criterios>,
    pub avance_automatico: Option<bool>,
    pub nivel_actual: Option<i64>,
}

#[derive(Clone)]
pub struct ModeloConfiguracion {
    bd: Arc<BaseDatos>,
}

fn de_fila(f: &Fila) -> ConfiguracionAlumno {
    ConfiguracionAlumno {
        alumno_id: f.entero("alumno_id"),
        leccion_id: f.entero("leccion_id"),
        habilitada: f.logico("habilitada"),
        ppm_minimo: f.entero("ppm_minimo"),
        precision_minima: f.entero("precision_minima"),
        aprobaciones_requeridas: f.entero("aprobaciones_requeridas"),
        intentos_max: f.entero("intentos_max"),
        avance_automatico: f.logico("avance_automatico"),
        nivel_actual: f.entero("nivel_actual"),
    }
}

impl ModeloConfiguracion {
    pub fn nuevo(bd: Arc<BaseDatos>) -> Self {
        ModeloConfiguracion { bd }
    }

    fn buscar(&self, alumno_id: i64, leccion_id: i64) -> Resultado<Option<ConfiguracionAlumno>> {
        let fila = self.bd.conexion.consultar_una(
            "SELECT * FROM configuracion_alumno WHERE alumno_id = ? AND leccion_id = ?",
            valores![alumno_id, leccion_id],
        )?;
        Ok(fila.as_ref().map(de_fila))
    }

    /// Devuelve la configuración y la crea con valores por defecto si falta.
    ///
    /// La comprobación y la inserción van en una misma transacción, así dos
    /// hilos no pueden insertar la misma fila a la vez. Una configuración
    /// nueva hereda el nivel inicial del alumno (el mayor `nivel_actual` de
    /// sus otras lecciones) y, si la lección es de un nivel inferior, queda
    /// deshabilitada, igual que las que existían al crear al alumno.
    pub fn obtener_o_crear(&self, alumno_id: i64, leccion_id: i64) -> Resultado<ConfiguracionAlumno> {
        if let Some(c) = self.buscar(alumno_id, leccion_id)? {
            return Ok(c);
        }
        let con = &self.bd.conexion;
        con.transaccion(|| {
            if let Some(c) = self.buscar(alumno_id, leccion_id)? {
                return Ok(c);
            }
            let nivel_actual = self.nivel_inicial(alumno_id)?;
            let habilitada = con
                .consultar_una("SELECT nivel FROM lecciones WHERE id = ?", valores![leccion_id])?
                .is_none_or(|l| l.entero("nivel") >= nivel_actual);
            let c = Criterios::default();
            con.ejecutar(
                "INSERT INTO configuracion_alumno (alumno_id, leccion_id, habilitada, ppm_minimo, precision_minima, \
                 aprobaciones_requeridas, intentos_max, avance_automatico, nivel_actual) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                valores![
                    alumno_id,
                    leccion_id,
                    habilitada,
                    c.ppm_minimo,
                    c.precision_minima,
                    c.aprobaciones_requeridas,
                    c.intentos_max,
                    true,
                    nivel_actual
                ],
            )?;
            self.buscar(alumno_id, leccion_id)?
                .ok_or_else(|| Error::BaseDatos("No se pudo leer la configuración recién creada.".into()))
        })
    }

    pub fn actualizar(&self, alumno_id: i64, leccion_id: i64, cambios: CambiosConfiguracion) -> Resultado<()> {
        let mut partes: Vec<&str> = Vec::new();
        let mut valores: Vec<Valor> = Vec::new();
        let mut anadir = |parte, valor| {
            partes.push(parte);
            valores.push(valor);
        };
        if let Some(v) = cambios.habilitada {
            anadir("habilitada = ?", v.into());
        }
        if let Some(c) = cambios.criterios {
            anadir("ppm_minimo = ?", c.ppm_minimo.into());
            anadir("precision_minima = ?", c.precision_minima.into());
            anadir("aprobaciones_requeridas = ?", c.aprobaciones_requeridas.into());
            anadir("intentos_max = ?", c.intentos_max.into());
        }
        if let Some(v) = cambios.avance_automatico {
            anadir("avance_automatico = ?", v.into());
        }
        if let Some(v) = cambios.nivel_actual {
            anadir("nivel_actual = ?", v.into());
        }
        if partes.is_empty() {
            return Ok(());
        }
        self.obtener_o_crear(alumno_id, leccion_id)?;
        valores.extend([alumno_id.into(), leccion_id.into()]);
        let sql = format!(
            "UPDATE configuracion_alumno SET {} WHERE alumno_id = ? AND leccion_id = ?",
            partes.join(", ")
        );
        self.bd.conexion.ejecutar(&sql, &valores)?;
        Ok(())
    }

    /// Nivel desde el que empieza el alumno: el mayor `nivel_actual` de sus
    /// lecciones (1 si no tiene ninguna configurada).
    pub fn nivel_inicial(&self, alumno_id: i64) -> Resultado<i64> {
        let fila = self.bd.conexion.consultar_una(
            "SELECT MAX(nivel_actual) AS n FROM configuracion_alumno WHERE alumno_id = ?",
            valores![alumno_id],
        )?;
        Ok(fila.map(|f| f.entero("n")).filter(|n| *n != 0).unwrap_or(1))
    }

    /// Agrupa varias operaciones en una sola transacción.
    pub fn transaccion<T>(&self, accion: impl FnOnce() -> Resultado<T>) -> Resultado<T> {
        self.bd.conexion.transaccion(accion)
    }
}
