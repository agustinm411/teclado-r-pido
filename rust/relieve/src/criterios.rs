//! Página de configuración: criterios de aprobación, lecciones habilitadas y
//! opciones de IA y voz. La comparten el profesor (para cada alumno) y el
//! usuario autónomo (para sí mismo).

use std::cell::RefCell;

use casimiro_nucleo::modelos::configuracion::{
    ConfiguracionAlumno, Criterios, RANGO_APROBACIONES, RANGO_INTENTOS, RANGO_PPM, RANGO_PRECISION,
};
use casimiro_nucleo::modelos::lecciones::Leccion;
use wxdragon::prelude::*;

use crate::accesibilidad::{etiquetar, fuente};
use crate::interfaz::{BORDE, boton, casilla, fila, horizontal, rejilla, rellenar_selector, texto, vertical};

/// Campos de los criterios de aprobación de una lección.
struct Formulario {
    panel: Panel,
    ppm: SpinCtrl,
    precision: SpinCtrl,
    aprobaciones: SpinCtrl,
    intentos: SpinCtrl,
    avance: CheckBox,
}

impl Formulario {
    fn nuevo(parent: &impl WxWidget) -> Self {
        let panel = Panel::builder(parent).build();
        let sizer = vertical();
        sizer.add(&texto(&panel, "Requisitos para dar la lección por aprobada:", 13), 0, BORDE, 5);
        let campos = rejilla(8);
        let campo = |rotulo: &str, nombre: String, (minimo, maximo): (i64, i64)| {
            fila(&panel, &campos, rotulo, &nombre, || {
                SpinCtrl::builder(&panel)
                    .with_range(minimo as i32, maximo as i32)
                    .with_initial_value(minimo as i32)
                    .build()
            })
        };
        let ppm = campo(
            "Palabras por minuto mínimas",
            format!(
                "Palabras por minuto mínimas para aprobar, de {} a {}. Con cero no se exige velocidad. En los \
                 ejercicios de teclas dictadas una por una la velocidad no se evalúa",
                RANGO_PPM.0, RANGO_PPM.1
            ),
            RANGO_PPM,
        );
        let precision = campo(
            "Precisión mínima (porcentaje)",
            format!(
                "Porcentaje mínimo de teclas correctas para aprobar, de {} a {}",
                RANGO_PRECISION.0, RANGO_PRECISION.1
            ),
            RANGO_PRECISION,
        );
        let aprobaciones = campo(
            "Aprobaciones requeridas",
            format!(
                "Cantidad de veces que hay que aprobar la lección para superarla, de {} a {}",
                RANGO_APROBACIONES.0, RANGO_APROBACIONES.1
            ),
            RANGO_APROBACIONES,
        );
        let intentos = campo(
            "Intentos máximos",
            format!("Intentos máximos por lección, de {} a {}", RANGO_INTENTOS.0, RANGO_INTENTOS.1),
            RANGO_INTENTOS,
        );
        sizer.add_sizer(&campos, 0, BORDE | SizerFlag::Expand, 5);
        let avance = casilla(
            &panel,
            "Avance automático a la siguiente lección",
            "Si se marca, al superar la lección se habilita la siguiente si estaba deshabilitada",
        );
        sizer.add(&avance, 0, BORDE, 5);
        panel.set_sizer(sizer, true);
        Formulario { panel, ppm, precision, aprobaciones, intentos, avance }
    }

    fn mostrar(&self, config: &ConfiguracionAlumno) {
        self.ppm.set_value(config.ppm_minimo as i32);
        self.precision.set_value(config.precision_minima as i32);
        self.aprobaciones.set_value(config.aprobaciones_requeridas as i32);
        self.intentos.set_value(config.intentos_max as i32);
        self.avance.set_value(config.avance_automatico);
    }
}

/// Textos accesibles que cambian según a quién se configura.
pub struct Nombres {
    pub guardar: &'static str,
    pub todas: &'static str,
    pub lecciones: &'static str,
}

/// Controles de la configuración. No guarda nada: la vista conecta los eventos.
pub struct PanelConfiguracion {
    pub leccion: Choice,
    pub guardar: Button,
    pub todas: Button,
    pub lecciones: CheckListBox,
    pub opciones: Vec<CheckBox>,
    formulario: Formulario,
    pares: RefCell<Vec<(Leccion, ConfiguracionAlumno)>>,
}

impl PanelConfiguracion {
    /// Crea los controles en el panel y los añade al sizer. `opciones` son el
    /// rótulo y el nombre accesible de cada casilla.
    pub fn nuevo(panel: &Panel, sizer: &BoxSizer, nombres: Nombres, opciones: &[(&str, &str)]) -> Self {
        let columnas = horizontal();
        let expandir = BORDE | SizerFlag::Expand;
        let caja = |titulo: &str| {
            let caja = StaticBoxSizerBuilder::new_with_label(Orientation::Vertical, panel, titulo).build();
            let contenedor = caja.get_static_box().expect("el sizer crea su cuadro");
            (caja, contenedor)
        };

        // --- izquierda: criterios de aprobación ---
        let (criterios, contenedor) = caja("Criterios de aprobación");
        let fila_leccion = horizontal();
        let rotulo = texto(&contenedor, "Lección:", 13);
        let leccion = Choice::builder(&contenedor).build();
        fuente(&leccion, 13);
        etiquetar(&leccion, "Lección cuyos criterios se muestran");
        fila_leccion.add(&rotulo, 0, SizerFlag::AlignCenterVertical | SizerFlag::Right, 8);
        fila_leccion.add(&leccion, 1, SizerFlag::Expand, 0);
        criterios.add_sizer(&fila_leccion, 0, expandir, 5);
        let formulario = Formulario::nuevo(&contenedor);
        criterios.add(&formulario.panel, 0, SizerFlag::Expand, 0);
        let botones = horizontal();
        let guardar = boton(&contenedor, "Guardar", nombres.guardar, 13);
        let todas = boton(&contenedor, "Aplicar a todas las lecciones", nombres.todas, 13);
        botones.add(&guardar, 0, BORDE, 5);
        botones.add(&todas, 0, BORDE, 5);
        criterios.add_sizer(&botones, 0, BORDE, 5);
        columnas.add_sizer(&criterios, 1, expandir, 5);

        // --- derecha: lecciones habilitadas y opciones ---
        let derecha = vertical();
        let (habilitadas, contenedor) = caja("Lecciones habilitadas");
        let lecciones = CheckListBox::builder(&contenedor).build();
        fuente(&lecciones, 13);
        etiquetar(&lecciones, nombres.lecciones);
        habilitadas.add(&lecciones, 1, expandir, 5);
        derecha.add_sizer(&habilitadas, 1, expandir, 5);
        let (extras, contenedor) = caja("Inteligencia artificial y voz");
        let opciones: Vec<CheckBox> =
            opciones.iter().map(|(rotulo, nombre)| casilla(&contenedor, rotulo, nombre)).collect();
        for c in &opciones {
            extras.add(c, 0, BORDE, 5);
        }
        derecha.add_sizer(&extras, 0, expandir, 5);
        columnas.add_sizer(&derecha, 1, expandir, 5);
        sizer.add_sizer(&columnas, 1, SizerFlag::Expand, 0);

        PanelConfiguracion { leccion, guardar, todas, lecciones, opciones, formulario, pares: RefCell::default() }
    }

    /// Rellena la página y deja elegida la lección indicada o la primera.
    pub fn mostrar(&self, pares: Vec<(Leccion, ConfiguracionAlumno)>, elegida: Option<i64>, opciones: &[bool]) {
        let titulos: Vec<String> = pares.iter().map(|(l, _)| titulo_leccion(l)).collect();
        rellenar_selector(&self.leccion, titulos.iter().map(String::as_str));
        self.lecciones.clear();
        for (i, (titulo, (_, config))) in titulos.iter().zip(&pares).enumerate() {
            self.lecciones.append(titulo);
            self.lecciones.check(i as u32, config.habilitada);
        }
        if !pares.is_empty() {
            let indice = pares.iter().position(|(l, _)| Some(l.id) == elegida).unwrap_or(0);
            self.leccion.set_selection(indice as u32);
        }
        for (casilla, activa) in self.opciones.iter().zip(opciones) {
            casilla.set_value(*activa);
        }
        self.pares.replace(pares);
        self.mostrar_criterios();
    }

    /// Pone al día los datos sin rehacer la lista de lecciones, para llamarla
    /// mientras se atiende uno de sus eventos.
    pub fn actualizar(&self, pares: Vec<(Leccion, ConfiguracionAlumno)>) {
        self.pares.replace(pares);
    }

    /// Carga en los campos los criterios de la lección elegida.
    pub fn mostrar_criterios(&self) {
        if let Some((_, config)) = self.par_actual() {
            self.formulario.mostrar(&config);
        }
    }

    fn par_actual(&self) -> Option<(Leccion, ConfiguracionAlumno)> {
        self.pares.borrow().get(self.leccion.get_selection()? as usize).cloned()
    }

    pub fn leccion_actual(&self) -> Option<Leccion> {
        self.par_actual().map(|(l, _)| l)
    }

    pub fn leccion_en(&self, indice: u32) -> Option<Leccion> {
        self.pares.borrow().get(indice as usize).map(|(l, _)| l.clone())
    }

    /// Criterios escritos y avance automático.
    pub fn datos(&self) -> (Criterios, bool) {
        let f = &self.formulario;
        let criterios = Criterios {
            ppm_minimo: f.ppm.value().into(),
            precision_minima: f.precision.value().into(),
            aprobaciones_requeridas: f.aprobaciones.value().into(),
            intentos_max: f.intentos.value().into(),
        };
        (criterios, f.avance.is_checked())
    }

    pub fn habilitar(&self, activo: bool) {
        self.leccion.enable(activo);
        self.formulario.panel.enable(activo);
        self.guardar.enable(activo);
        self.todas.enable(activo);
        self.lecciones.enable(activo);
        self.opciones.iter().for_each(|c| c.enable(activo));
    }
}

pub fn titulo_leccion(leccion: &Leccion) -> String {
    format!("Nivel {} — {}", leccion.nivel, leccion.nombre)
}
