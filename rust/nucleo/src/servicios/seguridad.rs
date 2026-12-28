//! Hash de contraseñas.
//!
//! Formato actual: PBKDF2-HMAC-SHA256 con sal aleatoria, guardado como
//! `pbkdf2$<iteraciones>$<hash hexadecimal>`. Las bases de versiones muy
//! antiguas guardan SHA-256 de una sola pasada; se siguen verificando y el
//! modelo de usuarios rehace el hash en el siguiente inicio de sesión.

use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::error::{Error, Resultado};
use crate::modelos::usuarios::TipoUsuario;

const PREFIJO: &str = "pbkdf2";
const ITERACIONES: u32 = 600_000;

pub fn generar_salt() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("el sistema no ofrece números aleatorios");
    hex::encode(bytes)
}

/// Letras y cifras que no se confunden entre sí al leerlas o copiarlas.
const ALFABETO_CODIGO: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Código aleatorio para recuperar una cuenta: cuatro grupos de cuatro.
pub fn generar_codigo() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("el sistema no ofrece números aleatorios");
    let letras: Vec<char> = bytes.iter().map(|b| ALFABETO_CODIGO[usize::from(b % 32)] as char).collect();
    letras.chunks(4).map(String::from_iter).collect::<Vec<_>>().join("-")
}

/// El código, sin importar mayúsculas, espacios ni guiones.
pub fn normalizar_codigo(codigo: &str) -> String {
    codigo.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_uppercase).collect()
}

/// Identificador hexadecimal aleatorio de 32 caracteres.
pub fn id_aleatorio() -> String {
    generar_salt()
}

fn derivar(contrasena: &str, salt: &str, iteraciones: u32) -> String {
    let mut derivado = [0u8; 32];
    // La sal se usa como texto (sus bytes UTF-8), no como hexadecimal: así la
    // guardan las bases existentes.
    pbkdf2::pbkdf2_hmac::<Sha256>(contrasena.as_bytes(), salt.as_bytes(), iteraciones, &mut derivado);
    format!("{PREFIJO}${iteraciones}${}", hex::encode(derivado))
}

pub fn hash_contrasena(contrasena: &str, salt: &str) -> String {
    derivar(contrasena, salt, ITERACIONES)
}

fn iteraciones_de(hash: &str) -> Option<u32> {
    let mut partes = hash.split('$');
    let (prefijo, iteraciones, _) = (partes.next()?, partes.next()?, partes.next()?);
    if prefijo != PREFIJO || partes.next().is_some() {
        return None;
    }
    iteraciones.parse().ok().filter(|i| *i > 0)
}

/// Indica si el hash usa el formato vigente (no hace falta rehacerlo).
pub fn es_hash_actual(hash: &str) -> bool {
    iteraciones_de(hash).is_some_and(|i| i >= ITERACIONES)
}

pub fn verificar(contrasena: &str, salt: &str, guardado: &str) -> bool {
    let calculado = match iteraciones_de(guardado) {
        Some(i) => derivar(contrasena, salt, i),
        None => hex::encode(Sha256::new().chain_update(salt).chain_update(contrasena).finalize()),
    };
    calculado.as_bytes().ct_eq(guardado.as_bytes()).into()
}

pub fn validar_longitud(contrasena: &str, tipo: TipoUsuario) -> Resultado<()> {
    // Los alumnos usan contraseñas cortas que gestiona su profesor.
    let minimo = if tipo == TipoUsuario::Alumno { 4 } else { 6 };
    if contrasena.chars().count() < minimo {
        return Err(Error::valor(format!("La contraseña debe tener al menos {minimo} caracteres.")));
    }
    Ok(())
}
