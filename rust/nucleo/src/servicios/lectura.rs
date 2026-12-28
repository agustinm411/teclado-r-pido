//! Cómo se nombra cada carácter al dictarlo.
//!
//! Cada tecla se traduce a un nombre inequívoco en español neutro («eñe»,
//! «espacio», «a con tilde»): la voz no distingue «B» de «b» ni «á» de «a», y
//! el usuario ciego necesita saber exactamente qué tecla se espera.

use unicode_normalization::UnicodeNormalization;

/// Nombre propio de los signos que la aplicación sabe dictar.
pub fn nombre_signo(c: char) -> Option<&'static str> {
    Some(match c {
        ' ' => "espacio",
        '\n' => "nueva línea",
        '\t' => "tabulación",
        '.' => "punto",
        ',' => "coma",
        ';' => "punto y coma",
        ':' => "dos puntos",
        '?' => "interrogación",
        '!' => "exclamación",
        '¿' => "abre interrogación",
        '¡' => "abre exclamación",
        '-' => "guion",
        '_' => "guion bajo",
        '\'' => "apóstrofo",
        '"' => "comillas",
        '(' => "abre paréntesis",
        ')' => "cierra paréntesis",
        '/' => "barra",
        '\\' => "barra invertida",
        '@' => "arroba",
        '%' => "por ciento",
        '+' => "más",
        '=' => "igual",
        '*' => "asterisco",
        '#' => "numeral",
        '$' => "signo de dólar",
        '&' => "y comercial",
        '<' => "menor que",
        '>' => "mayor que",
        'ñ' => "eñe",
        'Ñ' => "eñe mayúscula",
        _ => return None,
    })
}

fn nombre_diacritico(marca: char) -> Option<&'static str> {
    Some(match marca {
        '\u{301}' => "con tilde",
        '\u{300}' => "con acento grave",
        '\u{308}' => "con diéresis",
        '\u{302}' => "con acento circunflejo",
        '\u{303}' => "con virgulilla",
        '\u{327}' => "con cedilla",
        _ => return None,
    })
}

fn es_digito(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, '¹' | '²' | '³' | '⁰'..='⁹')
}

/// Indica si la aplicación sabe dictar el carácter.
pub fn es_dictable(c: char) -> bool {
    c.is_alphabetic() || es_digito(c) || nombre_signo(c).is_some()
}

/// Indica si el carácter se puede escribir con un teclado en español.
pub fn es_escribible(c: char) -> bool {
    es_dictable(c) || "€[]{}|~^`´¨°·¬£¢".contains(c)
}

/// Cambia lo que ponen los procesadores de texto y las páginas web por lo que
/// se escribe con el teclado: comillas curvas, rayas, puntos suspensivos,
/// espacios especiales, saltos de línea de Windows y tildes separadas de su
/// letra. Con ellos, quien practica no podría pasar de ese carácter.
pub fn normalizar_contenido(texto: &str) -> String {
    let mut limpio = String::with_capacity(texto.len());
    for c in texto.replace("\r\n", "\n").nfc() {
        match c {
            '“' | '”' | '„' | '‟' | '«' | '»' | '″' => limpio.push('"'),
            '‘' | '’' | '‚' | '‛' | '‹' | '›' | '′' => limpio.push('\''),
            '‐'..='―' | '−' | '•' => limpio.push('-'),
            '…' => limpio.push_str("..."),
            'ﬁ' => limpio.push_str("fi"),
            'ﬂ' => limpio.push_str("fl"),
            '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}' => limpio.push('\n'),
            // Invisibles: guion opcional, espacios de ancho cero, marcas de
            // dirección y BOM.
            '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}' | '\u{feff}' => {}
            c if c.is_whitespace() && !matches!(c, '\n' | '\t') => limpio.push(' '),
            c => limpio.push(c),
        }
    }
    limpio
}

/// Caracteres del contenido, ya normalizado, que no se pueden escribir, sin
/// repetir.
pub fn no_escribibles(texto: &str) -> Vec<char> {
    let mut raros: Vec<char> = Vec::new();
    for c in normalizar_contenido(texto).chars().filter(|c| !es_escribible(*c)) {
        if !raros.contains(&c) {
            raros.push(c);
        }
    }
    raros
}

/// Nombre inequívoco de un carácter: «b mayúscula», «u con diéresis».
pub fn nombre_caracter(c: char) -> String {
    if let Some(nombre) = nombre_signo(c) {
        return nombre.into();
    }
    if !c.is_alphabetic() {
        return c.into();
    }
    let mut descompuesto = c.nfd();
    let mut nombre: String = descompuesto.next().into_iter().flat_map(char::to_lowercase).collect();
    for marca in descompuesto.filter_map(nombre_diacritico) {
        nombre.push(' ');
        nombre.push_str(marca);
    }
    if c.is_uppercase() {
        nombre.push_str(" mayúscula");
    }
    nombre
}

/// Como [`nombre_caracter`], con los nombres propios del dictado detallado: el
/// salto de línea indica la tecla que lo produce y los signos de cierre se
/// distinguen de los de apertura.
pub fn nombre_caracter_detallado(c: char) -> String {
    match c {
        '\n' => "salto de línea, pulsa Intro".into(),
        '?' => "cierra interrogación".into(),
        '!' => "cierra exclamación".into(),
        _ => nombre_caracter(c),
    }
}

/// Nombre del carácter según el alumno use o no el dictado detallado.
pub fn nombrar(c: char, detallado: bool) -> String {
    if detallado { nombre_caracter_detallado(c) } else { nombre_caracter(c) }
}

/// Lectura carácter a carácter.
pub fn deletrear(texto: &str) -> String {
    texto.chars().map(nombre_caracter).collect::<Vec<_>>().join(", ")
}

/// Indica si la letra es mayúscula o lleva tilde u otro diacrítico. La eñe no
/// cuenta: tiene tecla propia y la voz ya la pronuncia bien.
fn letra_marcada(c: char) -> bool {
    c.is_alphabetic() && (c.is_uppercase() || (c != 'ñ' && c.nfd().count() > 1))
}

/// Lee la palabra y nombra sus mayúsculas y tildes: «Árbol: a con tilde
/// mayúscula». Una palabra entera en mayúsculas se anuncia como tal en lugar
/// de nombrar letra por letra.
fn describir_palabra(palabra: &str) -> String {
    let mut letras = palabra.chars().filter(|c| c.is_alphabetic());
    let mut marcas = Vec::new();
    if letras.clone().count() > 1 && letras.all(char::is_uppercase) {
        marcas.push("todo en mayúsculas".to_string());
        marcas.extend(palabra.chars().flat_map(char::to_lowercase).filter(|c| letra_marcada(*c)).map(nombre_caracter));
    } else {
        marcas.extend(palabra.chars().filter(|c| letra_marcada(*c)).map(nombre_caracter));
    }
    if marcas.is_empty() { palabra.into() } else { format!("{palabra}: {}", marcas.join(", ")) }
}

/// Lectura detallada de un texto: las palabras con sus mayúsculas y tildes, y
/// los signos, saltos de línea y tabulaciones nombrados en su sitio. Los
/// espacios se omiten salvo al final, donde indican la tecla que falta pulsar.
pub fn describir_detallado(texto: &str) -> String {
    let nucleo = texto.trim_end();
    let mut partes = Vec::new();
    let mut palabra = String::new();
    for c in nucleo.chars() {
        if c.is_alphanumeric() {
            palabra.push(c);
            continue;
        }
        if !palabra.is_empty() {
            partes.push(describir_palabra(&std::mem::take(&mut palabra)));
        }
        if c != ' ' {
            partes.push(nombre_caracter_detallado(c));
        }
    }
    if !palabra.is_empty() {
        partes.push(describir_palabra(&palabra));
    }
    partes.extend(texto[nucleo.len()..].chars().map(nombre_caracter_detallado));
    partes.join(", ")
}

/// Lectura de una palabra o frase, nombrando los espacios finales: «sol » se
/// dice «sol, espacio», para que se sepa que hay que pulsarlo antes de la
/// siguiente unidad.
pub fn describir_unidad(texto: &str, detallado: bool) -> String {
    if detallado {
        return describir_detallado(texto);
    }
    let nucleo = texto.trim_end();
    let mut partes: Vec<String> = Vec::new();
    if !nucleo.is_empty() {
        partes.push(nucleo.into());
    }
    partes.extend(texto[nucleo.len()..].chars().map(nombre_caracter));
    partes.join(", ")
}
