//! Voz en Windows: SAPI 5.
//!
//! Además de las voces que enumera SAPI se leen las del registro de 32 bits
//! (WOW6432Node), invisibles para una aplicación de 64 bits, y las del
//! usuario actual.

use std::collections::HashSet;

use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Win32::Media::Speech::{
    IEnumSpObjectTokens, ISpObjectToken, ISpObjectTokenCategory, ISpVoice, SpObjectToken, SpObjectTokenCategory,
    SpVoice, SPCAT_VOICES, SPF_ASYNC, SPF_IS_NOT_XML, SPF_IS_XML, SPF_PURGEBEFORESPEAK,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY};
use winreg::RegKey;

use super::{Ajustes, Voz, TONO_NEUTRO};

const RUTA_TOKENS: &str = r"SOFTWARE\Microsoft\Speech\Voices\Tokens";

/// COM se inicializa por hilo. Repetirlo es inocuo.
fn iniciar_com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

fn crear_motor() -> windows::core::Result<ISpVoice> {
    unsafe { CoCreateInstance(&SpVoice, None, CLSCTX_ALL) }
}

pub fn disponible() -> bool {
    iniciar_com();
    crear_motor().is_ok()
}

/// Copia una cadena reservada por COM y la libera.
unsafe fn tomar_cadena(cadena: windows::core::PWSTR) -> String {
    if cadena.is_null() {
        return String::new();
    }
    let texto = cadena.to_string().unwrap_or_default();
    CoTaskMemFree(Some(cadena.0 as *const _));
    texto
}

fn voces_com() -> windows::core::Result<Vec<Voz>> {
    iniciar_com();
    let mut voces = Vec::new();
    unsafe {
        let categoria: ISpObjectTokenCategory = CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL)?;
        categoria.SetId(SPCAT_VOICES, false)?;
        let tokens: IEnumSpObjectTokens = categoria.EnumTokens(PCWSTR::null(), PCWSTR::null())?;
        let mut total = 0;
        tokens.GetCount(&mut total)?;
        for indice in 0..total {
            let Ok(token) = tokens.Item(indice) else { continue };
            let Ok(id) = token.GetId().map(|c| tomar_cadena(c)) else { continue };
            // El valor sin nombre del token es la descripción de la voz.
            let nombre = token.GetStringValue(PCWSTR::null()).map(|c| tomar_cadena(c)).unwrap_or_default();
            voces.push(con_nombre(id, nombre));
        }
    }
    Ok(voces)
}

fn con_nombre(id: String, nombre: String) -> Voz {
    let nombre = if nombre.is_empty() { id.rsplit('\\').next().unwrap_or_default().to_string() } else { nombre };
    Voz { id, nombre }
}

fn voces_registro() -> Vec<Voz> {
    let mut voces = Vec::new();
    for (raiz, vista, prefijo) in [
        (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY, r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Speech\Voices\Tokens"),
        (HKEY_CURRENT_USER, KEY_WOW64_64KEY, r"HKEY_CURRENT_USER\SOFTWARE\Microsoft\Speech\Voices\Tokens"),
        (
            HKEY_LOCAL_MACHINE,
            KEY_WOW64_32KEY,
            r"HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Speech\Voices\Tokens",
        ),
    ] {
        let Ok(tokens) = RegKey::predef(raiz).open_subkey_with_flags(RUTA_TOKENS, KEY_READ | vista) else { continue };
        for token in tokens.enum_keys().flatten() {
            let nombre =
                tokens.open_subkey(&token).and_then(|k| k.get_value::<String, _>("")).unwrap_or_default();
            voces.push(con_nombre(format!("{prefijo}\\{token}"), nombre));
        }
    }
    voces
}

pub fn listar_voces() -> Vec<Voz> {
    // Una voz presente en varias vistas se ofrece una sola vez.
    let mut vistas = HashSet::new();
    let mut voces = voces_com().unwrap_or_default();
    voces.extend(voces_registro());
    voces.retain(|v| vistas.insert(v.id.rsplit('\\').next().unwrap_or_default().to_lowercase()));
    voces
}

pub struct Motor;

impl Motor {
    pub fn nuevo() -> Self {
        iniciar_com();
        Motor
    }

    pub fn hablar(&mut self, texto: &str, ajustes: &Ajustes, vigente: &dyn Fn() -> bool) {
        if self.intentar(texto, ajustes, vigente).is_err() && ajustes.voz_id.is_some() {
            // Por ejemplo, una voz cuyo motor solo existe como DLL de 32 bits:
            // se recurre a la voz por defecto en vez de quedar mudos.
            let por_defecto = Ajustes { voz_id: None, ..ajustes.clone() };
            let _ = self.intentar(texto, &por_defecto, vigente);
        }
    }

    fn intentar(&self, texto: &str, ajustes: &Ajustes, vigente: &dyn Fn() -> bool) -> windows::core::Result<()> {
        unsafe {
            let motor = crear_motor()?;
            if let Some(id) = &ajustes.voz_id {
                let token: ISpObjectToken = CoCreateInstance(&SpObjectToken, None, CLSCTX_ALL)?;
                token.SetId(PCWSTR::null(), &HSTRING::from(id.as_str()), false)?;
                motor.SetVoice(&token)?;
            }
            // SAPI usa un rango de -10 a 10.
            motor.SetRate(((ajustes.velocidad - 200) / 10).clamp(-10, 10))?;
            motor.SetVolume(ajustes.volumen as u16)?;
            let (texto, formato) = if ajustes.tono == TONO_NEUTRO {
                (texto.to_string(), SPF_IS_NOT_XML)
            } else {
                // SAPI solo acepta el tono como etiqueta XML.
                let tono = (ajustes.tono - TONO_NEUTRO).div_euclid(5).clamp(-10, 10);
                (format!("<pitch absmiddle=\"{tono}\"/>{}", escapar_xml(texto)), SPF_IS_XML)
            };
            motor.Speak(&HSTRING::from(texto), (SPF_ASYNC.0 | formato.0) as u32, None)?;
            // WaitUntilDone devuelve S_FALSE (un éxito) al agotar el plazo, así
            // que hay que mirar el código exacto.
            while (Interface::vtable(&motor).WaitUntilDone)(motor.as_raw(), 20) == windows::Win32::Foundation::S_FALSE
            {
                if !vigente() {
                    motor.Speak(PCWSTR::null(), (SPF_ASYNC.0 | SPF_PURGEBEFORESPEAK.0) as u32, None)?;
                    break;
                }
            }
            Ok(())
        }
    }
}

fn escapar_xml(texto: &str) -> String {
    texto.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
