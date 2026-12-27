//! Pestaña Ejercicios, común al profesor y al usuario autónomo: lista de
//! ejercicios y su gestión, a mano o con IA.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use casimiro_nucleo::Resultado;
use casimiro_nucleo::controladores::ejercicios::GestionEjercicios;
use casimiro_nucleo::modelos::lecciones::{CambiosLeccion, Leccion, NuevaLeccion};
use casimiro_nucleo::servicios::ia::EjercicioGenerado;
use casimiro_nucleo::servicios::voz::ServicioVoz;
use wxdragon::prelude::*;

use crate::accesibilidad::{etiquetar, fuente};
use crate::criterios::titulo_leccion;
use crate::interfaz::{
    BORDE, Dialogo, Icono, al, avisar, boton, confirmar, en_segundo_plano, fila, horizontal, mensaje_error,
    pedir_opcion, rejilla, texto, vertical,
};

const EXTENSION: &str = ".json";
const FILTRO: &str = "Ejercicios de Casimiro (*.json)|*.json";

type Gestor = Arc<dyn GestionEjercicios>;

pub struct PaginaEjercicios {
    pub panel: Panel,
    lista: ListBox,
    estado_ia: StaticText,
    gestor: Gestor,
    voz: Arc<ServicioVoz>,
    ejercicios: RefCell<Vec<Leccion>>,
    /// Avisa a la vista de que la lista cambió, para poner al día otras pestañas.
    al_cambiar: Box<dyn Fn()>,
}

impl PaginaEjercicios {
    pub fn nueva(
        parent: &impl WxWidget,
        gestor: Gestor,
        voz: Arc<ServicioVoz>,
        al_cambiar: impl Fn() + 'static,
    ) -> Rc<Self> {
        let panel = Panel::builder(parent).build();
        let sizer = vertical();
        let instruccion = texto(
            &panel,
            "Puedes crear, modificar, eliminar, importar y exportar ejercicios. Para crear un nivel nuevo, asigna \
             a un ejercicio el nivel siguiente al más alto.",
            13,
        );
        instruccion.wrap(880);
        sizer.add(&instruccion, 0, BORDE, 10);
        let lista = ListBox::builder(&panel).build();
        fuente(&lista, 14);
        etiquetar(&lista, "Lista de ejercicios");
        sizer.add(&lista, 1, BORDE | SizerFlag::Expand, 10);
        let estado_ia = texto(&panel, "", 13);
        sizer.add(&estado_ia, 0, SizerFlag::Left | SizerFlag::Right, 10);

        let botones = horizontal();
        let crear = |rotulo: &str, nombre: &str| {
            let b = boton(&panel, rotulo, nombre, 14);
            botones.add(&b, 0, BORDE, 5);
            b
        };
        let nuevo = crear("Nuevo", "Crear un ejercicio nuevo escribiendo su contenido");
        let con_ia = crear(
            "Generar con IA",
            "Crear un ejercicio nuevo generando su contenido con inteligencia artificial a partir del nivel, el \
             tema y sus instrucciones",
        );
        let editar = crear("Modificar", "Modificar el ejercicio seleccionado");
        let eliminar = crear("Eliminar", "Eliminar el ejercicio seleccionado");
        let importar = crear("Importar", "Añadir los ejercicios de un archivo exportado desde Casimiro");
        let exportar =
            crear("Exportar", "Guardar el ejercicio seleccionado o todos en un archivo para compartirlos");
        sizer.add_sizer(&botones, 0, BORDE, 5);
        panel.set_sizer(sizer, true);

        let pagina = Rc::new(PaginaEjercicios {
            panel,
            lista,
            estado_ia,
            gestor,
            voz,
            ejercicios: RefCell::default(),
            al_cambiar: Box::new(al_cambiar),
        });
        nuevo.on_click(al(&pagina, |p| p.crear(false)));
        con_ia.on_click(al(&pagina, |p| p.crear(true)));
        editar.on_click(al(&pagina, Self::editar));
        eliminar.on_click(al(&pagina, Self::eliminar));
        importar.on_click(al(&pagina, Self::importar));
        exportar.on_click(al(&pagina, Self::exportar));
        lista.on_item_double_clicked(al(&pagina, Self::editar));
        pagina.cargar();
        pagina
    }

    pub fn enfocar(&self) {
        self.actualizar_estado_ia();
        self.lista.set_focus();
    }

    fn motivo_sin_ia(&self) -> Option<String> {
        motivo_sin_ia(&self.gestor)
    }

    fn actualizar_estado_ia(&self) {
        self.estado_ia.set_label(&match self.motivo_sin_ia() {
            None => "Inteligencia artificial disponible.".into(),
            Some(motivo) => format!("IA no disponible: {motivo}"),
        });
        self.panel.layout();
    }

    fn cargar(&self) {
        let ejercicios = self.gestor.listar_ejercicios().unwrap_or_else(|e| {
            self.voz.decir(mensaje_error(&e));
            Vec::new()
        });
        self.lista.clear();
        for leccion in &ejercicios {
            self.lista.append(&titulo_leccion(leccion));
        }
        if !ejercicios.is_empty() {
            self.lista.set_selection(0, true);
        }
        self.ejercicios.replace(ejercicios);
        self.actualizar_estado_ia();
    }

    /// Tras un cambio: recarga la lista, avisa a la vista y lo anuncia.
    fn cambiado(&self, mensaje: String) {
        self.cargar();
        (self.al_cambiar)();
        self.voz.decir(mensaje);
    }

    fn seleccionado(&self) -> Option<Leccion> {
        self.ejercicios.borrow().get(self.lista.get_selection()? as usize).cloned()
    }

    fn mostrar_error(&self, error: impl ToString, titulo: &str) {
        avisar(&self.panel, &error.to_string(), titulo, Icono::Error);
    }

    fn crear(&self, con_ia: bool) {
        if con_ia {
            if let Some(motivo) = self.motivo_sin_ia() {
                avisar(&self.panel, &motivo, "IA no disponible", Icono::Informacion);
                self.voz.decir(motivo);
                return;
            }
        }
        let Some(datos) = editar_ejercicio(&self.panel, &self.gestor, None, con_ia) else { return };
        let nombre = datos.nombre.clone();
        match self.gestor.crear_ejercicio(datos) {
            Ok(_) => self.cambiado(format!("Ejercicio {nombre} creado.")),
            Err(e) => self.mostrar_error(e, "Error"),
        }
    }

    fn editar(self: &Rc<Self>) {
        let Some(leccion) = self.seleccionado() else { return };
        let Some(datos) = editar_ejercicio(&self.panel, &self.gestor, Some(&leccion), false) else { return };
        let nombre = datos.nombre.clone();
        let cambios = CambiosLeccion {
            nivel: Some(datos.nivel),
            nombre: Some(datos.nombre),
            contenido: Some(datos.contenido),
            descripcion: Some(datos.descripcion),
            instrucciones: Some(datos.instrucciones),
        };
        match self.gestor.actualizar_ejercicio(leccion.id, cambios) {
            Ok(()) => self.cambiado(format!("Ejercicio {nombre} actualizado.")),
            Err(e) => self.mostrar_error(e, "Error"),
        }
    }

    fn eliminar(self: &Rc<Self>) {
        let Some(leccion) = self.seleccionado() else { return };
        let pregunta = format!(
            "¿Eliminar el ejercicio {}? Se borrará también el historial de todos los que lo practicaron. Esta \
             acción no se puede deshacer.",
            leccion.nombre
        );
        if !confirmar(&self.panel, &pregunta, "Confirmar eliminación") {
            return;
        }
        match self.gestor.eliminar_ejercicio(leccion.id) {
            Ok(()) => self.cambiado(format!("Ejercicio {} eliminado.", leccion.nombre)),
            Err(e) => self.mostrar_error(e, "Error"),
        }
    }

    fn importar(self: &Rc<Self>) {
        let dialogo = FileDialog::builder(&self.panel)
            .with_message("Importar ejercicios")
            .with_wildcard(FILTRO)
            .with_style(FileDialogStyle::Open | FileDialogStyle::FileMustExist)
            .build();
        if dialogo.show_modal() != ID_OK {
            return;
        }
        let Some(ruta) = dialogo.get_path() else { return };
        match self.gestor.importar_ejercicios(Path::new(&ruta)) {
            Ok(importados) => self.cambiado(format!("{} ejercicios importados.", importados.len())),
            Err(e) => {
                self.mostrar_error(&e, "Error al importar");
                self.voz.decir(format!("Error al importar: {e}"));
            }
        }
    }

    fn exportar(self: &Rc<Self>) {
        if self.ejercicios.borrow().is_empty() {
            self.voz.decir("No hay ejercicios que exportar.");
            return;
        }
        let leccion = self.seleccionado();
        let uno = leccion.as_ref().map(|l| format!("Solo el seleccionado: {}", l.nombre));
        let opciones: Vec<&str> = uno.as_deref().into_iter().chain(["Todos los ejercicios"]).collect();
        let Some(elegida) =
            pedir_opcion(&self.panel, "¿Qué ejercicios quieres exportar?", "Exportar ejercicios", &opciones, 0)
        else {
            return;
        };
        let solo = leccion.filter(|_| elegida == 0);
        let nombre = solo.as_ref().map_or("ejercicios".into(), |l| nombre_de_archivo(&l.nombre));
        let dialogo = FileDialog::builder(&self.panel)
            .with_message("Exportar ejercicios")
            .with_default_file(&format!("{nombre}{EXTENSION}"))
            .with_wildcard(FILTRO)
            .with_style(FileDialogStyle::Save | FileDialogStyle::OverwritePrompt)
            .build();
        if dialogo.show_modal() != ID_OK {
            return;
        }
        let Some(mut ruta) = dialogo.get_path() else { return };
        if !ruta.to_lowercase().ends_with(EXTENSION) {
            ruta += EXTENSION;
        }
        let ids = solo.map(|l| [l.id]);
        match self.gestor.exportar_ejercicios(Path::new(&ruta), ids.as_ref().map(|i| i.as_slice())) {
            Ok(cantidad) => self.voz.decir(format!("{cantidad} ejercicios exportados.")),
            Err(e) => {
                self.mostrar_error(&e, "Error al exportar");
                self.voz.decir(format!("Error al exportar: {e}"));
            }
        }
    }
}

fn motivo_sin_ia(gestor: &Gestor) -> Option<String> {
    (!gestor.ia_disponible())
        .then(|| gestor.motivo_ia_no_disponible().unwrap_or_else(|| "IA no disponible.".into()))
}

/// Cambia los caracteres que Windows no admite en nombres de archivo.
fn nombre_de_archivo(nombre: &str) -> String {
    nombre.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_")
}

/// Controles del editor que usa la generación con IA. `abierto` indica que el
/// diálogo sigue en pantalla: la respuesta puede llegar después de cerrarlo.
struct Editor {
    ventana: Dialog,
    abierto: Cell<bool>,
    gestor: Gestor,
    nivel: SpinCtrl,
    contenido: TextCtrl,
    instrucciones: TextCtrl,
    tema: TextCtrl,
    generar: Button,
}

/// Abre el editor de un ejercicio y devuelve lo escrito, o `None` si se cancela.
/// Con `con_ia` el foco empieza en las instrucciones para la IA.
fn editar_ejercicio(
    parent: &Panel,
    gestor: &Gestor,
    leccion: Option<&Leccion>,
    con_ia: bool,
) -> Option<NuevaLeccion> {
    let titulo = match leccion {
        Some(_) => "Modificar ejercicio",
        None if con_ia => "Nuevo ejercicio con IA",
        None => "Nuevo ejercicio",
    };
    let d = Dialogo::nuevo(parent, titulo, 560, 720);
    let v = &d.ventana;
    let campos = rejilla(8);
    let nombre = fila(v, &campos, "Nombre", "Nombre del ejercicio", || TextCtrl::builder(v).build());
    // Hasta un nivel más que el más alto existente: así se crea un nivel nuevo.
    let nuevo = gestor.nivel_maximo().unwrap_or(0) + 1;
    let ayuda = format!("Nivel del ejercicio, de 1 a {nuevo}. El nivel {nuevo} crea un nivel nuevo");
    let nivel = fila(v, &campos, "Nivel", &ayuda, || {
        SpinCtrl::builder(v).with_range(1, nuevo as i32).with_initial_value(1).build()
    });
    let descripcion = fila(v, &campos, "Descripción", "Descripción breve del ejercicio", || {
        TextCtrl::builder(v).build()
    });
    d.sizer.add_sizer(&campos, 0, BORDE | SizerFlag::Expand, 15);

    let lados = SizerFlag::Left | SizerFlag::Right;
    let varias_lineas = |rotulo: &str, nombre: &str, alto: i32| {
        let rotulo = texto(v, rotulo, 13);
        rotulo.wrap(520);
        d.sizer.add(&rotulo, 0, lados, 15);
        let t = TextCtrl::builder(v).with_style(TextCtrlStyle::MultiLine).build();
        fuente(&t, 14);
        etiquetar(&t, nombre);
        t.set_min_size(Size::new(-1, alto));
        d.sizer.add(&t, 1, BORDE | SizerFlag::Expand, 15);
        t
    };
    let contenido = varias_lineas("Texto que se escribirá al practicar:", "Contenido del ejercicio", 90);
    // La explicación generada ocupa varias líneas: se leen sin desplazarse.
    let instrucciones = varias_lineas(
        "Instrucciones (guían a la IA; al generar se convierten en la explicación que se leerá al practicar):",
        "Instrucciones del ejercicio. Guían la generación con IA y, tras generar, se sustituyen por la \
         explicación que se dictará al comenzar la práctica",
        150,
    );

    let fila_ia = horizontal();
    let rotulo = StaticText::builder(v).with_label("Tema").build();
    let tema = TextCtrl::builder(v).build();
    etiquetar(&tema, "Tema opcional para la generación con IA");
    // El botón queda siempre habilitado: si la IA no está disponible, al pulsarlo
    // se explica el motivo (uno deshabilitado no se alcanza con Tab).
    let generar = Button::builder(v).with_label("Generar con IA").build();
    etiquetar(
        &generar,
        "Generar el contenido con inteligencia artificial según nivel, tema e instrucciones. Revísalo antes de \
         guardar",
    );
    fila_ia.add(&rotulo, 0, SizerFlag::AlignCenterVertical, 0);
    fila_ia.add(&tema, 1, SizerFlag::Expand | lados, 8);
    fila_ia.add(&generar, 0, SizerFlag::AlignCenterVertical, 0);
    d.sizer.add_sizer(&fila_ia, 0, SizerFlag::Expand | lados | SizerFlag::Bottom, 15);
    let aceptar = d.preparar();

    let ventana = d.ventana;
    aceptar.on_click(move |evento| {
        let vacio = |campo: &TextCtrl| campo.get_value().trim().is_empty();
        let (mensaje, titulo, campo) = if vacio(&nombre) {
            ("Escribe un nombre.", "Falta el nombre", nombre)
        } else if vacio(&contenido) {
            ("Escribe el contenido o genéralo con IA.", "Falta el contenido", contenido)
        } else {
            return;
        };
        evento.event.skip(false);
        avisar(&ventana, mensaje, titulo, Icono::Ninguno);
        campo.set_focus();
    });
    if let Some(l) = leccion {
        nombre.set_value(&l.nombre);
        nivel.set_value(l.nivel as i32);
        descripcion.set_value(&l.descripcion);
        contenido.set_value(&l.contenido);
        instrucciones.set_value(&l.instrucciones);
    }
    if con_ia { instrucciones.set_focus() } else { nombre.set_focus() }

    let editor = Rc::new(Editor {
        ventana,
        abierto: Cell::new(true),
        gestor: gestor.clone(),
        nivel,
        contenido,
        instrucciones,
        tema,
        generar,
    });
    generar.on_click(al(&editor, Editor::generar));
    let aceptado = d.mostrar();
    editor.abierto.set(false);
    let leer = |campo: &TextCtrl| campo.get_value().trim().to_string();
    aceptado.then(|| NuevaLeccion {
        nivel: nivel.value().into(),
        nombre: leer(&nombre),
        contenido: leer(&contenido),
        descripcion: leer(&descripcion),
        instrucciones: leer(&instrucciones),
        ..NuevaLeccion::default()
    })
}

impl Editor {
    fn generar(self: &Rc<Self>) {
        if let Some(motivo) = motivo_sin_ia(&self.gestor) {
            return avisar(&self.ventana, &motivo, "IA no disponible", Icono::Informacion);
        }
        self.generar.enable(false);
        self.generar.set_label("Generando…");
        let gestor = self.gestor.clone();
        let nivel = self.nivel.value().into();
        let tema = self.tema.get_value();
        // Las instrucciones también guían a la IA, no solo se leen al practicar.
        let instrucciones = self.instrucciones.get_value();
        let editor = self.clone();
        en_segundo_plano(
            move || gestor.generar_contenido_ia(nivel, &tema, &instrucciones),
            move |resultado| editor.generado(resultado),
        );
    }

    fn generado(&self, resultado: Resultado<EjercicioGenerado>) {
        if !self.abierto.get() {
            return;
        }
        self.generar.enable(true);
        self.generar.set_label("Generar con IA");
        let generado = match resultado {
            Ok(generado) => generado,
            Err(e) => return avisar(&self.ventana, &e.to_string(), "Error de IA", Icono::Error),
        };
        self.contenido.set_value(&generado.contenido);
        // Las instrucciones se sustituyen por la explicación redactada para quien
        // practica, que es lo que se leerá. Se puede retocar antes de guardar.
        if !generado.explicacion.is_empty() {
            self.instrucciones.set_value(&generado.explicacion);
        }
        self.contenido.set_focus();
    }
}
