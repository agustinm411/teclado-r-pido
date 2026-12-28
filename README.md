# Relieve

Aplicación de escritorio para aprender mecanografía en español neutro.
Totalmente accesible para personas ciegas o con baja visión y
creada por un desarrollador ciego. El nombre recuerda las marcas en relieve de la
F y la J, que indican dónde poner los dedos sin mirar. Los ejercicios los
personaliza el profesor para cada alumno.

Está escrita en Rust y usa los controles nativos del sistema. El código, la
compilación y las pruebas se explican en [`rust/README.md`](rust/README.md).

Para aprender a usarla, consulta el [manual de usuario](docs/manual-de-usuario.md).

## Síntesis de voz

La voz sintética (SAPI 5 en Windows, espeak-ng en Linux) **dicta al usuario lo que debe escribir** antes y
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
  local `~/.relieve/datos.db`; no necesita servidor ni configuración.
  Es el motor por defecto.
- **Institucional (MariaDB)** — aula o red. Los datos se guardan en un
  servidor **MariaDB** (10.5 o superior) compartido.
  Preparación del servidor con los valores por defecto:

```sql
CREATE DATABASE relieve CHARACTER SET utf8mb4 COLLATE utf8mb4_spanish_ci;
CREATE USER 'relieve'@'%' IDENTIFIED BY 'una_contraseña_propia';
GRANT ALL PRIVILEGES ON relieve.* TO 'relieve'@'%';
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
  REVOKE ALL PRIVILEGES ON relieve.* FROM 'relieve'@'%';
  GRANT SELECT, INSERT, UPDATE, DELETE ON relieve.* TO 'relieve'@'%';
  ```

- Limite el host del usuario a la red del aula (`'relieve'@'192.168.1.%'`
  en lugar de `'%'`) y no exponga el puerto 3306 fuera de ella.
- Haga copias de seguridad periódicas (`mariadb-dump relieve`).

La elección y los datos de conexión se leen del archivo `config.ini`
(junto a la aplicación o en `~/.relieve/config.ini`), que escriben
los instaladores:

```ini
[base_de_datos]
motor = sqlite          ; o mariadb
; solo para mariadb:
host = 127.0.0.1
puerto = 3306
usuario = relieve
contrasena = ...
nombre = relieve
```

Las variables de entorno `RELIEVE_BD_MOTOR`, `RELIEVE_BD_RUTA`,
`RELIEVE_BD_HOST`, `RELIEVE_BD_PUERTO`, `RELIEVE_BD_USUARIO`,
`RELIEVE_BD_CONTRASENA` y `RELIEVE_BD_NOMBRE` tienen prioridad sobre el
archivo.

Con MariaDB, al arrancar por primera vez, si existe la base SQLite personal y
la base del servidor está vacía, **los datos se importan automáticamente**.

Los ajustes propios de cada equipo (voz elegida, volumen, velocidad, tono y
ahorro de peticiones de IA) se guardan en `~/.relieve/preferencias.ini`, no
en la base de datos: en uso institucional la base la comparten todos los
equipos. La licencia de Relieve va con cada profesor (columna de la tabla
de usuarios), así que en uso institucional le sigue a cualquier equipo del
aula.

## Inteligencia artificial y licencias

Los ejercicios y mensajes generados con IA no salen de la aplicación hacia
Anthropic, sino hacia el **servidor de IA de Relieve** (carpeta `rust/servidor/`),
que es quien guarda la clave de la API, los prompts y el modelo. Así la clave
nunca viaja con la aplicación ni se puede extraer de los instaladores.

**La licencia es del profesor.** Cada profesor (y cada usuario autónomo)
tiene su propia **licencia** (`REL-XXXXX-XXXXX-XXXXX-XXXXX`); sus alumnos la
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
`rust/servidor/README.md`).

El profesor introduce su licencia desde el menú **Opciones, Licencia de
Relieve**; para los alumnos el menú está deshabilitado. Los instaladores
pueden escribir una **licencia por defecto** en `config.ini` (también vale la
variable de entorno `RELIEVE_LICENCIA`): la recibe automáticamente el primer
profesor o autónomo que inicie sesión sin licencia propia, lo que basta en
una instalación con un solo profesor. El dominio del servidor lo piden los
instaladores y se guarda en `config.ini` (también vale la variable de entorno
`RELIEVE_IA_URL`). Sin dominio, las funciones de IA quedan desactivadas:

```ini
[ia]
; sin url no hay funciones de IA
url = https://ia.su-dominio.com
licencia = REL-XXXXX-XXXXX-XXXXX-XXXXX
```

El **ahorro de peticiones** (menú Opciones, activado por defecto) guarda las
respuestas en la base de datos y, cuando hay suficientes para una misma
petición, reutiliza una al azar sin gastar cuota, incluso sin conexión.

## Instaladores

Ambos instaladores muestran la **licencia de uso** (GNU GPL v2), que hay que
aceptar para continuar, y preguntan el **tipo de uso** (personal o institucional) y
configuran el motor de base de datos según la respuesta; en el uso
institucional piden además los datos de conexión del servidor MariaDB. Después
piden el **dominio del servidor de IA**, que se deja en blanco si no se usarán
las funciones de IA, y, si se indicó, la **licencia de IA** (opcional: se
puede introducir luego desde el menú Opciones). Al reinstalar proponen los
valores anteriores (tipo de uso, MariaDB e IA) y guardan la configuración previa
en `config.ini.anterior`. También instalan el **manual de
usuario** en HTML, con su acceso en el menú. Tras cambiar el Markdown del manual,
regenera el HTML con `docs/generar_manual.py`.

- **Linux** — `rust/installer/linux/instalar.sh`. Interactivo, o desatendido con
  `--aceptar-licencia --uso personal|institucional` (`--ayuda` muestra todas las opciones). Copia el
  programa, escribe `config.ini`, prueba la conexión (institucional) y crea el
  lanzador y la entrada de menú.
- **Windows** — `rust/installer/windows/construir.bat` genera el instalador con
  Inno Setup 6. GitHub Actions también lo genera con cada cambio; queda en
  «Artifacts», al final de cada ejecución.

## Actualizaciones

Al entrar un profesor o un autónomo, la aplicación consulta una vez al día la última
versión en GitHub Releases y ofrece instalarla. La consulta no envía datos del
usuario. Solo se instala lo firmado con la clave Ed25519 del proyecto. Cómo crear
la clave y publicar una versión: [`docs/publicar.md`](docs/publicar.md). Las
novedades salen de [`CHANGELOG.md`](CHANGELOG.md).

En una instalación institucional cada equipo se actualiza por separado.

## Contraseñas

Profesores y autónomos cambian la suya en el menú Opciones. Al crear la cuenta
reciben un **código de recuperación** de un solo uso, del que solo se guarda el
hash; con «Olvidé mi contraseña» sirve para poner una nueva. Las cuentas de
versiones anteriores pueden crearlo en el menú Opciones. La contraseña de los
alumnos la cambia su profesor.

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
  - *Ejercicios*: lista de ejercicios con «Nuevo» (a mano o con IA),
    «Modificar», «Eliminar», «Importar» y «Exportar»; indica si la IA está
    disponible y por qué no. Los que vienen con la aplicación son comunes: al
    modificar uno se crea una copia del profesor, y al eliminarlo se oculta solo
    para él y sus alumnos; los demás no notan el cambio. Los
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
