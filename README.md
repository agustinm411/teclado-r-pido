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

## Base de datos: dos tipos de uso

La aplicación admite dos motores según el tipo de uso, elegido durante la
instalación (o en `config.ini`):

- **Personal (SQLite)** — un solo equipo. Los datos se guardan en el archivo
  local `~/.teclaexperta/datos.db`; no necesita servidor ni configuración.
  Es el motor por defecto.
- **Institucional (MariaDB)** — aula o red. Los datos se guardan en un
  servidor **MariaDB** (10.5 o superior) compartido, vía PyMySQL.
  Preparación del servidor con los valores por defecto:

```sql
CREATE DATABASE teclaexperta CHARACTER SET utf8mb4 COLLATE utf8mb4_spanish_ci;
CREATE USER 'teclaexperta'@'%' IDENTIFIED BY 'una_contraseña_propia';
GRANT ALL PRIVILEGES ON teclaexperta.* TO 'teclaexperta'@'%';
```

La elección y los datos de conexión se leen del archivo `config.ini`
(junto a la aplicación o en `~/.teclaexperta/config.ini`), que escriben
los instaladores:

```ini
[base_de_datos]
motor = sqlite          ; o mariadb
; solo para mariadb:
host = 127.0.0.1
puerto = 3306
usuario = teclaexperta
contrasena = ...
nombre = teclaexperta
```

Las variables de entorno `TECLA_BD_MOTOR`, `TECLA_BD_RUTA`, `TECLA_BD_HOST`,
`TECLA_BD_PUERTO`, `TECLA_BD_USUARIO`, `TECLA_BD_CONTRASENA` y
`TECLA_BD_NOMBRE` tienen prioridad sobre el archivo.

Con MariaDB, al arrancar por primera vez, si existe la antigua base SQLite y
la base del servidor está vacía, **los datos se importan automáticamente**.

## Instaladores

Ambos instaladores preguntan el **tipo de uso** (personal o institucional) y
configuran el motor de base de datos según la respuesta; en el uso
institucional piden además los datos de conexión del servidor MariaDB.

- **Linux** — `installer/linux/instalar.sh`. Interactivo, o desatendido con
  `--uso personal|institucional` (y `--host`, `--usuario`, etc.). Copia la
  aplicación, crea un entorno virtual con las dependencias, escribe
  `config.ini`, prueba la conexión (institucional) y crea el lanzador y la
  entrada de menú.
- **Windows** — `installer/windows/construir.bat` genera el instalador:
  empaqueta la aplicación con PyInstaller (`TeclaExperta.spec`) y compila
  `TeclaExperta.iss` con Inno Setup 6. El instalador resultante muestra la
  página "Tipo de uso" y, si es institucional, la de datos del servidor;
  al terminar escribe `config.ini` en la carpeta de instalación.

## Pruebas

`python -m unittest discover -s tests` corre con SQLite (sin servidor).
Con `TECLA_PRUEBAS_MOTOR=mariadb` corren contra un servidor MariaDB creando
una base efímera por prueba; para ello el usuario necesita:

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
