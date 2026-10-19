# Casimiro

Aplicación de escritorio en Python 3.12 con wxPython para enseñar mecanografía
en español neutro. Totalmente accesible para personas ciegas o con baja visión
— de ahí el guiño del nombre: Casimiro, «casi miro». Los ejercicios los
personaliza el profesor para cada alumno.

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
(profesor, alumno, autónomo). La aplicación no puede impedirlo por sí sola;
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
equipos. La licencia de Casimiro (menú Opciones) sí es común a la instalación
y, en uso institucional, solo la puede ver y cambiar un profesor.

## Inteligencia artificial y licencias

Los ejercicios y mensajes generados con IA no salen de la aplicación hacia
Anthropic, sino hacia el **servidor de IA de Casimiro** (carpeta `servidor/`),
que es quien guarda la clave de la API, los prompts y el modelo. Así la clave
nunca viaja con la aplicación ni se puede extraer de los instaladores.

Cada cliente recibe una **licencia** (`CAS-XXXXX-XXXXX-XXXXX-XXXXX`) con un
**plan de duración** (3 meses, 6 meses o 1 año desde su creación), una
**cuota mensual de peticiones** independiente del plan y un **máximo de
equipos** (3 por defecto). Cuando quedan 15 días o menos, la aplicación avisa
por voz al profesor (o al usuario, en uso personal) al iniciar sesión; al
caducar, la IA deja de funcionar hasta que se renueve.
La aplicación la envía en cada petición junto con un identificador de equipo
que genera una vez y guarda en `~/.casimiro/preferencias.ini`; el servidor
valida la licencia, descuenta la cuota y rechaza las licencias revocadas,
caducadas, agotadas o usadas en más equipos de los permitidos, con un mensaje
que la aplicación lee por voz. Las licencias se crean y administran en el
servidor (véase `servidor/README.md`).

La licencia se introduce desde el menú **Opciones, Licencia de Casimiro**
(se guarda en la base de datos, común a la instalación) o la escriben los
instaladores en `config.ini`; también se acepta la variable de entorno
`CASIMIRO_LICENCIA`. La dirección del servidor es `URL_SERVIDOR_POR_DEFECTO`
en `src/services/ai_service.py` (cámbiela antes de generar los instaladores),
o bien `CASIMIRO_IA_URL` o `config.ini`:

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

- **Profesor** — gestiona alumnos, criterios y lecciones. Puede modificar los
  criterios de aprobación de cada alumno (velocidad y precisión mínimas,
  aprobaciones requeridas e intentos máximos) por lección o para todas a la vez.
- **Alumno** — practica las lecciones habilitadas por su profesor, que es
  quien define sus criterios de aprobación.
- **Autónomo** — uso libre sin restricciones; define sus propios criterios
  de aprobación desde su panel.
