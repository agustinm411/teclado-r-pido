//! Utilidades de accesibilidad compartidas por las vistas.

use wxdragon::prelude::*;

pub const TAMANO_FUENTE_MIN: i32 = 12;
pub const TAMANO_FUENTE_MAX: i32 = 48;
pub const TAMANO_FUENTE_DEFECTO: i32 = 18;

/// Pone a un control la fuente legible de la aplicación.
pub fn fuente(control: &impl WxWidget, tamano: i32) {
    if let Some(f) = Font::builder().with_point_size(tamano).with_family(FontFamily::Default).build() {
        control.set_font(&f);
    }
}

/// Asigna el nombre que anuncian los lectores de pantalla.
///
/// En Windows y macOS lo hace wxWidgets (solo para el control en sí: los
/// elementos de una lista conservan su propio texto). En Linux wxWidgets no lo
/// ofrece, así que se escribe directamente en el objeto accesible de GTK.
pub fn etiquetar(control: &impl WxWidget, etiqueta: &str) {
    control.set_name(etiqueta);
    control.set_accessibility_label(etiqueta);
    #[cfg(target_os = "linux")]
    gtk::nombrar(control.get_handle(), etiqueta);
}

#[cfg(target_os = "linux")]
mod gtk {
    use std::ffi::{CStr, CString, c_char, c_int, c_void};

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_container_get_type() -> usize;
        fn gtk_container_forall(c: *mut c_void, f: extern "C" fn(*mut c_void, *mut c_void), datos: *mut c_void);
        fn gtk_widget_get_accessible(w: *mut c_void) -> *mut c_void;
        fn gtk_widget_get_can_focus(w: *mut c_void) -> c_int;
    }
    #[link(name = "gobject-2.0")]
    unsafe extern "C" {
        fn g_type_check_instance_is_a(instancia: *mut c_void, tipo: usize) -> c_int;
    }
    #[link(name = "atk-1.0")]
    unsafe extern "C" {
        fn atk_object_set_name(objeto: *mut c_void, nombre: *const c_char);
    }

    /// Nombra el control y los controles internos que reciben el foco (la lista
    /// dentro de su área desplazable, por ejemplo).
    pub fn nombrar(control: *mut c_void, nombre: &str) {
        let Ok(nombre) = CString::new(nombre) else { return };
        if !control.is_null() {
            // SAFETY: `control` es el GtkWidget vivo del control que se acaba de
            // crear, en el hilo de la interfaz; GTK copia el nombre.
            unsafe { aplicar(control, &nombre) }
        }
    }

    unsafe fn aplicar(widget: *mut c_void, nombre: &CStr) {
        unsafe {
            let accesible = gtk_widget_get_accessible(widget);
            if !accesible.is_null() {
                atk_object_set_name(accesible, nombre.as_ptr());
            }
            if g_type_check_instance_is_a(widget, gtk_container_get_type()) != 0 {
                gtk_container_forall(widget, interno, nombre.as_ptr() as *mut c_void);
            }
        }
    }

    extern "C" fn interno(widget: *mut c_void, nombre: *mut c_void) {
        // SAFETY: GTK llama con cada hijo vivo, y `nombre` sigue prestado por
        // `nombrar` durante el recorrido.
        unsafe {
            if gtk_widget_get_can_focus(widget) != 0 {
                aplicar(widget, CStr::from_ptr(nombre as *const c_char));
            } else if g_type_check_instance_is_a(widget, gtk_container_get_type()) != 0 {
                gtk_container_forall(widget, interno, nombre);
            }
        }
    }
}
