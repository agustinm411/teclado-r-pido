//! Núcleo de Casimiro: todo lo que no depende de la interfaz gráfica.
//!
//! Sigue el patrón Modelo–Vista–Controlador; las vistas viven en el crate
//! `casimiro` (wxDragon, controles nativos).

pub mod controladores;
pub mod error;
pub mod modelos;
pub mod servicios;

pub use error::{Error, Resultado};
