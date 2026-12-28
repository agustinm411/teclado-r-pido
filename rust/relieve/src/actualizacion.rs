//! Ofrece, descarga e instala una versión nueva de Relieve.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use relieve_nucleo::Resultado;
use relieve_nucleo::servicios::actualizaciones::{
    Actualizacion, Avance, Instalacion, PAGINA_DESCARGAS, ServicioActualizaciones, VERSION_ACTUAL,
};
use relieve_nucleo::servicios::voz::ServicioVoz;
use wxdragon::prelude::*;

use crate::accesibilidad::{etiquetar, fuente};
use crate::interfaz::{Dialogo, Icono, avisar, en_segundo_plano};

const TITULO: &str = "Actualizar Relieve";
const LADOS: SizerFlag = SizerFlag::Left.union(SizerFlag::Right).union(SizerFlag::Expand);

#[cfg(windows)]
type Preparada = std::path::PathBuf;
#[cfg(not(windows))]
type Preparada = relieve_nucleo::servicios::actualizaciones::OrdenInstalar;

/// Dice y muestra un mensaje.
pub fn anunciar(parent: &dyn WxWidget, voz: &Arc<ServicioVoz>, mensaje: &str, icono: Icono) {
    voz.decir(mensaje);
    avisar(parent, mensaje, TITULO, icono);
}

/// Muestra las novedades y, si la persona quiere, instala la versión nueva.
/// Devuelve `true` si hay que cerrar esta copia.
pub fn ofrecer(
    parent: &dyn WxWidget,
    voz: &Arc<ServicioVoz>,
    servicio: &Arc<ServicioActualizaciones>,
    nueva: &Actualizacion,
) -> bool {
    let instalacion = nueva.instalacion();
    let (pasos, rotulo) = match instalacion {
        Instalacion::Directa if cfg!(windows) => {
            ("Relieve se cerrará, Windows te pedirá permiso y Relieve se volverá a abrir.", "Actualizar")
        }
        Instalacion::Directa => ("Relieve se cerrará y se volverá a abrir.", "Actualizar"),
        Instalacion::ConAdministrador => {
            ("Se descargará y te daremos la orden para que la instale quien administra el equipo.", "Descargar")
        }
        Instalacion::Manual => ("Se abrirá la página de descargas en el navegador.", "Abrir la página"),
    };
    let mensaje =
        format!("Hay una versión nueva de Relieve: la {}. Tienes la {VERSION_ACTUAL}. {pasos}", nueva.version);
    let d = Dialogo::nuevo(parent, TITULO, 520, 380);
    d.explicar(&mensaje);
    let novedades = TextCtrl::builder(&d.ventana)
        .with_value(&nueva.novedades)
        .with_style(TextCtrlStyle::MultiLine | TextCtrlStyle::ReadOnly)
        .with_size(Size::new(-1, 180))
        .build();
    fuente(&novedades, 13);
    etiquetar(&novedades, "Novedades de la versión nueva");
    d.sizer.add(&novedades, 1, LADOS, 15);
    let actualizar = d.preparar_con(rotulo, Some("Más tarde"));
    actualizar.set_focus();
    voz.decir(&mensaje);
    voz.decir(format!("Novedades: {}", nueva.novedades));
    if !d.mostrar() {
        return false;
    }
    drop(d);
    if instalacion == Instalacion::Manual {
        if !launch_default_browser(PAGINA_DESCARGAS, BrowserLaunchFlags::Default) {
            let mensaje = format!("No se pudo abrir el navegador. La dirección es {PAGINA_DESCARGAS}");
            anunciar(parent, voz, &mensaje, Icono::Aviso);
        }
        return false;
    }
    let instalada = match descargar(parent, voz, servicio, nueva) {
        None => {
            voz.decir("Actualización cancelada.");
            return false;
        }
        Some(Ok(preparada)) => instalar(parent, voz, &instalacion, &preparada),
        Some(Err(e)) => Err(e),
    };
    instalada.unwrap_or_else(|e| {
        anunciar(parent, voz, &e.to_string(), Icono::Aviso);
        false
    })
}

/// Descarga con una barra de progreso. `None` si se cancela.
fn descargar(
    parent: &dyn WxWidget,
    voz: &Arc<ServicioVoz>,
    servicio: &Arc<ServicioActualizaciones>,
    nueva: &Actualizacion,
) -> Option<Resultado<Preparada>> {
    let d = Dialogo::nuevo(parent, TITULO, 460, 0);
    d.explicar(&format!("Descargando la versión {}…", nueva.version));
    let barra = Gauge::builder(&d.ventana).with_range(100).build();
    etiquetar(&barra, "Progreso de la descarga");
    d.sizer.add(&barra, 0, LADOS, 15);
    d.preparar_con("Cancelar", None).set_focus();
    voz.decir("Descargando la versión nueva.");

    let avance = Arc::new(Avance::default());
    let resultado = Rc::new(RefCell::new(None));
    let abierto = Rc::new(Cell::new(true));
    {
        let (servicio, nueva, avance) = (servicio.clone(), nueva.clone(), avance.clone());
        let (resultado, abierto, ventana) = (resultado.clone(), abierto.clone(), d.ventana);
        en_segundo_plano(
            move || servicio.descargar(&nueva, &avance).and_then(preparar),
            move |r| {
                if abierto.get() {
                    resultado.replace(Some(r));
                    ventana.end_modal(ID_OK);
                }
            },
        );
    }
    let reloj = Timer::new(&d.ventana);
    let dicho = Cell::new(0);
    let hasta_ahora = avance.clone();
    let voz_reloj = voz.clone();
    reloj.on_tick(move |_| {
        let porcentaje = hasta_ahora.porcentaje();
        barra.set_value(porcentaje);
        let cuarto = porcentaje / 25;
        if cuarto > dicho.replace(cuarto) && cuarto < 4 {
            voz_reloj.decir(format!("{} por ciento.", cuarto * 25));
        }
    });
    reloj.start(300, false);
    d.mostrar();
    reloj.stop();
    abierto.set(false);
    // Si ya terminó, no tiene efecto.
    avance.cancelar();
    resultado.take()
}

#[cfg(windows)]
fn preparar(ruta: std::path::PathBuf) -> Resultado<Preparada> {
    Ok(ruta)
}

#[cfg(not(windows))]
fn preparar(ruta: std::path::PathBuf) -> Resultado<Preparada> {
    relieve_nucleo::servicios::actualizaciones::preparar_paquete(&ruta)
}

#[cfg(windows)]
fn instalar(_: &dyn WxWidget, _: &ServicioVoz, _: &Instalacion, instalador: &Preparada) -> Resultado<bool> {
    relieve_nucleo::servicios::actualizaciones::abrir_instalador(instalador).map(|()| true)
}

#[cfg(not(windows))]
fn instalar(parent: &dyn WxWidget, voz: &Arc<ServicioVoz>, como: &Instalacion, orden: &Preparada) -> Resultado<bool> {
    if *como == Instalacion::Directa {
        return orden.ejecutar().map(|()| true);
    }
    let mensaje = "La versión nueva está descargada. Cierra Relieve y ejecuta esta orden en una terminal, con una \
                   cuenta que pueda administrar el equipo:";
    let d = Dialogo::nuevo(parent, TITULO, 560, 0);
    d.explicar(mensaje);
    let campo =
        TextCtrl::builder(&d.ventana).with_value(&orden.para_terminal()).with_style(TextCtrlStyle::ReadOnly).build();
    fuente(&campo, 13);
    etiquetar(&campo, "Orden para instalar la versión nueva");
    d.sizer.add(&campo, 0, LADOS, 15);
    d.preparar_informativo();
    campo.set_focus();
    campo.select_all();
    voz.decir(format!("{mensaje} Está seleccionada: puedes copiarla con Control más C."));
    d.mostrar();
    Ok(false)
}
