//! Vista para alumno y usuario autónomo.
//!
//! El alumno ve una sola pantalla: la lista de lecciones para practicar. El
//! autónomo es su propio profesor y tiene tres pestañas: Practicar,
//! Configuración y Ejercicios.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use casimiro_nucleo::Resultado;
use casimiro_nucleo::controladores::alumno::ControladorAlumno;
use casimiro_nucleo::modelos::lecciones::Leccion;
use casimiro_nucleo::modelos::sesiones::Sesion;
use casimiro_nucleo::servicios::voz::ServicioVoz;
use wxdragon::prelude::*;

use crate::accesibilidad::{etiquetar, fuente};
use crate::criterios::{Nombres, PanelConfiguracion, titulo_leccion};
use crate::cuaderno::Cuaderno;
use crate::ejercicios::PaginaEjercicios;
use crate::interfaz::{
    BORDE, Icono, al, avisar, boton, en_segundo_plano, horizontal, mensaje_error, pedir_texto, texto, vertical,
};

const INSTRUCCIONES: &str = "Usa las flechas para elegir una lección y pulsa Enter para comenzar.";

/// Lo que la ventana principal hace por la vista.
pub struct AccionesAlumno {
    pub practicar: Box<dyn Fn(Leccion)>,
    pub cerrar_sesion: Box<dyn Fn()>,
}

pub struct VistaAlumno {
    pub panel: Panel,
    practicar: PaginaPracticar,
    /// Solo el autónomo se configura a sí mismo.
    config: Option<PanelConfiguracion>,
    controlador: Arc<ControladorAlumno>,
    voz: Arc<ServicioVoz>,
    acciones: AccionesAlumno,
    lecciones: RefCell<Vec<Leccion>>,
}

/// Lista de lecciones, práctica, ejercicio con IA e historial.
struct PaginaPracticar {
    panel: Panel,
    lista: ListBox,
    practicar: Button,
    con_ia: Button,
    progreso: Button,
}

impl PaginaPracticar {
    fn nueva(parent: &impl WxWidget) -> Self {
        let panel = Panel::builder(parent).build();
        let sizer = vertical();
        sizer.add(&texto(&panel, INSTRUCCIONES, 14), 0, BORDE, 10);
        let lista = ListBox::builder(&panel).build();
        fuente(&lista, 16);
        etiquetar(&lista, "Lista de lecciones disponibles");
        sizer.add(&lista, 1, BORDE | SizerFlag::Expand, 10);
        let practicar = boton(&panel, "Practicar", "Iniciar práctica de la lección seleccionada", 14);
        let con_ia = boton(
            &panel,
            "Ejercicio con IA",
            "Crear un ejercicio nuevo con inteligencia artificial y practicarlo",
            14,
        );
        let progreso = boton(&panel, "Ver mi progreso", "Ver historial de sesiones", 14);
        let botones = horizontal();
        for b in [&practicar, &con_ia, &progreso] {
            botones.add(b, 0, BORDE, 5);
        }
        sizer.add_sizer(&botones, 0, BORDE, 5);
        panel.set_sizer(sizer, true);
        PaginaPracticar { panel, lista, practicar, con_ia, progreso }
    }
}

impl VistaAlumno {
    pub fn nueva(
        parent: &Frame,
        controlador: ControladorAlumno,
        voz: Arc<ServicioVoz>,
        acciones: AccionesAlumno,
    ) -> Rc<Self> {
        let controlador = Arc::new(controlador);
        let panel = Panel::builder(parent).build();
        let sizer = vertical();
        let bienvenida = format!("¡Qué bueno verte, {}!", controlador.usuario().nombre);
        sizer.add(&texto(&panel, &bienvenida, 22), 0, BORDE, 10);

        let cuaderno = controlador.es_autonomo().then(|| Cuaderno::nuevo(&panel, voz.clone()));
        let (practicar, pagina_config) = match &cuaderno {
            Some(c) => {
                sizer.add(&c.control, 1, BORDE | SizerFlag::Expand, 10);
                (PaginaPracticar::nueva(&c.control), Some(pagina_configuracion(&c.control)))
            }
            None => {
                let pagina = PaginaPracticar::nueva(&panel);
                sizer.add(&pagina.panel, 1, SizerFlag::Expand, 0);
                (pagina, None)
            }
        };
        if !controlador.puede_usar_ia() {
            practicar.con_ia.hide();
        }
        let (panel_config, config) = pagina_config.unzip();
        let vista = Rc::new(VistaAlumno {
            panel,
            practicar,
            config,
            controlador,
            voz,
            acciones,
            lecciones: RefCell::default(),
        });
        vista.conectar();
        if let (Some(cuaderno), Some(panel_config)) = (cuaderno, panel_config) {
            vista.preparar_cuaderno(&cuaderno, &panel_config);
        }

        let cerrar = boton(&panel, "Cerrar sesión", "Cerrar sesión y volver al inicio", 14);
        cerrar.on_click(al(&vista, |v| (v.acciones.cerrar_sesion)()));
        sizer.add(&cerrar, 0, BORDE, 10);
        panel.set_sizer(sizer, true);

        vista.cargar_lecciones();
        vista.voz.decir(format!(
            "{} lecciones disponibles. Usa las flechas para elegir y pulsa Enter para comenzar.",
            vista.lecciones.borrow().len()
        ));
        vista
    }

    fn conectar(self: &Rc<Self>) {
        let p = &self.practicar;
        p.practicar.on_click(al(self, |v| v.practicar_elegida()));
        p.con_ia.on_click(al(self, Self::ejercicio_con_ia));
        p.progreso.on_click(al(self, |v| v.mostrar_progreso()));
        p.lista.on_item_double_clicked(al(self, |v| v.practicar_elegida()));
        // En Windows la lista no convierte Enter en doble clic, y solo `char_hook`
        // lo recibe: antes que él, el diálogo lo toma para sí. Se consume: en
        // GTK sí lo hace y la práctica empezaría dos veces.
        let vista = self.clone();
        p.lista.on_char_hook(move |evento| {
            let WindowEventData::Keyboard(tecla) = &evento else { return };
            if matches!(tecla.get_key_code(), Some(WXK_RETURN | WXK_NUMPAD_ENTER)) {
                evento.skip(false);
                vista.practicar_elegida();
            }
        });
    }

    fn preparar_cuaderno(self: &Rc<Self>, cuaderno: &Cuaderno, panel_config: &Panel) {
        let vista = self.clone();
        cuaderno.anadir(&self.practicar.panel, "Practicar", INSTRUCCIONES, move || vista.enfocar());

        let vista = self.clone();
        cuaderno.anadir(
            panel_config,
            "Configuración",
            "Ajusta tus criterios de aprobación, las lecciones habilitadas y tus opciones de inteligencia \
             artificial y voz.",
            move || {
                vista.recargar_config();
                if let Some(c) = &vista.config {
                    c.leccion.set_focus();
                }
            },
        );

        let vista = self.clone();
        let ejercicios =
            PaginaEjercicios::nueva(&cuaderno.control, self.controlador.clone(), self.voz.clone(), move || {
                vista.cargar_lecciones();
                vista.recargar_config();
            });
        let pagina = ejercicios.clone();
        cuaderno.anadir(
            &ejercicios.panel,
            "Ejercicios",
            "Lista de tus ejercicios. Botón Nuevo o Generar con IA para crear uno; Importar y Exportar para \
             compartirlos.",
            move || pagina.enfocar(),
        );
        cuaderno.atender_teclas_de(&self.panel);

        let Some(config) = &self.config else { return };
        config.leccion.on_selection_changed(al(self, |v| {
            if let Some(c) = &v.config {
                c.mostrar_criterios();
            }
        }));
        config.guardar.on_click(al(self, |v| v.guardar_criterios()));
        config.todas.on_click(al(self, |v| v.guardar_en_todas()));
        let vista = self.clone();
        config.lecciones.on_toggled(move |e| {
            if let Some(indice) = e.get_selection() {
                vista.marcar_leccion(indice);
            }
        });
        config.opciones[0].on_toggled(al(self, |v| {
            v.cambiar_opcion(0, "Mensajes motivacionales", "activados", "desactivados", |c, si| {
                c.cambiar_mi_motivacion(si)
            })
        }));
        config.opciones[1].on_toggled(al(self, |v| {
            v.cambiar_opcion(1, "Dictado detallado", "activado", "desactivado", |c, si| {
                c.cambiar_mi_dictado_detallado(si)
            })
        }));
        self.recargar_config();
    }

    pub fn enfocar(&self) {
        self.practicar.lista.set_focus();
    }

    /// Devuelve el valor o anuncia el error.
    fn anunciar_error<T>(&self, resultado: Resultado<T>) -> Option<T> {
        resultado.map_err(|e| self.voz.decir(mensaje_error(&e))).ok()
    }

    // --- Practicar ---------------------------------------------------------------

    /// Rellena la lista y mantiene elegida la misma lección.
    fn cargar_lecciones(&self) {
        let lecciones = self.anunciar_error(self.controlador.lecciones_disponibles()).unwrap_or_default();
        let anterior = self.leccion_elegida().map(|l| l.id);
        let lista = &self.practicar.lista;
        lista.clear();
        for leccion in &lecciones {
            lista.append(&titulo_leccion(leccion));
        }
        if !lecciones.is_empty() {
            let indice = lecciones.iter().position(|l| Some(l.id) == anterior).unwrap_or(0);
            lista.set_selection(indice as u32, true);
        }
        self.lecciones.replace(lecciones);
    }

    fn leccion_elegida(&self) -> Option<Leccion> {
        self.lecciones.borrow().get(self.practicar.lista.get_selection()? as usize).cloned()
    }

    fn practicar_elegida(&self) {
        if let Some(leccion) = self.leccion_elegida() {
            (self.acciones.practicar)(leccion);
        }
    }

    fn ejercicio_con_ia(self: &Rc<Self>) {
        let pregunta = "¿Sobre qué tema quieres practicar? Puedes dejarlo vacío.";
        let Some(tema) = pedir_texto(&self.panel, pregunta, "Ejercicio con IA", "") else { return };
        self.practicar.con_ia.enable(false);
        self.voz.decir("Generando ejercicio. Espera un momento.");
        let controlador = self.controlador.clone();
        let vista = self.clone();
        en_segundo_plano(move || controlador.generar_ejercicio_ia(&tema), move |resultado| {
            vista.ejercicio_generado(resultado);
        });
    }

    fn ejercicio_generado(&self, resultado: Resultado<Leccion>) {
        // El panel pudo cerrarse mientras se generaba.
        if !self.panel.is_valid() || !self.panel.is_shown() {
            return;
        }
        self.practicar.con_ia.enable(true);
        match resultado {
            Ok(leccion) => (self.acciones.practicar)(leccion),
            Err(e) => {
                avisar(&self.panel, &e.to_string(), "Error de IA", Icono::Error);
                self.voz.decir("No se pudo generar el ejercicio.");
            }
        }
    }

    fn mostrar_progreso(&self) {
        let Some(sesiones) = self.anunciar_error(self.controlador.historial()) else { return };
        let mensaje = resumen_sesiones(&sesiones)
            .unwrap_or_else(|| "Todavía no tienes sesiones registradas.".into());
        avisar(&self.panel, &mensaje, "Mi progreso", Icono::Informacion);
        self.voz.decir("Mostrando historial de sesiones.");
    }

    // --- Configuración -----------------------------------------------------------

    /// Vuelve a leer lecciones y opciones, conservando la lección elegida.
    fn recargar_config(&self) {
        let Some(config) = &self.config else { return };
        let Some(pares) = self.anunciar_error(self.controlador.lecciones_con_config()) else { return };
        let usuario = self.controlador.usuario();
        let elegida = config.leccion_actual().map(|l| l.id);
        config.mostrar(pares, elegida, &[usuario.motivacion_ia, usuario.dictado_detallado]);
    }

    fn guardado(&self, resultado: Resultado<()>, mensaje: String) {
        match resultado {
            Ok(()) => {
                self.recargar_config();
                self.voz.decir(mensaje);
            }
            Err(e) => {
                avisar(&self.panel, &e.to_string(), "Error", Icono::Error);
                self.voz.decir(mensaje_error(&e));
            }
        }
    }

    fn guardar_criterios(&self) {
        let Some(config) = &self.config else { return };
        let Some(leccion) = config.leccion_actual() else {
            return self.voz.decir("No hay lección que configurar.");
        };
        let (criterios, avance) = config.datos();
        let resultado = self.controlador.cambiar_mis_criterios(leccion.id, criterios, Some(avance));
        self.guardado(resultado, format!("Criterios de aprobación guardados para {}.", leccion.nombre));
    }

    fn guardar_en_todas(&self) {
        let Some(config) = &self.config else { return };
        let (criterios, avance) = config.datos();
        let resultado = self.controlador.cambiar_mis_criterios_todas(criterios, Some(avance));
        self.guardado(resultado, "Criterios de aprobación aplicados a todas las lecciones.".into());
    }

    fn marcar_leccion(&self, indice: u32) {
        let Some(config) = &self.config else { return };
        let Some(leccion) = config.leccion_en(indice) else { return };
        let habilitada = config.lecciones.is_checked(indice);
        let resultado = self.controlador.habilitar_mi_leccion(leccion.id, habilitada);
        if self.anunciar_error(resultado).is_none() {
            config.lecciones.check(indice, !habilitada);
            return;
        }
        // Sin rehacer esta lista (se está atendiendo su evento): basta con releer
        // la configuración y poner al día la pestaña Practicar.
        if let Some(pares) = self.anunciar_error(self.controlador.lecciones_con_config()) {
            config.actualizar(pares);
        }
        self.cargar_lecciones();
        let estado = if habilitada { "habilitada" } else { "deshabilitada" };
        self.voz.decir(format!("Lección {} {estado}.", leccion.nombre));
    }

    fn cambiar_opcion(
        &self,
        indice: usize,
        nombre: &str,
        si: &str,
        no: &str,
        accion: impl FnOnce(&ControladorAlumno, bool) -> Resultado<()>,
    ) {
        let Some(config) = &self.config else { return };
        let casilla = config.opciones[indice];
        let activa = casilla.is_checked();
        if self.anunciar_error(accion(&self.controlador, activa)).is_none() {
            casilla.set_value(!activa);
            return;
        }
        self.voz.decir(format!("{nombre} {}.", if activa { si } else { no }));
    }
}

/// Página de configuración del autónomo, como la del profesor sin el selector de
/// alumno.
fn pagina_configuracion(parent: &Notebook) -> (Panel, PanelConfiguracion) {
    let panel = Panel::builder(parent).build();
    let sizer = vertical();
    let nombres = Nombres {
        guardar: "Guardar mis criterios para la lección elegida",
        todas: "Guardar estos criterios en todas mis lecciones",
        lecciones: "Mis lecciones. Espacio marca o desmarca; el cambio se guarda al momento. Solo las marcadas \
                    aparecen en Practicar",
    };
    let config = PanelConfiguracion::nuevo(&panel, &sizer, nombres, &[OPCION_MOTIVACION, OPCION_DETALLADO]);
    panel.set_sizer(sizer, true);
    (panel, config)
}

pub const OPCION_MOTIVACION: (&str, &str) = (
    "Mensajes motivacionales con IA",
    "Leer un mensaje motivacional con IA al terminar cada práctica. Se guarda al momento",
);
pub const OPCION_DETALLADO: (&str, &str) = (
    "Dictado detallado",
    "La voz indica mayúsculas, tildes, signos de puntuación y saltos de línea. Se guarda al momento",
);

/// Las diez últimas sesiones, una por línea; `None` si no hay.
pub fn resumen_sesiones(sesiones: &[Sesion]) -> Option<String> {
    let linea = |s: &Sesion| {
        format!(
            "{}: PPM {:.0}, precisión {:.0}%, {}",
            s.fecha_legible(),
            s.ppm,
            s.precision_pct,
            if s.aprobada { "aprobada" } else { "no aprobada" }
        )
    };
    (!sesiones.is_empty()).then(|| sesiones.iter().take(10).map(linea).collect::<Vec<_>>().join("\n"))
}
