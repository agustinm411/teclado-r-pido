//! Ventana principal: menú, voz, licencia y navegación entre paneles.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use relieve_nucleo::Resultado;
use relieve_nucleo::controladores::alumno::ControladorAlumno;
use relieve_nucleo::controladores::auth::ControladorAuth;
use relieve_nucleo::controladores::practica::{ControladorPractica, OpcionesPractica, ServiciosPractica};
use relieve_nucleo::controladores::profesor::ControladorProfesor;
use relieve_nucleo::modelos::base_datos::{BaseDatos, Motor, Opciones};
use relieve_nucleo::modelos::cache_ia::ModeloCacheIa;
use relieve_nucleo::modelos::configuracion::ModeloConfiguracion;
use relieve_nucleo::modelos::lecciones::{Leccion, ModeloLecciones};
use relieve_nucleo::modelos::preferencias::{ModeloPreferencias, PreferenciasLocales};
use relieve_nucleo::modelos::sesiones::ModeloSesiones;
use relieve_nucleo::modelos::usuarios::{ModeloUsuarios, TipoUsuario, Usuario};
use relieve_nucleo::servicios::actualizaciones::{Actualizacion, ServicioActualizaciones, VERSION_ACTUAL};
use relieve_nucleo::servicios::ia::{
    EstadoLicencia, GeneradorIa, ServicioIa, licencia_por_defecto, normalizar_licencia, nuevo_id_equipo,
};
use relieve_nucleo::servicios::voz::{
    Ajustes, ServicioVoz, TONO_NEUTRO, VELOCIDAD_MAX, VELOCIDAD_MIN, listar_voces,
};
use wxdragon::prelude::*;

use crate::accesibilidad::etiquetar;
use crate::actualizacion;
use crate::alumno::{AccionesAlumno, VistaAlumno};
use crate::interfaz::{
    Dialogo, Icono, avisar, diferir, en_segundo_plano, hay_dialogo, mensaje_error, pedir_opcion, pedir_texto, texto, vertical,
};
use crate::login::VistaLogin;
use crate::cuentas::{cambiar_contrasena, crear_codigo};
use crate::practica::{AjustesPantalla, VistaPractica};
use crate::profesor::VistaProfesor;

const MENU_VOZ: i32 = ID_HIGHEST + 1;
const MENU_AJUSTES: i32 = ID_HIGHEST + 2;
const MENU_LICENCIA: i32 = ID_HIGHEST + 3;
const MENU_AHORRO: i32 = ID_HIGHEST + 4;
const MENU_CONTRASENA: i32 = ID_HIGHEST + 5;
const MENU_CODIGO: i32 = ID_HIGHEST + 6;
const MENU_MANUAL: i32 = ID_HIGHEST + 7;
const MENU_ACTUALIZAR: i32 = ID_HIGHEST + 8;
const MENU_AVISAR: i32 = ID_HIGHEST + 9;

/// Preferencias que se guardan en este equipo y no en la base de datos: en uso
/// institucional la base la comparten todos los ordenadores del aula.
const CLAVES_LOCALES: [&str; 5] = ["voz_id", "voz_velocidad", "voz_volumen", "voz_tono", "ia_ahorro"];

pub struct Ventana {
    marco: Frame,
    usuarios: ModeloUsuarios,
    lecciones: ModeloLecciones,
    sesiones: ModeloSesiones,
    config: ModeloConfiguracion,
    /// Preferencias de la base de datos: siguen al usuario a cualquier equipo.
    preferencias: ModeloPreferencias,
    locales: PreferenciasLocales,
    voz: Arc<ServicioVoz>,
    ia: Arc<ServicioIa>,
    auth: Rc<ControladorAuth>,
    panel: Cell<Option<Panel>>,
    usuario: RefCell<Option<Usuario>>,
    /// El aviso de caducidad de la licencia se da una vez por arranque.
    caducidad_avisada: Cell<bool>,
    actualizaciones: Arc<ServicioActualizaciones>,
    /// Versión nueva que se ofrecerá cuando no interrumpa.
    por_ofrecer: RefCell<Option<Actualizacion>>,
    practicando: Cell<bool>,
}

impl Ventana {
    /// Abre la base de datos y muestra la ventana. Si no se puede, el error ya
    /// se ha mostrado.
    pub fn abrir() -> Option<Rc<Self>> {
        let marco = Frame::builder().with_title("Relieve").with_size(Size::new(960, 700)).build();
        match Self::nueva(marco) {
            Ok(ventana) => {
                ventana.mostrar_login();
                marco.centre();
                marco.show(true);
                Some(ventana)
            }
            Err(e) => {
                eprintln!("{e}");
                avisar(&marco, &e.to_string(), "Base de datos no disponible", Icono::Error);
                marco.destroy();
                None
            }
        }
    }

    fn nueva(marco: Frame) -> Resultado<Rc<Self>> {
        let bd = Arc::new(BaseDatos::abrir(Opciones::default())?);
        let usuarios = ModeloUsuarios::nuevo(bd.clone());
        let lecciones = ModeloLecciones::nuevo(bd.clone());
        lecciones.inicializar()?;
        let preferencias = ModeloPreferencias::nuevo(bd.clone());
        let locales = PreferenciasLocales::cargar(None);
        locales.importar_si_falta(&preferencias, &CLAVES_LOCALES)?;

        let entera = |clave: &str, defecto: i32| {
            locales.obtener(clave).and_then(|v| v.trim().parse().ok()).unwrap_or(defecto)
        };
        let voz = Arc::new(ServicioVoz::nuevo(Ajustes {
            voz_id: locales.obtener("voz_id"),
            velocidad: entera("voz_velocidad", 170),
            volumen: entera("voz_volumen", 100),
            tono: entera("voz_tono", TONO_NEUTRO),
        }));
        // La licencia es de cada profesor o autónomo y se fija al iniciar sesión.
        let equipo = id_de_instalacion(&preferencias, &locales)?;
        let ia = Arc::new(ServicioIa::nuevo(Some(ModeloCacheIa::nuevo(bd.clone())), &equipo));
        ia.establecer_ahorro(locales.obtener("ia_ahorro").is_none_or(|v| v == "1"));

        let ventana = Rc::new(Ventana {
            marco,
            // En una instalación institucional (MariaDB) no hay autónomos.
            auth: Rc::new(ControladorAuth::nuevo(usuarios.clone(), bd.motor != Motor::Mariadb)),
            usuarios,
            lecciones,
            sesiones: ModeloSesiones::nuevo(bd.clone()),
            config: ModeloConfiguracion::nuevo(bd),
            preferencias,
            locales,
            voz,
            ia,
            panel: Cell::new(None),
            usuario: RefCell::default(),
            caducidad_avisada: Cell::new(false),
            actualizaciones: Arc::default(),
            por_ofrecer: RefCell::default(),
            practicando: Cell::new(false),
        });
        ventana.crear_menu();
        // Pulsar Control calla la voz en cualquier pantalla. `char_hook` sube
        // desde el control con foco, salvo que un panel ya lo haya atendido.
        let voz = ventana.voz.clone();
        marco.on_char_hook(move |evento| {
            if let WindowEventData::Keyboard(tecla) = &evento {
                if matches!(tecla.get_key_code(), Some(WXK_RAW_CONTROL)) {
                    voz.silenciar();
                }
            }
        });
        let voz = ventana.voz.clone();
        marco.on_close(move |_| voz.detener());
        Ok(ventana)
    }

    // --- menú --------------------------------------------------------------------

    fn crear_menu(self: &Rc<Self>) {
        let menu = Menu::builder()
            .append_item(MENU_VOZ, "Cambiar &voz…\tCtrl+Shift+V", "Elegir la voz usada para el dictado")
            .append_item(
                MENU_AJUSTES,
                "&Ajustes de voz…\tCtrl+Shift+A",
                "Modificar el volumen, la velocidad y el tono de la voz",
            )
            .append_item(
                MENU_LICENCIA,
                "&Licencia de Relieve…",
                "Introducir la licencia que activa los ejercicios con IA",
            )
            .append_check_item(
                MENU_AHORRO,
                "Ahorro de &peticiones de IA",
                "Reutilizar respuestas ya generadas por la IA para gastar menos cuota",
            )
            .append_separator()
            .append_item(MENU_CONTRASENA, "Cambiar &contraseña…", "Cambiar la contraseña de tu cuenta")
            .append_item(
                MENU_CODIGO,
                "Código de &recuperación…",
                "Crear un código para entrar si olvidas tu contraseña",
            )
            .build();
        let ayuda = Menu::builder()
            .append_item(MENU_MANUAL, "&Manual de usuario", "Abrir el manual de usuario en el navegador")
            .append_separator()
            .append_item(MENU_ACTUALIZAR, "&Buscar actualizaciones…", "Comprobar si hay una versión nueva de Relieve")
            .append_check_item(
                MENU_AVISAR,
                "&Avisar de versiones nuevas",
                "Buscar una versión nueva una vez al día, al iniciar sesión",
            )
            .build();
        self.marco.set_menu_bar(MenuBar::builder().append(menu, "&Opciones").append(ayuda, "Ay&uda").build());
        self.en_menu(|barra| {
            barra.check_item(MENU_AHORRO, self.ia.ahorro_activo());
            barra.check_item(MENU_AVISAR, self.avisa_de_versiones());
        });
        let ventana = self.clone();
        self.marco.on_menu(move |e| match e.get_id() {
            MENU_VOZ => ventana.cambiar_voz(),
            MENU_AJUSTES => ventana.ajustar_voz(),
            MENU_LICENCIA => ventana.cambiar_licencia(),
            MENU_AHORRO => ventana.cambiar_ahorro(),
            MENU_CONTRASENA => ventana.con_cuenta(cambiar_contrasena),
            MENU_CODIGO => ventana.con_cuenta(crear_codigo),
            MENU_MANUAL => ventana.abrir_manual(),
            MENU_ACTUALIZAR => ventana.buscar_actualizaciones(),
            MENU_AVISAR => ventana.cambiar_aviso_de_versiones(),
            _ => {}
        });
    }

    fn en_menu(&self, accion: impl FnOnce(MenuBar)) {
        if let Some(barra) = self.marco.get_menu_bar() {
            accion(barra);
        }
    }

    /// La licencia es de cada profesor o autónomo; el alumno usa la de su
    /// profesor y no la ve ni la cambia.
    fn puede_gestionar_licencia(&self) -> bool {
        self.usuario.borrow().as_ref().is_some_and(|u| u.tipo.tiene_licencia())
    }

    fn fijar_usuario(&self, usuario: Option<Usuario>) {
        self.usuario.replace(usuario);
        self.en_menu(|barra| {
            // La contraseña del alumno, la licencia y las actualizaciones son
            // cosa de su profesor.
            for id in [MENU_LICENCIA, MENU_CONTRASENA, MENU_CODIGO, MENU_ACTUALIZAR, MENU_AVISAR] {
                barra.enable_item(id, self.puede_gestionar_licencia());
            }
        });
    }

    /// Abre un diálogo de la cuenta del usuario, si es profesor o autónomo.
    fn con_cuenta(&self, dialogo: fn(&dyn WxWidget, &Arc<ServicioVoz>, &Rc<ControladorAuth>, Usuario)) {
        let usuario = self.usuario.borrow().clone();
        if let Some(usuario) = usuario.filter(|u| u.tipo.tiene_licencia()) {
            dialogo(&self.marco, &self.voz, &self.auth, usuario);
        }
    }

    /// El manual lo copian los instaladores junto al programa.
    fn abrir_manual(&self) {
        let nombre = if cfg!(windows) { "Manual.html" } else { "manual.html" };
        let ruta = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join(nombre))).filter(|r| r.is_file());
        if ruta.is_some_and(|r| launch_default_application(&r.to_string_lossy())) {
            return self.voz.decir("Abriendo el manual en el navegador.");
        }
        let mensaje = format!("No se pudo abrir el manual. Debería estar junto al programa, en el archivo {nombre}.");
        self.voz.decir(&mensaje);
        avisar(&self.marco, &mensaje, "Manual de usuario", Icono::Aviso);
    }

    fn cambiar_ahorro(&self) {
        let activo = !self.ia.ahorro_activo();
        self.en_menu(|barra| barra.check_item(MENU_AHORRO, activo));
        self.ia.establecer_ahorro(activo);
        self.locales.establecer("ia_ahorro", if activo { "1" } else { "0" });
        self.voz.decir(if activo {
            "Ahorro de peticiones activado: se reutilizarán respuestas de la IA."
        } else {
            "Ahorro de peticiones desactivado: cada petición gastará cuota."
        });
    }

    fn cambiar_voz(&self) {
        let voces = listar_voces();
        if voces.is_empty() {
            let mensaje = "No se encontraron voces instaladas en este equipo.\n\nEn Windows, instala una voz desde \
                           Configuración > Hora e idioma > Voz > Agregar voces. En Linux, instala espeak-ng.";
            return avisar(&self.marco, mensaje, "Cambiar voz", Icono::Informacion);
        }
        let nombres: Vec<&str> = voces.iter().map(|v| v.nombre.as_str()).collect();
        let mut ajustes = self.voz.ajustes();
        let actual = voces.iter().position(|v| Some(&v.id) == ajustes.voz_id.as_ref()).unwrap_or(0);
        let elegida = pedir_opcion(&self.marco, "Elige la voz para el dictado:", "Cambiar voz", &nombres, actual);
        let Some(voz) = elegida.and_then(|i| voces.get(i)) else { return };
        ajustes.voz_id = Some(voz.id.clone());
        self.voz.establecer_ajustes(ajustes);
        self.locales.establecer("voz_id", &voz.id);
        self.voz.decir(format!("Esta es la nueva voz: {}", voz.nombre));
    }

    fn ajustar_voz(&self) {
        let ajustes = self.voz.ajustes();
        let d = Dialogo::nuevo(&self.marco, "Ajustes de voz", 460, 380);
        let deslizador = |rotulo: &str, nombre: &str, valor: i32, minimo: i32, maximo: i32| {
            let lados = SizerFlag::Left | SizerFlag::Right;
            d.sizer.add(&texto(&d.ventana, rotulo, 13), 0, lados | SizerFlag::Top, 15);
            let s = Slider::builder(&d.ventana)
                .with_value(valor)
                .with_min_value(minimo)
                .with_max_value(maximo)
                .with_style(SliderStyle::Default | SliderStyle::Labels)
                .build();
            etiquetar(&s, nombre);
            d.sizer.add(&s, 0, SizerFlag::Expand | lados, 15);
            s
        };
        let volumen = deslizador(
            "Volumen (0 a 100)",
            "Volumen de la voz, de 0, silencio, a 100, máximo",
            ajustes.volumen,
            0,
            100,
        );
        let velocidad = deslizador(
            "Velocidad (80 a 300 palabras por minuto)",
            "Velocidad de la voz en palabras por minuto, de 80 a 300",
            ajustes.velocidad,
            VELOCIDAD_MIN,
            VELOCIDAD_MAX,
        );
        let tono = deslizador(
            "Tono (0 grave a 100 agudo; 50 es el normal)",
            "Tono de la voz, de 0, grave, a 100, agudo. 50 es el tono normal",
            ajustes.tono,
            0,
            100,
        );
        d.preparar();
        volumen.set_focus();
        if !d.mostrar() {
            return;
        }
        let nuevos = Ajustes {
            volumen: volumen.value(),
            velocidad: velocidad.value(),
            tono: tono.value(),
            ..ajustes
        };
        self.locales.establecer("voz_volumen", &nuevos.volumen.to_string());
        self.locales.establecer("voz_velocidad", &nuevos.velocidad.to_string());
        self.locales.establecer("voz_tono", &nuevos.tono.to_string());
        self.voz.establecer_ajustes(nuevos);
        self.voz.decir("Así suena la voz con los nuevos ajustes.");
    }

    // --- licencia ------------------------------------------------------------------

    /// Pone en el servicio de IA la licencia que corresponde al usuario. Profesor
    /// y autónomo: la suya; si no tienen y la instalación trae una por defecto,
    /// la reciben ahora. Alumno: la de su profesor.
    fn configurar_licencia(&self, usuario: &mut Usuario) -> Resultado<()> {
        let mut licencia = self.usuarios.licencia_de(usuario)?;
        let mut motivo = None;
        if !usuario.tipo.tiene_licencia() {
            motivo = Some(
                "Tu profesor no tiene configurada una licencia de Relieve. Las funciones de inteligencia \
                 artificial se activarán cuando la introduzca desde su cuenta.",
            );
        } else if licencia.is_none() {
            licencia = licencia_por_defecto();
            if let Some(l) = &licencia {
                self.usuarios.establecer_licencia(usuario.id, l)?;
                usuario.licencia = Some(l.clone());
            }
        }
        self.ia.establecer_licencia(licencia.as_deref(), motivo);
        Ok(())
    }

    fn cambiar_licencia(self: &Rc<Self>) {
        let usuario = self.usuario.borrow().clone();
        let Some(usuario) = usuario.filter(|u| u.tipo.tiene_licencia()) else {
            let mensaje = "La licencia de Relieve la configura el profesor desde su cuenta; los alumnos usan la de \
                           su profesor.";
            avisar(&self.marco, mensaje, "Licencia de Relieve", Icono::Informacion);
            return self.voz.decir(mensaje);
        };
        let pregunta = "Escribe tu licencia de Relieve (en blanco para quitarla). Tus alumnos la usarán para los \
                        mensajes y ejercicios con IA:";
        let actual = usuario.licencia.as_deref().unwrap_or_default();
        let Some(escrita) = pedir_texto(&self.marco, pregunta, "Licencia de Relieve", actual) else { return };
        let licencia = normalizar_licencia(&escrita);
        let guardada = self.usuarios.establecer_licencia(usuario.id, licencia.as_deref().unwrap_or_default());
        if let Err(e) = guardada {
            return self.voz.decir(mensaje_error(&e));
        }
        if let Some(u) = self.usuario.borrow_mut().as_mut() {
            u.licencia = licencia.clone();
        }
        self.ia.establecer_licencia(licencia.as_deref(), None);
        if let Some(motivo) = self.ia.motivo_no_disponible() {
            self.voz.decir(format!("Funciones de inteligencia artificial desactivadas. {motivo}"));
            return avisar(&self.marco, &motivo, "IA no disponible", Icono::Informacion);
        }
        self.voz.decir("Comprobando la licencia con el servidor de Relieve.");
        self.consultar_licencia(|ventana, estado| match estado {
            Ok(estado) => {
                let mensaje = format!(
                    "Licencia válida, a nombre de {}. Este mes quedan {} de {} peticiones de inteligencia \
                     artificial. Equipos registrados: {} de {}. {}",
                    estado.cliente,
                    estado.restantes_mes,
                    estado.cuota_mensual,
                    estado.equipos.unwrap_or(0),
                    estado.max_equipos.unwrap_or(0),
                    estado.describir_caducidad()
                );
                ventana.anunciar_licencia(mensaje.trim(), !estado.aviso_caducidad);
            }
            Err(e) => {
                let mut mensaje = e.to_string();
                if e.codigo() == "sin_conexion" {
                    mensaje += " La licencia queda guardada y se usará cuando haya conexión.";
                }
                ventana.anunciar_licencia(&mensaje, false);
            }
        });
    }

    /// Pregunta al servidor por la licencia sin congelar la interfaz.
    fn consultar_licencia(
        self: &Rc<Self>,
        al_terminar: impl FnOnce(&Self, Resultado<EstadoLicencia>) + 'static,
    ) {
        let ia = self.ia.clone();
        let ventana = self.clone();
        en_segundo_plano(
            move || ia.comprobar_licencia(),
            move |estado| {
                if ventana.marco.is_valid() {
                    al_terminar(&ventana, estado);
                }
            },
        );
    }

    /// Al iniciar sesión quien gestiona la licencia, avisa si caduca pronto o si
    /// ya no vale.
    fn avisar_caducidad(self: &Rc<Self>) {
        if self.caducidad_avisada.get() || !self.ia.disponible() || !self.puede_gestionar_licencia() {
            return;
        }
        self.caducidad_avisada.set(true);
        self.consultar_licencia(|ventana, estado| {
            let aviso = match estado {
                Ok(estado) => estado.aviso(),
                Err(e) if matches!(e.codigo(), "licencia_caducada" | "licencia_revocada") => e.to_string(),
                Err(_) => return,
            };
            if !aviso.is_empty() {
                ventana.anunciar_licencia(&aviso, false);
            }
        });
    }

    fn anunciar_licencia(&self, mensaje: &str, correcta: bool) {
        self.voz.decir(mensaje);
        let icono = if correcta { Icono::Informacion } else { Icono::Aviso };
        avisar(&self.marco, mensaje, "Licencia de Relieve", icono);
    }

    // --- actualizaciones --------------------------------------------------------------

    fn avisa_de_versiones(&self) -> bool {
        self.locales.obtener("actualizaciones_avisar").is_none_or(|v| v == "1")
    }

    fn cambiar_aviso_de_versiones(&self) {
        let activo = !self.avisa_de_versiones();
        self.locales.establecer("actualizaciones_avisar", if activo { "1" } else { "0" });
        self.en_menu(|barra| barra.check_item(MENU_AVISAR, activo));
        self.voz.decir(if activo {
            "Relieve te avisará cuando haya una versión nueva."
        } else {
            "Relieve no buscará versiones nuevas. Puedes buscarlas en el menú Ayuda."
        });
    }

    /// Búsqueda pedida desde el menú: siempre dice el resultado.
    fn buscar_actualizaciones(self: &Rc<Self>) {
        self.voz.decir("Buscando actualizaciones.");
        self.consultar_version(|ventana, version| match version {
            Ok(Some(nueva)) => {
                ventana.por_ofrecer.replace(Some(nueva));
                ventana.mostrar_actualizacion();
            }
            Ok(None) => {
                let mensaje = format!("Tienes la última versión de Relieve, la {VERSION_ACTUAL}.");
                actualizacion::anunciar(&ventana.marco, &ventana.voz, &mensaje, Icono::Informacion);
            }
            Err(e) => actualizacion::anunciar(&ventana.marco, &ventana.voz, &e.to_string(), Icono::Aviso),
        });
    }

    /// Búsqueda diaria al entrar quien puede actualizar. Los fallos se callan:
    /// un aula sin Internet no debe oírlos cada día.
    fn buscar_version_del_dia(self: &Rc<Self>) {
        let consultada = self.locales.obtener("actualizaciones_dia");
        if !self.puede_gestionar_licencia() || !self.avisa_de_versiones() || consultada == Some(dia_actual()) {
            return;
        }
        self.consultar_version(|ventana, version| {
            let Ok(version) = version else { return };
            if version.is_none() {
                ventana.locales.establecer("actualizaciones_dia", &dia_actual());
            }
            ventana.por_ofrecer.replace(version);
            ventana.ofrecer_actualizacion();
        });
    }

    fn consultar_version(
        self: &Rc<Self>,
        al_terminar: impl FnOnce(&Self, Resultado<Option<Actualizacion>>) + 'static,
    ) {
        let servicio = self.actualizaciones.clone();
        let ventana = self.clone();
        en_segundo_plano(
            move || servicio.buscar(),
            move |version| {
                if ventana.marco.is_valid() {
                    al_terminar(&ventana, version);
                }
            },
        );
    }

    /// Ofrece la versión encontrada en la búsqueda diaria si no interrumpe una práctica ni otro
    /// diálogo. Si interrumpe, queda para la próxima vez que se vuelva al panel.
    fn ofrecer_actualizacion(&self) {
        if !self.practicando.get() && !hay_dialogo() && self.puede_gestionar_licencia() {
            self.mostrar_actualizacion();
        }
    }

    fn mostrar_actualizacion(&self) {
        let Some(nueva) = self.por_ofrecer.take() else { return };
        self.locales.establecer("actualizaciones_dia", &dia_actual());
        if actualizacion::ofrecer(&self.marco, &self.voz, &self.actualizaciones, &nueva) {
            self.marco.close(true);
        }
    }

    // --- navegación ------------------------------------------------------------------

    fn reemplazar(&self, panel: Panel, enfocar: impl FnOnce() + 'static) {
        if let Some(anterior) = self.panel.replace(Some(panel)) {
            // La navegación suele venir de un evento del propio panel: se oculta
            // ya y se destruye cuando el evento termine.
            anterior.hide();
            diferir(move || anterior.destroy());
        }
        let sizer = vertical();
        sizer.add(&panel, 1, SizerFlag::Expand, 0);
        self.marco.set_sizer(sizer, true);
        self.marco.layout();
        // Sin un control con foco, Tab no funciona hasta hacer clic.
        diferir(enfocar);
    }

    pub fn mostrar_login(self: &Rc<Self>) {
        // Sin sesión no hay licencia: la del siguiente usuario se fija al entrar.
        self.ia.establecer_licencia(None, None);
        self.fijar_usuario(None);
        self.practicando.set(false);
        let ventana = self.clone();
        let vista = VistaLogin::nueva(&self.marco, self.auth.clone(), self.voz.clone(), move |usuario| {
            ventana.iniciar_sesion(usuario);
        });
        self.reemplazar(vista.panel, move || vista.enfocar());
    }

    fn iniciar_sesion(self: &Rc<Self>, usuario: Usuario) {
        if let Err(e) = self.mostrar_panel_de(usuario) {
            // Por ejemplo, el servidor MariaDB dejó de responder.
            let mensaje = mensaje_error(&e);
            avisar(&self.marco, &mensaje, "Aviso", Icono::Error);
            self.voz.decir(mensaje);
        }
    }

    fn mostrar_panel_de(self: &Rc<Self>, mut usuario: Usuario) -> Resultado<()> {
        self.configurar_licencia(&mut usuario)?;
        let ia: Option<Arc<dyn GeneradorIa>> = Some(self.ia.clone());
        let ventana = self.clone();
        let cerrar_sesion = move || ventana.mostrar_login();
        if usuario.tipo == TipoUsuario::Profesor {
            let controlador = ControladorProfesor::nuevo(
                usuario.clone(),
                self.usuarios.clone(),
                self.config.clone(),
                self.sesiones.clone(),
                self.lecciones.clone(),
                (*self.auth).clone(),
                ia,
            )?;
            self.fijar_usuario(Some(usuario));
            let vista = VistaProfesor::nueva(&self.marco, controlador, self.voz.clone(), cerrar_sesion);
            self.reemplazar(vista.panel, move || vista.enfocar());
        } else {
            let controlador = ControladorAlumno::nuevo(
                usuario.clone(),
                self.usuarios.clone(),
                self.lecciones.clone(),
                self.config.clone(),
                self.sesiones.clone(),
                ia,
            );
            self.fijar_usuario(Some(usuario));
            let ventana = self.clone();
            let acciones = AccionesAlumno {
                practicar: Box::new(move |leccion| {
                    if let Err(e) = ventana.iniciar_practica(leccion) {
                        ventana.voz.decir(mensaje_error(&e));
                    }
                }),
                cerrar_sesion: Box::new(cerrar_sesion),
            };
            let vista = VistaAlumno::nueva(&self.marco, controlador, self.voz.clone(), acciones);
            self.reemplazar(vista.panel, move || vista.enfocar());
        }
        self.practicando.set(false);
        self.avisar_caducidad();
        if self.por_ofrecer.borrow().is_some() {
            let ventana = self.clone();
            diferir(move || ventana.ofrecer_actualizacion());
        } else {
            self.buscar_version_del_dia();
        }
        Ok(())
    }

    fn iniciar_practica(self: &Rc<Self>, leccion: Leccion) -> Resultado<()> {
        let Some(usuario) = self.usuario.borrow().clone() else { return Ok(()) };
        // Alumno y autónomo se evalúan con sus criterios: los del alumno los fija
        // su profesor; los del autónomo, él mismo.
        let config = self.config.obtener_o_crear(usuario.id, leccion.id)?;
        let clave_pantalla = format!("practica_{}", usuario.id);
        let pantalla = AjustesPantalla::leer(self.preferencias.obtener(&clave_pantalla)?.as_deref());
        let es_alumno = usuario.tipo == TipoUsuario::Alumno;
        // La siguiente lección sale de la lista que ve el usuario.
        let dueno = if es_alumno { usuario.profesor_id } else { Some(usuario.id) };
        let siguiente_leccion = self.lecciones.siguiente(leccion.id, dueno)?;
        let servicios = ServiciosPractica {
            sesiones: self.sesiones.clone(),
            config: self.config.clone(),
            voz: self.voz.clone(),
            aplausos: Box::new(|| {
                wxdragon::bell();
                wxdragon::bell();
            }),
            ia: Some(self.ia.clone()),
        };
        let opciones = OpcionesPractica {
            config: Some(config),
            motivacion_ia: usuario.motivacion_ia,
            nombre_usuario: usuario.nombre,
            // Al agotar los intentos solo se bloquea la lección al alumno; la
            // vuelve a habilitar su profesor.
            bloquear_si_agota: es_alumno,
            siguiente_leccion,
            dictado_detallado: usuario.dictado_detallado,
        };
        let controlador = ControladorPractica::iniciar(servicios, leccion, usuario.id, opciones);
        let ventana = self.clone();
        let preferencias = self.preferencias.clone();
        let al_ajustar = move |ajustes: AjustesPantalla| {
            // Si no se puede guardar, el ajuste vale igual para esta práctica.
            let _ = preferencias.establecer(&clave_pantalla, &ajustes.guardar());
        };
        let vista =
            VistaPractica::nueva(&self.marco, controlador, pantalla, al_ajustar, move || ventana.tras_practica());
        self.practicando.set(true);
        self.reemplazar(vista.panel, move || vista.enfocar());
        Ok(())
    }

    /// Vuelve al panel. Se relee el usuario: el profesor pudo cambiar sus
    /// permisos o eliminarlo mientras practicaba.
    fn tras_practica(self: &Rc<Self>) {
        let Some(id) = self.usuario.borrow().as_ref().map(|u| u.id) else { return };
        match self.usuarios.buscar_por_id(id) {
            Ok(Some(usuario)) => self.iniciar_sesion(usuario),
            Ok(None) => self.mostrar_login(),
            Err(e) => {
                self.voz.decir(mensaje_error(&e));
                self.mostrar_login();
            }
        }
    }
}

/// Día en curso, para buscar versiones nuevas una vez al día.
fn dia_actual() -> String {
    let segundos = std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_secs());
    (segundos / 86_400).to_string()
}

/// Identificador de esta instalación ante el servidor de IA. Vive en la base de
/// datos, así toda un aula institucional cuenta como un solo equipo. Se crea una
/// vez.
fn id_de_instalacion(preferencias: &ModeloPreferencias, locales: &PreferenciasLocales) -> Resultado<String> {
    let guardado = |id: Option<String>| id.filter(|id| !id.is_empty());
    if let Some(id) = guardado(preferencias.obtener("equipo_id")?) {
        return Ok(id);
    }
    // Versiones anteriores lo guardaban en el archivo local.
    let id = guardado(locales.obtener("equipo_id")).unwrap_or_else(nuevo_id_equipo);
    preferencias.establecer("equipo_id", &id)?;
    Ok(id)
}
