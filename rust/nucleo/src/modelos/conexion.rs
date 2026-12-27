//! Conexión única a la base de datos, común a SQLite y MariaDB.
//!
//! Los modelos escriben el SQL una sola vez, en el subconjunto que comparten
//! ambos motores y con marcadores «?». La conexión la usan varios hilos (la
//! interfaz, la generación con IA y los mensajes de motivación): un cerrojo
//! reentrante serializa las sentencias y mantiene cada transacción en un
//! solo hilo.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike};
use mysql::prelude::Queryable;
use parking_lot::ReentrantMutex;
use rusqlite::types::{ToSqlOutput, ValueRef};

use crate::error::{Error, Resultado};

#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Nulo,
    Entero(i64),
    Real(f64),
    Texto(String),
    Fecha(NaiveDateTime),
}

macro_rules! desde {
    ($($tipo:ty, $v:ident => $e:expr);+ $(;)?) => {
        $(impl From<$tipo> for Valor { fn from($v: $tipo) -> Self { $e } })+
    };
}
desde! {
    i64, v => Valor::Entero(v);
    i32, v => Valor::Entero(v.into());
    bool, v => Valor::Entero(v.into());
    f64, v => Valor::Real(v);
    &str, v => Valor::Texto(v.into());
    String, v => Valor::Texto(v);
    &String, v => Valor::Texto(v.clone());
}
impl<T: Into<Valor>> From<Option<T>> for Valor {
    fn from(v: Option<T>) -> Self {
        v.map_or(Valor::Nulo, Into::into)
    }
}

/// Lista de parámetros de una sentencia.
#[macro_export]
macro_rules! valores {
    ($($v:expr),* $(,)?) => { &[$($crate::modelos::conexion::Valor::from($v)),*][..] };
}

impl rusqlite::ToSql for Valor {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(match self {
            Valor::Nulo => ToSqlOutput::Owned(rusqlite::types::Value::Null),
            Valor::Entero(v) => ToSqlOutput::from(*v),
            Valor::Real(v) => ToSqlOutput::from(*v),
            Valor::Texto(v) => ToSqlOutput::from(v.as_str()),
            Valor::Fecha(v) => ToSqlOutput::from(v.format("%Y-%m-%d %H:%M:%S%.f").to_string()),
        })
    }
}

fn de_sqlite(v: ValueRef<'_>) -> Valor {
    match v {
        ValueRef::Null => Valor::Nulo,
        ValueRef::Integer(v) => Valor::Entero(v),
        ValueRef::Real(v) => Valor::Real(v),
        ValueRef::Text(v) | ValueRef::Blob(v) => Valor::Texto(String::from_utf8_lossy(v).into_owned()),
    }
}

fn a_mysql(v: &Valor) -> mysql::Value {
    match v {
        Valor::Nulo => mysql::Value::NULL,
        Valor::Entero(v) => mysql::Value::Int(*v),
        Valor::Real(v) => mysql::Value::Double(*v),
        Valor::Texto(v) => mysql::Value::Bytes(v.clone().into_bytes()),
        Valor::Fecha(v) => mysql::Value::Date(
            v.year() as u16,
            v.month() as u8,
            v.day() as u8,
            v.hour() as u8,
            v.minute() as u8,
            v.second() as u8,
            v.nanosecond() / 1000,
        ),
    }
}

fn de_mysql(v: mysql::Value) -> Valor {
    match v {
        mysql::Value::NULL => Valor::Nulo,
        mysql::Value::Int(v) => Valor::Entero(v),
        mysql::Value::UInt(v) => Valor::Entero(v as i64),
        mysql::Value::Float(v) => Valor::Real(v.into()),
        mysql::Value::Double(v) => Valor::Real(v),
        mysql::Value::Bytes(v) => Valor::Texto(String::from_utf8_lossy(&v).into_owned()),
        mysql::Value::Date(a, m, d, h, mi, s, us) => NaiveDate::from_ymd_opt(a.into(), m.into(), d.into())
            .and_then(|f| f.and_hms_micro_opt(h.into(), mi.into(), s.into(), us))
            .map_or(Valor::Nulo, Valor::Fecha),
        otro @ mysql::Value::Time(..) => Valor::Texto(otro.as_sql(true)),
    }
}

/// Fila ya leída, accesible por nombre de columna.
#[derive(Debug, Clone)]
pub struct Fila {
    columnas: Arc<Vec<String>>,
    valores: Vec<Valor>,
}

impl Fila {
    pub fn columnas(&self) -> &[String] {
        &self.columnas
    }
    pub fn obtener(&self, columna: &str) -> &Valor {
        self.columnas.iter().position(|c| c == columna).map_or(&Valor::Nulo, |i| &self.valores[i])
    }
    pub fn entero(&self, columna: &str) -> i64 {
        self.entero_opcional(columna).unwrap_or(0)
    }
    pub fn entero_opcional(&self, columna: &str) -> Option<i64> {
        match self.obtener(columna) {
            Valor::Entero(v) => Some(*v),
            Valor::Real(v) => Some(*v as i64),
            Valor::Texto(v) => v.trim().parse().ok(),
            _ => None,
        }
    }
    pub fn logico(&self, columna: &str) -> bool {
        self.entero(columna) != 0
    }
    pub fn real(&self, columna: &str) -> f64 {
        match self.obtener(columna) {
            Valor::Entero(v) => *v as f64,
            Valor::Real(v) => *v,
            Valor::Texto(v) => v.trim().parse().unwrap_or(0.0),
            _ => 0.0,
        }
    }
    pub fn texto(&self, columna: &str) -> String {
        self.texto_opcional(columna).unwrap_or_default()
    }
    pub fn texto_opcional(&self, columna: &str) -> Option<String> {
        match self.obtener(columna) {
            Valor::Nulo => None,
            Valor::Texto(v) => Some(v.clone()),
            Valor::Entero(v) => Some(v.to_string()),
            Valor::Real(v) => Some(v.to_string()),
            Valor::Fecha(v) => Some(v.to_string()),
        }
    }
}

/// Resultado de una sentencia que modifica datos.
#[derive(Debug, Clone, Copy)]
pub struct Cambio {
    pub ultimo_id: i64,
    pub filas: u64,
}

enum Motor {
    Sqlite(rusqlite::Connection),
    Maria { opciones: Box<mysql::Opts>, con: Option<mysql::Conn> },
}

pub struct Conexion {
    motor: ReentrantMutex<RefCell<Motor>>,
    en_transaccion: ReentrantMutex<Cell<bool>>,
}

impl Conexion {
    pub fn sqlite(con: rusqlite::Connection) -> Self {
        Self::nueva(Motor::Sqlite(con))
    }

    pub fn mariadb(opciones: mysql::Opts) -> Resultado<Self> {
        let con = mysql::Conn::new(opciones.clone())?;
        Ok(Self::nueva(Motor::Maria { opciones: Box::new(opciones), con: Some(con) }))
    }

    fn nueva(motor: Motor) -> Self {
        Conexion {
            motor: ReentrantMutex::new(RefCell::new(motor)),
            en_transaccion: ReentrantMutex::new(Cell::new(false)),
        }
    }

    /// Ejecuta `accion` con el motor, reconectando antes si el servidor
    /// MariaDB cerró la conexión por inactividad (habitual en un aula con la
    /// aplicación abierta toda la jornada). Dentro de una transacción no se
    /// reconecta: se perdería lo ya hecho.
    fn con_motor<T>(&self, accion: impl FnOnce(&mut Motor) -> Resultado<T>) -> Resultado<T> {
        let guardia = self.motor.lock();
        let comprobar = !self.en_transaccion.lock().get();
        let mut motor = guardia.borrow_mut();
        if let Motor::Maria { opciones, con } = &mut *motor {
            if comprobar && !con.as_mut().is_some_and(|c| c.ping().is_ok()) {
                *con = None;
                *con = Some(mysql::Conn::new((**opciones).clone())?);
            }
        }
        accion(&mut motor)
    }

    pub fn consultar(&self, sql: &str, parametros: &[Valor]) -> Resultado<Vec<Fila>> {
        self.con_motor(|motor| match motor {
            Motor::Sqlite(con) => {
                let mut sentencia = con.prepare(sql)?;
                let columnas = Arc::new(sentencia.column_names().iter().map(|c| c.to_string()).collect::<Vec<_>>());
                let mut filas = sentencia.query(rusqlite::params_from_iter(parametros))?;
                let mut resultado = Vec::new();
                while let Some(fila) = filas.next()? {
                    let valores =
                        (0..columnas.len()).map(|i| fila.get_ref(i).map(de_sqlite)).collect::<Result<_, _>>()?;
                    resultado.push(Fila { columnas: columnas.clone(), valores });
                }
                Ok(resultado)
            }
            Motor::Maria { con, .. } => {
                let con = con.as_mut().ok_or_else(sin_conexion)?;
                let filas: Vec<mysql::Row> = con.exec(sql, parametros_mysql(parametros))?;
                let columnas = Arc::new(
                    filas
                        .first()
                        .map(|f| f.columns_ref().iter().map(|c| c.name_str().into_owned()).collect())
                        .unwrap_or_default(),
                );
                Ok(filas
                    .into_iter()
                    .map(|f| Fila {
                        columnas: Arc::clone(&columnas),
                        valores: f.unwrap().into_iter().map(de_mysql).collect(),
                    })
                    .collect())
            }
        })
    }

    pub fn consultar_una(&self, sql: &str, parametros: &[Valor]) -> Resultado<Option<Fila>> {
        Ok(self.consultar(sql, parametros)?.into_iter().next())
    }

    pub fn ejecutar(&self, sql: &str, parametros: &[Valor]) -> Resultado<Cambio> {
        self.con_motor(|motor| match motor {
            Motor::Sqlite(con) => {
                let filas = con.execute(sql, rusqlite::params_from_iter(parametros))? as u64;
                Ok(Cambio { ultimo_id: con.last_insert_rowid(), filas })
            }
            Motor::Maria { con, .. } => {
                let con = con.as_mut().ok_or_else(sin_conexion)?;
                if parametros.is_empty() {
                    // DDL y variables de sesión: no todo admite preparación.
                    con.query_drop(sql)?;
                } else {
                    con.exec_drop(sql, parametros_mysql(parametros))?;
                }
                Ok(Cambio { ultimo_id: con.last_insert_id() as i64, filas: con.affected_rows() })
            }
        })
    }

    /// Ejecuta varias sentencias separadas por «;».
    pub fn ejecutar_guion(&self, guion: &str) -> Resultado<()> {
        for sentencia in guion.split(';').filter(|s| !s.trim().is_empty()) {
            self.ejecutar(sentencia, &[])?;
        }
        Ok(())
    }

    /// Transacción: se confirma si `accion` termina bien y se revierte si
    /// devuelve un error. Una transacción anidada se une a la exterior.
    pub fn transaccion<T>(&self, accion: impl FnOnce() -> Resultado<T>) -> Resultado<T> {
        let _cerrojo = self.motor.lock();
        if self.en_transaccion.lock().get() {
            return accion();
        }
        self.ejecutar("BEGIN", &[])?;
        // La marca se quita también si `accion` entra en pánico.
        struct Marca<'a>(&'a Conexion, bool);
        impl Drop for Marca<'_> {
            fn drop(&mut self) {
                if !self.1 {
                    let _ = self.0.ejecutar("ROLLBACK", &[]);
                }
                self.0.en_transaccion.lock().set(false);
            }
        }
        self.en_transaccion.lock().set(true);
        let mut marca = Marca(self, false);
        let valor = accion()?;
        self.ejecutar("COMMIT", &[])?;
        marca.1 = true;
        Ok(valor)
    }
}

fn parametros_mysql(parametros: &[Valor]) -> mysql::Params {
    if parametros.is_empty() {
        mysql::Params::Empty
    } else {
        mysql::Params::Positional(parametros.iter().map(a_mysql).collect())
    }
}

fn sin_conexion() -> Error {
    Error::BaseDatos("No hay conexión con el servidor MariaDB.".into())
}
