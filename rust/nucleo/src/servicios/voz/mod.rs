//! Servicio de síntesis de voz.
//!
//! Una cola de mensajes que un hilo aparte habla en orden, para no bloquear la
//! interfaz. En Windows se habla con SAPI 5; en Linux, con eSpeak NG. Sin
//! ningún motor instalado los mensajes solo quedan en el historial.

#[cfg(not(windows))]
#[path = "espeak.rs"]
mod motor;
#[cfg(windows)]
#[path = "sapi.rs"]
mod motor;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use parking_lot::Mutex;

use super::lectura::{deletrear, describir_unidad, nombrar};

pub const VELOCIDAD_MIN: i32 = 80;
pub const VELOCIDAD_MAX: i32 = 300;
/// En la escala de 0 a 100, 50 es el tono natural de la voz.
pub const TONO_NEUTRO: i32 = 50;
const HISTORIAL_MAX: usize = 500;

/// Voz instalada en el sistema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voz {
    pub id: String,
    pub nombre: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ajustes {
    pub voz_id: Option<String>,
    /// Palabras por minuto aproximadas, de 80 a 300.
    pub velocidad: i32,
    /// De 0 (silencio) a 100.
    pub volumen: i32,
    /// De 0 (grave) a 100 (agudo).
    pub tono: i32,
}

impl Default for Ajustes {
    fn default() -> Self {
        Ajustes { voz_id: None, velocidad: 170, volumen: 100, tono: TONO_NEUTRO }
    }
}

impl Ajustes {
    fn acotados(mut self) -> Self {
        self.velocidad = self.velocidad.clamp(VELOCIDAD_MIN, VELOCIDAD_MAX);
        self.volumen = self.volumen.clamp(0, 100);
        self.tono = self.tono.clamp(0, 100);
        self
    }
}

struct Compartido {
    ajustes: Mutex<Ajustes>,
    /// Solo los últimos mensajes, para que no crezca sin límite en una jornada.
    historial: Mutex<VecDeque<String>>,
    /// Cada mensaje viaja con la generación vigente al encolarlo; silenciar la
    /// incrementa, y el hilo descarta o corta los de generaciones anteriores.
    generacion: AtomicU64,
}

pub struct ServicioVoz {
    compartido: Arc<Compartido>,
    cola: Mutex<Option<Sender<(u64, String)>>>,
    hilo: Mutex<Option<JoinHandle<()>>>,
}

impl ServicioVoz {
    /// Arranca la voz. Usa la voz indicada si sigue instalada; si no, la
    /// primera en español.
    pub fn nuevo(mut ajustes: Ajustes) -> Self {
        let voces = listar_voces();
        ajustes.voz_id = elegir_voz(&voces, ajustes.voz_id.as_deref());
        let servicio = Self::muda(ajustes);
        if motor::disponible() {
            let (envio, recepcion) = channel::<(u64, String)>();
            let compartido = servicio.compartido.clone();
            let hilo = thread::Builder::new().name("voz".into()).spawn(move || {
                let mut motor = motor::Motor::nuevo();
                for (generacion, texto) in recepcion {
                    let vigente = || compartido.generacion.load(Ordering::SeqCst) == generacion;
                    if vigente() {
                        let ajustes = compartido.ajustes.lock().clone();
                        motor.hablar(&texto, &ajustes, &vigente);
                    }
                }
            });
            if let Ok(hilo) = hilo {
                *servicio.cola.lock() = Some(envio);
                *servicio.hilo.lock() = Some(hilo);
            }
        }
        servicio
    }

    /// Servicio que solo registra los mensajes, sin hablar.
    pub fn muda(ajustes: Ajustes) -> Self {
        ServicioVoz {
            compartido: Arc::new(Compartido {
                ajustes: Mutex::new(ajustes.acotados()),
                historial: Mutex::default(),
                generacion: AtomicU64::new(0),
            }),
            cola: Mutex::new(None),
            hilo: Mutex::new(None),
        }
    }

    pub fn activa(&self) -> bool {
        self.cola.lock().is_some()
    }

    pub fn ajustes(&self) -> Ajustes {
        self.compartido.ajustes.lock().clone()
    }

    /// Cambia voz, velocidad, volumen y tono; surte efecto en el siguiente
    /// mensaje.
    pub fn establecer_ajustes(&self, ajustes: Ajustes) {
        *self.compartido.ajustes.lock() = ajustes.acotados();
    }

    pub fn decir(&self, texto: impl Into<String>) {
        let texto = texto.into();
        if texto.is_empty() {
            return;
        }
        {
            let mut historial = self.compartido.historial.lock();
            if historial.len() == HISTORIAL_MAX {
                historial.pop_front();
            }
            historial.push_back(texto.clone());
        }
        if let Some(cola) = &*self.cola.lock() {
            let _ = cola.send((self.compartido.generacion.load(Ordering::SeqCst), texto));
        }
    }

    /// Calla la voz de inmediato: corta la locución en curso y descarta los
    /// mensajes pendientes. Los que se digan después se hablan con normalidad.
    pub fn silenciar(&self) {
        self.compartido.generacion.fetch_add(1, Ordering::SeqCst);
    }

    /// Calla la voz y espera a que el hilo termine, para que nada siga sonando
    /// tras cerrar la aplicación. Después ya no habla.
    pub fn detener(&self) {
        self.silenciar();
        // Al soltarse la cola, el hilo sale de su bucle.
        *self.cola.lock() = None;
        if let Some(hilo) = self.hilo.lock().take() {
            let _ = hilo.join();
        }
    }

    /// Dicta un texto carácter por carácter.
    pub fn dictar(&self, texto: &str) {
        if !texto.is_empty() {
            self.decir(format!("Escribe: {}", deletrear(texto)));
        }
    }

    /// Dicta la tecla que hay que pulsar a continuación.
    pub fn dictar_caracter(&self, caracter: char, detallado: bool) {
        self.decir(nombrar(caracter, detallado));
    }

    /// Dicta una palabra o una frase.
    pub fn dictar_unidad(&self, texto: &str, detallado: bool) {
        self.decir(describir_unidad(texto, detallado));
    }

    pub fn error(&self, esperado: char, detallado: bool) {
        self.decir(format!("Error. Esperado {}", nombrar(esperado, detallado)));
    }

    pub fn historial(&self) -> Vec<String> {
        self.compartido.historial.lock().iter().cloned().collect()
    }
}

impl Drop for ServicioVoz {
    fn drop(&mut self) {
        self.detener();
    }
}

/// Voces instaladas en el sistema; vacía si no hay motor.
pub fn listar_voces() -> Vec<Voz> {
    motor::listar_voces()
}

fn elegir_voz(voces: &[Voz], preferida: Option<&str>) -> Option<String> {
    if let Some(p) = preferida {
        if voces.iter().any(|v| v.id == p) {
            return Some(p.into());
        }
    }
    voces
        .iter()
        .find(|v| {
            let (nombre, id) = (v.nombre.to_lowercase(), v.id.to_lowercase());
            nombre.contains("spanish") || nombre.contains("espan") || nombre.contains("españ") || id.contains("es-")
                || id.contains("es_")
        })
        .map(|v| v.id.clone())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn voz(id: &str, nombre: &str) -> Voz {
        Voz { id: id.into(), nombre: nombre.into() }
    }

    #[test]
    fn elige_la_preferida_o_una_en_espanol() {
        let voces = [voz("en", "English"), voz("roa/es", "Spanish_(Spain)"), voz("x", "Otra")];
        assert_eq!(elegir_voz(&voces, Some("x")).as_deref(), Some("x"));
        assert_eq!(elegir_voz(&voces, Some("desinstalada")).as_deref(), Some("roa/es"));
        assert_eq!(elegir_voz(&voces[..1], None), None);
    }
}
