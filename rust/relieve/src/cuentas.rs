//! Contraseña y código de recuperación de profesores y autónomos. La de los
//! alumnos la cambia su profesor.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use relieve_nucleo::controladores::auth::ControladorAuth;
use relieve_nucleo::modelos::usuarios::Usuario;
use relieve_nucleo::servicios::lectura::deletrear;
use relieve_nucleo::servicios::voz::ServicioVoz;
use relieve_nucleo::{Error, Resultado};
use wxdragon::prelude::*;

use crate::accesibilidad::{etiquetar, fuente};
use crate::interfaz::{BORDE, Dialogo, Icono, avisar, fila, rejilla};

const GUARDALO: &str = "Este es tu código de recuperación. Guárdalo en un lugar seguro: es la única forma de entrar si \
                        olvidas tu contraseña, y no se puede volver a ver.";

/// Campo de un formulario: rótulo, nombre accesible y si oculta lo escrito.
type Campo<'a> = (&'a str, &'a str, bool);

/// Diálogo que solo se cierra al cancelar o cuando `accion` acepta los valores.
/// Así, tras un error no hay que volver a escribirlo todo.
fn formulario(
    parent: &dyn WxWidget,
    voz: &Arc<ServicioVoz>,
    titulo: &str,
    explicacion: &str,
    campos: &[Campo],
    accion: impl Fn(&[String]) -> Resultado<()> + 'static,
) -> bool {
    let d = Dialogo::nuevo(parent, titulo, 480, 0);
    d.explicar(explicacion);
    let filas = rejilla(8);
    let controles: Vec<TextCtrl> = campos
        .iter()
        .map(|(rotulo, nombre, oculto)| {
            fila(&d.ventana, &filas, rotulo, nombre, || {
                let estilo = if *oculto { TextCtrlStyle::Password } else { TextCtrlStyle::Default };
                TextCtrl::builder(&d.ventana).with_style(estilo).build()
            })
        })
        .collect();
    d.sizer.add_sizer(&filas, 1, BORDE | SizerFlag::Expand, 15);
    let aceptar = d.preparar();
    controles[0].set_focus();
    let ventana = d.ventana;
    let voz = voz.clone();
    aceptar.on_click(move |evento| {
        let valores: Vec<String> = controles.iter().map(|c| c.get_value()).collect();
        if let Err(e) = accion(&valores) {
            evento.event.skip(false);
            voz.decir(e.to_string());
            avisar(&ventana, &e.to_string(), "Aviso", Icono::Aviso);
            controles[0].set_focus();
        }
    });
    d.mostrar()
}

fn iguales(nueva: &str, repetida: &str) -> Resultado<()> {
    if nueva == repetida { Ok(()) } else { Err(Error::valor("Las dos contraseñas nuevas no coinciden.")) }
}

/// Muestra el código en un campo de solo lectura, para leerlo letra a letra o
/// copiarlo, y lo deletrea.
pub fn mostrar_codigo(parent: &dyn WxWidget, voz: &ServicioVoz, aviso: &str, codigo: &str) {
    let d = Dialogo::nuevo(parent, "Código de recuperación", 480, 0);
    let mensaje = format!("{aviso} {GUARDALO}");
    d.explicar(mensaje.trim());
    let campo = TextCtrl::builder(&d.ventana).with_value(codigo).with_style(TextCtrlStyle::ReadOnly).build();
    fuente(&campo, 20);
    etiquetar(&campo, "Código de recuperación");
    d.sizer.add(&campo, 0, SizerFlag::Expand | SizerFlag::Left | SizerFlag::Right, 15);
    d.preparar_informativo();
    campo.set_focus();
    campo.select_all();
    voz.decir(mensaje.trim());
    voz.decir(format!("Código: {}.", deletrear(&codigo.to_lowercase())));
    d.mostrar();
}

pub fn cambiar_contrasena(parent: &dyn WxWidget, voz: &Arc<ServicioVoz>, auth: &Rc<ControladorAuth>, usuario: Usuario) {
    let auth = auth.clone();
    let cambiada = formulario(
        parent,
        voz,
        "Cambiar contraseña",
        "La contraseña nueva debe tener al menos 6 caracteres.",
        &[
            ("Contraseña actual", "Contraseña actual", true),
            ("Contraseña nueva", "Contraseña nueva, al menos 6 caracteres", true),
            ("Repite la nueva", "Repite la contraseña nueva", true),
        ],
        move |v| {
            iguales(&v[1], &v[2])?;
            auth.cambiar_contrasena(&usuario, &v[0], &v[1])
        },
    );
    if cambiada {
        voz.decir("Contraseña cambiada.");
    }
}

pub fn crear_codigo(parent: &dyn WxWidget, voz: &Arc<ServicioVoz>, auth: &Rc<ControladorAuth>, usuario: Usuario) {
    let auth = auth.clone();
    let codigo = Rc::new(RefCell::new(String::new()));
    let creado = codigo.clone();
    let aceptado = formulario(
        parent,
        voz,
        "Código de recuperación",
        "Con este código puedes entrar si olvidas tu contraseña. Al crear uno nuevo, el anterior deja de servir.",
        &[("Contraseña actual", "Contraseña actual, para crear un código de recuperación", true)],
        move |v| {
            creado.replace(auth.crear_codigo_recuperacion(&usuario, &v[0])?);
            Ok(())
        },
    );
    if aceptado {
        mostrar_codigo(parent, voz, "", &codigo.borrow());
    }
}

/// Pone una contraseña nueva con el código. Devuelve el usuario si lo consigue.
pub fn recuperar(parent: &dyn WxWidget, voz: &Arc<ServicioVoz>, auth: &Rc<ControladorAuth>) -> Option<Usuario> {
    let explicacion = "Escribe tu nombre, el código de recuperación que guardaste y una contraseña nueva. Si eres \
                       alumno, pide a tu profesor que te la cambie.";
    voz.decir(explicacion);
    let auth = auth.clone();
    let obtenido = Rc::new(RefCell::new(None));
    let resultado = obtenido.clone();
    formulario(
        parent,
        voz,
        "Recuperar la cuenta",
        explicacion,
        &[
            ("Nombre", "Nombre de la cuenta", false),
            ("Código", "Código de recuperación", false),
            ("Contraseña nueva", "Contraseña nueva, al menos 6 caracteres", true),
            ("Repite la nueva", "Repite la contraseña nueva", true),
        ],
        move |v| {
            iguales(&v[2], &v[3])?;
            resultado.replace(Some(auth.recuperar_cuenta(&v[0], &v[1], &v[2])?));
            Ok(())
        },
    );
    let (usuario, codigo) = obtenido.take()?;
    mostrar_codigo(parent, voz, "Contraseña cambiada. El código que usaste ya no sirve.", &codigo);
    Some(usuario)
}
