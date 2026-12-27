//! Importación y exportación de ejercicios en archivos JSON.
//!
//! El archivo guarda solo los datos del ejercicio, sin identificadores ni
//! autor: al importarlo en otro equipo, los ejercicios pasan a ser de quien
//! los importa.

use std::path::Path;

use serde_json::{json, Value};

use crate::error::{Error, Resultado};
use crate::modelos::lecciones::{Leccion, NuevaLeccion};

pub const FORMATO: &str = "casimiro-ejercicios";
pub const VERSION: i64 = 1;

/// Escribe las lecciones en `ruta`. Devuelve cuántas se exportaron.
pub fn exportar(lecciones: &[Leccion], ruta: &Path) -> Resultado<usize> {
    let ejercicios: Vec<Value> = lecciones
        .iter()
        .map(|l| {
            json!({
                "nivel": l.nivel,
                "nombre": l.nombre,
                "contenido": l.contenido,
                "descripcion": l.descripcion,
                "instrucciones": l.instrucciones,
            })
        })
        .collect();
    let datos = json!({"formato": FORMATO, "version": VERSION, "ejercicios": ejercicios});
    let texto = serde_json::to_string_pretty(&datos).map_err(|e| Error::valor(e.to_string()))?;
    std::fs::write(ruta, texto).map_err(|e| Error::valor(format!("No se pudo escribir el archivo: {e}")))?;
    Ok(lecciones.len())
}

/// Lee y valida un archivo de ejercicios completo; si algo no es válido no se
/// devuelve nada, para no importar a medias.
pub fn leer(ruta: &Path) -> Resultado<Vec<NuevaLeccion>> {
    let bytes = std::fs::read(ruta).map_err(|e| Error::valor(format!("No se pudo leer el archivo: {e}")))?;
    let datos: Value = std::str::from_utf8(&bytes)
        .ok()
        .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
        .ok_or_else(|| Error::valor("El archivo no es un archivo de ejercicios válido."))?;
    if datos.get("formato").and_then(Value::as_str) != Some(FORMATO) {
        return Err(Error::valor("El archivo no es un archivo de ejercicios de Casimiro."));
    }
    let lista = datos
        .get("ejercicios")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::valor("El archivo no contiene una lista de ejercicios."))?;
    lista.iter().enumerate().map(|(i, item)| interpretar(i + 1, item)).collect()
}

fn interpretar(posicion: usize, item: &Value) -> Resultado<NuevaLeccion> {
    if !item.is_object() {
        return Err(Error::valor(format!("El ejercicio {posicion} no es válido.")));
    }
    let nivel = item.get("nivel").and_then(Value::as_i64).filter(|n| *n >= 1).ok_or_else(|| {
        Error::valor(format!(
            "El ejercicio {posicion} tiene un nivel no válido: debe ser un número entero mayor o igual que 1."
        ))
    })?;
    let texto = |campo: &str| match item.get(campo) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(s)) => Ok(s.trim().to_string()),
        Some(_) => Err(Error::valor(format!("El ejercicio {posicion} tiene un campo {campo} no válido."))),
    };
    let leccion = NuevaLeccion {
        nivel,
        nombre: texto("nombre")?,
        contenido: texto("contenido")?,
        descripcion: texto("descripcion")?,
        instrucciones: texto("instrucciones")?,
        ..Default::default()
    };
    if leccion.nombre.is_empty() || leccion.contenido.is_empty() {
        return Err(Error::valor(format!("El ejercicio {posicion} no tiene nombre o contenido.")));
    }
    Ok(leccion)
}
