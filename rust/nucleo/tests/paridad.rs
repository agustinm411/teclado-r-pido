//! Las mismas entradas dan los mismos resultados que daba la versión en Python,
//! guardados en `vectores.json`.

use casimiro_nucleo::controladores::practica::{TipoEjercicio, detectar_tipo, segmentar};
use casimiro_nucleo::modelos::lecciones::Leccion;
use casimiro_nucleo::servicios::lectura::{
    deletrear, describir_detallado, nombre_caracter, nombre_caracter_detallado,
};
use casimiro_nucleo::servicios::seguridad;
use serde_json::{Value, json};

fn vectores() -> Value {
    serde_json::from_str(include_str!("vectores.json")).unwrap()
}

const TIPOS: [(&str, TipoEjercicio); 3] = [
    ("caracteres", TipoEjercicio::Caracteres),
    ("palabras", TipoEjercicio::Palabras),
    ("frases", TipoEjercicio::Frases),
];

#[test]
fn nombres_de_caracteres() {
    let mut distintos = Vec::new();
    for caso in vectores()["caracteres"].as_array().unwrap() {
        let c = caso[0].as_str().unwrap().chars().next().unwrap();
        let obtenido = json!([caso[0], nombre_caracter(c), nombre_caracter_detallado(c)]);
        if obtenido != *caso {
            distintos.push(format!("{caso} -> {obtenido}"));
        }
    }
    assert!(distintos.is_empty(), "{}", distintos.join("\n"));
}

#[test]
fn deletreo_descripcion_y_segmentos() {
    let mut distintos = Vec::new();
    for caso in vectores()["textos"].as_array().unwrap() {
        let texto = caso["texto"].as_str().unwrap();
        let letras: Vec<char> = texto.chars().collect();
        let mut comparar = |que: &str, obtenido: Value, esperado: &Value| {
            if obtenido != *esperado {
                distintos.push(format!("{que} de {texto:?}:\n  python {esperado}\n  rust   {obtenido}"));
            }
        };
        comparar("deletreo", json!(deletrear(texto)), &caso["deletreo"]);
        comparar("descripción", json!(describir_detallado(texto)), &caso["detallado"]);
        for (nombre, tipo) in TIPOS {
            let unidades = json!([segmentar(&letras, tipo, false), segmentar(&letras, tipo, true)]);
            comparar(nombre, unidades, &caso["unidades"][nombre]);
        }
    }
    assert!(distintos.is_empty(), "{}", distintos.join("\n"));
}

#[test]
fn tipos_de_ejercicio() {
    for caso in vectores()["tipos"].as_array().unwrap() {
        let texto = |i: usize| caso[i].as_str().unwrap_or_default().to_string();
        let leccion = Leccion {
            id: 1,
            nivel: 1,
            nombre: texto(0),
            descripcion: texto(1),
            contenido: texto(2),
            creada_por: None,
            instrucciones: String::new(),
            efimera: false,
        };
        let nombre = TIPOS.iter().find(|(_, t)| *t == detectar_tipo(&leccion)).unwrap().0;
        assert_eq!(nombre, texto(3), "{caso}");
    }
}

#[test]
fn contrasenas() {
    for caso in vectores()["hashes"].as_array().unwrap() {
        let [clave, sal, actual, antiguo] = [0, 1, 2, 3].map(|i| caso[i].as_str().unwrap());
        assert_eq!(seguridad::hash_contrasena(clave, sal), actual);
        for guardado in [actual, antiguo] {
            assert!(seguridad::verificar(clave, sal, guardado));
            assert!(!seguridad::verificar("otra", sal, guardado));
        }
        assert!(seguridad::es_hash_actual(actual) && !seguridad::es_hash_actual(antiguo));
    }
}
