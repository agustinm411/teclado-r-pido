//! Vista de inicio de sesión y creación de perfil.

use std::rc::Rc;
use std::sync::Arc;

use casimiro_nucleo::{Error, Resultado};
use casimiro_nucleo::controladores::auth::ControladorAuth;
use casimiro_nucleo::modelos::usuarios::Usuario;
use casimiro_nucleo::servicios::voz::ServicioVoz;
use wxdragon::prelude::*;

use crate::accesibilidad::{etiquetar, fuente};
use crate::interfaz::{BORDE, Dialogo, Icono, al, avisar, boton, fila, horizontal, mensaje_error, rejilla, texto, vertical};

pub struct VistaLogin {
    pub panel: Panel,
    nombre: TextCtrl,
    contrasena: TextCtrl,
    auth: Rc<ControladorAuth>,
    voz: Arc<ServicioVoz>,
    al_entrar: Box<dyn Fn(Usuario)>,
}

impl VistaLogin {
    pub fn nueva(
        parent: &Frame,
        auth: Rc<ControladorAuth>,
        voz: Arc<ServicioVoz>,
        al_entrar: impl Fn(Usuario) + 'static,
    ) -> Rc<Self> {
        let panel = Panel::builder(parent).build();
        let sizer = vertical();
        let titulo = texto(&panel, "Casimiro", 28);
        etiquetar(&titulo, "Título de la aplicación");
        sizer.add(&titulo, 0, BORDE | SizerFlag::AlignCenterHorizontal, 15);
        let lema = texto(&panel, "Aprende a escribir con el profe Casimiro", 16);
        etiquetar(&lema, "Lema de la aplicación");
        let lados = SizerFlag::Left | SizerFlag::Right | SizerFlag::Bottom;
        sizer.add(&lema, 0, lados | SizerFlag::AlignCenterHorizontal, 10);

        let formulario = rejilla(10);
        let campo = |rotulo: &str, nombre: &str, estilo: TextCtrlStyle| {
            let etiqueta = texto(&panel, rotulo, 16);
            formulario.add(&etiqueta, 0, SizerFlag::AlignCenterVertical, 0);
            let c = TextCtrl::builder(&panel).with_style(estilo).build();
            fuente(&c, 16);
            etiquetar(&c, nombre);
            formulario.add(&c, 1, SizerFlag::Expand, 0);
            c
        };
        // Enter entra desde los dos campos, como promete la bienvenida.
        let nombre = campo("Nombre:", "Nombre de usuario", TextCtrlStyle::ProcessEnter);
        let contrasena =
            campo("Contraseña:", "Contraseña", TextCtrlStyle::Password | TextCtrlStyle::ProcessEnter);
        sizer.add_sizer(&formulario, 0, BORDE | SizerFlag::Expand, 20);

        let botones = horizontal();
        let entrar = boton(&panel, "Iniciar sesión", "Iniciar sesión con las credenciales escritas", 14);
        let autonomo = boton(&panel, "Crear perfil autónomo", "Crear un nuevo perfil autónomo", 14);
        let profesor = boton(&panel, "Crear cuenta de profesor", "Crear una cuenta de profesor", 14);
        for b in [&entrar, &autonomo, &profesor] {
            botones.add(b, 0, BORDE, 5);
        }
        sizer.add_sizer(&botones, 0, BORDE | SizerFlag::AlignCenterHorizontal, 10);
        // En una instalación institucional no se crean perfiles autónomos.
        if !auth.permite_autonomos() {
            autonomo.hide();
        }
        panel.set_sizer(sizer, true);

        let vista = Rc::new(VistaLogin { panel, nombre, contrasena, auth, voz, al_entrar: Box::new(al_entrar) });
        entrar.on_click(al(&vista, Self::entrar));
        nombre.on_text_enter(al(&vista, Self::entrar));
        contrasena.on_text_enter(al(&vista, Self::entrar));
        autonomo.on_click(al(&vista, Self::crear_autonomo));
        profesor.on_click(al(&vista, Self::crear_profesor));
        vista.voz.decir(
            "¡Hola! Soy el profe Casimiro y me alegra mucho que estés aquí. Vamos a aprender a escribir juntos, a \
             tu ritmo y sin prisas. Escribe tu nombre y tu contraseña. Con Tab pasas de un campo a otro, y con \
             Enter entramos.",
        );
        vista
    }

    pub fn enfocar(&self) {
        self.nombre.set_focus();
    }

    fn entrar(self: &Rc<Self>) {
        let resultado = self.auth.iniciar_sesion(&self.nombre.get_value(), &self.contrasena.get_value());
        self.completar(resultado, None);
    }

    /// Entra con el usuario obtenido o anuncia el error.
    fn completar(&self, resultado: Resultado<Usuario>, creado: Option<&str>) {
        match resultado {
            Ok(usuario) => {
                if let Some(mensaje) = creado {
                    self.anunciar(mensaje);
                }
                (self.al_entrar)(usuario);
            }
            Err(e) => self.anunciar_error(&e),
        }
    }

    fn anunciar_error(&self, error: &Error) {
        match error {
            // Por ejemplo, el servidor MariaDB dejó de responder.
            Error::BaseDatos(_) => self.anunciar(&mensaje_error(error)),
            _ => self.anunciar(&error.to_string()),
        }
    }

    /// Nombre y contraseña escritos; si falta alguno, lo avisa.
    fn credenciales(&self, aviso: &str) -> Option<(String, String)> {
        let nombre = self.nombre.get_value().trim().to_string();
        let contrasena = self.contrasena.get_value();
        if nombre.is_empty() || contrasena.is_empty() {
            self.anunciar(aviso);
            return None;
        }
        Some((nombre, contrasena))
    }

    fn crear_autonomo(self: &Rc<Self>) {
        let aviso = "Escribe tu nombre y tu contraseña antes de crear el perfil.";
        let Some((nombre, contrasena)) = self.credenciales(aviso) else { return };
        let resultado = self.auth.crear_autonomo(&nombre, &contrasena);
        self.completar(resultado, Some("Perfil autónomo creado. Iniciando sesión."));
    }

    fn crear_profesor(self: &Rc<Self>) {
        let aviso = "Escribe tu nombre y tu contraseña antes de crear la cuenta.";
        let Some((nombre, contrasena)) = self.credenciales(aviso) else { return };
        let autorizante = match self.auth.registro_profesor_requiere_autorizacion() {
            Ok(false) => None,
            Ok(true) => match self.pedir_autorizacion() {
                Some(credenciales) => Some(credenciales),
                None => return,
            },
            Err(e) => return self.anunciar_error(&e),
        };
        let autorizante = autorizante.as_ref().map(|(n, c)| (n.as_str(), c.as_str()));
        let resultado = self.auth.crear_profesor(&nombre, &contrasena, autorizante);
        self.completar(resultado, Some("Cuenta de profesor creada. Iniciando sesión."));
    }

    /// Pide las credenciales de un profesor existente que autorice el alta.
    fn pedir_autorizacion(&self) -> Option<(String, String)> {
        self.voz.decir(
            "Ya existe un profesor. Escribe el nombre y la contraseña de un profesor que autorice la nueva cuenta.",
        );
        let d = Dialogo::nuevo(&self.panel, "Autorización de profesor", 420, 260);
        let instruccion = texto(
            &d.ventana,
            "Ya existe un profesor. Para crear otra cuenta, un profesor registrado debe autorizarla con sus \
             credenciales:",
            13,
        );
        instruccion.wrap(380);
        d.sizer.add(&instruccion, 0, BORDE, 10);
        let campos = rejilla(8);
        let nombre = fila(&d.ventana, &campos, "Profesor", "Nombre del profesor que autoriza", || {
            TextCtrl::builder(&d.ventana).build()
        });
        let contrasena = fila(&d.ventana, &campos, "Contraseña", "Contraseña del profesor que autoriza", || {
            TextCtrl::builder(&d.ventana).with_style(TextCtrlStyle::Password).build()
        });
        d.sizer.add_sizer(&campos, 1, BORDE | SizerFlag::Expand, 15);
        d.preparar();
        nombre.set_focus();
        d.mostrar().then(|| (nombre.get_value().trim().into(), contrasena.get_value()))
    }

    fn anunciar(&self, mensaje: &str) {
        avisar(&self.panel, mensaje, "Aviso", Icono::Informacion);
        self.voz.decir(mensaje);
    }
}
