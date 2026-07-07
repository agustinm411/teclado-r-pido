# TeclaExperta / TeclaMágica

Aplicación de escritorio en Python 3.12 con wxPython para enseñar mecanografía
en español neutro. Totalmente accesible para personas ciegas o con baja visión,
con dos modos: **TeclaMágica** (niños) y **TeclaExperta** (adultos).

## Arquitectura

El proyecto sigue el patrón **Modelo–Vista–Controlador (MVC)**:

```
src/
├── models/         # Acceso a MariaDB y entidades del dominio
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

## Base de datos (MariaDB)

Los datos se guardan en un servidor **MariaDB** (10.5 o superior), al que la
aplicación se conecta con PyMySQL. Preparación con los valores por defecto:

```sql
CREATE DATABASE teclaexperta CHARACTER SET utf8mb4 COLLATE utf8mb4_spanish_ci;
CREATE USER 'teclaexperta'@'localhost' IDENTIFIED BY 'teclaexperta';
GRANT ALL PRIVILEGES ON teclaexperta.* TO 'teclaexperta'@'localhost';
```

Si el servidor, el usuario o la contraseña son otros, defínalos con las
variables de entorno `TECLA_BD_HOST`, `TECLA_BD_PUERTO`, `TECLA_BD_USUARIO`,
`TECLA_BD_CONTRASENA` y `TECLA_BD_NOMBRE`.

Al arrancar por primera vez, si existe la antigua base SQLite
(`~/.teclaexperta/datos.db`) y la base MariaDB está vacía, **los datos se
importan automáticamente** (usuarios, lecciones, historial y preferencias).

Para ejecutar las pruebas hace falta un servidor MariaDB accesible con
permiso para crear bases `teclaexperta_test_…`; sin servidor, las pruebas
de base de datos se omiten:

```sql
GRANT ALL PRIVILEGES ON `teclaexperta\_%`.* TO 'teclaexperta'@'localhost';
GRANT CREATE ON *.* TO 'teclaexperta'@'localhost';
```

## Ejecución

```bash
pip install -r requirements.txt
python main.py
```

## Perfiles

- **Profesor** — gestiona alumnos, criterios y lecciones.
- **Alumno** — practica las lecciones habilitadas por su profesor.
- **Autónomo** — uso libre sin restricciones.
