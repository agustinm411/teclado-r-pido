//! Gestión de ejercicios, común al profesor y al usuario autónomo.

use std::path::Path;
use std::sync::Arc;

use crate::error::{Error, Resultado};
use crate::modelos::lecciones::{CambiosLeccion, Leccion, ModeloLecciones, NuevaLeccion};
use crate::modelos::usuarios::{TipoUsuario, Usuario};
use crate::servicios::archivos;
use crate::servicios::ia::{EjercicioGenerado, GeneradorIa};

/// Crear, modificar, eliminar, importar, exportar y generar con IA. Lo usa
/// quien es dueño de sus ejercicios (profesor o autónomo); el alumno recibe un
/// error de permiso en cualquier operación.
pub trait GestionEjercicios: Send + Sync {
    /// Dueño de los ejercicios.
    fn propietario(&self) -> Usuario;
    fn lecciones(&self) -> &ModeloLecciones;
    fn servicio_ia(&self) -> Option<&Arc<dyn GeneradorIa>>;

    fn exigir_gestion(&self) -> Resultado<Usuario> {
        let propietario = self.propietario();
        if propietario.tipo == TipoUsuario::Alumno {
            return Err(Error::permiso("Los ejercicios los gestiona tu profesor."));
        }
        Ok(propietario)
    }

    fn listar_ejercicios(&self) -> Resultado<Vec<Leccion>> {
        self.lecciones().listar_todas(Some(self.exigir_gestion()?.id))
    }

    /// Nivel más alto que tiene algún ejercicio del propietario. Los niveles no
    /// tienen tope: un ejercicio con uno mayor crea un nivel nuevo.
    fn nivel_maximo(&self) -> Resultado<i64> {
        self.lecciones().nivel_maximo(Some(self.exigir_gestion()?.id))
    }

    fn crear_ejercicio(&self, ejercicio: NuevaLeccion) -> Resultado<Leccion> {
        let propietario = self.exigir_gestion()?;
        validar(Some(&ejercicio.nombre), Some(&ejercicio.contenido), Some(ejercicio.nivel))?;
        self.lecciones().crear(NuevaLeccion {
            nombre: ejercicio.nombre.trim().into(),
            contenido: ejercicio.contenido.trim().into(),
            instrucciones: ejercicio.instrucciones.trim().into(),
            creada_por: Some(propietario.id),
            efimera: false,
            ..ejercicio
        })
    }

    /// Comprueba que el ejercicio exista y esté en la lista del propietario:
    /// borrar una lección arrastra las sesiones y la configuración de todos los
    /// que la practicaron.
    fn verificar_ejercicio(&self, id: i64) -> Resultado<Leccion> {
        let propietario = self.exigir_gestion()?;
        let leccion = self.lecciones().buscar(id)?.ok_or_else(|| Error::valor("El ejercicio no existe."))?;
        if leccion.efimera || leccion.creada_por.is_some_and(|autor| autor != propietario.id) {
            return Err(Error::permiso(
                "Ese ejercicio lo creó otro usuario; solo puedes modificar o eliminar los de tu lista de ejercicios.",
            ));
        }
        Ok(leccion)
    }

    fn actualizar_ejercicio(&self, id: i64, cambios: CambiosLeccion) -> Resultado<()> {
        self.verificar_ejercicio(id)?;
        validar(cambios.nombre.as_deref(), cambios.contenido.as_deref(), cambios.nivel)?;
        self.lecciones().actualizar(id, cambios)
    }

    fn eliminar_ejercicio(&self, id: i64) -> Resultado<()> {
        self.verificar_ejercicio(id)?;
        self.lecciones().eliminar(id)
    }

    /// Guarda ejercicios en un archivo JSON; sin `ids`, todos. Devuelve cuántos.
    fn exportar_ejercicios(&self, ruta: &Path, ids: Option<&[i64]>) -> Resultado<usize> {
        let mut lecciones = self.listar_ejercicios()?;
        if let Some(ids) = ids {
            lecciones.retain(|l| ids.contains(&l.id));
        }
        if lecciones.is_empty() {
            return Err(Error::valor("No hay ejercicios que exportar."));
        }
        archivos::exportar(&lecciones, ruta)
    }

    /// Crea los ejercicios de un archivo JSON. Se valida entero antes de crear
    /// nada, y se crean todos o ninguno.
    fn importar_ejercicios(&self, ruta: &Path) -> Resultado<Vec<Leccion>> {
        let propietario = self.exigir_gestion()?;
        let mut ejercicios = archivos::leer(ruta)?;
        if ejercicios.is_empty() {
            return Err(Error::valor("El archivo no contiene ejercicios."));
        }
        for e in &mut ejercicios {
            e.creada_por = Some(propietario.id);
        }
        self.lecciones().crear_varias(ejercicios)
    }

    // --- inteligencia artificial ---------------------------------------------

    fn motivo_ia_no_disponible(&self) -> Option<String> {
        match self.servicio_ia() {
            None => Some("El servicio de IA no está configurado.".into()),
            Some(ia) => ia.motivo_no_disponible(),
        }
    }

    fn ia_disponible(&self) -> bool {
        self.motivo_ia_no_disponible().is_none()
    }

    /// Genera el contenido de un ejercicio y su explicación para leer por voz.
    /// Las instrucciones se envían a la IA para que el texto las respete (por
    /// ejemplo, «solo las letras f y j»). Bloqueante: hace una petición de red.
    fn generar_contenido_ia(&self, nivel: i64, tema: &str, instrucciones: &str) -> Resultado<EjercicioGenerado> {
        self.exigir_gestion()?;
        match self.servicio_ia() {
            Some(ia) if ia.disponible() => ia.generar_ejercicio(nivel, tema, instrucciones),
            _ => Err(Error::permiso("Funciones de IA no disponibles.")),
        }
    }
}

fn validar(nombre: Option<&str>, contenido: Option<&str>, nivel: Option<i64>) -> Resultado<()> {
    if [nombre, contenido].into_iter().flatten().any(|t| t.trim().is_empty()) {
        return Err(Error::valor("El nombre y el contenido no pueden estar vacíos."));
    }
    if nivel.is_some_and(|n| n < 1) {
        return Err(Error::valor("El nivel debe ser 1 o mayor."));
    }
    Ok(())
}
