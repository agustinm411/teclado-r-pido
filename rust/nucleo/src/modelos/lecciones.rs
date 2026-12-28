//! Lecciones y contenido inicial.

use std::sync::Arc;

use super::base_datos::BaseDatos;
use super::conexion::{Fila, Valor};
use crate::error::{Error, Resultado};
use crate::valores;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leccion {
    pub id: i64,
    pub nivel: i64,
    pub nombre: String,
    pub contenido: String,
    pub descripcion: String,
    pub creada_por: Option<i64>,
    pub instrucciones: String,
    pub efimera: bool,
}

#[derive(Debug, Clone, Default)]
pub struct NuevaLeccion {
    pub nivel: i64,
    pub nombre: String,
    pub contenido: String,
    pub descripcion: String,
    pub creada_por: Option<i64>,
    pub instrucciones: String,
    /// Ejercicio rápido con IA: se practica una vez y no se lista.
    pub efimera: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CambiosLeccion {
    pub nivel: Option<i64>,
    pub nombre: Option<String>,
    pub contenido: Option<String>,
    pub descripcion: Option<String>,
    pub instrucciones: Option<String>,
}

/// Condición de los listados generales: lecciones del sistema (`creada_por`
/// NULL) o de profesores. Los ejercicios propios de los autónomos solo los ve
/// su autor, y los efímeros no los ve nadie.
const SOLO_VISIBLES: &str = "efimera = 0 AND (creada_por IS NULL OR creada_por IN \
                             (SELECT id FROM usuarios WHERE tipo = 'profesor'))";

#[derive(Clone)]
pub struct ModeloLecciones {
    bd: Arc<BaseDatos>,
}

fn de_fila(f: &Fila) -> Leccion {
    Leccion {
        id: f.entero("id"),
        nivel: f.entero("nivel"),
        nombre: f.texto("nombre"),
        contenido: f.texto("contenido"),
        descripcion: f.texto("descripcion"),
        creada_por: f.entero_opcional("creada_por"),
        instrucciones: f.texto("instrucciones"),
        efimera: f.logico("efimera"),
    }
}

impl ModeloLecciones {
    pub fn nuevo(bd: Arc<BaseDatos>) -> Self {
        ModeloLecciones { bd }
    }

    pub fn crear(&self, l: NuevaLeccion) -> Resultado<Leccion> {
        let cambio = self.bd.conexion.ejecutar(
            "INSERT INTO lecciones (nivel, nombre, contenido, descripcion, creada_por, instrucciones, efimera) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            valores![l.nivel, l.nombre, l.contenido, l.descripcion, l.creada_por, l.instrucciones, l.efimera],
        )?;
        self.buscar(cambio.ultimo_id)?
            .ok_or_else(|| Error::BaseDatos("No se pudo leer la lección recién creada.".into()))
    }

    /// Crea varias lecciones: o todas, o ninguna.
    pub fn crear_varias(&self, lecciones: Vec<NuevaLeccion>) -> Resultado<Vec<Leccion>> {
        self.bd.conexion.transaccion(|| lecciones.into_iter().map(|l| self.crear(l)).collect())
    }

    pub fn actualizar(&self, id: i64, cambios: CambiosLeccion) -> Resultado<()> {
        let campos: Vec<(&str, Valor)> = [
            ("nivel = ?", cambios.nivel.map(Valor::from)),
            ("nombre = ?", cambios.nombre.map(Valor::from)),
            ("contenido = ?", cambios.contenido.map(Valor::from)),
            ("descripcion = ?", cambios.descripcion.map(Valor::from)),
            ("instrucciones = ?", cambios.instrucciones.map(Valor::from)),
        ]
        .into_iter()
        .filter_map(|(c, v)| Some((c, v?)))
        .collect();
        if campos.is_empty() {
            return Ok(());
        }
        let (partes, mut valores): (Vec<&str>, Vec<Valor>) = campos.into_iter().unzip();
        valores.push(id.into());
        self.bd.conexion.ejecutar(&format!("UPDATE lecciones SET {} WHERE id = ?", partes.join(", ")), &valores)?;
        Ok(())
    }

    /// Quita una lección común de la lista del usuario y de sus alumnos. Los
    /// demás la conservan.
    pub fn ocultar(&self, id: i64, usuario_id: i64) -> Resultado<()> {
        self.bd
            .conexion
            .ejecutar("REPLACE INTO lecciones_ocultas (usuario_id, leccion_id) VALUES (?, ?)", valores![usuario_id, id])?;
        Ok(())
    }

    /// Cambia una lección común solo para el usuario y sus alumnos: crea una
    /// copia propia que ocupa el lugar de la original. La configuración y el
    /// historial de ellos pasan a la copia, para que no pierdan el progreso.
    pub fn personalizar(&self, comun: &Leccion, usuario_id: i64, cambios: CambiosLeccion) -> Resultado<Leccion> {
        let con = &self.bd.conexion;
        con.transaccion(|| {
            let copia = self.crear(NuevaLeccion {
                nivel: comun.nivel,
                nombre: comun.nombre.clone(),
                contenido: comun.contenido.clone(),
                descripcion: comun.descripcion.clone(),
                instrucciones: comun.instrucciones.clone(),
                creada_por: Some(usuario_id),
                efimera: false,
            })?;
            con.ejecutar("UPDATE lecciones SET origen_id = ? WHERE id = ?", valores![comun.id, copia.id])?;
            self.actualizar(copia.id, cambios)?;
            for (tabla, columna) in [("configuracion_alumno", "alumno_id"), ("sesiones", "usuario_id")] {
                con.ejecutar(
                    &format!(
                        "UPDATE {tabla} SET leccion_id = ? WHERE leccion_id = ? AND {columna} IN \
                         (SELECT id FROM usuarios WHERE id = ? OR profesor_id = ?)"
                    ),
                    valores![copia.id, comun.id, usuario_id, usuario_id],
                )?;
            }
            self.ocultar(comun.id, usuario_id)?;
            self.buscar(copia.id)?
                .ok_or_else(|| Error::BaseDatos("No se pudo leer la lección recién creada.".into()))
        })
    }

    pub fn eliminar(&self, id: i64) -> Resultado<()> {
        self.bd.conexion.ejecutar("DELETE FROM lecciones WHERE id = ?", valores![id])?;
        Ok(())
    }

    pub fn buscar(&self, id: i64) -> Resultado<Option<Leccion>> {
        let fila = self.bd.conexion.consultar_una("SELECT * FROM lecciones WHERE id = ?", valores![id])?;
        Ok(fila.as_ref().map(de_fila))
    }

    /// Lecciones visibles, ordenadas por nivel.
    ///
    /// Sin autor: las del sistema y las de todos los profesores. Con autor (un
    /// profesor o un autónomo): solo las suyas y las del sistema que no haya
    /// quitado o cambiado. Una copia ocupa el lugar de su original.
    pub fn listar_todas(&self, autor: Option<i64>) -> Resultado<Vec<Leccion>> {
        let con = &self.bd.conexion;
        let filas = match autor {
            None => con.consultar(&format!("SELECT * FROM lecciones WHERE {SOLO_VISIBLES} ORDER BY nivel, id"), &[])?,
            Some(id) => con.consultar(
                "SELECT * FROM lecciones WHERE efimera = 0 AND (creada_por = ? OR (creada_por IS NULL AND id NOT IN \
                 (SELECT leccion_id FROM lecciones_ocultas WHERE usuario_id = ?))) \
                 ORDER BY nivel, COALESCE(origen_id, id), id",
                valores![id, id],
            )?,
        };
        Ok(filas.iter().map(de_fila).collect())
    }

    /// Lección que sigue a la indicada en el orden de [`Self::listar_todas`].
    pub fn siguiente(&self, id: i64, autor: Option<i64>) -> Resultado<Option<Leccion>> {
        Ok(self.listar_todas(autor)?.into_iter().skip_while(|l| l.id != id).nth(1))
    }

    /// Nivel más alto entre las lecciones visibles (1 si no hay).
    pub fn nivel_maximo(&self, autor: Option<i64>) -> Resultado<i64> {
        Ok(self.listar_todas(autor)?.iter().map(|l| l.nivel).max().unwrap_or(1))
    }

    pub fn contar(&self) -> Resultado<i64> {
        Ok(self.bd.conexion.consultar_una("SELECT COUNT(*) AS c FROM lecciones", &[])?.map_or(0, |f| f.entero("c")))
    }

    /// Inserta el contenido inicial si aún no hay ninguna lección.
    pub fn inicializar(&self) -> Resultado<()> {
        if self.contar()? > 0 {
            return Ok(());
        }
        let iniciales = LECCIONES.iter().map(|&(nivel, nombre, contenido, descripcion)| NuevaLeccion {
            nivel,
            nombre: nombre.into(),
            contenido: contenido.into(),
            descripcion: descripcion.into(),
            ..Default::default()
        });
        self.crear_varias(iniciales.collect())?;
        Ok(())
    }
}

/// Contenido inicial, en español neutro: nivel, nombre, contenido y
/// descripción.
pub const LECCIONES: [(i64, &str, &str, &str); 9] = [
    (
        1,
        "Fila base — posición de dedos",
        "asdf jklñ asdf jklñ asdf jklñ fff jjj ddd kkk sss lll aaa ñññ",
        "Fila central: A S D F G H J K L Ñ",
    ),
    (1, "Fila base — combinaciones", "fas jal das kal sal lañ fal jak ñas fad das lak", "Combinaciones de la fila base"),
    (2, "Fila superior", "qwer tyui op qwer tyui op werty uiop qwerty", "Fila superior: Q W E R T Y U I O P"),
    (
        2,
        "Palabras comunes",
        "perro casa mesa libro silla puerta ventana ciudad",
        "Palabras frecuentes en español neutro",
    ),
    (3, "Fila inferior", "zxcv bnm zxcv bnm zxcvbnm zxcv bnm", "Fila inferior: Z X C V B N M"),
    (3, "Frases cotidianas", "Buenos días. ¿Cómo está usted? Muchas gracias por su ayuda.", "Frases de uso diario"),
    (
        4,
        "Números y símbolos",
        "1234 5678 90 12,34 56.78 (90) 100% 25 + 75 = 100",
        "Uso profesional de números y símbolos",
    ),
    (
        5,
        "Texto variado",
        "La lectura abre puertas a mundos nuevos y enriquece el espíritu.",
        "Texto continuo de práctica",
    ),
    (
        6,
        "Modo examen",
        "La constancia, la paciencia y la práctica diaria construyen al experto.",
        "Velocidad y fluidez sin ayudas",
    ),
];
