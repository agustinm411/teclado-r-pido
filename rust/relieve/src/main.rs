//! Relieve: mecanografía accesible para personas ciegas.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod accesibilidad;
mod actualizacion;
mod alumno;
mod criterios;
mod cuaderno;
mod cuentas;
mod ejercicios;
mod interfaz;
mod login;
mod practica;
mod profesor;
mod ventana;

use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};

use relieve_nucleo::modelos::base_datos::{BaseDatos, Opciones};

static FALLO: AtomicBool = AtomicBool::new(false);

fn main() -> ExitCode {
    // La actualización de Linux comprueba así que el programa nuevo arranca.
    if std::env::args().any(|a| a == "--version") {
        println!("Relieve {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    // Para los instaladores: prueba la conexión sin abrir ventanas.
    if std::env::args().any(|a| a == "--comprobar-bd") {
        return match BaseDatos::abrir(Opciones::default()) {
            Ok(_) => {
                println!("Conexión correcta.");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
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
