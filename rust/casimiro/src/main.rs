//! Casimiro: mecanografía accesible para personas ciegas.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod accesibilidad;
mod alumno;
mod criterios;
mod cuaderno;
mod ejercicios;
mod interfaz;
mod login;
mod practica;
mod profesor;
mod ventana;

use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};

static FALLO: AtomicBool = AtomicBool::new(false);

fn main() -> ExitCode {
    let resultado = wxdragon::main(|_| {
        if ventana::Ventana::abrir().is_none() {
            FALLO.store(true, Ordering::Relaxed);
        }
    });
    if let Err(e) = &resultado {
        eprintln!("No se pudo iniciar la interfaz: {e}");
    }
    if resultado.is_err() || FALLO.load(Ordering::Relaxed) { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
