# TeclaExperta / TeclaMágica

Aplicación de escritorio en Python 3.12 con wxPython para enseñar mecanografía
en español neutro. Totalmente accesible para personas ciegas o con baja visión,
con dos modos: **TeclaMágica** (niños) y **TeclaExperta** (adultos).

## Arquitectura

El proyecto sigue el patrón **Modelo–Vista–Controlador (MVC)**:

```
src/
├── models/         # Acceso a SQLite y entidades del dominio
├── views/          # Interfaces wxPython (sin lógica de negocio)
├── controllers/    # Orquestan modelos y vistas
├── services/       # Voz (pyttsx3), sonido, seguridad
└── data/           # Contenido estático (lecciones, animales guía)
```

## Síntesis de voz

La voz sintética (pyttsx3) **dicta al usuario lo que debe escribir** antes y
durante cada ejercicio, lo que permite practicar sin ver la pantalla. Cada
carácter se anuncia con su nombre fonético (por ejemplo "eñe", "punto", "coma",
"espacio") para máxima claridad.

## Ejecución

```bash
pip install -r requirements.txt
python main.py
```

## Perfiles

- **Profesor** — gestiona alumnos, criterios y lecciones.
- **Alumno** — practica las lecciones habilitadas por su profesor.
- **Autónomo** — uso libre sin restricciones.
