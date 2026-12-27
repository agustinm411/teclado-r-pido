//! Apertura de la base de datos, creación del esquema y migraciones.
//!
//! La aplicación admite dos motores, pensados para dos tipos de uso:
//!
//! * **sqlite** (uso personal): un archivo local (`~/.casimiro/datos.db`), sin
//!   servidor ni configuración. Es el motor por defecto.
//! * **mariadb** (uso institucional): un servidor MariaDB (10.5 o superior)
//!   compartido por los equipos del aula.
//!
//! El motor y los datos de conexión se resuelven por este orden: opciones
//! indicadas en el código, variables de entorno, archivo de configuración y
//! valores por defecto. El archivo de configuración lo escribe el instalador
//! y se busca en: la ruta de `CASIMIRO_BD_CONFIG`, `config.ini` junto al
//! ejecutable y `~/.casimiro/config.ini`.
//!
//! ```ini
//! [base_de_datos]
//! motor = sqlite
//! ruta = /ruta/al/archivo.db
//! ```
//!
//! ```ini
//! [base_de_datos]
//! motor = mariadb
//! host = 127.0.0.1
//! puerto = 3306
//! usuario = casimiro
//! contrasena = casimiro
//! nombre = casimiro
//! ```
//!
//! Variables equivalentes: `CASIMIRO_BD_MOTOR`, `_RUTA`, `_HOST`, `_PUERTO`,
//! `_USUARIO`, `_CONTRASENA` y `_NOMBRE`. Se siguen aceptando las `TECLA_BD_*`
//! y la carpeta `~/.teclaexperta` de cuando la aplicación se llamaba
//! TeclaExperta.
//!
//! Con MariaDB, si la base está vacía y existe la base SQLite personal, sus
//! datos se importan automáticamente una sola vez.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeZone, Utc};

use super::conexion::{Conexion, Fila, Valor};
use super::esquema::{ESQUEMA_MARIADB, ESQUEMA_SQLITE};
use super::ini::{Ini, Seccion};
use crate::error::{Error, Resultado};
use crate::valores;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motor {
    Sqlite,
    Mariadb,
}

/// Datos de conexión indicados por el código; lo que falte se resuelve con
/// el entorno y el archivo de configuración.
#[derive(Debug, Default, Clone)]
pub struct Opciones {
    pub motor: Option<String>,
    pub nombre: Option<String>,
    pub host: Option<String>,
    pub puerto: Option<String>,
    pub usuario: Option<String>,
    pub contrasena: Option<String>,
    /// Archivo de la base SQLite.
    pub ruta: Option<PathBuf>,
    /// Base SQLite que se importa a una base MariaDB recién creada.
    pub importar_de: Option<PathBuf>,
}

pub struct BaseDatos {
    pub conexion: Conexion,
    pub motor: Motor,
    /// Nombre de la base en MariaDB (vacío con SQLite).
    nombre: String,
}

pub fn carpeta_datos() -> PathBuf {
    carpeta_personal().join(".casimiro")
}

fn carpeta_antigua() -> PathBuf {
    carpeta_personal().join(".teclaexperta")
}

fn carpeta_personal() -> PathBuf {
    std::env::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

/// Renombra `~/.teclaexperta` a `~/.casimiro`, una sola vez. Si no se puede,
/// las rutas antiguas siguen sirviendo.
fn migrar_carpeta_antigua() {
    if carpeta_antigua().is_dir() && !carpeta_datos().exists() {
        let _ = std::fs::rename(carpeta_antigua(), carpeta_datos());
    }
}

/// Lee `CASIMIRO_BD_*`, o `TECLA_BD_*` de versiones anteriores.
fn variable(sufijo: &str) -> Option<String> {
    ["CASIMIRO_BD_", "TECLA_BD_"]
        .iter()
        .find_map(|p| std::env::var(format!("{p}{sufijo}")).ok().filter(|v| !v.is_empty()))
}

fn rutas_config() -> Vec<PathBuf> {
    let mut rutas: Vec<PathBuf> = variable("CONFIG").map(PathBuf::from).into_iter().collect();
    if let Some(carpeta) = std::env::current_exe().ok().as_deref().and_then(Path::parent) {
        rutas.push(carpeta.join("config.ini"));
    }
    rutas.push(carpeta_datos().join("config.ini"));
    rutas.push(carpeta_antigua().join("config.ini"));
    rutas
}

/// Lee una sección del primer `config.ini` que exista y la contenga.
pub fn leer_config(seccion: &str) -> Seccion {
    leer_config_de(&rutas_config(), seccion)
}

pub fn leer_config_de(rutas: &[PathBuf], seccion: &str) -> Seccion {
    rutas
        .iter()
        .filter(|r| r.is_file())
        .find_map(|r| Ini::leer(r)?.seccion(seccion).cloned())
        .unwrap_or_default()
}

fn puerto_valido(valor: &str) -> Resultado<u16> {
    valor.trim().parse().ok().filter(|p| *p != 0).ok_or_else(|| {
        Error::BaseDatos(format!(
            "El puerto de MariaDB no es válido: «{valor}». Indique un número entre 1 y 65535 en config.ini o en \
             CASIMIRO_BD_PUERTO."
        ))
    })
}

/// Orden de importación hacia MariaDB: respeta las claves foráneas.
const TABLAS: [&str; 7] =
    ["usuarios", "lecciones", "configuracion_alumno", "sesiones", "preferencias", "cache_ia", "logros"];

/// Lecciones efímeras: los ejercicios rápidos con IA de alumnos y autónomos,
/// que no se listan. Antes de existir la columna, todo lo que no había creado
/// un profesor era efímero (el autónomo no podía crear ejercicios); esta
/// sentencia los marca al añadir la columna o al importar una base antigua.
const MARCAR_EFIMERAS: &str =
    "UPDATE lecciones SET efimera = 1 WHERE creada_por IN (SELECT id FROM usuarios WHERE tipo <> 'profesor')";

/// Columnas añadidas después de la primera versión: tabla, columna y tipo en
/// cada motor.
const COLUMNAS_NUEVAS: [(&str, &str, &str, &str); 7] = [
    ("usuarios", "ia_habilitada", "INTEGER NOT NULL DEFAULT 0", "TINYINT(1) NOT NULL DEFAULT 0"),
    ("usuarios", "motivacion_ia", "INTEGER NOT NULL DEFAULT 0", "TINYINT(1) NOT NULL DEFAULT 0"),
    ("usuarios", "dictado_detallado", "INTEGER NOT NULL DEFAULT 0", "TINYINT(1) NOT NULL DEFAULT 0"),
    ("usuarios", "licencia", "TEXT", "VARCHAR(64) NULL"),
    (
        "lecciones",
        "creada_por",
        "INTEGER REFERENCES usuarios(id) ON DELETE CASCADE",
        "INT NULL, ADD FOREIGN KEY (creada_por) REFERENCES usuarios(id) ON DELETE CASCADE",
    ),
    ("lecciones", "instrucciones", "TEXT", "TEXT"),
    ("lecciones", "efimera", "INTEGER NOT NULL DEFAULT 0", "TINYINT(1) NOT NULL DEFAULT 0"),
];

impl BaseDatos {
    pub fn abrir(opciones: Opciones) -> Resultado<BaseDatos> {
        migrar_carpeta_antigua();
        Self::abrir_con_config(opciones, &leer_config("base_de_datos"))
    }

    pub fn abrir_con_config(opciones: Opciones, config: &Seccion) -> Resultado<BaseDatos> {
        let motor =
            resolver(opciones.motor.clone(), "MOTOR", config, "motor", "sqlite").trim().to_lowercase();
        match motor.as_str() {
            "sqlite" => Self::abrir_sqlite(opciones, config),
            "mariadb" => Self::abrir_mariadb(opciones, config),
            otro => Err(Error::BaseDatos(format!(
                "Motor de base de datos desconocido: «{otro}». Use 'sqlite' (uso personal) o 'mariadb' (uso \
                 institucional)."
            ))),
        }
    }

    // --- SQLite (uso personal) ---------------------------------------------

    fn abrir_sqlite(opciones: Opciones, config: &Seccion) -> Resultado<BaseDatos> {
        let por_defecto = carpeta_datos().join("datos.db");
        let mut ruta = opciones
            .ruta
            .or_else(|| variable("RUTA").map(PathBuf::from))
            .or_else(|| config.get("ruta").filter(|r| !r.is_empty()).map(PathBuf::from))
            .unwrap_or_else(|| por_defecto.clone());
        let antigua = carpeta_antigua().join("datos.db");
        if ruta == por_defecto && !ruta.exists() && antigua.exists() {
            // La carpeta antigua no se pudo renombrar: se sigue usando.
            ruta = antigua;
        }
        let no_abre = |e: String| {
            Error::BaseDatos(format!("No se pudo abrir la base de datos SQLite en {}: {e}", ruta.display()))
        };
        if let Some(carpeta) = ruta.parent() {
            std::fs::create_dir_all(carpeta).map_err(|e| no_abre(e.to_string()))?;
        }
        let con = rusqlite::Connection::open(&ruta).map_err(|e| no_abre(e.to_string()))?;
        let bd = BaseDatos { conexion: Conexion::sqlite(con), motor: Motor::Sqlite, nombre: String::new() };
        // Abrir no lee el archivo: uno dañado falla aquí.
        bd.preparar_sqlite().map_err(|e| {
            Error::BaseDatos(format!("La base de datos SQLite de {} está dañada o no es válida: {e}", ruta.display()))
        })?;
        Ok(bd)
    }

    fn preparar_sqlite(&self) -> Resultado<()> {
        self.conexion.ejecutar("PRAGMA foreign_keys = ON", &[])?;
        self.conexion.transaccion(|| self.conexion.ejecutar_guion(ESQUEMA_SQLITE))?;
        self.anadir_columnas()?;
        self.eliminar_modo_sqlite()
    }

    /// Quita la columna `modo` de bases creadas cuando existía el modo niños.
    ///
    /// La columna tenía una restricción CHECK, así que no se puede soltar con
    /// ALTER TABLE DROP COLUMN: cada tabla se reconstruye con el esquema
    /// actual copiando las columnas comunes. Las lecciones infantiles del
    /// sistema se eliminan; las creadas por profesores se conservan.
    fn eliminar_modo_sqlite(&self) -> Resultado<()> {
        let con = &self.conexion;
        for tabla in ["usuarios", "lecciones", "sesiones"] {
            if !self.columnas(tabla)?.contains("modo") {
                continue;
            }
            if tabla == "lecciones" {
                con.ejecutar("DELETE FROM lecciones WHERE modo = 'ninos' AND creada_por IS NULL", &[])?;
            }
            let nueva = format!("{tabla}__nueva");
            let ddl = ESQUEMA_SQLITE
                .split(';')
                .find(|s| s.contains(&format!("EXISTS {tabla} (")))
                .expect("la tabla está en el esquema")
                .replacen(&format!("IF NOT EXISTS {tabla}"), &nueva, 1);
            con.ejecutar("PRAGMA foreign_keys = OFF", &[])?;
            let resultado = con.transaccion(|| {
                con.ejecutar(&format!("DROP TABLE IF EXISTS {nueva}"), &[])?;
                con.ejecutar(&ddl, &[])?;
                let comunes = self
                    .columnas(tabla)?
                    .intersection(&self.columnas(&nueva)?)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ");
                con.ejecutar(&format!("INSERT INTO {nueva} ({comunes}) SELECT {comunes} FROM {tabla}"), &[])?;
                con.ejecutar(&format!("DROP TABLE {tabla}"), &[])?;
                con.ejecutar(&format!("ALTER TABLE {nueva} RENAME TO {tabla}"), &[])?;
                Ok(())
            });
            con.ejecutar("PRAGMA foreign_keys = ON", &[])?;
            resultado?;
        }
        Ok(())
    }

    // --- MariaDB (uso institucional) ---------------------------------------

    fn abrir_mariadb(opciones: Opciones, config: &Seccion) -> Resultado<BaseDatos> {
        let nombre = resolver(opciones.nombre, "NOMBRE", config, "nombre", "casimiro").replace('`', "");
        let host = resolver(opciones.host, "HOST", config, "host", "127.0.0.1");
        let puerto = puerto_valido(&resolver(opciones.puerto, "PUERTO", config, "puerto", "3306"))?;
        let usuario = resolver(opciones.usuario, "USUARIO", config, "usuario", "casimiro");
        // Una contraseña vacía indicada a propósito es válida.
        let contrasena = opciones
            .contrasena
            .or_else(|| variable("CONTRASENA"))
            .or_else(|| config.get("contrasena").cloned())
            .unwrap_or_else(|| "casimiro".into());
        let base = mysql::OptsBuilder::new()
            .ip_or_hostname(Some(host.clone()))
            .tcp_port(puerto)
            .user(Some(usuario.clone()))
            .pass(Some(contrasena))
            .prefer_socket(false)
            .tcp_connect_timeout(Some(std::time::Duration::from_secs(10)));
        let conectar = || -> Resultado<Conexion> {
            // Sin permiso para crear bases, la base debe existir ya: lo
            // confirmará la conexión siguiente.
            let inicial = Conexion::mariadb(base.clone().into())?;
            let _ = inicial.ejecutar(
                &format!(
                    "CREATE DATABASE IF NOT EXISTS `{nombre}` CHARACTER SET utf8mb4 COLLATE utf8mb4_spanish_ci"
                ),
                &[],
            );
            Conexion::mariadb(base.clone().db_name(Some(nombre.clone())).into())
        };
        let conexion = conectar().map_err(|e| {
            Error::BaseDatos(format!(
                "No se pudo conectar con el servidor MariaDB en {host}:{puerto} (usuario {usuario}, base {nombre}): \
                 {e}. Compruebe que el servidor está en marcha y que los datos de conexión del archivo config.ini (o \
                 de las variables de entorno CASIMIRO_BD_*) son correctos."
            ))
        })?;
        let bd = BaseDatos { conexion, motor: Motor::Mariadb, nombre };
        bd.preparar_mariadb().map_err(|e| {
            Error::BaseDatos(format!(
                "No se pudo preparar la base {} en MariaDB: {e}. Compruebe que el usuario tiene permiso para crear \
                 tablas o pida al administrador que las cree.",
                bd.nombre
            ))
        })?;
        let origen = opciones.importar_de.unwrap_or_else(|| {
            let actual = carpeta_datos().join("datos.db");
            if actual.exists() { actual } else { carpeta_antigua().join("datos.db") }
        });
        bd.importar_sqlite(&origen);
        Ok(bd)
    }

    fn preparar_mariadb(&self) -> Resultado<()> {
        // Con el esquema completo no se ejecuta DDL: así la aplicación puede
        // usar un usuario con solo SELECT, INSERT, UPDATE y DELETE (CREATE
        // TABLE IF NOT EXISTS exige el permiso CREATE aunque la tabla exista).
        let existentes: HashSet<String> = self
            .conexion
            .consultar(
                "SELECT TABLE_NAME AS t FROM information_schema.tables WHERE table_schema = ?",
                valores![&self.nombre],
            )?
            .iter()
            .map(|f| f.texto("t"))
            .collect();
        if TABLAS.iter().any(|t| !existentes.contains(*t)) {
            self.conexion.ejecutar_guion(ESQUEMA_MARIADB)?;
        }
        self.anadir_columnas()?;
        // MariaDB suelta con la columna las restricciones CHECK que solo la
        // referencian a ella, así que aquí no hace falta reconstruir tablas.
        for tabla in ["usuarios", "lecciones", "sesiones"] {
            if self.columnas(tabla)?.contains("modo") {
                if tabla == "lecciones" {
                    self.conexion
                        .ejecutar("DELETE FROM lecciones WHERE modo = 'ninos' AND creada_por IS NULL", &[])?;
                }
                self.conexion.ejecutar(&format!("ALTER TABLE {tabla} DROP COLUMN modo"), &[])?;
            }
        }
        Ok(())
    }

    /// Copia una sola vez los datos de la base SQLite personal a MariaDB.
    ///
    /// Solo actúa si la base MariaDB está recién creada (sin usuarios ni
    /// lecciones) y el archivo existe. Todo va en una transacción: si algo
    /// falla, la base queda vacía y la aplicación arranca como una
    /// instalación nueva.
    fn importar_sqlite(&self, ruta: &Path) {
        if !ruta.exists() {
            return;
        }
        let vacia = |t: &str| {
            self.conexion
                .consultar_una(&format!("SELECT COUNT(*) AS c FROM {t}"), &[])
                .ok()
                .flatten()
                .is_some_and(|f| f.entero("c") == 0)
        };
        if !vacia("usuarios") || !vacia("lecciones") {
            return;
        }
        let abierta = rusqlite::Connection::open_with_flags(ruta, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY);
        let Ok(vieja) = abierta else { return };
        let vieja = Conexion::sqlite(vieja);
        let resultado = self.conexion.transaccion(|| self.copiar_desde(&vieja));
        let _ = self.conexion.ejecutar("SET FOREIGN_KEY_CHECKS = 1", &[]);
        if let Err(e) = resultado {
            eprintln!(
                "Aviso: no se pudieron importar los datos de {} a MariaDB ({e}). La aplicación arranca con la base \
                 vacía.",
                ruta.display()
            );
        }
    }

    fn copiar_desde(&self, vieja: &Conexion) -> Resultado<()> {
        // Los identificadores se conservan para no romper las referencias; el
        // orden no importa con las claves foráneas desactivadas (es una
        // variable de la sesión).
        self.conexion.ejecutar("SET FOREIGN_KEY_CHECKS = 0", &[])?;
        let columnas_lecciones = columnas_sqlite(vieja, "lecciones").unwrap_or_default();
        // Lecciones infantiles del sistema de una base que nunca se migró: se
        // descartan junto con las filas que las referencian, que con las
        // claves foráneas desactivadas quedarían huérfanas.
        let mut descartadas = HashSet::new();
        if columnas_lecciones.contains("modo") {
            let condicion = if columnas_lecciones.contains("creada_por") { " AND creada_por IS NULL" } else { "" };
            descartadas = vieja
                .consultar(&format!("SELECT id FROM lecciones WHERE modo = 'ninos'{condicion}"), &[])
                .unwrap_or_default()
                .iter()
                .map(|f| f.entero("id"))
                .collect();
        }
        for tabla in TABLAS {
            // Una base antigua puede no tener todas las tablas.
            let Ok(filas) = vieja.consultar(&format!("SELECT * FROM {tabla}"), &[]) else { continue };
            let campo = if tabla == "lecciones" { "id" } else { "leccion_id" };
            let descartar = |f: &Fila| f.entero_opcional(campo).is_some_and(|id| descartadas.contains(&id));
            let admitidas = self.columnas(tabla)?;
            for fila in filas.iter().filter(|f| !descartar(f)) {
                let columnas: Vec<&String> = fila.columnas().iter().filter(|c| admitidas.contains(*c)).collect();
                let valores: Vec<Valor> = columnas
                    .iter()
                    .map(|c| match (c.as_str(), fila.obtener(c)) {
                        // SQLite guarda estas fechas en UTC y MariaDB en la
                        // hora local del servidor.
                        ("fecha" | "fecha_creacion" | "fecha_obtenido", Valor::Texto(t)) => {
                            utc_a_local(t).map_or_else(|| Valor::Texto(t.clone()), Valor::Fecha)
                        }
                        (_, v) => v.clone(),
                    })
                    .collect();
                let nombres = columnas.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(", ");
                let marcas = vec!["?"; valores.len()].join(", ");
                self.conexion.ejecutar(&format!("INSERT INTO {tabla} ({nombres}) VALUES ({marcas})"), &valores)?;
            }
        }
        if !columnas_lecciones.contains("efimera") {
            self.conexion.ejecutar(MARCAR_EFIMERAS, &[])?;
        }
        Ok(())
    }

    // --- común --------------------------------------------------------------

    /// Adapta bases creadas con esquemas previos.
    fn anadir_columnas(&self) -> Resultado<()> {
        for (tabla, columna, sqlite, mariadb) in COLUMNAS_NUEVAS {
            if self.columnas(tabla)?.contains(columna) {
                continue;
            }
            let tipo = if self.motor == Motor::Sqlite { sqlite } else { mariadb };
            self.conexion.transaccion(|| {
                self.conexion.ejecutar(&format!("ALTER TABLE {tabla} ADD COLUMN {columna} {tipo}"), &[])?;
                if columna == "efimera" {
                    self.conexion.ejecutar(MARCAR_EFIMERAS, &[])?;
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    /// Columnas de una tabla; vacío si no existe.
    pub fn columnas(&self, tabla: &str) -> Resultado<BTreeSet<String>> {
        match self.motor {
            Motor::Sqlite => columnas_sqlite(&self.conexion, tabla),
            Motor::Mariadb => Ok(self
                .conexion
                .consultar(
                    "SELECT COLUMN_NAME AS c FROM information_schema.columns WHERE table_schema = ? AND table_name = ?",
                    valores![&self.nombre, tabla],
                )?
                .iter()
                .map(|f| f.texto("c"))
                .collect()),
        }
    }
}

fn resolver(indicado: Option<String>, sufijo: &str, config: &Seccion, clave: &str, por_defecto: &str) -> String {
    indicado
        .filter(|v| !v.is_empty())
        .or_else(|| variable(sufijo))
        .or_else(|| config.get(clave).filter(|v| !v.is_empty()).cloned())
        .unwrap_or_else(|| por_defecto.into())
}

fn columnas_sqlite(con: &Conexion, tabla: &str) -> Resultado<BTreeSet<String>> {
    Ok(con.consultar(&format!("PRAGMA table_info({tabla})"), &[])?.iter().map(|f| f.texto("name")).collect())
}

/// Interpreta una fecha UTC de SQLite y la pasa a la hora local. Devuelve
/// `None` si el texto no es una fecha.
pub fn utc_a_local(texto: &str) -> Option<NaiveDateTime> {
    let texto = texto.trim();
    if let Ok(f) = DateTime::parse_from_rfc3339(texto) {
        return Some(f.with_timezone(&Local).naive_local());
    }
    ["%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M"]
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(texto, f).ok())
        .or_else(|| NaiveDate::parse_from_str(texto, "%Y-%m-%d").ok()?.and_hms_opt(0, 0, 0))
        .map(|f| Utc.from_utc_datetime(&f).with_timezone(&Local).naive_local())
}
