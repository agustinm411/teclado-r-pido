//! Vista de práctica de mecanografía.
//!
//! Solo presenta el estado; la lógica está en `ControladorPractica`. La voz
//! dicta el ejercicio de forma progresiva y cada tecla se verifica al momento.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relieve_nucleo::controladores::practica::ControladorPractica;
use wxdragon::prelude::*;
use wxdragon::widgets::textctrl::TextAttr;

use crate::accesibilidad::{
    TAMANO_FUENTE_DEFECTO, TAMANO_FUENTE_MAX, TAMANO_FUENTE_MIN, etiquetar, fuente,
};
use crate::interfaz::{BORDE, al, diferir, horizontal, vertical};

/// Espera tras la última tecla antes de volver al panel.
const ESPERA_FINAL_MS: i32 = 300;

/// Fondo y texto del alto contraste: amarillo sobre negro.
const CONTRASTE: (Colour, Colour) = (Colour::rgb(0, 0, 0), Colour::rgb(255, 255, 0));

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

/// Controles de la pantalla, dentro de su propio panel. Se rehacen al cambiar el
/// alto contraste: es la única forma de recuperar los colores del sistema.
#[derive(Clone, Copy)]
struct Controles {
    panel: Panel,
    titulo: StaticText,
    instruccion: StaticText,
    objetivo: TextCtrl,
    entrada: TextCtrl,
    siguiente: StaticText,
    metricas: StaticText,
    botones: [Button; 4],
}

impl Controles {
    fn nuevos(parent: &Panel, leccion: &str) -> Self {
        let panel = Panel::builder(parent).build();
        let sizer = vertical();
        let rotulo = |contenido: &str| {
            let t = StaticText::builder(&panel).with_label(contenido).build();
            sizer.add(&t, 0, BORDE, 10);
            t
        };
        let titulo = rotulo(leccion);
        let instruccion = rotulo(
            "Escucha atentamente. La voz te dictará lo que debes escribir y esperará a que lo teclees en el campo \
             de escritura antes de dictar lo siguiente. Pulsa F1 para repetir lo pendiente, F2 para escuchar el \
             siguiente carácter, F3 para escuchar la palabra que estás escribiendo, Control para detener la voz, \
             Escape para salir.",
        );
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
        let metricas = rotulo("PPM: 0   Precisión: 100%");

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
        Controles { panel, titulo, instruccion, objetivo, entrada, siguiente, metricas, botones }
    }

    /// Amarillo sobre negro.
    fn aplicar_contraste(&self) {
        let textos: [&dyn WxWidget; 7] = [
            &self.panel,
            &self.titulo,
            &self.instruccion,
            &self.objetivo,
            &self.entrada,
            &self.siguiente,
            &self.metricas,
        ];
        for control in textos.into_iter().chain(self.botones.iter().map(|b| b as &dyn WxWidget)) {
            control.set_background_color(CONTRASTE.0);
            control.set_foreground_color(CONTRASTE.1);
        }
    }

    fn aplicar_fuente(&self, tamano: i32) {
        fuente(&self.titulo, tamano + 4);
        fuente(&self.instruccion, tamano - 2);
        fuente(&self.objetivo, tamano);
        fuente(&self.entrada, tamano);
        fuente(&self.siguiente, tamano + 2);
        fuente(&self.metricas, tamano - 2);
        self.panel.layout();
    }
}

/// Tamaño de letra y alto contraste, que cada usuario conserva.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct AjustesPantalla {
    tamano: i32,
    alto_contraste: bool,
}

impl AjustesPantalla {
    /// Lee lo que escribe [`Self::guardar`]; si falta o no se entiende, los
    /// valores iniciales.
    pub fn leer(texto: Option<&str>) -> Self {
        let mut partes = texto.unwrap_or_default().split(' ');
        let tamano = partes.next().and_then(|t| t.parse().ok()).unwrap_or(TAMANO_FUENTE_DEFECTO);
        AjustesPantalla {
            tamano: tamano.clamp(TAMANO_FUENTE_MIN, TAMANO_FUENTE_MAX),
            alto_contraste: partes.next() == Some("1"),
        }
    }

    pub fn guardar(self) -> String {
        format!("{} {}", self.tamano, u8::from(self.alto_contraste))
    }
}

pub struct VistaPractica {
    pub panel: Panel,
    controles: Cell<Controles>,
    controlador: RefCell<ControladorPractica>,
    al_terminar: Box<dyn Fn()>,
    al_ajustar: Box<dyn Fn(AjustesPantalla)>,
    ajustes: Cell<AjustesPantalla>,
    /// Desde que la lección termina (o se sale) hasta que se reemplaza el panel:
    /// evita que cada tecla de la espera vuelva a avisar del final.
    terminando: Cell<bool>,
    temporizador: Timer<Panel>,
}

impl VistaPractica {
    pub fn nueva(
        parent: &Frame,
        controlador: ControladorPractica,
        ajustes: AjustesPantalla,
        al_ajustar: impl Fn(AjustesPantalla) + 'static,
        al_terminar: impl Fn() + 'static,
    ) -> Rc<Self> {
        let panel = Panel::builder(parent).build();
        let controles = Controles::nuevos(&panel, &controlador.estado().leccion.nombre);
        let vista = Rc::new(VistaPractica {
            panel,
            controles: Cell::new(controles),
            controlador: RefCell::new(controlador),
            al_terminar: Box::new(al_terminar),
            al_ajustar: Box::new(al_ajustar),
            ajustes: Cell::new(ajustes),
            terminando: Cell::new(false),
            temporizador: Timer::new(&panel),
        });
        vista.montar();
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
        vista
    }

    /// Conecta los controles actuales y los pone en pantalla.
    fn montar(self: &Rc<Self>) {
        let controles = self.controles.get();
        let ajustes = self.ajustes.get();
        if ajustes.alto_contraste {
            controles.aplicar_contraste();
        }
        controles.aplicar_fuente(ajustes.tamano);
        controles.instruccion.wrap(700);
        let sizer = vertical();
        sizer.add(&controles.panel, 1, SizerFlag::Expand, 0);
        self.panel.set_sizer(sizer, true);
        self.panel.layout();
        self.refrescar();

        let [aumentar, disminuir, contraste, salir] = controles.botones;
        aumentar.on_click(al(self, |v| v.cambiar_fuente(2)));
        disminuir.on_click(al(self, |v| v.cambiar_fuente(-2)));
        contraste.on_click(al(self, Self::alternar_contraste));
        salir.on_click(al(self, |v| v.salir()));
        let entrada = controles.entrada;
        let v = self.clone();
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
    }

    /// El foco va al campo de escritura, para teclear sin hacer clic antes.
    pub fn enfocar(&self) {
        self.controles.get().entrada.set_focus();
    }

    /// Devuelve si la tecla era de control y ya se atendió.
    fn tecla_de_control(self: &Rc<Self>, codigo: i32, ctrl: bool) -> bool {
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
                if !self.terminando.get() && !ctrl && !es_de_navegacion(codigo) && !self.controles.get().entrada.has_focus() {
                    self.controles.get().entrada.set_focus();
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
        let controles = self.controles.get();
        let controlador = self.controlador.borrow();
        let estado = controlador.estado();
        // Texto objetivo: ya escrito, carácter actual y pendiente.
        let posicion = estado.posicion as i64;
        controles.objetivo.set_value(&estado.leccion.contenido);
        // Se da estilo a todos los tramos: en Windows el texto nuevo hereda el
        // último que se aplicó, no el del control.
        let (fondo, tinta) = if self.ajustes.get().alto_contraste {
            CONTRASTE
        } else {
            (controles.objetivo.get_background_color(), controles.objetivo.get_foreground_color())
        };
        let pintar = |desde: i64, hasta: i64, fondo: Colour, tinta: Colour| {
            if desde < hasta {
                let mut estilo = TextAttr::new();
                estilo.set_background_colour(fondo);
                estilo.set_text_colour(tinta);
                controles.objetivo.set_style(desde, hasta, &estilo);
            }
        };
        let total = estado.total() as i64;
        let actual = (posicion + 1).min(total);
        pintar(0, posicion, fondo, Colour::rgb(80, 160, 80));
        pintar(posicion, actual, Colour::rgb(0, 90, 180), Colour::rgb(255, 255, 255));
        pintar(actual, total, fondo, tinta);
        // Sin esto, en un texto largo la parte actual quedaría fuera de la vista.
        controles.objetivo.set_insertion_point(posicion);

        controles.siguiente.set_label(&match controlador.caracter_esperado() {
            None => "Lección terminada.".into(),
            Some(c @ (' ' | '\n' | '\t')) => format!("Siguiente carácter: '{}'", c.escape_default()),
            Some(c) => format!("Siguiente carácter: {c}"),
        });
        controles.metricas.set_label(&format!(
            "PPM: {:.0}   Precisión: {:.0}%   Aciertos: {}   Errores: {}",
            estado.ppm(),
            estado.precision_pct(),
            estado.aciertos,
            estado.errores
        ));
    }

    fn cambiar_fuente(&self, cambio: i32) {
        let mut ajustes = self.ajustes.get();
        ajustes.tamano = (ajustes.tamano + cambio).clamp(TAMANO_FUENTE_MIN, TAMANO_FUENTE_MAX);
        if self.ajustes.replace(ajustes) != ajustes {
            (self.al_ajustar)(ajustes);
            self.controles.get().aplicar_fuente(ajustes.tamano);
            self.refrescar();
        }
    }

    /// Cambia entre amarillo sobre negro y los colores del sistema.
    fn alternar_contraste(self: &Rc<Self>) {
        let mut ajustes = self.ajustes.get();
        ajustes.alto_contraste = !ajustes.alto_contraste;
        self.ajustes.set(ajustes);
        (self.al_ajustar)(ajustes);
        let nuevos = Controles::nuevos(&self.panel, &self.controlador.borrow().estado().leccion.nombre);
        let anteriores = self.controles.replace(nuevos);
        let con_boton = anteriores.botones[2].has_focus();
        anteriores.panel.hide();
        self.montar();
        if con_boton { nuevos.botones[2].set_focus() } else { nuevos.entrada.set_focus() }
        // Puede venir de un evento del propio botón: se destruye al terminar.
        diferir(move || anteriores.panel.destroy());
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
