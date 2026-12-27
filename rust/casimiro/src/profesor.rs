//! Vista del profesor, en tres pestañas: Alumnos (lista y gestión diaria),
//! Configuración del alumno (criterios, lecciones y opciones) y Ejercicios.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use casimiro_nucleo::Resultado;
use casimiro_nucleo::controladores::ejercicios::GestionEjercicios;
use casimiro_nucleo::controladores::profesor::ControladorProfesor;
use casimiro_nucleo::modelos::configuracion::CambiosConfiguracion;
use casimiro_nucleo::modelos::usuarios::Usuario;
use casimiro_nucleo::servicios::voz::ServicioVoz;
use wxdragon::prelude::*;

use crate::accesibilidad::{etiquetar, fuente};
use crate::alumno::{OPCION_DETALLADO, OPCION_MOTIVACION, resumen_sesiones};
use crate::criterios::{Nombres, PanelConfiguracion};
use crate::cuaderno::Cuaderno;
use crate::ejercicios::PaginaEjercicios;
use crate::interfaz::{
    BORDE, Dialogo, Icono, al, avisar, boton, confirmar, fila, horizontal, mensaje_error, pedir_texto, rejilla,
    rellenar_selector, texto, vertical,
};

const OPCION_IA: (&str, &str) = (
    "Permitir ejercicios con IA",
    "Permitir al alumno crear ejercicios con inteligencia artificial, con cargo a la cuota del profesor. Se \
     guarda al momento",
);

pub struct VistaProfesor {
    pub panel: Panel,
    cuaderno: Cuaderno,
    /// Lista de alumnos de la primera pestaña y selector de la segunda: los dos
    /// muestran los mismos alumnos, con el mismo elegido.
    lista: ListBox,
    selector: Choice,
    config: PanelConfiguracion,
    controlador: Arc<ControladorProfesor>,
    voz: Arc<ServicioVoz>,
    al_cerrar_sesion: Box<dyn Fn()>,
    alumnos: RefCell<Vec<Usuario>>,
}

impl VistaProfesor {
    pub fn nueva(
        parent: &Frame,
        controlador: ControladorProfesor,
        voz: Arc<ServicioVoz>,
        al_cerrar_sesion: impl Fn() + 'static,
    ) -> Rc<Self> {
        let controlador = Arc::new(controlador);
        let nombre = controlador.profesor().nombre.clone();
        let panel = Panel::builder(parent).build();
        let sizer = vertical();
        sizer.add(&texto(&panel, &format!("Panel del profesor: {nombre}"), 22), 0, BORDE, 10);
        let cuaderno = Cuaderno::nuevo(&panel, voz.clone());
        sizer.add(&cuaderno.control, 1, BORDE | SizerFlag::Expand, 10);

        // --- pestaña Alumnos ---
        let pagina_alumnos = Panel::builder(&cuaderno.control).build();
        let sizer_alumnos = vertical();
        let lista = ListBox::builder(&pagina_alumnos).build();
        fuente(&lista, 16);
        etiquetar(&lista, "Lista de mis alumnos");
        sizer_alumnos.add(&lista, 1, BORDE | SizerFlag::Expand, 10);
        let botones = horizontal();
        let nuevo_boton = |rotulo: &str, nombre: &str| {
            let b = boton(&pagina_alumnos, rotulo, nombre, 14);
            botones.add(&b, 0, BORDE, 5);
            b
        };
        let crear = nuevo_boton("Crear alumno", "Crear un nuevo alumno");
        let restablecer =
            nuevo_boton("Restablecer contraseña", "Restablecer la contraseña del alumno seleccionado");
        let historial = nuevo_boton("Ver historial", "Ver historial del alumno seleccionado");
        let configurar = nuevo_boton(
            "Configurar alumno",
            "Ir a la pestaña de configuración del alumno seleccionado: criterios de aprobación, lecciones y \
             opciones de IA y voz",
        );
        let eliminar = nuevo_boton("Eliminar alumno", "Eliminar permanentemente el alumno seleccionado");
        sizer_alumnos.add_sizer(&botones, 0, BORDE, 5);
        pagina_alumnos.set_sizer(sizer_alumnos, true);

        // --- pestaña Configuración del alumno ---
        let pagina_config = Panel::builder(&cuaderno.control).build();
        let sizer_config = vertical();
        let fila_alumno = horizontal();
        let rotulo = texto(&pagina_config, "Alumno:", 14);
        let selector = Choice::builder(&pagina_config).build();
        fuente(&selector, 14);
        etiquetar(&selector, "Alumno que se configura");
        fila_alumno.add(&rotulo, 0, SizerFlag::AlignCenterVertical | SizerFlag::Right, 8);
        fila_alumno.add(&selector, 1, SizerFlag::Expand, 0);
        sizer_config.add_sizer(&fila_alumno, 0, BORDE | SizerFlag::Expand, 10);
        let nombres = Nombres {
            guardar: "Guardar los criterios de la lección elegida",
            todas: "Guardar estos criterios en todas las lecciones del alumno",
            lecciones: "Lecciones del alumno. Espacio marca o desmarca; el cambio se guarda al momento",
        };
        let config = PanelConfiguracion::nuevo(
            &pagina_config,
            &sizer_config,
            nombres,
            &[OPCION_IA, OPCION_MOTIVACION, OPCION_DETALLADO],
        );
        pagina_config.set_sizer(sizer_config, true);

        let vista = Rc::new(VistaProfesor {
            panel,
            cuaderno,
            lista,
            selector,
            config,
            controlador,
            voz,
            al_cerrar_sesion: Box::new(al_cerrar_sesion),
            alumnos: RefCell::default(),
        });
        crear.on_click(al(&vista, Self::crear_alumno));
        restablecer.on_click(al(&vista, |v| v.restablecer_contrasena()));
        historial.on_click(al(&vista, |v| v.ver_historial()));
        configurar.on_click(al(&vista, |v| v.cuaderno.ir_a(1)));
        eliminar.on_click(al(&vista, |v| v.eliminar_alumno()));
        vista.conectar_configuracion();
        vista.anadir_paginas(&pagina_alumnos, &pagina_config);

        let cerrar = boton(&panel, "Cerrar sesión", "Cerrar sesión y volver al inicio", 14);
        cerrar.on_click(al(&vista, |v| (v.al_cerrar_sesion)()));
        sizer.add(&cerrar, 0, BORDE, 10);
        panel.set_sizer(sizer, true);

        vista.recargar_alumnos(None);
        vista.voz.decir(format!(
            "Panel de profesor de {nombre}. Tres pestañas: Alumnos, Configuración del alumno y Ejercicios. Control \
             más Tab cambia de pestaña. Tab para navegar."
        ));
        vista
    }

    fn anadir_paginas(self: &Rc<Self>, alumnos: &Panel, config: &Panel) {
        let cuaderno = &self.cuaderno;
        let lista = self.lista;
        cuaderno.anadir(
            alumnos,
            "Alumnos",
            "Lista de alumnos. Botón Crear alumno para añadir uno nuevo.",
            move || lista.set_focus(),
        );
        let selector = self.selector;
        cuaderno.anadir(
            config,
            "Configuración del alumno",
            "Elija el alumno y ajuste sus criterios, lecciones y opciones.",
            move || selector.set_focus(),
        );
        let vista = self.clone();
        let ejercicios =
            PaginaEjercicios::nueva(&cuaderno.control, self.controlador.clone(), self.voz.clone(), move || {
                vista.cargar_alumno();
            });
        let pagina = ejercicios.clone();
        cuaderno.anadir(
            &ejercicios.panel,
            "Ejercicios",
            "Lista de ejercicios. Botón Nuevo o Generar con IA para crear uno; Importar y Exportar para \
             compartirlos.",
            move || pagina.enfocar(),
        );
        cuaderno.atender_teclas_de(&self.panel);
    }

    fn conectar_configuracion(self: &Rc<Self>) {
        self.lista.on_selection_changed(al(self, |v| {
            if let Some(indice) = v.lista.get_selection() {
                if v.selector.get_selection() != Some(indice) {
                    v.selector.set_selection(indice);
                    v.cargar_alumno();
                }
            }
        }));
        self.selector.on_selection_changed(al(self, |v| {
            if let Some(indice) = v.selector.get_selection() {
                v.lista.set_selection(indice, true);
            }
            v.cargar_alumno();
            if let Some(alumno) = v.alumno() {
                v.voz.decir(format!("Configurando a {}.", alumno.nombre));
            }
        }));
        let config = &self.config;
        config.leccion.on_selection_changed(al(self, |v| v.config.mostrar_criterios()));
        config.guardar.on_click(al(self, |v| v.guardar_criterios()));
        config.todas.on_click(al(self, |v| v.guardar_en_todas()));
        let vista = self.clone();
        config.lecciones.on_toggled(move |e| {
            if let Some(indice) = e.get_selection() {
                vista.marcar_leccion(indice);
            }
        });
        config.opciones[0].on_toggled(al(self, |v| {
            v.cambiar_opcion(0, "Ejercicios con IA", "permitidos", "quitados", |c, id, si| {
                c.habilitar_ia_alumno(id, si)
            })
        }));
        config.opciones[1].on_toggled(al(self, |v| {
            v.cambiar_opcion(1, "Mensajes motivacionales", "activados", "desactivados", |c, id, si| {
                c.habilitar_motivacion_alumno(id, si)
            })
        }));
        config.opciones[2].on_toggled(al(self, |v| {
            v.cambiar_opcion(2, "Dictado detallado", "activado", "desactivado", |c, id, si| {
                c.habilitar_dictado_detallado_alumno(id, si)
            })
        }));
    }

    /// Foco inicial en la lista de alumnos, para navegar con Tab.
    pub fn enfocar(&self) {
        self.lista.set_focus();
    }

    /// Devuelve el valor o anuncia el error.
    fn anunciar_error<T>(&self, resultado: Resultado<T>) -> Option<T> {
        resultado.map_err(|e| self.voz.decir(mensaje_error(&e))).ok()
    }

    // --- alumnos -----------------------------------------------------------------

    fn alumno(&self) -> Option<Usuario> {
        self.alumnos.borrow().get(self.lista.get_selection()? as usize).cloned()
    }

    /// Vuelve a leer los alumnos y los muestra en las dos pestañas. Deja elegido
    /// el indicado o, si no, el que lo estaba.
    fn recargar_alumnos(&self, elegido: Option<i64>) {
        let elegido = elegido.or_else(|| self.alumno().map(|a| a.id));
        let alumnos = self.anunciar_error(self.controlador.listar_mis_alumnos()).unwrap_or_default();
        self.lista.clear();
        for a in &alumnos {
            self.lista.append(&descripcion(a));
        }
        rellenar_selector(&self.selector, alumnos.iter().map(|a| a.nombre.as_str()));
        if !alumnos.is_empty() {
            let indice = alumnos.iter().position(|a| Some(a.id) == elegido).unwrap_or(0) as u32;
            self.lista.set_selection(indice, true);
            self.selector.set_selection(indice);
        }
        self.alumnos.replace(alumnos);
        self.cargar_alumno();
    }

    fn crear_alumno(self: &Rc<Self>) {
        let nivel_maximo = self.anunciar_error(self.controlador.nivel_maximo()).unwrap_or(1).max(1);
        let Some((nombre, contrasena, nivel)) = pedir_alumno(&self.panel, nivel_maximo) else { return };
        match self.controlador.crear_alumno(&nombre, &contrasena, nivel) {
            Ok(alumno) => {
                self.recargar_alumnos(Some(alumno.id));
                self.voz.decir(format!("Alumno {nombre} creado."));
            }
            Err(e) => self.voz.decir(e.to_string()),
        }
    }

    fn restablecer_contrasena(&self) {
        let Some(alumno) = self.alumno() else { return };
        let pregunta = format!("Nueva contraseña para {}:", alumno.nombre);
        let Some(nueva) = pedir_texto(&self.panel, &pregunta, "Restablecer contraseña", "") else { return };
        if self.anunciar_error(self.controlador.restablecer_contrasena(alumno.id, &nueva)).is_some() {
            self.voz.decir("Contraseña restablecida.");
        }
    }

    fn ver_historial(&self) {
        let Some(alumno) = self.alumno() else { return };
        let Some(sesiones) = self.anunciar_error(self.controlador.historial_alumno(alumno.id)) else { return };
        let mensaje = resumen_sesiones(&sesiones)
            .unwrap_or_else(|| format!("{} todavía no tiene sesiones.", alumno.nombre));
        avisar(&self.panel, &mensaje, &format!("Historial de {}", alumno.nombre), Icono::Ninguno);
    }

    fn eliminar_alumno(&self) {
        let Some(alumno) = self.alumno() else { return };
        let pregunta = format!("¿Eliminar a {}? Esta acción no se puede deshacer.", alumno.nombre);
        if !confirmar(&self.panel, &pregunta, "Confirmar eliminación") {
            return;
        }
        if self.anunciar_error(self.controlador.eliminar_alumno(alumno.id)).is_some() {
            self.recargar_alumnos(None);
            self.voz.decir(format!("Alumno {} eliminado.", alumno.nombre));
        }
    }

    // --- configuración del alumno ---------------------------------------------------

    /// Rellena la segunda pestaña con los datos del alumno elegido.
    fn cargar_alumno(&self) {
        let alumno = self.alumno();
        self.config.habilitar(alumno.is_some());
        let Some(alumno) = alumno else { return self.config.mostrar(Vec::new(), None, &[]) };
        let pares =
            self.anunciar_error(self.controlador.lecciones_con_config(alumno.id)).unwrap_or_default();
        let opciones = [alumno.ia_habilitada, alumno.motivacion_ia, alumno.dictado_detallado];
        self.config.mostrar(pares, None, &opciones);
    }

    fn releer_config(&self, alumno_id: i64) {
        if let Some(pares) = self.anunciar_error(self.controlador.lecciones_con_config(alumno_id)) {
            self.config.actualizar(pares);
        }
    }

    fn cambios(&self) -> CambiosConfiguracion {
        let (criterios, avance) = self.config.datos();
        CambiosConfiguracion { criterios: Some(criterios), avance_automatico: Some(avance), ..Default::default() }
    }

    fn guardar_criterios(&self) {
        let (Some(alumno), Some(leccion)) = (self.alumno(), self.config.leccion_actual()) else {
            return self.voz.decir("No hay lección que configurar.");
        };
        let resultado = self.controlador.cambiar_criterios(alumno.id, leccion.id, self.cambios());
        if self.anunciar_error(resultado).is_some() {
            self.releer_config(alumno.id);
            self.config.mostrar_criterios();
            self.voz.decir(format!("Criterios de {} guardados para {}.", alumno.nombre, leccion.nombre));
        }
    }

    fn guardar_en_todas(&self) {
        let Some(alumno) = self.alumno() else { return };
        let resultado = self.controlador.cambiar_criterios_todas(alumno.id, self.cambios());
        if self.anunciar_error(resultado).is_some() {
            self.releer_config(alumno.id);
            self.config.mostrar_criterios();
            self.voz.decir(format!("Criterios de {} aplicados a todas las lecciones.", alumno.nombre));
        }
    }

    fn marcar_leccion(&self, indice: u32) {
        let (Some(alumno), Some(leccion)) = (self.alumno(), self.config.leccion_en(indice)) else { return };
        let habilitada = self.config.lecciones.is_checked(indice);
        let resultado = self.controlador.bloquear_leccion(alumno.id, leccion.id, !habilitada);
        if self.anunciar_error(resultado).is_none() {
            self.config.lecciones.check(indice, !habilitada);
            return;
        }
        self.releer_config(alumno.id);
        let estado = if habilitada { "habilitada" } else { "deshabilitada" };
        self.voz.decir(format!("Lección {} {estado}.", leccion.nombre));
    }

    fn cambiar_opcion(
        &self,
        indice: usize,
        nombre: &str,
        si: &str,
        no: &str,
        accion: impl FnOnce(&ControladorProfesor, i64, bool) -> Resultado<()>,
    ) {
        let Some(alumno) = self.alumno() else { return };
        let casilla = self.config.opciones[indice];
        let activa = casilla.is_checked();
        if self.anunciar_error(accion(&self.controlador, alumno.id, activa)).is_none() {
            casilla.set_value(!activa);
            return;
        }
        // La lista de la pestaña Alumnos muestra estas opciones entre paréntesis.
        if let Some(alumnos) = self.anunciar_error(self.controlador.listar_mis_alumnos()) {
            if let Some((i, a)) = alumnos.iter().enumerate().find(|(_, a)| a.id == alumno.id) {
                self.lista.set_string(i as u32, &descripcion(a));
            }
            self.alumnos.replace(alumnos);
        }
        self.voz.decir(format!("{nombre} {} para {}.", if activa { si } else { no }, alumno.nombre));
    }
}

/// Nombre del alumno y sus opciones activas.
fn descripcion(alumno: &Usuario) -> String {
    let extras: Vec<&str> = [
        (alumno.ia_habilitada, "IA permitida"),
        (alumno.motivacion_ia, "motivación IA"),
        (alumno.dictado_detallado, "dictado detallado"),
    ]
    .into_iter()
    .filter_map(|(activa, texto)| activa.then_some(texto))
    .collect();
    if extras.is_empty() { alumno.nombre.clone() } else { format!("{}  ({})", alumno.nombre, extras.join(", ")) }
}

/// Pide nombre, contraseña y nivel inicial del alumno nuevo.
fn pedir_alumno(parent: &Panel, nivel_maximo: i64) -> Option<(String, String, i64)> {
    let d = Dialogo::nuevo(parent, "Crear alumno", 360, 320);
    let v = &d.ventana;
    let campos = rejilla(8);
    let nombre = fila(v, &campos, "Nombre", "Nombre del alumno", || TextCtrl::builder(v).build());
    let contrasena =
        fila(v, &campos, "Contraseña", "Contraseña del alumno, al menos 4 caracteres", || {
            TextCtrl::builder(v).with_style(TextCtrlStyle::Password).build()
        });
    let ayuda = format!(
        "Nivel inicial del alumno, de 1 a {nivel_maximo}. Las lecciones de niveles inferiores quedan deshabilitadas"
    );
    let nivel = fila(v, &campos, "Nivel inicial", &ayuda, || {
        SpinCtrl::builder(v).with_range(1, nivel_maximo as i32).with_initial_value(1).build()
    });
    d.sizer.add_sizer(&campos, 1, BORDE | SizerFlag::Expand, 15);
    d.preparar();
    nombre.set_focus();
    d.mostrar().then(|| (nombre.get_value().trim().into(), contrasena.get_value(), nivel.value().into()))
}
