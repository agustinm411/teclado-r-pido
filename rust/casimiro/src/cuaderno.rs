//! Cuaderno de pestañas accesible, compartido por los paneles con configuración.
//!
//! Al cambiar de pestaña dicta su nombre y lleva el foco al control principal de
//! la página. Ctrl+1, Ctrl+2… saltan a cada pestaña; Ctrl+Tab y Ctrl+Mayús+Tab
//! pasan a la siguiente y a la anterior (GTK no lo hace por sí mismo).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use casimiro_nucleo::servicios::voz::ServicioVoz;
use wxdragon::prelude::*;

use crate::accesibilidad::{etiquetar, fuente};
use crate::interfaz::diferir;

struct Pagina {
    anuncio: String,
    foco: Rc<dyn Fn()>,
}

#[derive(Clone)]
pub struct Cuaderno {
    pub control: Notebook,
    paginas: Rc<RefCell<Vec<Pagina>>>,
}

impl Cuaderno {
    pub fn nuevo(parent: &impl WxWidget, voz: Arc<ServicioVoz>) -> Self {
        let control = Notebook::builder(parent).build();
        fuente(&control, 14);
        etiquetar(&control, "Pestañas. Control más Tab cambia de pestaña; Control más un número salta a ella");
        let cuaderno = Cuaderno { control, paginas: Rc::default() };
        let paginas = cuaderno.paginas.clone();
        control.on_page_changed(move |e| {
            // Los cambios de los cuadros internos no llegan aquí con página.
            let indice = e.get_selection().and_then(|i| usize::try_from(i).ok());
            let paginas = paginas.borrow();
            let Some(pagina) = indice.and_then(|i| paginas.get(i)) else { return };
            voz.decir(pagina.anuncio.clone());
            let foco = pagina.foco.clone();
            diferir(move || foco());
        });
        cuaderno
    }

    /// Añade una página. `foco` da el foco a su control principal al abrirla y
    /// `descripcion` se dicta tras el título.
    pub fn anadir(&self, pagina: &Panel, titulo: &str, descripcion: &str, foco: impl Fn() + 'static) {
        // Primero en el cuaderno: añadir la primera página puede emitir un
        // cambio de pestaña que no debe dictarse.
        self.control.add_page(pagina, titulo, false, None);
        self.paginas.borrow_mut().push(Pagina {
            anuncio: format!("Pestaña {titulo}. {descripcion}").trim().into(),
            foco: Rc::new(foco),
        });
    }

    pub fn ir_a(&self, indice: usize) {
        if indice < self.control.get_page_count() && self.control.selection() != indice as i32 {
            self.control.set_selection(indice);
        }
    }

    /// Pasa a la pestaña contigua, dando la vuelta al llegar al final.
    fn avanzar(&self, paso: i32) {
        let total = self.control.get_page_count() as i32;
        if total > 0 {
            self.ir_a((self.control.selection() + paso).rem_euclid(total) as usize);
        }
    }

    /// Atiende Ctrl+1…9 y Ctrl+Tab en el panel que contiene el cuaderno.
    pub fn atender_teclas_de(&self, panel: &Panel) {
        let cuaderno = self.clone();
        panel.on_char_hook(move |evento| {
            let WindowEventData::Keyboard(tecla) = &evento else { return };
            if !tecla.control_down() || tecla.alt_down() {
                return;
            }
            let codigo = tecla.get_key_code().unwrap_or(0);
            let numero = codigo - '0' as i32;
            if codigo == WXK_TAB {
                cuaderno.avanzar(if tecla.shift_down() { -1 } else { 1 });
            } else if (1..=9).contains(&numero) {
                cuaderno.ir_a(numero as usize - 1);
            } else {
                return;
            }
            evento.skip(false);
        });
    }
}
