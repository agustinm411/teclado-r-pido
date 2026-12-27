//! Sesiones de práctica.

use std::sync::Arc;

use super::base_datos::{utc_a_local, BaseDatos, Motor};
use super::conexion::{Fila, Valor};
use crate::error::{Error, Resultado};
use crate::valores;

#[derive(Debug, Clone, PartialEq)]
pub struct Sesion {
    pub id: i64,
    pub usuario_id: i64,
    pub leccion_id: i64,
    fecha: Valor,
    pub ppm: f64,
    pub precision_pct: f64,
    pub duracion_seg: f64,
    pub aprobada: bool,
}

impl Sesion {
    /// Fecha para mostrar o dictar (día/mes/año hora:minutos), en hora local.
    pub fn fecha_legible(&self) -> String {
        match &self.fecha {
            Valor::Fecha(f) => f.format("%d/%m/%Y %H:%M").to_string(),
            Valor::Texto(t) => t.clone(),
            _ => String::new(),
        }
    }
}

/// SQLite guarda la fecha en UTC, como texto; MariaDB, en la hora del
/// servidor, que se deja tal cual.
fn fecha_local(valor: &Valor, motor: Motor) -> Valor {
    match (motor, valor) {
        (Motor::Sqlite, Valor::Texto(t)) => utc_a_local(t).map_or_else(|| valor.clone(), Valor::Fecha),
        _ => valor.clone(),
    }
}

#[derive(Clone)]
pub struct ModeloSesiones {
    bd: Arc<BaseDatos>,
}

impl ModeloSesiones {
    pub fn nuevo(bd: Arc<BaseDatos>) -> Self {
        ModeloSesiones { bd }
    }

    fn de_fila(&self, f: &Fila) -> Sesion {
        Sesion {
            id: f.entero("id"),
            usuario_id: f.entero("usuario_id"),
            leccion_id: f.entero("leccion_id"),
            fecha: fecha_local(f.obtener("fecha"), self.bd.motor),
            ppm: f.real("ppm"),
            precision_pct: f.real("precision_pct"),
            duracion_seg: f.real("duracion_seg"),
            aprobada: f.logico("aprobada"),
        }
    }

    pub fn registrar(
        &self,
        usuario_id: i64,
        leccion_id: i64,
        ppm: f64,
        precision_pct: f64,
        duracion_seg: f64,
        aprobada: bool,
    ) -> Resultado<Sesion> {
        let con = &self.bd.conexion;
        let id = con
            .ejecutar(
                "INSERT INTO sesiones (usuario_id, leccion_id, ppm, precision_pct, duracion_seg, aprobada) \
                 VALUES (?, ?, ?, ?, ?, ?)",
                valores![usuario_id, leccion_id, ppm, precision_pct, duracion_seg, aprobada],
            )?
            .ultimo_id;
        con.consultar_una("SELECT * FROM sesiones WHERE id = ?", valores![id])?
            .map(|f| self.de_fila(&f))
            .ok_or_else(|| Error::BaseDatos("No se pudo leer la sesión recién guardada.".into()))
    }

    /// Últimas sesiones del usuario, la más reciente primero.
    pub fn historial(&self, usuario_id: i64, limite: i64) -> Resultado<Vec<Sesion>> {
        let filas = self.bd.conexion.consultar(
            "SELECT * FROM sesiones WHERE usuario_id = ? ORDER BY fecha DESC, id DESC LIMIT ?",
            valores![usuario_id, limite],
        )?;
        Ok(filas.iter().map(|f| self.de_fila(f)).collect())
    }

    /// Cuenta las últimas sesiones seguidas con el resultado indicado: las
    /// posteriores a la última con el resultado contrario, sin tope.
    fn racha(&self, usuario_id: i64, leccion_id: i64, aprobada: bool) -> Resultado<i64> {
        let fila = self.bd.conexion.consultar_una(
            "SELECT COUNT(*) AS c FROM sesiones WHERE usuario_id = ? AND leccion_id = ? AND aprobada = ? \
             AND id > COALESCE((SELECT MAX(id) FROM sesiones \
             WHERE usuario_id = ? AND leccion_id = ? AND aprobada <> ?), 0)",
            valores![usuario_id, leccion_id, aprobada, usuario_id, leccion_id, aprobada],
        )?;
        Ok(fila.map_or(0, |f| f.entero("c")))
    }

    /// Indica si el usuario aprobó la lección alguna vez.
    pub fn ha_aprobado(&self, usuario_id: i64, leccion_id: i64) -> Resultado<bool> {
        let fila = self.bd.conexion.consultar_una(
            "SELECT 1 AS uno FROM sesiones WHERE usuario_id = ? AND leccion_id = ? AND aprobada = 1 LIMIT 1",
            valores![usuario_id, leccion_id],
        )?;
        Ok(fila.is_some())
    }

    pub fn aprobaciones_consecutivas(&self, usuario_id: i64, leccion_id: i64) -> Resultado<i64> {
        self.racha(usuario_id, leccion_id, true)
    }

    pub fn fallos_consecutivos(&self, usuario_id: i64, leccion_id: i64) -> Resultado<i64> {
        self.racha(usuario_id, leccion_id, false)
    }
}
