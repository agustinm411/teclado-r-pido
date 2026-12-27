//! Vista de práctica de mecanografía.
//!
//! Solo presenta el estado; la lógica está en `ControladorPractica`. La voz
//! dicta el ejercicio de forma progresiva y cada tecla se verifica al momento.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use casimiro_nucleo::controladores::practica::ControladorPractica;
use wxdragon::prelude::*;
use wxdragon::widgets::textctrl::TextAttr;

use crate::accesibilidad::{
    TAMANO_FUENTE_DEFECTO, TAMANO_FUENTE_MAX, TAMANO_FUENTE_MIN, etiquetar, fuente,
};
use crate::interfaz::{BORDE, al, diferir, horizontal, vertical};

/// Espera tras la última tecla antes de volver al panel.
const ESPERA_FINAL_MS: i32 = 300;

/// Teclas que no escriben nada: con ellas no se reclama el foco para el campo de
/// escritura, así Tab y las flechas sirven para moverse por la pantalla.
fn es_de_navegacion(codigo: i32) -> bool {
    matches!(
        codigo,
        WXK_TAB | WXK_SHIFT | WXK_ALT | WXK_MENU | WXK_WINDOWS_LEFT | WXK_WINDOWS_RIGHT | WXK_WINDOWS_MENU
            | WXK_CAPITAL | WXK_NUMLOCK | WXK_SCROLL | WXK_PAUSE | WXK_INSERT | WXK_DELETE | WXK_BACK | WXK_HOME
            | WXK_END | WXK_PAGEUP | WXK_PAGEDOWN | WXK_LEFT | WXK_RIGHT | WXK_UP | WXK_DOWN | WXK_RETURN
            | WXK_NUMPAD_ENTER | WXK_ESCAPE | WXK_F1..=WXK_F24
    )
}

pub struct VistaPractica {
    pub panel: Panel,
    controlador: RefCell<ControladorPractica>,
    al_terminar: Box<dyn Fn()>,
    tamano: Cell<i32>,
    /// Fondo y texto de cada control antes del alto contraste, si está activo.
    colores_previos: RefCell<Option<Vec<(Colour, Colour)>>>,
    /// Desde que la lección termina (o se sale) hasta que se reemplaza el panel:
    /// evita que cada tecla de la espera vuelva a avisar del final.
    terminando: Cell<bool>,
    temporizador: Timer<Panel>,
    titulo: StaticText,
    instruccion: StaticText,
    objetivo: TextCtrl,
    entrada: TextCtrl,
    siguiente: StaticText,
    metricas: StaticText,
    botones: [Button; 4],
}

impl VistaPractica {
    pub fn nueva(parent: &Frame, controlador: ControladorPractica, al_terminar: impl Fn() + 'static) -> Rc<Self> {
        let panel = Panel::builder(parent).build();
        let sizer = vertical();
        let rotulo = |contenido: &str| StaticText::builder(&panel).with_label(contenido).build();

        let titulo = rotulo(&controlador.estado().leccion.nombre);
        sizer.add(&titulo, 0, BORDE, 10);
        let instruccion = rotulo(
            "Escucha atentamente. La voz te dictará lo que debes escribir y esperará a que lo teclees en el campo \
             de escritura antes de dictar lo siguiente. Pulsa F1 para repetir lo pendiente, F2 para escuchar el \
             siguiente carácter, F3 para escuchar la palabra que estás escribiendo, Control para detener la voz, \
             Escape para salir.",
        );
        sizer.add(&instruccion, 0, BORDE, 10);

        let objetivo = TextCtrl::builder(&panel)
            .with_style(
                TextCtrlStyle::MultiLine | TextCtrlStyle::ReadOnly | TextCtrlStyle::Rich2 | TextCtrlStyle::NoVScroll,
            )
            .build();
        etiquetar(&objetivo, "Texto a escribir");
        sizer.add(&objetivo, 1, BORDE | SizerFlag::Expand, 10);

        // Campo donde se escribe. Un control de texto recibe los caracteres de
        // forma fiable en todas las plataformas; cada uno se procesa y se
        // consume, así queda siempre vacío. Con ProcessEnter y ProcessTab, Intro
        // y Tabulador llegan como caracteres cuando la lección los pide.
        let entrada = TextCtrl::builder(&panel)
            .with_style(TextCtrlStyle::ProcessEnter | TextCtrlStyle::ProcessTab)
            .build();
        etiquetar(&entrada, "Escribe aquí lo que dicta la voz");
        sizer.add(&entrada, 0, BORDE | SizerFlag::Expand, 10);

        let siguiente = rotulo("Siguiente carácter: —");
        sizer.add(&siguiente, 0, BORDE, 10);
        let metricas = rotulo("PPM: 0   Precisión: 100%");
        sizer.add(&metricas, 0, BORDE, 10);

        let fila = horizontal();
        let botones = [
            ("A+  (Ctrl++)", "Aumentar tamaño de fuente"),
            ("A−  (Ctrl+-)", "Disminuir tamaño de fuente"),
            ("Alto contraste  (Ctrl+H)", "Activar o desactivar alto contraste"),
            ("Salir  (Esc)", "Salir de la práctica"),
        ]
        .map(|(rotulo, nombre)| {
            let b = Button::builder(&panel).with_label(rotulo).build();
            etiquetar(&b, nombre);
            fila.add(&b, 0, BORDE, 5);
            b
        });
        sizer.add_sizer(&fila, 0, BORDE, 5);
        panel.set_sizer(sizer, true);

        let vista = Rc::new(VistaPractica {
            panel,
            controlador: RefCell::new(controlador),
            al_terminar: Box::new(al_terminar),
            tamano: Cell::new(TAMANO_FUENTE_DEFECTO),
            colores_previos: RefCell::default(),
            terminando: Cell::new(false),
            temporizador: Timer::new(&panel),
            titulo,
            instruccion,
            objetivo,
            entrada,
            siguiente,
            metricas,
            botones,
        });
        vista.aplicar_fuente();
        vista.instruccion.wrap(700);
        vista.refrescar();

        let [aumentar, disminuir, contraste, salir] = vista.botones;
        aumentar.on_click(al(&vista, |v| v.cambiar_fuente(2)));
        disminuir.on_click(al(&vista, |v| v.cambiar_fuente(-2)));
        contraste.on_click(al(&vista, |v| v.alternar_contraste()));
        salir.on_click(al(&vista, |v| v.salir()));
        vista.temporizador.on_tick(al(&vista, |v| (v.al_terminar)()));

        // `char_hook` atiende las teclas de control: sube desde el control con
        // foco. La escritura se procesa en el `char` del campo, donde el sistema
        // ya compuso las teclas muertas («á», «é»…).
        let v = vista.clone();
        panel.on_char_hook(move |evento| {
            if let WindowEventData::Keyboard(tecla) = &evento {
                if v.tecla_de_control(tecla.get_key_code().unwrap_or(0), tecla.control_down()) {
                    evento.skip(false);
                }
            }
        });
        let v = vista.clone();
        entrada.on_char(move |evento| {
            if let WindowEventData::Keyboard(tecla) = &evento {
                // Ctrl o Alt solos señalan un atajo; juntos son AltGr, necesario
                // para caracteres como la arroba en el teclado español.
                if tecla.control_down() == tecla.alt_down()
                    && v.escribir(tecla.get_key_code().unwrap_or(0), tecla.get_unicode_key())
                {
                    evento.skip(false);
                }
            }
        });
        // Lo que llegue al campo por otra vía (pegar, por ejemplo) no cuenta
        // como escritura: se descarta.
        entrada.on_text_changed(move |_| {
            if !entrada.get_value().is_empty() {
                diferir(move || entrada.change_value(""));
            }
        });
        vista
    }

    /// El foco va al campo de escritura, para teclear sin hacer clic antes.
    pub fn enfocar(&self) {
        self.entrada.set_focus();
    }

    /// Devuelve si la tecla era de control y ya se atendió.
    fn tecla_de_control(&self, codigo: i32, ctrl: bool) -> bool {
        const MAS: i32 = '+' as i32;
        const IGUAL: i32 = '=' as i32;
        const MENOS: i32 = '-' as i32;
        const H: i32 = 'H' as i32;
        match codigo {
            // Pulsar Control (solo o al inicio de un atajo) calla la voz.
            WXK_RAW_CONTROL => self.controlador.borrow().silenciar_voz(),
            WXK_ESCAPE => self.salir(),
            WXK_F1 => self.controlador.borrow().repetir_objetivo(),
            WXK_F2 => self.controlador.borrow().repetir_siguiente(),
            WXK_F3 => self.controlador.borrow().leer_palabra(),
            IGUAL | MAS | WXK_NUMPAD_ADD if ctrl => self.cambiar_fuente(2),
            MENOS | WXK_NUMPAD_SUBTRACT if ctrl => self.cambiar_fuente(-2),
            H if ctrl => self.alternar_contraste(),
            _ => {
                // Tecla de escritura con el foco en otro control: se devuelve al
                // campo para que las siguientes no se pierdan.
                if !self.terminando.get() && !ctrl && !es_de_navegacion(codigo) && !self.entrada.has_focus() {
                    self.entrada.set_focus();
                }
                return false;
            }
        }
        true
    }

    /// Procesa un carácter escrito. Devuelve si lo consumió.
    fn escribir(&self, codigo: i32, unicode: Option<i32>) -> bool {
        if self.terminando.get() {
            return true;
        }
        let caracter = match codigo {
            WXK_RETURN | WXK_NUMPAD_ENTER => '\n',
            WXK_TAB => '\t',
            // El carácter llega definitivo: acentos ya compuestos y mayúsculas
            // según Shift y Bloq Mayús reales.
            _ => match unicode.and_then(|u| char::from_u32(u as u32)).filter(|c| !c.is_ascii_control()) {
                Some(c) => c,
                None => return false,
            },
        };
        let resultado = self.controlador.borrow_mut().procesar_tecla(caracter);
        self.refrescar();
        if resultado.terminada {
            self.terminando.set(true);
            self.temporizador.start(ESPERA_FINAL_MS, true);
        }
        true
    }

    fn refrescar(&self) {
        let controlador = self.controlador.borrow();
        let estado = controlador.estado();
        // Texto objetivo: ya escrito, carácter actual y pendiente.
        let posicion = estado.posicion as i64;
        self.objetivo.set_value(&estado.leccion.contenido);
        let mut escrito = TextAttr::new();
        escrito.set_text_colour(Colour::rgb(80, 160, 80));
        self.objetivo.set_style(0, posicion, &escrito);
        if estado.posicion < estado.total() {
            let mut actual = TextAttr::new();
            actual.set_text_colour(Colour::rgb(255, 255, 255));
            actual.set_background_colour(Colour::rgb(0, 90, 180));
            self.objetivo.set_style(posicion, posicion + 1, &actual);
        }
        // Sin esto, en un texto largo la parte actual quedaría fuera de la vista.
        self.objetivo.set_insertion_point(posicion);

        self.siguiente.set_label(&match controlador.caracter_esperado() {
            None => "Lección terminada.".into(),
            Some(c @ (' ' | '\n' | '\t')) => format!("Siguiente carácter: '{}'", c.escape_default()),
            Some(c) => format!("Siguiente carácter: {c}"),
        });
        self.metricas.set_label(&format!(
            "PPM: {:.0}   Precisión: {:.0}%   Aciertos: {}   Errores: {}",
            estado.ppm(),
            estado.precision_pct(),
            estado.aciertos,
            estado.errores
        ));
    }

    fn aplicar_fuente(&self) {
        let t = self.tamano.get();
        fuente(&self.titulo, t + 4);
        fuente(&self.instruccion, t - 2);
        fuente(&self.objetivo, t);
        fuente(&self.entrada, t);
        fuente(&self.siguiente, t + 2);
        fuente(&self.metricas, t - 2);
        self.panel.layout();
    }

    fn cambiar_fuente(&self, cambio: i32) {
        let nuevo = (self.tamano.get() + cambio).clamp(TAMANO_FUENTE_MIN, TAMANO_FUENTE_MAX);
        if self.tamano.replace(nuevo) != nuevo {
            self.aplicar_fuente();
            self.refrescar();
        }
    }

    /// Amarillo sobre negro, o los colores que tenía cada control.
    fn alternar_contraste(&self) {
        let v = self;
        let textos: [&dyn WxWidget; 7] =
            [&v.panel, &v.titulo, &v.instruccion, &v.objetivo, &v.entrada, &v.siguiente, &v.metricas];
        let controles: Vec<&dyn WxWidget> =
            textos.into_iter().chain(v.botones.iter().map(|b| b as &dyn WxWidget)).collect();
        let previos = self.colores_previos.take();
        for (i, control) in controles.iter().enumerate() {
            let (fondo, tinta) = previos
                .as_ref()
                .map_or((Colour::rgb(0, 0, 0), Colour::rgb(255, 255, 0)), |colores| colores[i]);
            if previos.is_none() {
                self.colores_previos
                    .borrow_mut()
                    .get_or_insert_default()
                    .push((control.get_background_color(), control.get_foreground_color()));
            }
            control.set_background_color(fondo);
            control.set_foreground_color(tinta);
            control.refresh(true, None);
        }
        self.refrescar();
    }

    fn salir(&self) {
        if self.terminando.replace(true) {
            return;
        }
        // Al salir a mitad de la lección se descarta el dictado pendiente.
        self.controlador.borrow().silenciar_voz();
        (self.al_terminar)();
    }
}
