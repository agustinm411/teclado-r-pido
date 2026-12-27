//! Prueba mínima de accesibilidad: una ventana con cada tipo de control que usa
//! Casimiro, para revisarla con el lector de pantalla de cada sistema.
//!
//!     cargo run -p casimiro --example prueba_accesible

#[allow(dead_code)]
#[path = "../src/accesibilidad.rs"]
mod accesibilidad;

use accesibilidad::etiquetar;
use wxdragon::prelude::*;

fn main() {
    let _ = wxdragon::main(|_| {
        let ventana = Frame::builder().with_title("Prueba accesible").with_size(Size::new(600, 700)).build();
        let cuaderno = Notebook::builder(&ventana).build();
        etiquetar(&cuaderno, "Pestañas de prueba");
        let p = Panel::builder(&cuaderno).build();
        let s = BoxSizer::builder(Orientation::Vertical).build();
        let flags = SizerFlag::All | SizerFlag::Expand;

        s.add(&StaticText::builder(&p).with_label("Texto fijo").build(), 0, flags, 5);
        let campo = TextCtrl::builder(&p).build();
        etiquetar(&campo, "Campo de texto");
        s.add(&campo, 0, flags, 5);
        let clave = TextCtrl::builder(&p).with_style(TextCtrlStyle::Password).build();
        etiquetar(&clave, "Contraseña");
        s.add(&clave, 0, flags, 5);
        let varias = TextCtrl::builder(&p).with_style(TextCtrlStyle::MultiLine).build();
        etiquetar(&varias, "Texto de varias líneas");
        s.add(&varias, 1, flags, 5);
        let lista = ListBox::builder(&p).build();
        lista.set_items(&["Primera lección", "Segunda lección"]);
        etiquetar(&lista, "Lista de lecciones");
        s.add(&lista, 1, flags, 5);
        let marcas = CheckListBox::builder(&p).build();
        marcas.append("Lección marcada");
        marcas.append("Lección sin marcar");
        marcas.check(0, true);
        etiquetar(&marcas, "Lecciones habilitadas");
        s.add(&marcas, 1, flags, 5);
        let selector = Choice::builder(&p).build();
        selector.append("Ana");
        selector.append("Beto");
        selector.set_selection(0);
        etiquetar(&selector, "Alumno que se configura");
        s.add(&selector, 0, flags, 5);
        let numero = SpinCtrl::builder(&p).with_range(0, 200).build();
        etiquetar(&numero, "Palabras por minuto");
        s.add(&numero, 0, flags, 5);
        let barra = Slider::builder(&p).with_value(40).build();
        etiquetar(&barra, "Volumen de la voz");
        s.add(&barra, 0, flags, 5);
        let casilla = CheckBox::builder(&p).with_label("Casilla").build();
        etiquetar(&casilla, "Casilla con nombre propio");
        s.add(&casilla, 0, flags, 5);
        let boton = Button::builder(&p).with_label("Abrir diálogo").build();
        etiquetar(&boton, "Botón que abre un diálogo");
        s.add(&boton, 0, flags, 5);
        boton.on_click(move |_| {
            MessageDialog::builder(&ventana, "Mensaje del diálogo", "Diálogo").build().show_modal();
        });
        p.set_sizer(s, true);
        cuaderno.add_page(&p, "Controles", true, None);
        ventana.show(true);
        campo.set_focus();
    });
}
