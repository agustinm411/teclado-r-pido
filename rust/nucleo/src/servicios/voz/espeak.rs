//! Voz en Linux: eSpeak NG, un proceso por mensaje.
//!
//! Un proceso aparte se corta al instante (basta con terminarlo) y un fallo
//! del sintetizador no arrastra a la aplicación.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;

use super::{Ajustes, Voz};

/// Programa instalado: `espeak-ng` o, en su defecto, `espeak`.
fn programa() -> Option<&'static str> {
    static PROGRAMA: OnceLock<Option<&str>> = OnceLock::new();
    *PROGRAMA.get_or_init(|| {
        ["espeak-ng", "espeak"].into_iter().find(|p| {
            Command::new(p).arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok()
        })
    })
}

pub fn disponible() -> bool {
    programa().is_some()
}

pub fn listar_voces() -> Vec<Voz> {
    let Some(salida) = programa().and_then(|p| Command::new(p).arg("--voices").output().ok()) else {
        return Vec::new();
    };
    interpretar_voces(&String::from_utf8_lossy(&salida.stdout))
}

/// Columnas: prioridad, idioma, edad/género, nombre, archivo y otros idiomas.
/// El nombre no lleva espacios (eSpeak los cambia por guiones bajos).
fn interpretar_voces(tabla: &str) -> Vec<Voz> {
    tabla
        .lines()
        .skip(1)
        .filter_map(|linea| {
            let columnas: Vec<&str> = linea.split_whitespace().collect();
            Some(Voz { id: columnas.get(4)?.to_string(), nombre: columnas[3].replace('_', " ") })
        })
        .collect()
}

pub struct Motor;

impl Motor {
    pub fn nuevo() -> Self {
        Motor
    }

    pub fn hablar(&mut self, texto: &str, ajustes: &Ajustes, vigente: &dyn Fn() -> bool) {
        let Some(programa) = programa() else { return };
        let mut orden = Command::new(programa);
        orden
            .args(["-s", &ajustes.velocidad.to_string()])
            .args(["-a", &ajustes.volumen.to_string()])
            .args(["-p", &ajustes.tono.min(99).to_string()])
            .args(["-b", "1", "--stdin"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(voz) = &ajustes.voz_id {
            orden.args(["-v", voz]);
        }
        let Ok(mut proceso) = orden.spawn() else { return };
        if let Some(mut entrada) = proceso.stdin.take() {
            let _ = entrada.write_all(texto.as_bytes());
        }
        while let Ok(None) = proceso.try_wait() {
            if !vigente() {
                let _ = proceso.kill();
                let _ = proceso.wait();
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn interpreta_la_tabla_de_voces() {
        let tabla = "Pty Language       Age/Gender VoiceName          File                 Other Languages\n \
                     5  es              --/M      Spanish_(Spain)    roa/es               \n \
                     5  es-419          --/M      Spanish_(Latin_America) roa/es-419           (es-mx 6)\n";
        let voces = interpretar_voces(tabla);
        assert_eq!(voces.len(), 2);
        assert_eq!((voces[1].id.as_str(), voces[1].nombre.as_str()), ("roa/es-419", "Spanish (Latin America)"));
    }
}
