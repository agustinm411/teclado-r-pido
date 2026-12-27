//! Panel de alumno y del usuario autónomo.
//!
//! El autónomo es su propio profesor: además de practicar gestiona sus
//! ejercicios, sus criterios de aprobación, las lecciones habilitadas y sus
//! opciones de IA y voz. Al alumno todo eso se lo fija su profesor, y cualquier
//! intento de cambiarlo devuelve un error de permiso.

use std::sync::Arc;

use parking_lot::RwLock;

use super::ejercicios::GestionEjercicios;
use crate::error::{Error, Resultado};
use crate::modelos::configuracion::{CambiosConfiguracion, ConfiguracionAlumno, Criterios, ModeloConfiguracion};
use crate::modelos::lecciones::{Leccion, ModeloLecciones, NuevaLeccion};
use crate::modelos::sesiones::{ModeloSesiones, Sesion};
use crate::modelos::usuarios::{ModeloUsuarios, TipoUsuario, Usuario};
use crate::servicios::ia::GeneradorIa;

pub struct ControladorAlumno {
    usuario: RwLock<Usuario>,
    usuarios: ModeloUsuarios,
    lecciones: ModeloLecciones,
    config: ModeloConfiguracion,
    sesiones: ModeloSesiones,
    ia: Option<Arc<dyn GeneradorIa>>,
}

impl GestionEjercicios for ControladorAlumno {
    fn propietario(&self) -> Usuario {
        self.usuario()
    }
    fn lecciones(&self) -> &ModeloLecciones {
        &self.lecciones
    }
    fn servicio_ia(&self) -> Option<&Arc<dyn GeneradorIa>> {
        self.ia.as_ref()
    }
}

impl ControladorAlumno {
    pub fn nuevo(
        usuario: Usuario,
        usuarios: ModeloUsuarios,
        lecciones: ModeloLecciones,
        config: ModeloConfiguracion,
        sesiones: ModeloSesiones,
        ia: Option<Arc<dyn GeneradorIa>>,
    ) -> Self {
        ControladorAlumno { usuario: RwLock::new(usuario), usuarios, lecciones, config, sesiones, ia }
    }

    pub fn usuario(&self) -> Usuario {
        self.usuario.read().clone()
    }

    fn id(&self) -> i64 {
        self.usuario.read().id
    }

    pub fn es_autonomo(&self) -> bool {
        self.usuario.read().tipo == TipoUsuario::Autonomo
    }

    fn exigir_autonomo(&self, mensaje: &str) -> Resultado<()> {
        if self.es_autonomo() { Ok(()) } else { Err(Error::permiso(mensaje)) }
    }

    /// Autor cuyos ejercicios ve el usuario, además de los del sistema: el
    /// alumno, los de su profesor; el autónomo, los suyos.
    pub fn autor_visible(&self) -> Option<i64> {
        let usuario = self.usuario.read();
        if usuario.tipo == TipoUsuario::Alumno { usuario.profesor_id } else { Some(usuario.id) }
    }

    fn lecciones_visibles(&self) -> Resultado<Vec<Leccion>> {
        self.lecciones.listar_todas(self.autor_visible())
    }

    fn con_config(&self) -> Resultado<Vec<(Leccion, ConfiguracionAlumno)>> {
        let id = self.id();
        self.lecciones_visibles()?
            .into_iter()
            .map(|l| self.config.obtener_o_crear(id, l.id).map(|c| (l, c)))
            .collect()
    }

    /// Lecciones habilitadas, las que se pueden practicar.
    pub fn lecciones_disponibles(&self) -> Resultado<Vec<Leccion>> {
        Ok(self.con_config()?.into_iter().filter(|(_, c)| c.habilitada).map(|(l, _)| l).collect())
    }

    /// Todas las lecciones del autónomo con su configuración, habilitadas o no.
    pub fn lecciones_con_config(&self) -> Resultado<Vec<(Leccion, ConfiguracionAlumno)>> {
        self.exigir_autonomo("La configuración la define tu profesor.")?;
        self.con_config()
    }

    pub fn configuracion_de(&self, leccion_id: i64) -> Resultado<ConfiguracionAlumno> {
        self.config.obtener_o_crear(self.id(), leccion_id)
    }

    /// Lección que se habilita al superar la indicada, según el orden de la
    /// lista.
    pub fn siguiente_leccion(&self, leccion_id: i64) -> Resultado<Option<Leccion>> {
        self.lecciones.siguiente(leccion_id, self.autor_visible())
    }

    /// Modifica los criterios de aprobación propios y, si se indica, el avance
    /// automático (solo autónomos).
    pub fn cambiar_mis_criterios(
        &self,
        leccion_id: i64,
        criterios: Criterios,
        avance_automatico: Option<bool>,
    ) -> Resultado<()> {
        self.exigir_autonomo("Los criterios de aprobación los define tu profesor.")?;
        criterios.validar()?;
        let cambios = CambiosConfiguracion { criterios: Some(criterios), avance_automatico, ..Default::default() };
        self.config.actualizar(self.id(), leccion_id, cambios)
    }

    /// Aplica los mismos criterios a todas las lecciones.
    pub fn cambiar_mis_criterios_todas(&self, criterios: Criterios, avance_automatico: Option<bool>) -> Resultado<()> {
        self.exigir_autonomo("Los criterios de aprobación los define tu profesor.")?;
        self.config.transaccion(|| {
            for leccion in self.lecciones_visibles()? {
                self.cambiar_mis_criterios(leccion.id, criterios, avance_automatico)?;
            }
            Ok(())
        })
    }

    /// Habilita o deshabilita una lección propia (solo autónomos).
    pub fn habilitar_mi_leccion(&self, leccion_id: i64, habilitar: bool) -> Resultado<()> {
        self.exigir_autonomo("Las lecciones habilitadas las define tu profesor.")?;
        if !self.lecciones_visibles()?.iter().any(|l| l.id == leccion_id) {
            return Err(Error::valor("Esa lección no está en tu lista."));
        }
        let cambios = CambiosConfiguracion { habilitada: Some(habilitar), ..Default::default() };
        self.config.actualizar(self.id(), leccion_id, cambios)
    }

    /// Mensajes motivacionales con IA al terminar cada práctica.
    pub fn cambiar_mi_motivacion(&self, activar: bool) -> Resultado<()> {
        self.exigir_autonomo("Estas opciones las define tu profesor.")?;
        self.usuarios.establecer_motivacion(self.id(), activar)?;
        self.usuario.write().motivacion_ia = activar;
        Ok(())
    }

    /// La voz nombra mayúsculas, tildes, signos y saltos de línea.
    pub fn cambiar_mi_dictado_detallado(&self, activar: bool) -> Resultado<()> {
        self.exigir_autonomo("Estas opciones las define tu profesor.")?;
        self.usuarios.establecer_dictado_detallado(self.id(), activar)?;
        self.usuario.write().dictado_detallado = activar;
        Ok(())
    }

    pub fn historial(&self) -> Resultado<Vec<Sesion>> {
        self.sesiones.historial(self.id(), 50)
    }

    pub fn leccion(&self, id: i64) -> Resultado<Option<Leccion>> {
        self.lecciones.buscar(id)
    }

    // --- inteligencia artificial ---------------------------------------------

    /// Los autónomos siempre pueden; los alumnos, si el profesor lo habilitó.
    pub fn puede_usar_ia(&self) -> bool {
        self.ia_disponible() && (self.es_autonomo() || self.usuario.read().ia_habilitada)
    }

    /// Nivel de dificultad del ejercicio con IA, según el progreso.
    ///
    /// Es el nivel de la primera lección disponible que el usuario no ha
    /// aprobado nunca; si las aprobó todas, el más alto; sin lecciones, 3. El
    /// nivel inicial que fija el profesor actúa como mínimo.
    pub fn nivel_para_ia(&self) -> Resultado<i64> {
        let disponibles = self.lecciones_disponibles()?;
        let Some(mut nivel) = disponibles.iter().map(|l| l.nivel).max() else { return Ok(3) };
        for leccion in &disponibles {
            if !self.sesiones.ha_aprobado(self.id(), leccion.id)? {
                nivel = leccion.nivel;
                break;
            }
        }
        Ok(nivel.max(self.config.nivel_inicial(self.id())?))
    }

    /// Genera un ejercicio con IA y lo guarda como lección personal.
    ///
    /// Queda asociada al usuario para que el historial funcione, pero es
    /// efímera: no aparece en ningún listado. Bloqueante (red).
    pub fn generar_ejercicio_ia(&self, tema: &str) -> Resultado<Leccion> {
        let ia = self
            .ia
            .as_ref()
            .filter(|_| self.puede_usar_ia())
            .ok_or_else(|| Error::permiso("Las funciones de IA no están habilitadas."))?;
        let nivel = self.nivel_para_ia()?;
        let contenido = ia.generar_ejercicio(nivel, tema, "")?.contenido;
        // El tipo de dictado se deduce del nombre y la descripción. El tema que
        // escribe el usuario no va en ellos: palabras como «texto» o «frase»
        // cambiarían el tipo. Lo fija el nivel, como en la petición a la IA.
        let tipo = match nivel {
            ..=1 => "teclas",
            2 => "palabras",
            _ => "frases",
        };
        let tema = tema.trim();
        self.lecciones.crear(NuevaLeccion {
            nivel,
            nombre: "Ejercicio con IA".into(),
            contenido,
            descripcion: format!("Ejercicio de {tipo} generado con inteligencia artificial"),
            creada_por: Some(self.id()),
            instrucciones: if tema.is_empty() { String::new() } else { format!("Tema: {tema}.") },
            efimera: true,
        })
    }
}
