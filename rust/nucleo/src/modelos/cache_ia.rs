//! Reserva de respuestas de la IA para ahorrar tokens.
//!
//! Guarda los textos ya generados agrupados por una clave (por ejemplo,
//! `motivacion|si`). Cuando una clave junta suficientes respuestas, el
//! servicio de IA reutiliza una al azar en lugar de llamar al servidor: no se
//! gasta cuota y sigue funcionando sin conexión.

use std::sync::Arc;

use super::base_datos::BaseDatos;
use crate::error::Resultado;
use crate::valores;

#[derive(Clone)]
pub struct ModeloCacheIa {
    bd: Arc<BaseDatos>,
}

impl ModeloCacheIa {
    pub fn nuevo(bd: Arc<BaseDatos>) -> Self {
        ModeloCacheIa { bd }
    }

    pub fn contar(&self, clave: &str) -> Resultado<usize> {
        let fila = self
            .bd
            .conexion
            .consultar_una("SELECT COUNT(*) AS c FROM cache_ia WHERE clave = ?", valores![clave])?;
        Ok(fila.map_or(0, |f| f.entero("c") as usize))
    }

    /// Añade una respuesta a la reserva de la clave, sin duplicar textos. Si la
    /// reserva está llena se descarta la más antigua, para que se renueve poco
    /// a poco en lugar de crecer sin límite.
    pub fn guardar(&self, clave: &str, texto: &str, maximo: usize) -> Resultado<()> {
        let texto = texto.trim();
        if texto.is_empty() {
            return Ok(());
        }
        let con = &self.bd.conexion;
        con.transaccion(|| {
            let repetido = con
                .consultar_una("SELECT 1 AS uno FROM cache_ia WHERE clave = ? AND texto = ?", valores![clave, texto])?;
            if repetido.is_some() {
                return Ok(());
            }
            if self.contar(clave)? >= maximo {
                // En dos pasos para valer en SQLite y MariaDB: la primera no
                // admite ORDER BY/LIMIT en DELETE y la segunda no admite
                // subconsultas sobre la propia tabla que se borra.
                if let Some(antigua) =
                    con.consultar_una("SELECT MIN(id) AS id FROM cache_ia WHERE clave = ?", valores![clave])?
                {
                    con.ejecutar("DELETE FROM cache_ia WHERE id = ?", valores![antigua.entero("id")])?;
                }
            }
            con.ejecutar("INSERT INTO cache_ia (clave, texto) VALUES (?, ?)", valores![clave, texto])?;
            Ok(())
        })
    }

    /// Una respuesta al azar de la reserva, si la hay.
    pub fn aleatorio(&self, clave: &str) -> Resultado<Option<String>> {
        // El azar se resuelve aquí porque la función SQL difiere entre motores
        // y las reservas son pequeñas.
        let filas = self.bd.conexion.consultar("SELECT texto FROM cache_ia WHERE clave = ?", valores![clave])?;
        if filas.is_empty() {
            return Ok(None);
        }
        let azar = getrandom::u32().unwrap_or(0) as usize;
        Ok(Some(filas[azar % filas.len()].texto("texto")))
    }
}
