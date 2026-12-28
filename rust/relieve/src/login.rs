//! Vista de inicio de sesión y creación de perfil.

use std::rc::Rc;
use std::sync::Arc;

use relieve_nucleo::{Error, Resultado};
use relieve_nucleo::controladores::auth::ControladorAuth;
use relieve_nucleo::modelos::usuarios::Usuario;
use relieve_nucleo::servicios::voz::ServicioVoz;
use wxdragon::prelude::*;

use crate::accesibilidad::{etiquetar, fuente};
use crate::cuentas::{mostrar_codigo, recuperar};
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
        let titulo = texto(&panel, "Relieve", 28);
        sizer.add(&titulo, 0, BORDE | SizerFlag::AlignCenterHorizontal, 15);
        let lema = texto(&panel, "Aprende a escribir al tacto", 16);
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
        let olvidada =
            boton(&panel, "Olvidé mi contraseña", "Recuperar la cuenta con el código de recuperación", 14);
        for b in [&entrar, &autonomo, &profesor, &olvidada] {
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
        olvidada.on_click(al(&vista, |v| {
            if let Some(usuario) = recuperar(&v.panel, &v.voz, &v.auth) {
                (v.al_entrar)(usuario);
            }
        }));
        vista.voz.decir(
            "¡Hola! Te damos la bienvenida a Relieve. Aquí aprenderás a escribir al tacto, a tu ritmo y sin prisas. \
             Escribe tu nombre y tu contraseña. Con Tab pasas de un campo a otro, y con Enter entras.",
        );
        vista
    }

    pub fn enfocar(&self) {
        self.nombre.set_focus();
    }

    fn entrar(self: &Rc<Self>) {
        let resultado = self.auth.iniciar_sesion(&self.nombre.get_value(), &self.contrasena.get_value());
        match resultado {
            Ok(usuario) => (self.al_entrar)(usuario),
            Err(e) => self.anunciar_error(&e),
        }
    }

    /// Tras crear la cuenta, muestra su código de recuperación y entra. Si no
    /// se pudo crear, anuncia el error.
    fn completar_alta(&self, resultado: Resultado<Usuario>, contrasena: &str, mensaje: &str) {
        let usuario = match resultado {
            Ok(usuario) => usuario,
            Err(e) => return self.anunciar_error(&e),
        };
        match self.auth.crear_codigo_recuperacion(&usuario, contrasena) {
            Ok(codigo) => mostrar_codigo(&self.panel, &self.voz, mensaje, &codigo),
            // La cuenta ya existe: el código se puede crear luego en Opciones.
            Err(_) => self.anunciar(mensaje),
        }
        (self.al_entrar)(usuario);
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
        self.completar_alta(resultado, &contrasena, "Perfil autónomo creado.");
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
        self.completar_alta(resultado, &contrasena, "Cuenta de profesor creada.");
    }

    /// Pide las credenciales de un profesor existente que autorice el alta.
    fn pedir_autorizacion(&self) -> Option<(String, String)> {
        self.voz.decir(
            "Ya existe un profesor. Escribe el nombre y la contraseña de un profesor que autorice la nueva cuenta.",
        );
        let d = Dialogo::nuevo(&self.panel, "Autorización de profesor", 420, 260);
        d.explicar(
            "Ya existe un profesor. Para crear otra cuenta, un profesor registrado debe autorizarla con sus \
             credenciales:",
        );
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
