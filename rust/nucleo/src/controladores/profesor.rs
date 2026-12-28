//! Panel de profesor.

use std::sync::Arc;

use super::auth::ControladorAuth;
use super::ejercicios::GestionEjercicios;
use crate::error::{Error, Resultado};
use crate::modelos::configuracion::{CambiosConfiguracion, ConfiguracionAlumno, ModeloConfiguracion};
use crate::modelos::lecciones::{Leccion, ModeloLecciones};
use crate::modelos::sesiones::{ModeloSesiones, Sesion};
use crate::modelos::usuarios::{ModeloUsuarios, TipoUsuario, Usuario};
use crate::servicios::ia::GeneradorIa;
use crate::servicios::seguridad;

pub struct ControladorProfesor {
    profesor: Usuario,
    usuarios: ModeloUsuarios,
    config: ModeloConfiguracion,
    sesiones: ModeloSesiones,
    lecciones: ModeloLecciones,
    auth: ControladorAuth,
    ia: Option<Arc<dyn GeneradorIa>>,
}

impl GestionEjercicios for ControladorProfesor {
    fn propietario(&self) -> Usuario {
        self.profesor.clone()
    }
    fn lecciones(&self) -> &ModeloLecciones {
        &self.lecciones
    }
    fn servicio_ia(&self) -> Option<&Arc<dyn GeneradorIa>> {
        self.ia.as_ref()
    }
}

impl ControladorProfesor {
    pub fn nuevo(
        profesor: Usuario,
        usuarios: ModeloUsuarios,
        config: ModeloConfiguracion,
        sesiones: ModeloSesiones,
        lecciones: ModeloLecciones,
        auth: ControladorAuth,
        ia: Option<Arc<dyn GeneradorIa>>,
    ) -> Resultado<Self> {
        if profesor.tipo != TipoUsuario::Profesor {
            return Err(Error::valor("El usuario no es profesor."));
        }
        Ok(ControladorProfesor { profesor, usuarios, config, sesiones, lecciones, auth, ia })
    }

    pub fn profesor(&self) -> &Usuario {
        &self.profesor
    }

    pub fn listar_mis_alumnos(&self) -> Resultado<Vec<Usuario>> {
        self.usuarios.listar_alumnos(self.profesor.id)
    }

    /// El alumno empieza en `nivel_inicial`: las lecciones de niveles
    /// inferiores quedan deshabilitadas (se pueden volver a habilitar desde
    /// «Lecciones habilitadas»).
    pub fn crear_alumno(&self, nombre: &str, contrasena: &str, nivel_inicial: i64) -> Resultado<Usuario> {
        let alumno = self.auth.crear_alumno(nombre, contrasena, self.profesor.id)?;
        self.config.transaccion(|| {
            for leccion in self.lecciones.listar_todas(Some(self.profesor.id))? {
                let cambios = CambiosConfiguracion {
                    nivel_actual: Some(nivel_inicial),
                    habilitada: Some(leccion.nivel >= nivel_inicial),
                    ..Default::default()
                };
                self.config.actualizar(alumno.id, leccion.id, cambios)?;
            }
            Ok(())
        })?;
        Ok(alumno)
    }

    fn verificar_alumno(&self, id: i64) -> Resultado<Usuario> {
        self.usuarios
            .buscar_por_id(id)?
            .filter(|a| a.profesor_id == Some(self.profesor.id))
            .ok_or_else(|| Error::permiso("Ese alumno no te pertenece."))
    }

    pub fn restablecer_contrasena(&self, alumno_id: i64, nueva: &str) -> Resultado<()> {
        let alumno = self.verificar_alumno(alumno_id)?;
        seguridad::validar_longitud(nueva, alumno.tipo)?;
        self.usuarios.restablecer_contrasena(alumno_id, nueva)
    }

    /// Cambia criterios, habilitación o avance automático de una lección.
    pub fn cambiar_criterios(
        &self,
        alumno_id: i64,
        leccion_id: i64,
        cambios: CambiosConfiguracion,
    ) -> Resultado<()> {
        self.verificar_alumno(alumno_id)?;
        cambios.criterios.map_or(Ok(()), |c| c.validar())?;
        self.config.actualizar(alumno_id, leccion_id, cambios)
    }

    /// Aplica los mismos cambios a todas las lecciones del alumno.
    pub fn cambiar_criterios_todas(&self, alumno_id: i64, cambios: CambiosConfiguracion) -> Resultado<()> {
        self.config.transaccion(|| {
            for leccion in self.lecciones.listar_todas(Some(self.profesor.id))? {
                self.cambiar_criterios(alumno_id, leccion.id, cambios)?;
            }
            Ok(())
        })
    }

    pub fn bloquear_leccion(&self, alumno_id: i64, leccion_id: i64, bloquear: bool) -> Resultado<()> {
        let cambios = CambiosConfiguracion { habilitada: Some(!bloquear), ..Default::default() };
        self.cambiar_criterios(alumno_id, leccion_id, cambios)
    }

    pub fn eliminar_alumno(&self, alumno_id: i64) -> Resultado<()> {
        self.verificar_alumno(alumno_id)?;
        self.usuarios.eliminar(alumno_id)
    }

    pub fn lecciones_con_config(&self, alumno_id: i64) -> Resultado<Vec<(Leccion, ConfiguracionAlumno)>> {
        self.verificar_alumno(alumno_id)?;
        self.lecciones
            .listar_todas(Some(self.profesor.id))?
            .into_iter()
            .map(|l| self.config.obtener_o_crear(alumno_id, l.id).map(|c| (l, c)))
            .collect()
    }

    pub fn historial_alumno(&self, alumno_id: i64) -> Resultado<Vec<Sesion>> {
        self.verificar_alumno(alumno_id)?;
        self.sesiones.historial(alumno_id, 50)
    }

    pub fn habilitar_ia_alumno(&self, alumno_id: i64, habilitar: bool) -> Resultado<()> {
        self.verificar_alumno(alumno_id)?;
        self.usuarios.establecer_ia(alumno_id, habilitar)
    }

    /// Mensajes motivacionales con IA al terminar cada práctica.
    pub fn habilitar_motivacion_alumno(&self, alumno_id: i64, habilitar: bool) -> Resultado<()> {
        self.verificar_alumno(alumno_id)?;
        self.usuarios.establecer_motivacion(alumno_id, habilitar)
    }

    /// Dictado detallado: la voz nombra mayúsculas, tildes, signos y saltos de
    /// línea.
    pub fn habilitar_dictado_detallado_alumno(&self, alumno_id: i64, habilitar: bool) -> Resultado<()> {
        self.verificar_alumno(alumno_id)?;
        self.usuarios.establecer_dictado_detallado(alumno_id, habilitar)
    }
}
