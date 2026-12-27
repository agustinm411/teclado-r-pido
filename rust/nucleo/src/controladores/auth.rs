//! Autenticación y registro.

use crate::error::{Error, Resultado};
use crate::modelos::usuarios::{ModeloUsuarios, TipoUsuario, Usuario};
use crate::servicios::seguridad;

pub const MENSAJE_SIN_AUTONOMOS: &str = "En una instalación institucional no hay perfiles autónomos. Pide a tu \
                                         profesor que te cree una cuenta de alumno.";

#[derive(Clone)]
pub struct ControladorAuth {
    usuarios: ModeloUsuarios,
    permite_autonomos: bool,
}

impl ControladorAuth {
    /// `permite_autonomos` es falso en una instalación institucional
    /// (MariaDB): allí todos son profesores o alumnos de un profesor.
    pub fn nuevo(usuarios: ModeloUsuarios, permite_autonomos: bool) -> Self {
        ControladorAuth { usuarios, permite_autonomos }
    }

    pub fn permite_autonomos(&self) -> bool {
        self.permite_autonomos
    }

    pub fn iniciar_sesion(&self, nombre: &str, contrasena: &str) -> Resultado<Usuario> {
        let nombre = nombre.trim();
        if nombre.is_empty() || contrasena.is_empty() {
            return Err(Error::valor("Nombre y contraseña son obligatorios."));
        }
        let usuario = self
            .usuarios
            .autenticar(nombre, contrasena)?
            .ok_or_else(|| Error::valor("Credenciales incorrectas."))?;
        if usuario.tipo == TipoUsuario::Autonomo && !self.permite_autonomos {
            // Perfiles que llegaron, por ejemplo, al importar una base
            // personal: se conservan sus datos pero no pueden entrar.
            return Err(Error::permiso(MENSAJE_SIN_AUTONOMOS));
        }
        Ok(usuario)
    }

    pub fn crear_autonomo(&self, nombre: &str, contrasena: &str) -> Resultado<Usuario> {
        if !self.permite_autonomos {
            return Err(Error::permiso(MENSAJE_SIN_AUTONOMOS));
        }
        self.crear(nombre, contrasena, TipoUsuario::Autonomo, None)
    }

    /// La primera cuenta de profesor se crea libremente; las siguientes las
    /// debe autorizar un profesor existente con sus credenciales. Así un alumno
    /// no puede darse de alta como profesor.
    pub fn registro_profesor_requiere_autorizacion(&self) -> Resultado<bool> {
        self.usuarios.existe_profesor()
    }

    /// `autorizante` son el nombre y la contraseña de un profesor existente;
    /// es obligatorio cuando ya hay alguno registrado.
    pub fn crear_profesor(
        &self,
        nombre: &str,
        contrasena: &str,
        autorizante: Option<(&str, &str)>,
    ) -> Resultado<Usuario> {
        if self.registro_profesor_requiere_autorizacion()? {
            let (nombre_aut, contrasena_aut) = autorizante.ok_or_else(|| {
                Error::permiso(
                    "Para crear otra cuenta de profesor hace falta la autorización de un profesor existente.",
                )
            })?;
            let profesor = self.usuarios.autenticar(nombre_aut.trim(), contrasena_aut)?;
            if !profesor.is_some_and(|p| p.tipo == TipoUsuario::Profesor) {
                return Err(Error::permiso("Las credenciales del profesor autorizante no son correctas."));
            }
        }
        self.crear(nombre, contrasena, TipoUsuario::Profesor, None)
    }

    pub fn crear_alumno(&self, nombre: &str, contrasena: &str, profesor_id: i64) -> Resultado<Usuario> {
        self.crear(nombre, contrasena, TipoUsuario::Alumno, Some(profesor_id))
    }

    fn crear(
        &self,
        nombre: &str,
        contrasena: &str,
        tipo: TipoUsuario,
        profesor_id: Option<i64>,
    ) -> Resultado<Usuario> {
        let nombre = nombre.trim();
        if nombre.is_empty() {
            return Err(Error::valor("El nombre no puede estar vacío."));
        }
        if self.usuarios.buscar_por_nombre(nombre)?.is_some() {
            return Err(Error::valor("Ya existe un usuario con ese nombre."));
        }
        seguridad::validar_longitud(contrasena, tipo)?;
        self.usuarios.crear(nombre, contrasena, tipo, profesor_id)
    }
}
