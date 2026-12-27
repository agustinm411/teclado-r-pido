# Casimiro

Aplicación de escritorio en Python 3.12 con wxPython para enseñar mecanografía
en español neutro. Totalmente accesible para personas ciegas o con baja visión
y creada por un desarrollador ciego; de ahí el guiño del nombre: Casimiro,
«casi miro». Los ejercicios los personaliza el profesor para cada alumno.

> La versión 2, en Rust, se llama Relieve y está en la carpeta [`rust/`](rust/README.md). Usa los
> mismos datos que esta. Diferencias y estado: [`rust/MIGRACION.md`](rust/MIGRACION.md).

## Arquitectura

El proyecto sigue el patrón **Modelo–Vista–Controlador (MVC)**:

```
src/
├── models/         # Acceso a MariaDB y entidades del dominio
├── views/          # Interfaces wxPython (sin lógica de negocio)
├── controllers/    # Orquestan modelos y vistas
├── services/       # Voz (pyttsx3), sonido, seguridad, cliente del servidor de IA
└── data/           # Contenido estático (lecciones)
servidor/           # Servidor de IA de Casimiro (clave de Anthropic y licencias)
```

## Síntesis de voz

La voz sintética (pyttsx3) **dicta al usuario lo que debe escribir** antes y
durante cada ejercicio, lo que permite practicar sin ver la pantalla. Cada
carácter se anuncia con su nombre fonético (por ejemplo "eñe", "punto", "coma",
"espacio") para máxima claridad.

Atajos durante la práctica: **F1** repite lo pendiente, **F2** dice el
siguiente carácter, **F3** lee la palabra que se está escribiendo, **Control**
detiene la voz y **Escape** sale.

**Dictado detallado.** El profesor puede activarlo solo para los alumnos que
lo necesiten (botón «Dictado detallado» del panel del profesor). Con él, la
voz indica las mayúsculas y las tildes de cada palabra, nombra los signos de
puntuación y de interrogación o exclamación, y anuncia los saltos de línea
(«salto de línea, pulse Intro»). Por ejemplo, «¿Cómo estás?» se dicta como
«abre interrogación, Cómo: c mayúscula, o con tilde, estás: a con tilde,
cierra interrogación».

## Base de datos: dos tipos de uso

La aplicación admite dos motores según el tipo de uso, elegido durante la
instalación (o en `config.ini`):

- **Personal (SQLite)** — un solo equipo. Los datos se guardan en el archivo
  local `~/.casimiro/datos.db`; no necesita servidor ni configuración.
  Es el motor por defecto.
- **Institucional (MariaDB)** — aula o red. Los datos se guardan en un
  servidor **MariaDB** (10.5 o superior) compartido, vía PyMySQL.
  Preparación del servidor con los valores por defecto:

```sql
CREATE DATABASE casimiro CHARACTER SET utf8mb4 COLLATE utf8mb4_spanish_ci;
CREATE USER 'casimiro'@'%' IDENTIFIED BY 'una_contraseña_propia';
GRANT ALL PRIVILEGES ON casimiro.* TO 'casimiro'@'%';
```

**Seguridad en uso institucional.** Cada equipo del aula se conecta
directamente a MariaDB con el usuario y la contraseña de `config.ini`, que
cualquier persona con acceso al equipo puede leer. Con esos datos se puede
entrar en la base sin pasar por la aplicación y saltarse sus permisos
(profesor y alumno). La aplicación no puede impedirlo por sí sola;
para reducir el riesgo:

- Tras el primer arranque (que crea las tablas), deje al usuario de la
  aplicación solo con permisos sobre los datos. Al actualizar la aplicación,
  devuélvale temporalmente `ALL PRIVILEGES` hasta que un equipo arranque con
  la versión nueva, por si hay cambios de esquema:

  ```sql
  REVOKE ALL PRIVILEGES ON casimiro.* FROM 'casimiro'@'%';
  GRANT SELECT, INSERT, UPDATE, DELETE ON casimiro.* TO 'casimiro'@'%';
  ```

- Limite el host del usuario a la red del aula (`'casimiro'@'192.168.1.%'`
  en lugar de `'%'`) y no exponga el puerto 3306 fuera de ella.
- Haga copias de seguridad periódicas (`mariadb-dump casimiro`).

La elección y los datos de conexión se leen del archivo `config.ini`
(junto a la aplicación o en `~/.casimiro/config.ini`), que escriben
los instaladores:

```ini
[base_de_datos]
motor = sqlite          ; o mariadb
; solo para mariadb:
host = 127.0.0.1
puerto = 3306
usuario = casimiro
contrasena = ...
nombre = casimiro
```

Las variables de entorno `CASIMIRO_BD_MOTOR`, `CASIMIRO_BD_RUTA`,
`CASIMIRO_BD_HOST`, `CASIMIRO_BD_PUERTO`, `CASIMIRO_BD_USUARIO`,
`CASIMIRO_BD_CONTRASENA` y `CASIMIRO_BD_NOMBRE` tienen prioridad sobre el
archivo (las antiguas `TECLA_BD_*` se siguen aceptando).

**Instalaciones anteriores (TeclaExperta):** la carpeta `~/.teclaexperta` se
renombra sola a `~/.casimiro` al arrancar, y el `config.ini` existente sigue
valiendo tal cual, porque guarda los datos de conexión de forma explícita.

Con MariaDB, al arrancar por primera vez, si existe la antigua base SQLite y
la base del servidor está vacía, **los datos se importan automáticamente**.

**Al actualizar una instalación institucional, actualice todos los equipos a la
vez:** las contraseñas se guardan ahora con PBKDF2 y se convierten al formato
nuevo en el primer inicio de sesión desde un equipo actualizado; la versión
anterior no entiende ese formato y rechazaría a ese usuario.

Los ajustes propios de cada equipo (voz elegida, volumen, velocidad, tono y
ahorro de peticiones de IA) se guardan en `~/.casimiro/preferencias.ini`, no
en la base de datos: en uso institucional la base la comparten todos los
equipos. La licencia de Casimiro va con cada profesor (columna de la tabla
de usuarios), así que en uso institucional le sigue a cualquier equipo del
aula.

## Inteligencia artificial y licencias

Los ejercicios y mensajes generados con IA no salen de la aplicación hacia
Anthropic, sino hacia el **servidor de IA de Casimiro** (carpeta `servidor/`),
que es quien guarda la clave de la API, los prompts y el modelo. Así la clave
nunca viaja con la aplicación ni se puede extraer de los instaladores.

**La licencia es del profesor.** Cada profesor (y cada usuario autónomo)
tiene su propia **licencia** (`CAS-XXXXX-XXXXX-XXXXX-XXXXX`); sus alumnos la
usan sin verla, tanto para los mensajes motivacionales como para los
ejercicios con IA si el profesor se los habilita, y consumen la cuota del
profesor. Un alumno cuyo profesor no tiene licencia oye que la IA se
activará cuando su profesor la introduzca. La licencia tiene un **plan de
duración** (3 meses, 6 meses o 1 año desde su creación), una **cuota mensual
de peticiones** independiente del plan y el **número de equipos** que
contrate el cliente. Cuando quedan 15 días o menos, la aplicación avisa por voz al
profesor al iniciar sesión; al caducar, la IA deja de funcionar hasta que se
renueve.

El servidor cuenta **instalaciones**, no ordenadores: la aplicación genera
una vez un identificador de instalación y lo guarda en la base de datos, así
que en uso institucional toda el aula es un solo equipo, y en uso personal
cada ordenador es el suyo. Un profesor puede usar su licencia, por ejemplo,
en el aula, en casa y en un portátil. El servidor valida la licencia,
descuenta la cuota y rechaza las revocadas, caducadas, agotadas o usadas en
más equipos de los permitidos, con un mensaje que la aplicación lee por voz.
Las licencias se crean y administran en el servidor (véase
`servidor/README.md`).

El profesor introduce su licencia desde el menú **Opciones, Licencia de
Casimiro**; para los alumnos el menú está deshabilitado. Los instaladores
pueden escribir una **licencia por defecto** en `config.ini` (también vale la
variable de entorno `CASIMIRO_LICENCIA`): la recibe automáticamente el primer
profesor o autónomo que inicie sesión sin licencia propia, lo que basta en
una instalación con un solo profesor. La dirección del servidor es
`URL_SERVIDOR_POR_DEFECTO` en `src/services/ai_service.py` (cámbiela antes de
generar los instaladores), o bien `CASIMIRO_IA_URL` o `config.ini`:

```ini
[ia]
url = https://ia.su-dominio.com   ; opcional: otro servidor
licencia = CAS-XXXXX-XXXXX-XXXXX-XXXXX
```

El **ahorro de peticiones** (menú Opciones, activado por defecto) guarda las
respuestas en la base de datos y, cuando hay suficientes para una misma
petición, reutiliza una al azar sin gastar cuota, incluso sin conexión.

## Instaladores

Ambos instaladores preguntan el **tipo de uso** (personal o institucional) y
configuran el motor de base de datos según la respuesta; en el uso
institucional piden además los datos de conexión del servidor MariaDB. Después
piden la **licencia de Casimiro** (opcional: se puede introducir luego desde
el menú Opciones).

- **Linux** — `installer/linux/instalar.sh`. Interactivo, o desatendido con
  `--uso personal|institucional` (y `--host`, `--usuario`, `--licencia`,
  etc.). Copia la
  aplicación, crea un entorno virtual con las dependencias, escribe
  `config.ini`, prueba la conexión (institucional) y crea el lanzador y la
  entrada de menú.
- **Windows** — `installer/windows/construir.bat` genera el instalador:
  empaqueta la aplicación con PyInstaller (`Casimiro.spec`) y compila
  `Casimiro.iss` con Inno Setup 6. El instalador resultante muestra la
  página "Tipo de uso" y, si es institucional, la de datos del servidor;
  al terminar escribe `config.ini` en la carpeta de instalación.

## Pruebas

`python -m unittest discover -s tests` corre con SQLite (sin servidor).
Con `CASIMIRO_PRUEBAS_MOTOR=mariadb` corren contra un servidor MariaDB creando
una base efímera por prueba; para ello el usuario necesita:

```sql
GRANT ALL PRIVILEGES ON `casimiro\_%`.* TO 'casimiro'@'localhost';
GRANT CREATE ON *.* TO 'casimiro'@'localhost';
```

## Ejecución

```bash
pip install -r requirements.txt
python main.py
```

## Perfiles

- **Profesor** — su panel tiene tres pestañas (Ctrl+Tab o Ctrl+1, 2, 3 para
  cambiar; la voz anuncia cada una):
  - *Alumnos*: lista de alumnos; crear, restablecer contraseña, ver
    historial, eliminar y un botón que lleva a la configuración del alumno
    seleccionado.
  - *Configuración del alumno*: selector de alumno, criterios de aprobación
    por lección (velocidad y precisión mínimas, aprobaciones requeridas,
    intentos máximos y avance automático) con «Guardar» y «Aplicar a todas
    las lecciones», lista de lecciones habilitadas y casillas de IA y voz
    (ejercicios con IA, mensajes motivacionales, dictado detallado), que se
    guardan al marcarlas.
  - *Ejercicios*: lista de ejercicios con «Nuevo», «Generar con IA»,
    «Modificar», «Eliminar», «Importar» y «Exportar»; indica si la IA está
    disponible y por qué no. Todos los ejercicios de la lista se gestionan
    igual, vengan con la aplicación o los haya creado el profesor. Los
    niveles no tienen tope: asignar a un ejercicio el nivel siguiente al más
    alto crea un nivel nuevo. «Exportar» guarda el ejercicio seleccionado o
    todos en un archivo `.json`; «Importar» los añade desde ese archivo
    (por ejemplo, en otro equipo o para otro profesor).
- **Alumno** — practica las lecciones habilitadas por su profesor, que es
  quien define sus criterios de aprobación. Una sola pantalla.
- **Autónomo** — es su propio profesor; tres pestañas:
  - *Practicar*: las lecciones que tiene habilitadas y el ejercicio rápido
    con IA.
  - *Configuración*: como la del profesor, pero para sí mismo. Incluye los
    criterios de aprobación con avance automático, las lecciones
    habilitadas, los mensajes motivacionales con IA y el dictado detallado.
  - *Ejercicios*: la misma pestaña del profesor (crear a mano o con IA,
    modificar, eliminar, importar y exportar).

  Ve las lecciones de la aplicación y las suyas, no las de los profesores.
  Los ejercicios rápidos con IA de *Practicar* son de un solo uso y no se
  listan.

  Solo existe en uso personal (SQLite). En una instalación institucional
  (MariaDB) no aparece el botón «Crear perfil autónomo». Un autónomo que
  llegue a la base, por ejemplo al importar una base personal, no puede
  iniciar sesión, aunque sus datos se conservan.
