//! Lectura y escritura del subconjunto de INI que usa Casimiro.
//!
//! Es compatible con los archivos de versiones anteriores (configparser de
//! Python sin interpolación): claves sin distinguir mayúsculas, separador
//! «=» o «:», comentarios solo en líneas completas (una contraseña puede
//! contener «;» o «#») y valores que continúan en líneas sangradas.

use std::collections::BTreeMap;
use std::path::Path;

pub type Seccion = BTreeMap<String, String>;

#[derive(Debug, Default, Clone)]
pub struct Ini {
    secciones: BTreeMap<String, Seccion>,
}

impl Ini {
    pub fn analizar(texto: &str) -> Ini {
        let mut ini = Ini::default();
        let mut seccion: Option<String> = None;
        let mut clave: Option<String> = None;
        for linea in texto.lines() {
            let limpia = linea.trim();
            if limpia.is_empty() || limpia.starts_with('#') || limpia.starts_with(';') {
                continue;
            }
            let Some(nombre) = &seccion else {
                if let Some(s) = encabezado(limpia) {
                    ini.secciones.entry(s.into()).or_default();
                    seccion = Some(s.into());
                }
                continue;
            };
            let sangrada = linea.starts_with([' ', '\t']);
            if let (true, Some(c)) = (sangrada, &clave) {
                if let Some(valor) = ini.secciones.get_mut(nombre).and_then(|s| s.get_mut(c)) {
                    valor.push('\n');
                    valor.push_str(limpia);
                }
                continue;
            }
            if let Some(s) = encabezado(limpia) {
                ini.secciones.entry(s.into()).or_default();
                seccion = Some(s.into());
                clave = None;
            } else if let Some(pos) = limpia.find(['=', ':']) {
                let c = limpia[..pos].trim().to_lowercase();
                let valor = limpia[pos + 1..].trim().to_string();
                ini.secciones.entry(nombre.clone()).or_default().insert(c.clone(), valor);
                clave = Some(c);
            }
        }
        ini
    }

    /// Lee un archivo en UTF-8 (con o sin BOM) o, si no lo es, en
    /// Windows-1252: así escribían los instaladores antiguos y el Bloc de
    /// notas, y una contraseña con eñe hacía que se ignorase el archivo.
    pub fn leer(ruta: &Path) -> Option<Ini> {
        let bytes = std::fs::read(ruta).ok()?;
        let texto = match String::from_utf8(bytes) {
            Ok(t) => t,
            Err(e) => de_cp1252(&e.into_bytes()),
        };
        Some(Ini::analizar(texto.trim_start_matches('\u{feff}')))
    }

    pub fn seccion(&self, nombre: &str) -> Option<&Seccion> {
        self.secciones.get(nombre)
    }
}

fn encabezado(linea: &str) -> Option<&str> {
    linea.strip_prefix('[')?.split_once(']').map(|(s, _)| s)
}

pub fn escribir_seccion(nombre: &str, valores: &Seccion) -> String {
    let mut texto = format!("[{nombre}]\n");
    for (clave, valor) in valores {
        texto.push_str(&format!("{clave} = {}\n", valor.replace('\n', "\n\t")));
    }
    texto.push('\n');
    texto
}

fn de_cp1252(bytes: &[u8]) -> String {
    const ALTOS: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}',
        '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    bytes
        .iter()
        .map(|&b| match b {
            0x80..=0x9f => ALTOS[(b - 0x80) as usize],
            _ => b as char,
        })
        .collect()
}
