//! Práctica: coordina la vista, las sesiones y el servicio de voz.
//!
//! La voz dicta de forma progresiva: en lecciones de caracteres anuncia una
//! tecla y espera a que se pulse antes de dictar la siguiente; en lecciones de
//! palabras o frases dicta una unidad completa y espera a que se escriba.

use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::error::Resultado;
use crate::modelos::configuracion::{CambiosConfiguracion, ConfiguracionAlumno, ModeloConfiguracion};
use crate::modelos::lecciones::Leccion;
use crate::modelos::sesiones::ModeloSesiones;
use crate::servicios::ia::GeneradorIa;
use crate::servicios::lectura::{describir_detallado, es_escribible, nombrar, normalizar_contenido};
use crate::servicios::voz::ServicioVoz;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoEjercicio {
    Caracteres,
    Palabras,
    Frases,
}

impl TipoEjercicio {
    pub fn introduccion(self) -> &'static str {
        match self {
            TipoEjercicio::Caracteres => "A continuación, escribe las teclas que se te dictan, una por una.",
            TipoEjercicio::Palabras => "A continuación, escribe las palabras que se te dictan, una por una.",
            TipoEjercicio::Frases => "A continuación, escribe las frases que se te dictan, una por una.",
        }
    }
}

fn cierra_frase(c: char) -> bool {
    matches!(c, '.' | '?' | '!')
}

/// Clasifica la lección por su nombre y descripción y, como último recurso,
/// por la puntuación de fin de oración del contenido.
pub fn detectar_tipo(leccion: &Leccion) -> TipoEjercicio {
    let texto = format!("{} {}", leccion.nombre, leccion.descripcion).to_lowercase();
    if ["frase", "cuento", "texto", "examen", "velocidad"].iter().any(|c| texto.contains(c)) {
        return TipoEjercicio::Frases;
    }
    if texto.contains("palabra") {
        return TipoEjercicio::Palabras;
    }
    let mut letras = leccion.contenido.chars().peekable();
    while let Some(c) = letras.next() {
        if cierra_frase(c) && letras.peek().is_none_or(|s| s.is_whitespace()) {
            return TipoEjercicio::Frases;
        }
    }
    TipoEjercicio::Caracteres
}

/// Divide el contenido en unidades de dictado `(inicio, fin)`, contadas en
/// caracteres.
///
/// Cada palabra o frase incluye los espacios que la siguen, de modo que la
/// siguiente se dicte cuando el usuario terminó la anterior por completo,
/// separador incluido. Con `cortar_en_lineas`, un salto de línea también cierra
/// la frase, para que se anuncie al llegar a él.
pub fn segmentar(contenido: &[char], tipo: TipoEjercicio, cortar_en_lineas: bool) -> Vec<(usize, usize)> {
    let n = contenido.len();
    let avanzar = |mut i: usize, condicion: &dyn Fn(char) -> bool| {
        while i < n && condicion(contenido[i]) {
            i += 1;
        }
        i
    };
    let mut unidades = Vec::new();
    let mut inicio = 0;
    while inicio < n {
        let fin = match tipo {
            TipoEjercicio::Caracteres => inicio + 1,
            TipoEjercicio::Palabras => avanzar(avanzar(inicio, &|c| !c.is_whitespace()), &char::is_whitespace),
            TipoEjercicio::Frases => {
                let corte = avanzar(inicio, &|c| !(cierra_frase(c) || (cortar_en_lineas && c == '\n')));
                avanzar(avanzar(corte, &cierra_frase), &char::is_whitespace)
            }
        };
        unidades.push((inicio, fin));
        inicio = fin;
    }
    unidades
}

#[derive(Debug, Clone)]
pub struct EstadoPractica {
    pub leccion: Leccion,
    contenido: Vec<char>,
    pub posicion: usize,
    pub aciertos: u32,
    pub errores: u32,
    /// Se fija con la primera tecla: mientras la voz lee las instrucciones el
    /// usuario aún no puede escribir, y contar ese tiempo rebajaría sus
    /// palabras por minuto.
    inicio: Option<Instant>,
    fin: Option<Instant>,
    pub terminada: bool,
    /// Resultado, disponible al terminar.
    pub aprobada: bool,
    /// Aprobaciones seguidas (esta incluida) y cuántas exige la configuración.
    pub aprobaciones_consecutivas: i64,
    pub aprobaciones_requeridas: i64,
    /// Se alcanzaron las aprobaciones requeridas.
    pub superada: bool,
    /// Se agotaron los intentos máximos sin aprobar.
    pub intentos_agotados: bool,
    /// Además, la lección quedó deshabilitada para el alumno.
    pub bloqueada: bool,
    /// Lección que el avance automático habilitó al superar esta.
    pub leccion_desbloqueada: Option<Leccion>,
}

impl EstadoPractica {
    fn nuevo(mut leccion: Leccion) -> Self {
        // Los ejercicios guardados con versiones anteriores pueden tener
        // caracteres imposibles de escribir: se cambian o se descartan.
        leccion.contenido = normalizar_contenido(&leccion.contenido).chars().filter(|c| es_escribible(*c)).collect();
        EstadoPractica {
            contenido: leccion.contenido.chars().collect(),
            leccion,
            posicion: 0,
            aciertos: 0,
            errores: 0,
            inicio: None,
            fin: None,
            terminada: false,
            aprobada: false,
            aprobaciones_consecutivas: 0,
            aprobaciones_requeridas: 1,
            superada: false,
            intentos_agotados: false,
            bloqueada: false,
            leccion_desbloqueada: None,
        }
    }

    /// Número de caracteres de la lección.
    pub fn total(&self) -> usize {
        self.contenido.len()
    }

    pub fn transcurrido(&self) -> Duration {
        match self.inicio {
            None => Duration::ZERO,
            Some(inicio) => self.fin.unwrap_or_else(Instant::now).saturating_duration_since(inicio),
        }
    }

    pub fn precision_pct(&self) -> f64 {
        match self.aciertos + self.errores {
            0 => 100.0,
            total => 100.0 * f64::from(self.aciertos) / f64::from(total),
        }
    }

    pub fn ppm(&self) -> f64 {
        let minutos = self.transcurrido().as_secs_f64() / 60.0;
        if minutos <= 0.0 { 0.0 } else { f64::from(self.aciertos) / 5.0 / minutos }
    }
}

#[derive(Debug, Clone, Default)]
pub struct OpcionesPractica {
    pub config: Option<ConfiguracionAlumno>,
    pub motivacion_ia: bool,
    pub nombre_usuario: String,
    /// Si se agotan los intentos sin aprobar, la lección se deshabilita hasta
    /// que el profesor la habilite. El autónomo nunca se bloquea a sí mismo.
    pub bloquear_si_agota: bool,
    /// Lección que se habilita al superar esta, con avance automático.
    pub siguiente_leccion: Option<Leccion>,
    /// La voz nombra mayúsculas, tildes, signos y saltos de línea.
    pub dictado_detallado: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResultadoTecla {
    pub correcto: bool,
    pub terminada: bool,
}

pub struct ControladorPractica {
    sesiones: ModeloSesiones,
    config: ModeloConfiguracion,
    voz: Arc<ServicioVoz>,
    aplausos: Box<dyn Fn()>,
    ia: Option<Arc<dyn GeneradorIa>>,
    usuario_id: i64,
    opciones: OpcionesPractica,
    estado: EstadoPractica,
    tipo: TipoEjercicio,
    unidades: Vec<(usize, usize)>,
    unidad: usize,
    motivacion: Option<JoinHandle<()>>,
}

/// Servicios que usa la práctica.
pub struct ServiciosPractica {
    pub sesiones: ModeloSesiones,
    pub config: ModeloConfiguracion,
    pub voz: Arc<ServicioVoz>,
    /// Sonido de celebración.
    pub aplausos: Box<dyn Fn()>,
    pub ia: Option<Arc<dyn GeneradorIa>>,
}

impl ControladorPractica {
    /// Comienza la práctica: lee las instrucciones y dicta la primera unidad.
    pub fn iniciar(servicios: ServiciosPractica, leccion: Leccion, usuario_id: i64, opciones: OpcionesPractica) -> Self {
        let tipo = detectar_tipo(&leccion);
        let estado = EstadoPractica::nuevo(leccion);
        let practica = ControladorPractica {
            sesiones: servicios.sesiones,
            config: servicios.config,
            voz: servicios.voz,
            aplausos: servicios.aplausos,
            ia: servicios.ia,
            usuario_id,
            unidades: segmentar(&estado.contenido, tipo, opciones.dictado_detallado),
            opciones,
            estado,
            tipo,
            unidad: 0,
            motivacion: None,
        };
        practica.voz.decir(practica.estado.leccion.instrucciones.trim());
        practica.voz.decir(tipo.introduccion());
        practica.dictar_unidad();
        practica
    }

    pub fn estado(&self) -> &EstadoPractica {
        &self.estado
    }

    pub fn tipo(&self) -> TipoEjercicio {
        self.tipo
    }

    pub fn caracter_esperado(&self) -> Option<char> {
        if self.estado.terminada {
            return None;
        }
        self.estado.contenido.get(self.estado.posicion).copied()
    }

    pub fn procesar_tecla(&mut self, tecla: char) -> ResultadoTecla {
        let Some(esperado) = self.caracter_esperado() else {
            return ResultadoTecla { correcto: false, terminada: true };
        };
        let estado = &mut self.estado;
        estado.inicio.get_or_insert_with(Instant::now);
        let correcto = tecla == esperado;
        let mut unidad_completada = false;
        if correcto {
            estado.aciertos += 1;
            estado.posicion += 1;
            if self.unidades.get(self.unidad).is_none_or(|(_, fin)| estado.posicion >= *fin) {
                self.unidad += 1;
                unidad_completada = true;
            }
        } else {
            estado.errores += 1;
            self.voz.error(esperado, self.opciones.dictado_detallado);
        }
        if self.estado.posicion >= self.estado.total() {
            self.finalizar();
        } else if unidad_completada {
            self.dictar_unidad();
        }
        ResultadoTecla { correcto, terminada: self.estado.terminada }
    }

    fn dictar_unidad(&self) {
        let Some(&(inicio, fin)) = self.unidades.get(self.unidad) else { return };
        let fragmento = &self.estado.contenido[inicio..fin];
        let detallado = self.opciones.dictado_detallado;
        match (self.tipo, fragmento) {
            (TipoEjercicio::Caracteres, [c]) => self.voz.dictar_caracter(*c, detallado),
            _ => self.voz.dictar_unidad(&fragmento.iter().collect::<String>(), detallado),
        }
    }

    /// Detiene el dictado en curso y lo pendiente (atajo: tecla Control).
    pub fn silenciar_voz(&self) {
        self.voz.silenciar();
    }

    /// Vuelve a decir el carácter pendiente.
    pub fn repetir_siguiente(&self) {
        if let Some(c) = self.caracter_esperado() {
            self.voz.decir(format!("Siguiente: {}", nombrar(c, self.opciones.dictado_detallado)));
        }
    }

    /// Repite el dictado de la unidad pendiente (tecla, palabra o frase).
    pub fn repetir_objetivo(&self) {
        self.dictar_unidad();
    }

    /// Palabra que se está escribiendo, completa. Si lo pendiente es un
    /// separador, es la palabra que sigue. `None` si ya no quedan palabras.
    pub fn palabra_actual(&self) -> Option<String> {
        if self.estado.terminada {
            return None;
        }
        let texto = &self.estado.contenido;
        let pos = (self.estado.posicion..texto.len()).find(|i| !texto[*i].is_whitespace())?;
        let inicio = texto[..pos].iter().rposition(|c| c.is_whitespace()).map_or(0, |i| i + 1);
        let fin = texto[pos..].iter().position(|c| c.is_whitespace()).map_or(texto.len(), |i| pos + i);
        Some(texto[inicio..fin].iter().collect())
    }

    /// Lee en voz alta la palabra que se está escribiendo (atajo F3).
    pub fn leer_palabra(&self) {
        if let Some(palabra) = self.palabra_actual() {
            let palabra = if self.opciones.dictado_detallado { describir_detallado(&palabra) } else { palabra };
            self.voz.decir(format!("Palabra: {palabra}"));
        }
    }

    fn finalizar(&mut self) {
        self.estado.fin = Some(Instant::now());
        self.estado.terminada = true;
        let aprobada = self.evaluar();
        self.estado.aprobada = aprobada;
        // Si no se puede guardar (servidor caído, usuario eliminado por su
        // profesor mientras practicaba) se anuncia igualmente el resultado.
        let guardada = self
            .sesiones
            .registrar(
                self.usuario_id,
                self.estado.leccion.id,
                self.estado.ppm(),
                self.estado.precision_pct(),
                self.estado.transcurrido().as_secs_f64(),
                aprobada,
            )
            .is_ok();
        if guardada {
            if let Err(e) = self.aplicar_aprobaciones_e_intentos(aprobada) {
                eprintln!("Aviso: no se pudo actualizar el progreso: {e}");
            }
        }
        self.voz.decir(self.mensaje_final(guardada));
        if aprobada {
            (self.aplausos)();
        }
        self.pedir_motivacion(aprobada);
    }

    fn mensaje_final(&self, guardada: bool) -> String {
        let e = &self.estado;
        let resultado = if e.aprobada { "Lección aprobada." } else { "Lección no aprobada." };
        let mut mensaje = format!(
            "{resultado} {} palabras por minuto, {} por ciento de precisión.",
            e.ppm() as i64,
            e.precision_pct() as i64
        );
        if !guardada {
            mensaje += " No se pudo guardar el resultado.";
        }
        if e.aprobada {
            let requeridas = e.aprobaciones_requeridas;
            if requeridas > 1 && e.superada {
                mensaje += &format!(" Lección superada: {requeridas} aprobaciones seguidas.");
            } else if requeridas > 1 {
                mensaje += &format!(" Aprobación {} de {requeridas}.", e.aprobaciones_consecutivas);
            }
            if let Some(l) = &e.leccion_desbloqueada {
                mensaje += &format!(" Se ha habilitado la lección {}.", l.nombre);
            }
        } else if e.intentos_agotados {
            let intentos = self.opciones.config.as_ref().map_or(0, |c| c.intentos_max);
            mensaje += &format!(" Has agotado los {intentos} intentos permitidos.");
            if e.bloqueada {
                mensaje += " La lección queda bloqueada hasta que tu profesor la habilite de nuevo.";
            }
        }
        mensaje
    }

    /// La generación llama a la red: se hace en un hilo aparte y el mensaje se
    /// encola en la voz cuando llega. Si falla, la práctica termina igual.
    fn pedir_motivacion(&mut self, aprobada: bool) {
        let Some(ia) = self.ia.clone().filter(|ia| self.opciones.motivacion_ia && ia.disponible()) else { return };
        let voz = self.voz.clone();
        let nombre = self.opciones.nombre_usuario.clone();
        self.motivacion = Some(std::thread::spawn(move || {
            if let Ok(mensaje) = ia.generar_motivacion(&nombre, aprobada) {
                voz.decir(mensaje);
            }
        }));
    }

    /// Espera a que llegue el mensaje de motivación pedido, si lo hay.
    pub fn esperar_motivacion(&mut self) {
        if let Some(hilo) = self.motivacion.take() {
            let _ = hilo.join();
        }
    }

    /// Aplica las aprobaciones requeridas y los intentos máximos.
    ///
    /// Cada vez que se acumulan `intentos_max` fallos seguidos, los intentos se
    /// dan por agotados. Se usa el múltiplo (y no «al menos») para que, cuando
    /// el profesor vuelva a habilitar la lección, el alumno disponga otra vez
    /// de todos sus intentos sin guardar más estado.
    fn aplicar_aprobaciones_e_intentos(&mut self, aprobada: bool) -> Resultado<()> {
        let leccion_id = self.estado.leccion.id;
        let config = self.opciones.config.clone();
        let requeridas = config.as_ref().map_or(1, |c| c.aprobaciones_requeridas.max(1));
        self.estado.aprobaciones_requeridas = requeridas;
        if aprobada {
            let racha = self.sesiones.aprobaciones_consecutivas(self.usuario_id, leccion_id)?;
            self.estado.aprobaciones_consecutivas = racha;
            self.estado.superada = racha >= requeridas;
            return if self.estado.superada { self.avanzar() } else { Ok(()) };
        }
        let intentos = config.map_or(0, |c| c.intentos_max);
        if intentos <= 0 {
            return Ok(());
        }
        let fallos = self.sesiones.fallos_consecutivos(self.usuario_id, leccion_id)?;
        if fallos > 0 && fallos % intentos == 0 {
            self.estado.intentos_agotados = true;
            if self.opciones.bloquear_si_agota {
                let cambios = CambiosConfiguracion { habilitada: Some(false), ..Default::default() };
                self.config.actualizar(self.usuario_id, leccion_id, cambios)?;
                self.estado.bloqueada = true;
            }
        }
        Ok(())
    }

    /// Al superar la lección se habilita la siguiente si estaba deshabilitada.
    fn avanzar(&mut self) -> Resultado<()> {
        let Some(siguiente) = self.opciones.siguiente_leccion.clone() else { return Ok(()) };
        if !self.opciones.config.as_ref().is_some_and(|c| c.avance_automatico)
            || self.config.obtener_o_crear(self.usuario_id, siguiente.id)?.habilitada
        {
            return Ok(());
        }
        let cambios = CambiosConfiguracion { habilitada: Some(true), ..Default::default() };
        self.config.actualizar(self.usuario_id, siguiente.id, cambios)?;
        self.estado.leccion_desbloqueada = Some(siguiente);
        Ok(())
    }

    fn evaluar(&self) -> bool {
        let (ppm, precision) =
            self.opciones.config.as_ref().map_or((0, 0), |c| (c.ppm_minimo, c.precision_minima));
        // En el dictado tecla por tecla el ritmo lo marca la voz, no el alumno,
        // así que solo se evalúa la precisión.
        self.estado.precision_pct() >= precision as f64
            && (self.tipo == TipoEjercicio::Caracteres || self.estado.ppm() >= ppm as f64)
    }
}
