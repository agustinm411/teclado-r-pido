//! Entorno compartido por las pruebas de integración.
//!
//! Por defecto usan SQLite. Con `CASIMIRO_PRUEBAS_MOTOR=mariadb` corren contra
//! un servidor MariaDB (127.0.0.1:3306, usuario y contraseña «casimiro», o lo
//! que digan las variables `CASIMIRO_BD_*`), con una base efímera por prueba.
#![allow(dead_code)]

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use casimiro_nucleo::controladores::alumno::ControladorAlumno;
use casimiro_nucleo::controladores::auth::ControladorAuth;
use casimiro_nucleo::controladores::practica::{ControladorPractica, OpcionesPractica, ServiciosPractica};
use casimiro_nucleo::controladores::profesor::ControladorProfesor;
use casimiro_nucleo::modelos::base_datos::{BaseDatos, Opciones};
use casimiro_nucleo::modelos::configuracion::{ConfiguracionAlumno, Criterios, ModeloConfiguracion};
use casimiro_nucleo::modelos::lecciones::{Leccion, ModeloLecciones, NuevaLeccion};
use casimiro_nucleo::modelos::sesiones::ModeloSesiones;
use casimiro_nucleo::modelos::usuarios::{ModeloUsuarios, Usuario};
use casimiro_nucleo::servicios::ia::{EjercicioGenerado, GeneradorIa};
use casimiro_nucleo::servicios::voz::{Ajustes, ServicioVoz};
use casimiro_nucleo::{Error, Resultado};

static CONTADOR: AtomicU32 = AtomicU32::new(0);

pub fn nombre_unico(prefijo: &str) -> String {
    format!("casimiro_test_{prefijo}_{}_{}", std::process::id(), CONTADOR.fetch_add(1, Ordering::Relaxed))
}

pub fn con_mariadb() -> bool {
    std::env::var("CASIMIRO_PRUEBAS_MOTOR").is_ok_and(|m| m == "mariadb")
}

/// Base MariaDB que se borra al terminar la prueba, aunque falle.
pub struct BaseEfimera(pub Arc<BaseDatos>, pub String);

impl Drop for BaseEfimera {
    fn drop(&mut self) {
        let _ = self.0.conexion.ejecutar(&format!("DROP DATABASE `{}`", self.1), &[]);
    }
}

pub fn abrir_mariadb(nombre: &str, importar_de: Option<std::path::PathBuf>) -> Arc<BaseDatos> {
    let opciones =
        Opciones { motor: Some("mariadb".into()), nombre: Some(nombre.into()), importar_de, ..Default::default() };
    Arc::new(BaseDatos::abrir_con_config(opciones, &Default::default()).unwrap())
}

pub fn abrir_sqlite(ruta: &std::path::Path) -> Resultado<Arc<BaseDatos>> {
    let opciones = Opciones { motor: Some("sqlite".into()), ruta: Some(ruta.into()), ..Default::default() };
    BaseDatos::abrir_con_config(opciones, &Default::default()).map(Arc::new)
}

pub struct Entorno {
    pub usuarios: ModeloUsuarios,
    pub lecciones: ModeloLecciones,
    pub sesiones: ModeloSesiones,
    pub config: ModeloConfiguracion,
    pub auth: ControladorAuth,
    pub voz: Arc<ServicioVoz>,
    pub bd: Arc<BaseDatos>,
    pub carpeta: tempfile::TempDir,
    _base: Option<BaseEfimera>,
}

impl Entorno {
    pub fn nuevo() -> Self {
        let carpeta = tempfile::tempdir().unwrap();
        let (bd, base) = if con_mariadb() {
            let nombre = nombre_unico("e");
            let bd = abrir_mariadb(&nombre, None);
            (bd.clone(), Some(BaseEfimera(bd, nombre)))
        } else {
            (abrir_sqlite(&carpeta.path().join("datos.db")).unwrap(), None)
        };
        let usuarios = ModeloUsuarios::nuevo(bd.clone());
        let lecciones = ModeloLecciones::nuevo(bd.clone());
        lecciones.inicializar().unwrap();
        Entorno {
            sesiones: ModeloSesiones::nuevo(bd.clone()),
            config: ModeloConfiguracion::nuevo(bd.clone()),
            auth: ControladorAuth::nuevo(usuarios.clone(), true),
            voz: Arc::new(ServicioVoz::muda(Ajustes::default())),
            usuarios,
            lecciones,
            bd,
            carpeta,
            _base: base,
        }
    }

    pub fn juan(&self) -> Usuario {
        self.auth.crear_profesor("juan", "claveprof", None).unwrap()
    }

    /// Segundo profesor, autorizado por juan.
    pub fn maria(&self) -> Usuario {
        self.auth.crear_profesor("maria", "claveprof", Some(("juan", "claveprof"))).unwrap()
    }

    pub fn profesor(&self, u: &Usuario, ia: Option<Arc<dyn GeneradorIa>>) -> ControladorProfesor {
        ControladorProfesor::nuevo(
            u.clone(),
            self.usuarios.clone(),
            self.config.clone(),
            self.sesiones.clone(),
            self.lecciones.clone(),
            self.auth.clone(),
            ia,
        )
        .unwrap()
    }

    pub fn alumno(&self, u: &Usuario, ia: Option<Arc<dyn GeneradorIa>>) -> ControladorAlumno {
        ControladorAlumno::nuevo(
            self.releer(u),
            self.usuarios.clone(),
            self.lecciones.clone(),
            self.config.clone(),
            self.sesiones.clone(),
            ia,
        )
    }

    pub fn releer(&self, u: &Usuario) -> Usuario {
        self.usuarios.buscar_por_id(u.id).unwrap().unwrap()
    }

    pub fn crear_leccion(&self, nombre: &str, contenido: &str, descripcion: &str) -> Leccion {
        self.lecciones.crear(ejercicio(1, nombre, contenido, descripcion)).unwrap()
    }

    pub fn practica(&self, leccion: &Leccion, usuario_id: i64, opciones: OpcionesPractica) -> ControladorPractica {
        self.practica_con_ia(leccion, usuario_id, opciones, None)
    }

    pub fn practica_con_ia(
        &self,
        leccion: &Leccion,
        usuario_id: i64,
        opciones: OpcionesPractica,
        ia: Option<Arc<dyn GeneradorIa>>,
    ) -> ControladorPractica {
        let servicios = ServiciosPractica {
            sesiones: self.sesiones.clone(),
            config: self.config.clone(),
            voz: self.voz.clone(),
            aplausos: Box::new(|| {}),
            ia,
        };
        ControladorPractica::iniciar(servicios, leccion.clone(), usuario_id, opciones)
    }

    pub fn config_de(&self, usuario: &Usuario, leccion: &Leccion) -> ConfiguracionAlumno {
        self.config.obtener_o_crear(usuario.id, leccion.id).unwrap()
    }

    pub fn ultimo_mensaje(&self) -> String {
        self.voz.historial().last().cloned().unwrap_or_default()
    }
}

pub fn ejercicio(nivel: i64, nombre: &str, contenido: &str, descripcion: &str) -> NuevaLeccion {
    NuevaLeccion {
        nivel,
        nombre: nombre.into(),
        contenido: contenido.into(),
        descripcion: descripcion.into(),
        ..Default::default()
    }
}

pub fn criterios(cambiar: impl FnOnce(&mut Criterios)) -> Criterios {
    let mut c = Criterios::default();
    cambiar(&mut c);
    c
}

pub fn teclear(practica: &mut ControladorPractica, texto: &str) {
    for tecla in texto.chars() {
        practica.procesar_tecla(tecla);
    }
}

pub fn es_permiso<T>(r: Resultado<T>) -> bool {
    matches!(r, Err(Error::Permiso(_)))
}

pub fn es_valor<T>(r: Resultado<T>) -> bool {
    matches!(r, Err(Error::Valor(_)))
}

/// Doble de prueba: simula el servicio de IA sin tocar la red.
pub struct IaFalsa {
    pub disponible: bool,
    pub texto: String,
    pub llamadas: Mutex<Vec<String>>,
}

impl IaFalsa {
    pub fn nueva(disponible: bool, texto: &str) -> Arc<Self> {
        Arc::new(IaFalsa { disponible, texto: texto.into(), llamadas: Mutex::default() })
    }
}

impl GeneradorIa for IaFalsa {
    fn motivo_no_disponible(&self) -> Option<String> {
        (!self.disponible).then(|| "Sin licencia.".into())
    }
    fn generar_ejercicio(&self, nivel: i64, tema: &str, instrucciones: &str) -> Resultado<EjercicioGenerado> {
        self.llamadas.lock().unwrap().push(format!("ejercicio|{nivel}|{tema}|{instrucciones}"));
        Ok(EjercicioGenerado { contenido: self.texto.clone(), explicacion: "Practicarás palabras cortas.".into() })
    }
    fn generar_motivacion(&self, nombre: &str, aprobada: bool) -> Resultado<String> {
        self.llamadas.lock().unwrap().push(format!("motivacion|{nombre}|{aprobada}"));
        Ok(format!("¡Muy bien, {nombre}! Sigue practicando."))
    }
}
