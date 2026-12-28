//! Piezas comunes de las vistas: controles con fuente y nombre accesible,
//! avisos, diálogos y tareas en segundo plano.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use relieve_nucleo::Error;
use wxdragon::prelude::*;

use crate::accesibilidad::{etiquetar, fuente};

pub const BORDE: SizerFlag = SizerFlag::All;

pub fn vertical() -> BoxSizer {
    BoxSizer::builder(Orientation::Vertical).build()
}

pub fn horizontal() -> BoxSizer {
    BoxSizer::builder(Orientation::Horizontal).build()
}

/// Rejilla de dos columnas: etiqueta y control. La segunda se ensancha.
pub fn rejilla(espacio: i32) -> FlexGridSizer {
    let rejilla = FlexGridSizer::builder(0, 2).with_vgap(espacio).with_hgap(espacio).build();
    rejilla.add_growable_col(1, 1);
    rejilla
}

pub fn texto(parent: &impl WxWidget, contenido: &str, tamano: i32) -> StaticText {
    let t = StaticText::builder(parent).with_label(contenido).build();
    fuente(&t, tamano);
    t
}

pub fn boton(parent: &impl WxWidget, rotulo: &str, nombre: &str, tamano: i32) -> Button {
    let b = Button::builder(parent).with_label(rotulo).build();
    etiquetar(&b, nombre);
    fuente(&b, tamano);
    b
}

pub fn casilla(parent: &impl WxWidget, rotulo: &str, nombre: &str) -> CheckBox {
    let c = CheckBox::builder(parent).with_label(rotulo).build();
    etiquetar(&c, nombre);
    fuente(&c, 13);
    c
}

/// Añade a la rejilla la etiqueta visual y luego su control. Se crean en ese
/// orden: los lectores de pantalla asocian la etiqueta con lo que la sigue.
pub fn fila<W: WxWidget>(
    parent: &impl WxWidget,
    rejilla: &FlexGridSizer,
    etiqueta: &str,
    nombre: &str,
    crear: impl FnOnce() -> W,
) -> W {
    let rotulo = StaticText::builder(parent).with_label(etiqueta).build();
    rejilla.add(&rotulo, 0, SizerFlag::AlignCenterVertical, 0);
    let control = crear();
    etiquetar(&control, nombre);
    rejilla.add(&control, 1, SizerFlag::Expand, 0);
    control
}

/// Texto con el que se anuncia un error de una operación.
pub fn mensaje_error(error: &Error) -> String {
    format!("Error: {error}")
}

/// Adapta un método de una vista a un manejador de eventos.
pub fn al<V: 'static, E>(vista: &Rc<V>, metodo: fn(&Rc<V>)) -> impl FnMut(E) + 'static {
    let vista = vista.clone();
    move |_| metodo(&vista)
}

/// Rellena un selector con las opciones dadas.
pub fn rellenar_selector<'a>(selector: &Choice, opciones: impl IntoIterator<Item = &'a str>) {
    selector.clear();
    opciones.into_iter().for_each(|o| selector.append(o));
}

// --- avisos y diálogos ---------------------------------------------------------

thread_local! {
    static ABIERTOS: Cell<u32> = const { Cell::new(0) };
}

/// Muestra un diálogo y lleva la cuenta de los abiertos.
pub fn modal<T>(mostrar: impl FnOnce() -> T) -> T {
    ABIERTOS.set(ABIERTOS.get() + 1);
    let resultado = mostrar();
    ABIERTOS.set(ABIERTOS.get() - 1);
    resultado
}

/// Indica si hay un diálogo abierto, para no poner otro encima.
pub fn hay_dialogo() -> bool {
    ABIERTOS.get() > 0
}

pub enum Icono {
    Ninguno,
    Informacion,
    Aviso,
    Error,
}

/// Muestra un mensaje con un botón Aceptar.
pub fn avisar(parent: &dyn WxWidget, mensaje: &str, titulo: &str, icono: Icono) {
    let estilo = MessageDialogStyle::OK
        | match icono {
            Icono::Ninguno => MessageDialogStyle::IconNone,
            Icono::Informacion => MessageDialogStyle::IconInformation,
            Icono::Aviso => MessageDialogStyle::IconWarning,
            Icono::Error => MessageDialogStyle::IconError,
        };
    let dialogo = MessageDialog::builder(parent, mensaje, titulo).with_style(estilo).build();
    dialogo.set_ok_cancel_labels("Aceptar", "Cancelar");
    modal(|| dialogo.show_modal());
}

/// Pregunta de sí o no; por seguridad, la respuesta por defecto es no.
pub fn confirmar(parent: &dyn WxWidget, mensaje: &str, titulo: &str) -> bool {
    let estilo = MessageDialogStyle::YesNo | MessageDialogStyle::NoDefault | MessageDialogStyle::IconWarning;
    let dialogo = MessageDialog::builder(parent, mensaje, titulo).with_style(estilo).build();
    dialogo.set_yes_no_labels("Sí", "No");
    modal(|| dialogo.show_modal()) == ID_YES
}

/// Pide un texto; `None` si se cancela.
pub fn pedir_texto(parent: &dyn WxWidget, mensaje: &str, titulo: &str, valor: &str) -> Option<String> {
    let d = Dialogo::nuevo(parent, titulo, 480, 0);
    d.explicar(mensaje);
    let campo = TextCtrl::builder(&d.ventana).with_value(valor).build();
    fuente(&campo, 14);
    etiquetar(&campo, mensaje);
    d.sizer.add(&campo, 0, SizerFlag::Expand | SizerFlag::Left | SizerFlag::Right, 15);
    d.preparar();
    campo.set_focus();
    campo.select_all();
    d.mostrar().then(|| campo.get_value())
}

/// Pide elegir una opción de una lista; `None` si se cancela.
pub fn pedir_opcion(
    parent: &dyn WxWidget,
    mensaje: &str,
    titulo: &str,
    opciones: &[&str],
    elegida: usize,
) -> Option<usize> {
    let d = Dialogo::nuevo(parent, titulo, 480, 320);
    d.explicar(mensaje);
    let lista = ListBox::builder(&d.ventana).build();
    fuente(&lista, 14);
    etiquetar(&lista, mensaje);
    opciones.iter().for_each(|o| lista.append(o));
    lista.set_selection(elegida as u32, true);
    d.sizer.add(&lista, 1, SizerFlag::Expand | SizerFlag::Left | SizerFlag::Right, 15);
    d.preparar();
    let ventana = d.ventana;
    lista.on_item_double_clicked(move |_| ventana.end_modal(ID_OK));
    lista.set_focus();
    if !d.mostrar() {
        return None;
    }
    lista.get_selection().map(|i| i as usize)
}

/// Diálogo propio con botones Aceptar y Cancelar. Se destruye al soltarlo.
pub struct Dialogo {
    pub ventana: Dialog,
    pub sizer: BoxSizer,
    tamano: (i32, i32),
}

impl Dialogo {
    pub fn nuevo(parent: &dyn WxWidget, titulo: &str, ancho: i32, alto: i32) -> Self {
        let ventana = Dialog::builder(parent, titulo)
            .with_style(DialogStyle::DefaultDialogStyle | DialogStyle::ResizeBorder)
            .build();
        Dialogo { ventana, sizer: vertical(), tamano: (ancho, alto) }
    }

    /// Texto explicativo al principio del diálogo.
    pub fn explicar(&self, mensaje: &str) {
        let t = texto(&self.ventana, mensaje, 13);
        t.wrap(self.tamano.0 - 40);
        self.sizer.add(&t, 0, BORDE, 15);
    }

    /// Añade los botones y ajusta el tamaño al contenido. Se llama después de
    /// crear los campos: el orden de creación es el de tabulación. Devuelve el
    /// botón Aceptar.
    pub fn preparar(&self) -> Button {
        self.preparar_con("Aceptar", Some("Cancelar"))
    }

    /// Como [`Self::preparar`], solo con Aceptar: no hay nada que cancelar.
    pub fn preparar_informativo(&self) {
        self.preparar_con("Aceptar", None);
    }

    /// Como [`Self::preparar`], con los rótulos de los botones.
    pub fn preparar_con(&self, aceptar: &str, cancelar: Option<&str>) -> Button {
        let aceptar = Button::builder(&self.ventana).with_id(ID_OK).with_label(aceptar).build();
        aceptar.set_default();
        let botones = horizontal();
        botones.add_stretch_spacer(1);
        botones.add(&aceptar, 0, BORDE, 5);
        if let Some(rotulo) = cancelar {
            let boton = Button::builder(&self.ventana).with_id(ID_CANCEL).with_label(rotulo).build();
            botones.add(&boton, 0, BORDE, 5);
        }
        self.sizer.add_sizer(&botones, 0, BORDE | SizerFlag::Expand, 10);
        self.ventana.set_affirmative_id(ID_OK);
        self.ventana.set_escape_id(if cancelar.is_some() { ID_CANCEL } else { ID_OK });
        self.ventana.set_sizer_and_fit(self.sizer, true);
        let justo = self.ventana.get_size();
        self.ventana.set_size(Size::new(justo.width.max(self.tamano.0), justo.height.max(self.tamano.1)));
        self.ventana.centre();
        aceptar
    }

    /// Muestra el diálogo; `true` si se acepta.
    pub fn mostrar(&self) -> bool {
        modal(|| self.ventana.show_modal()) == ID_OK
    }
}

impl Drop for Dialogo {
    fn drop(&mut self) {
        self.ventana.destroy();
    }
}

// --- tareas diferidas y en segundo plano ------------------------------------------

type Continuacion = Box<dyn FnOnce(Box<dyn Any + Send>)>;

thread_local! {
    /// Lo que hará el hilo de la interfaz al recibir cada resultado. Se queda
    /// en él, así que puede usar controles y vistas.
    static PENDIENTES: RefCell<HashMap<u64, Continuacion>> = RefCell::default();
    static SIGUIENTE: Cell<u64> = const { Cell::new(0) };
}

fn registrar<T: 'static>(accion: impl FnOnce(T) + 'static) -> u64 {
    let id = SIGUIENTE.replace(SIGUIENTE.get() + 1);
    let accion: Continuacion = Box::new(move |valor| {
        if let Ok(valor) = valor.downcast::<T>() {
            accion(*valor);
        }
    });
    PENDIENTES.with_borrow_mut(|p| p.insert(id, accion));
    id
}

fn entregar<T: Send + 'static>(id: u64, valor: T) {
    wxdragon::call_after(Box::new(move || {
        let accion = PENDIENTES.with_borrow_mut(|p| p.remove(&id));
        if let Some(accion) = accion {
            accion(Box::new(valor));
        }
    }));
    wxdragon::app::wake_up_idle();
}

/// Ejecuta la acción cuando termine el evento en curso.
pub fn diferir(accion: impl FnOnce() + 'static) {
    entregar(registrar(move |()| accion()), ());
}

/// Hace un trabajo lento (red) en otro hilo y entrega el resultado en el de la
/// interfaz, para no congelarla.
pub fn en_segundo_plano<T: Send + 'static>(
    trabajo: impl FnOnce() -> T + Send + 'static,
    al_terminar: impl FnOnce(T) + 'static,
) {
    let id = registrar(al_terminar);
    std::thread::spawn(move || entregar(id, trabajo()));
}
