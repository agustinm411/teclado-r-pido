//! Usuarios: profesor, alumno y autónomo.

use std::sync::Arc;

use super::base_datos::BaseDatos;
use super::conexion::Fila;
use crate::error::{Error, Resultado};
use crate::servicios::seguridad;
use crate::valores;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoUsuario {
    Profesor,
    Alumno,
    Autonomo,
}

impl TipoUsuario {
    /// Valor guardado en la base de datos.
    pub fn clave(self) -> &'static str {
        match self {
            TipoUsuario::Profesor => "profesor",
            TipoUsuario::Alumno => "alumno",
            TipoUsuario::Autonomo => "autonomo",
        }
    }
    fn de_clave(clave: &str) -> Self {
        match clave {
            "profesor" => TipoUsuario::Profesor,
            "autonomo" => TipoUsuario::Autonomo,
            _ => TipoUsuario::Alumno,
        }
    }
    /// Profesores y autónomos poseen licencia de IA propia.
    pub fn tiene_licencia(self) -> bool {
        self != TipoUsuario::Alumno
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Usuario {
    pub id: i64,
    pub nombre: String,
    pub tipo: TipoUsuario,
    pub profesor_id: Option<i64>,
    pub ia_habilitada: bool,
    pub motivacion_ia: bool,
    pub dictado_detallado: bool,
    /// Licencia de Relieve (IA). La tienen profesores y autónomos; los
    /// alumnos usan la de su profesor (ver [`ModeloUsuarios::licencia_de`]).
    pub licencia: Option<String>,
}

#[derive(Clone)]
pub struct ModeloUsuarios {
    bd: Arc<BaseDatos>,
}

fn de_fila(f: &Fila) -> Usuario {
    Usuario {
        id: f.entero("id"),
        nombre: f.texto("nombre"),
        tipo: TipoUsuario::de_clave(&f.texto("tipo")),
        profesor_id: f.entero_opcional("profesor_id"),
        ia_habilitada: f.logico("ia_habilitada"),
        motivacion_ia: f.logico("motivacion_ia"),
        dictado_detallado: f.logico("dictado_detallado"),
        licencia: f.texto_opcional("licencia").filter(|l| !l.is_empty()),
    }
}

/// Las licencias se guardan sin espacios y en mayúsculas.
pub fn normalizar_licencia(licencia: &str) -> String {
    licencia.split_whitespace().collect::<String>().to_uppercase()
}

impl ModeloUsuarios {
    pub fn nuevo(bd: Arc<BaseDatos>) -> Self {
        ModeloUsuarios { bd }
    }

    pub fn crear(
        &self,
        nombre: &str,
        contrasena: &str,
        tipo: TipoUsuario,
        profesor_id: Option<i64>,
    ) -> Resultado<Usuario> {
        let salt = seguridad::generar_salt();
        let hash = seguridad::hash_contrasena(contrasena, &salt);
        let cambio = self.bd.conexion.ejecutar(
            "INSERT INTO usuarios (nombre, hash_contrasena, salt, tipo, profesor_id) VALUES (?, ?, ?, ?, ?)",
            valores![nombre, hash, salt, tipo.clave(), profesor_id],
        )?;
        self.buscar_por_id(cambio.ultimo_id)?
            .ok_or_else(|| Error::BaseDatos("No se pudo leer el usuario recién creado.".into()))
    }

    pub fn buscar_por_id(&self, id: i64) -> Resultado<Option<Usuario>> {
        let fila = self.bd.conexion.consultar_una("SELECT * FROM usuarios WHERE id = ?", valores![id])?;
        Ok(fila.as_ref().map(de_fila))
    }

    fn fila_por_nombre(&self, nombre: &str) -> Resultado<Option<Fila>> {
        self.bd.conexion.consultar_una("SELECT * FROM usuarios WHERE nombre = ?", valores![nombre])
    }

    pub fn buscar_por_nombre(&self, nombre: &str) -> Resultado<Option<Usuario>> {
        Ok(self.fila_por_nombre(nombre)?.as_ref().map(de_fila))
    }

    pub fn autenticar(&self, nombre: &str, contrasena: &str) -> Resultado<Option<Usuario>> {
        let Some(fila) = self.fila_por_nombre(nombre)? else { return Ok(None) };
        let hash = fila.texto("hash_contrasena");
        if !seguridad::verificar(contrasena, &fila.texto("salt"), &hash) {
            return Ok(None);
        }
        if !seguridad::es_hash_actual(&hash) {
            // Hash de una versión anterior: se rehace con el formato vigente.
            // Si no se puede escribir (base de solo lectura, sin permiso
            // UPDATE), el inicio de sesión sigue adelante igualmente.
            if let Err(e) = self.restablecer_contrasena(fila.entero("id"), contrasena) {
                eprintln!("Aviso: no se pudo actualizar el hash de la contraseña de {nombre}: {e}");
            }
        }
        Ok(Some(de_fila(&fila)))
    }

    pub fn existe_profesor(&self) -> Resultado<bool> {
        let fila =
            self.bd.conexion.consultar_una("SELECT 1 AS uno FROM usuarios WHERE tipo = 'profesor' LIMIT 1", &[])?;
        Ok(fila.is_some())
    }

    pub fn listar_alumnos(&self, profesor_id: i64) -> Resultado<Vec<Usuario>> {
        let filas = self
            .bd
            .conexion
            .consultar("SELECT * FROM usuarios WHERE profesor_id = ? ORDER BY nombre", valores![profesor_id])?;
        Ok(filas.iter().map(de_fila).collect())
    }

    pub fn restablecer_contrasena(&self, id: i64, nueva: &str) -> Resultado<()> {
        let salt = seguridad::generar_salt();
        let hash = seguridad::hash_contrasena(nueva, &salt);
        self.bd
            .conexion
            .ejecutar("UPDATE usuarios SET hash_contrasena = ?, salt = ? WHERE id = ?", valores![hash, salt, id])?;
        Ok(())
    }

    /// Crea un código de recuperación nuevo, que anula el anterior. Solo se
    /// guarda su hash: hay que mostrárselo ahora al usuario.
    pub fn nuevo_codigo_recuperacion(&self, id: i64) -> Resultado<String> {
        let codigo = seguridad::generar_codigo();
        let salt = seguridad::generar_salt();
        let hash = seguridad::hash_contrasena(&seguridad::normalizar_codigo(&codigo), &salt);
        self.bd
            .conexion
            .ejecutar("UPDATE usuarios SET recuperacion = ? WHERE id = ?", valores![format!("{salt} {hash}"), id])?;
        Ok(codigo)
    }

    /// Usuario al que corresponden el nombre y el código de recuperación.
    pub fn comprobar_codigo(&self, nombre: &str, codigo: &str) -> Resultado<Option<Usuario>> {
        let Some(fila) = self.fila_por_nombre(nombre)? else { return Ok(None) };
        let guardado = fila.texto_opcional("recuperacion").unwrap_or_default();
        let valido = guardado
            .split_once(' ')
            .is_some_and(|(salt, hash)| seguridad::verificar(&seguridad::normalizar_codigo(codigo), salt, hash));
        Ok(valido.then(|| de_fila(&fila)))
    }

    fn marcar(&self, id: i64, columna: &str, valor: bool) -> Resultado<()> {
        self.bd.conexion.ejecutar(&format!("UPDATE usuarios SET {columna} = ? WHERE id = ?"), valores![valor, id])?;
        Ok(())
    }

    pub fn establecer_ia(&self, id: i64, habilitada: bool) -> Resultado<()> {
        self.marcar(id, "ia_habilitada", habilitada)
    }

    pub fn establecer_motivacion(&self, id: i64, habilitada: bool) -> Resultado<()> {
        self.marcar(id, "motivacion_ia", habilitada)
    }

    pub fn establecer_dictado_detallado(&self, id: i64, habilitado: bool) -> Resultado<()> {
        self.marcar(id, "dictado_detallado", habilitado)
    }

    /// Guarda la licencia propia del usuario, o la quita si está vacía.
    pub fn establecer_licencia(&self, id: i64, licencia: &str) -> Resultado<()> {
        let licencia = Some(normalizar_licencia(licencia)).filter(|l| !l.is_empty());
        self.bd.conexion.ejecutar("UPDATE usuarios SET licencia = ? WHERE id = ?", valores![licencia, id])?;
        Ok(())
    }

    /// Licencia con la que el usuario usa la IA.
    ///
    /// Profesores y autónomos usan la suya; el alumno, la de su profesor (se
    /// lee de la base, por si el profesor la cambió en otro equipo).
    pub fn licencia_de(&self, usuario: &Usuario) -> Resultado<Option<String>> {
        if usuario.tipo != TipoUsuario::Alumno {
            return Ok(usuario.licencia.clone());
        }
        let Some(profesor) = usuario.profesor_id else { return Ok(None) };
        Ok(self.buscar_por_id(profesor)?.and_then(|p| p.licencia))
    }

    pub fn eliminar(&self, id: i64) -> Resultado<()> {
        self.bd.conexion.ejecutar("DELETE FROM usuarios WHERE id = ?", valores![id])?;
        Ok(())
    }
}
