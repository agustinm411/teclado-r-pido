# Manual de usuario de Relieve

Versión del programa: 2.1.0. Fecha del manual: 28 de diciembre de 2026.

## Contenido

1. [Qué es Relieve](#1-qué-es-relieve)
2. [Instalar Relieve](#2-instalar-relieve)
3. [Primeros pasos](#3-primeros-pasos)
4. [Practicar](#4-practicar)
5. [Tareas del profesor](#5-tareas-del-profesor)
6. [Tareas del usuario autónomo](#6-tareas-del-usuario-autónomo)
7. [Crear y compartir ejercicios](#7-crear-y-compartir-ejercicios)
8. [Usar la inteligencia artificial](#8-usar-la-inteligencia-artificial)
9. [Ajustar la voz](#9-ajustar-la-voz)
10. [Atajos de teclado y lector de pantalla](#10-atajos-de-teclado-y-lector-de-pantalla)
11. [Respaldar tus datos](#11-respaldar-tus-datos)
12. [Solución de problemas](#12-solución-de-problemas)
13. [Glosario](#13-glosario)
14. [Soporte](#14-soporte)

## 1. Qué es Relieve

Relieve enseña a escribir en el teclado sin mirar. Una voz te dicta lo que
debes escribir y te avisa al momento si te equivocas. Está pensado para personas
ciegas o con baja visión, y todo se puede hacer con el teclado.

Hay tres tipos de usuario:

- **Profesor**: crea alumnos, prepara ejercicios y decide cómo se aprueban.
- **Alumno**: practica las lecciones que su profesor le habilita.
- **Autónomo**: aprende por su cuenta y es su propio profesor. Solo existe en
  las instalaciones de uso personal.

La inteligencia artificial (IA) es **opcional**. Sin ella puedes practicar y
crear ejercicios con normalidad.

## 2. Instalar Relieve

### Antes de empezar

Decide el tipo de uso:

- **Personal**: un solo equipo. Los datos se guardan en ese equipo.
- **Institucional**: un aula o una red. Los datos se guardan en un servidor
  MariaDB compartido. Pide a quien administra el servidor su dirección, puerto,
  usuario, contraseña y nombre de la base de datos.

Si usarás la IA, ten a mano el **dominio** del servidor (por ejemplo,
`ia.su-dominio.com`) y la **licencia de IA**, que empieza por `REL-`.

### Instalar en Windows

Necesitas Windows de 64 bits.

1. Abre el archivo `Relieve-2.1.0-instalador.exe` y acepta el permiso que pide
   Windows.
2. Lee la licencia de uso (GNU GPL versión 2, en inglés), marca **Acepto el
   acuerdo** y pulsa **Siguiente**.
3. Confirma la carpeta de instalación y pulsa **Siguiente**.
4. Elige **Personal** o **Institucional** y pulsa **Siguiente**.
5. Si elegiste Institucional, escribe los datos del servidor MariaDB.
6. Escribe el dominio del servidor de IA. **Si no usarás la IA, deja el campo en
   blanco.**
7. Si escribiste un dominio, escribe la licencia de IA. Puedes dejarla en blanco
   e introducirla después.
8. Decide si quieres un icono en el escritorio, pulsa **Siguiente** y después
   **Instalar**.

Resultado: en el menú Inicio aparecen **Relieve Mecanografía** y **Manual de
Relieve**, que abre este manual en el navegador.

### Instalar en Linux

1. Extrae el archivo `relieve-2.1.0-linux-x86_64.tar.gz` y abre una terminal en la
   carpeta que aparece.
2. Ejecuta el instalador:

   ```bash
   ./instalar.sh
   ```

3. Responde `s` para aceptar la licencia de uso, `l` para leerla completa o `n`
   para cancelar.
4. Responde a las preguntas sobre el tipo de uso y el dominio de IA. Deja el
   dominio en blanco si no usarás la IA.

Resultado: en el menú de aplicaciones aparecen **Relieve** y **Manual de
Relieve**, que abre este manual en el navegador. Relieve también se abre con la
orden `relieve`.

Si instalas desde el código fuente, el instalador está en `rust/installer/linux`.
Compila el programa y tarda varios minutos. Necesitas además `espeak-ng`, que es la voz. En Debian y Ubuntu se
instala así:

```bash
sudo apt install espeak-ng
```

La opción `--ayuda` del instalador muestra cómo instalar sin preguntas.

### Actualizar desde Relieve

Cuando un profesor o un autónomo inicia sesión, Relieve busca una versión nueva,
una vez al día. Si la hay, la voz dice las novedades. Nunca interrumpe una
práctica, y los alumnos no reciben el aviso.

1. Pulsa **Actualizar**, o **Más tarde** para que te lo recuerde otro día.
2. En Windows, acepta el permiso que pide el sistema.

Resultado: Relieve se cierra, se actualiza y se vuelve a abrir. Se conservan tus
datos y tu configuración.

- Para buscar en cualquier momento, elige **Buscar actualizaciones** en el menú
  **Ayuda**.
- Para no recibir avisos, desmarca **Avisar de versiones nuevas** en el mismo menú.
- En Linux, si Relieve está instalado para todo el equipo, el botón es
  **Descargar**. Al terminar te da la orden que debe ejecutar quien administra el
  equipo.
- Si el botón es **Abrir la página**, descarga el instalador desde esa página y
  sigue el apartado siguiente.

La búsqueda no envía tu nombre ni tus datos.

### Actualizar a mano o reinstalar

Cierra Relieve y ejecuta el instalador nuevo. Se conservan los usuarios, los
ejercicios y el progreso. El instalador te propone el tipo de uso, los datos de
MariaDB, el dominio y la licencia de IA que ya tenías: acéptalos si no quieres
cambiar nada.

Si cambias el tipo de uso, no verás tus usuarios. No se han borrado: reinstala
con el tipo anterior. La configuración previa queda en `config.ini.anterior`,
dentro de la carpeta de instalación.

## 3. Primeros pasos

Al abrir Relieve, el foco está en el campo **Nombre**. Con Tab pasas de un campo
a otro.

### Crear tu cuenta

Los alumnos no crean su cuenta: se la da su profesor.

1. Escribe tu nombre de usuario en **Nombre**.
2. Escribe una contraseña de al menos 6 caracteres en **Contraseña**.
3. Pulsa **Crear perfil autónomo** o **Crear cuenta de profesor**.
4. Relieve muestra y deletrea tu **código de recuperación**. Guárdalo en un lugar
   seguro y pulsa Enter.

Resultado: entras directamente en tu cuenta.

Si ya existe un profesor, Relieve pide el nombre y la contraseña de un profesor
registrado para autorizar la cuenta nueva. Así un alumno no puede darse de alta
como profesor.

**Guarda bien el código de recuperación.** Es la única forma de entrar si olvidas
tu contraseña, y no se puede volver a ver.

### Cambiar tu contraseña

Solo para profesores y autónomos. La de un alumno la cambia su profesor.

1. En el menú **Opciones**, elige **Cambiar contraseña**.
2. Escribe la contraseña actual y dos veces la nueva.
3. Pulsa **Aceptar**.

### Recuperar tu cuenta si olvidas la contraseña

1. En la pantalla de inicio, pulsa **Olvidé mi contraseña**.
2. Escribe tu nombre, el código de recuperación y dos veces la contraseña nueva.
   En el código dan igual los guiones y las mayúsculas.
3. Pulsa **Aceptar**.
4. Guarda el código nuevo que aparece: el que usaste ya no sirve.

Resultado: entras directamente en tu cuenta.

Si perdiste el código o tu cuenta es de una versión anterior, crea uno mientras
aún puedas entrar: menú **Opciones**, **Código de recuperación**.

### Iniciar y cerrar sesión

1. Escribe tu nombre y tu contraseña.
2. Pulsa Enter o el botón **Iniciar sesión**.

Para salir de tu cuenta, pulsa **Cerrar sesión**.

## 4. Practicar

### Hacer una lección

1. En la lista de lecciones, elige una con las flechas. El usuario autónomo la
   encuentra en la pestaña **Practicar**.
2. Pulsa Enter o el botón **Practicar**.
3. Escucha las instrucciones y escribe lo que dicta la voz.
4. Sigue hasta el final del texto.

Resultado: la voz dice si aprobaste, tus palabras por minuto y tu precisión.
Después vuelves a la lista. El resultado queda guardado.

Ten en cuenta:

- Si te equivocas, la voz dice «Error. Esperado» y el carácter correcto. No hay
  que borrar nada: escribe el carácter correcto y continúa.
- Los espacios también se escriben.
- El tiempo empieza a contar con la primera tecla, no mientras escuchas.
- Pegar texto no sirve: Relieve lo descarta.
- Si sales antes de terminar, ese intento no se guarda.

### Pedir ayuda durante la práctica

- **F1** repite lo que falta por escribir.
- **F2** dice el siguiente carácter.
- **F3** lee la palabra que estás escribiendo.
- **Control** calla la voz.
- **Escape** sale de la práctica.

### Ajustar la pantalla

Durante la práctica puedes cambiar la letra y los colores:

- **Ctrl y más** aumenta la letra, y **Ctrl y menos** la reduce.
- **Ctrl+H** activa o quita el alto contraste, con letra amarilla sobre fondo
  negro.

Relieve los recuerda para tus próximas prácticas.

### Entender el resultado

- **Palabras por minuto (PPM)**: la velocidad. Cada 5 caracteres correctos
  cuentan como una palabra.
- **Precisión**: el porcentaje de pulsaciones correctas.

Para aprobar hay que alcanzar los mínimos de la lección. Si no se cambian, son
15 palabras por minuto y 85 % de precisión. Cuando la voz dicta tecla por tecla,
solo cuenta la precisión.

Una lección puede exigir varias aprobaciones seguidas. También tiene un máximo de
intentos fallidos seguidos, 5 si no se cambia. Si un alumno los agota, la lección
se bloquea hasta que su profesor la habilite de nuevo. Al autónomo no se le
bloquea.

### Ver tu progreso

Pulsa **Ver mi progreso**. Se muestran tus últimas 10 prácticas con fecha,
velocidad, precisión y resultado.

## 5. Tareas del profesor

El panel del profesor tiene tres pestañas: **Alumnos**, **Configuración del
alumno** y **Ejercicios**. Cambia de una a otra con Ctrl+Tab, o con Ctrl+1,
Ctrl+2 y Ctrl+3.

### Crear un alumno

1. En la pestaña **Alumnos**, pulsa **Crear alumno**.
2. Escribe el nombre y una contraseña de al menos 4 caracteres.
3. Elige el **Nivel inicial**. Las lecciones de niveles inferiores quedan
   deshabilitadas; puedes habilitarlas después.
4. Pulsa **Aceptar**.

Resultado: el alumno aparece en la lista. Dale su nombre de usuario y su
contraseña.

### Cambiar la contraseña de un alumno

1. En la pestaña **Alumnos**, elige al alumno.
2. Pulsa **Restablecer contraseña**.
3. Escribe la nueva y acepta. La contraseña queda a la vista mientras la
   escribes.

### Ver el progreso de un alumno

Elige al alumno en la pestaña **Alumnos** y pulsa **Ver historial**. Se muestran
sus últimas 10 prácticas.

### Eliminar un alumno

1. Elige al alumno en la pestaña **Alumnos**.
2. Pulsa **Eliminar alumno** y confirma.

**Advertencia:** no se puede deshacer.

### Definir cómo se aprueba una lección

1. En la pestaña **Alumnos**, elige al alumno y pulsa **Configurar alumno**.
2. En **Lección**, elige la lección.
3. Cambia los valores que necesites:
   - **Palabras por minuto mínimas**: de 0 a 200. Con 0 no se exige velocidad.
   - **Precisión mínima (porcentaje)**: de 0 a 100.
   - **Aprobaciones requeridas**: de 1 a 10, seguidas.
   - **Intentos máximos**: de 1 a 20.
   - **Avance automático a la siguiente lección**: al superar la lección, se
     habilita la siguiente si estaba deshabilitada.
4. Pulsa **Guardar**, o **Aplicar a todas las lecciones** para usar los mismos
   valores en todas.

Estos valores no se guardan hasta que pulsas uno de esos botones.

### Habilitar o bloquear lecciones

1. En la pestaña **Configuración del alumno**, elige al alumno.
2. Ve a la lista **Lecciones habilitadas**.
3. Elige una lección con las flechas y pulsa Espacio para marcarla o desmarcarla.

El cambio se guarda al momento. El alumno solo ve las lecciones marcadas. Así se
desbloquea también una lección con los intentos agotados.

### Activar opciones para un alumno

En la pestaña **Configuración del alumno** hay tres casillas. Se guardan al
marcarlas:

- **Permitir ejercicios con IA**: el alumno puede crear ejercicios con IA, con
  cargo a tu cuota.
- **Mensajes motivacionales con IA**: la voz lee un mensaje de ánimo al terminar
  cada práctica. También gasta tu cuota.
- **Dictado detallado**: la voz indica mayúsculas, tildes, signos y saltos de
  línea. No necesita IA.

Con el dictado detallado, «¿Cómo estás?» se dicta como «abre interrogación,
Cómo: c mayúscula, o con tilde, estás: a con tilde, cierra interrogación».

## 6. Tareas del usuario autónomo

El panel del autónomo tiene tres pestañas:

- **Practicar**: tus lecciones, el botón **Ejercicio con IA** (solo si la IA está
  disponible) y **Ver mi progreso**.
- **Configuración**: tus criterios de aprobación, las lecciones habilitadas, los
  mensajes motivacionales y el dictado detallado. Funciona como se explica en
  [Tareas del profesor](#5-tareas-del-profesor), pero para ti.
- **Ejercicios**: tus ejercicios. Se explica en la sección siguiente.

## 7. Crear y compartir ejercicios

El profesor y el autónomo gestionan los ejercicios en la pestaña **Ejercicios**.
Relieve ya trae 9, repartidos en 6 niveles.

### Crear un ejercicio sin IA

1. En la pestaña **Ejercicios**, pulsa **Nuevo**.
2. Escribe el **Nombre**.
3. Elige el **Nivel**. Con el nivel siguiente al más alto creas un nivel nuevo.
4. Si quieres, escribe una **Descripción**.
5. En **Texto que se escribirá al practicar**, escribe el contenido.
6. Si quieres, escribe las **Instrucciones**. La voz las lee al comenzar la
   práctica.
7. Pulsa **Aceptar**.

Si pegas un texto, Relieve cambia las comillas curvas, las rayas y los puntos
suspensivos por los del teclado. Si queda algo que no se puede escribir, como un
emoji, te dice qué es para que lo quites.

Resultado: el ejercicio aparece en la lista. Los alumnos del profesor lo ven si
su nivel es igual o superior al nivel inicial de cada uno.

### Elegir cómo se dicta un ejercicio

Relieve decide el dictado según el texto del ejercicio. Estas son las reglas, en
orden:

1. **Frase por frase**, si el nombre o la descripción contienen «frase»,
   «cuento», «texto», «examen» o «velocidad».
2. **Palabra por palabra**, si contienen «palabra».
3. **Frase por frase**, si el contenido tiene frases acabadas en punto,
   interrogación o exclamación.
4. **Tecla por tecla**, en los demás casos.

Por ejemplo, para dictar «casa mesa silla» por palabras, llama al ejercicio
«Palabras de la casa».

### Modificar o eliminar un ejercicio

1. Elige el ejercicio en la lista.
2. Pulsa **Modificar** o **Eliminar**.

**Advertencias:**

- Al eliminar un ejercicio tuyo se borra también el historial de quienes lo
  practicaron. No se puede deshacer.
- Si modificas un ejercicio de los que trae Relieve, se crea una copia tuya, que
  ven también tus alumnos con su progreso. Si lo eliminas, deja de aparecer solo
  para ti y para ellos, y se conserva el historial. Los demás profesores no notan
  ningún cambio.

### Exportar ejercicios

Sirve para llevarlos a otro equipo o dárselos a otro profesor.

1. En la pestaña **Ejercicios**, elige un ejercicio si solo quieres ese.
2. Pulsa **Exportar**.
3. Elige **Solo el seleccionado** o **Todos los ejercicios**.
4. Elige la carpeta y el nombre del archivo, y guarda.

Resultado: se crea un archivo `.json`. No contiene usuarios ni progreso.

### Importar ejercicios

1. En la pestaña **Ejercicios**, pulsa **Importar**.
2. Elige el archivo `.json`.

Resultado: los ejercicios se añaden a los que ya tienes. Si importas dos veces el
mismo archivo, quedan repetidos.

### Escribir muchos ejercicios en un archivo

No es necesario editar archivos para usar Relieve. Es una alternativa para crear
muchos ejercicios de una vez. Escribe un archivo `.json` con este formato y
guárdalo en UTF-8:

```json
{
  "formato": "relieve-ejercicios",
  "version": 1,
  "ejercicios": [
    {
      "nivel": 1,
      "nombre": "Letras f y j",
      "contenido": "fff jjj fjf jfj",
      "descripcion": "Dedos índices",
      "instrucciones": "Usa solo los dedos índices."
    },
    {
      "nivel": 2,
      "nombre": "Palabras de la casa",
      "contenido": "casa mesa silla puerta"
    }
  ]
}
```

El nivel, el nombre y el contenido son obligatorios. Si algún ejercicio tiene un
error, no se importa ninguno y Relieve indica cuál es.

## 8. Usar la inteligencia artificial

La IA necesita tres cosas: el dominio del servidor en el equipo, una licencia y
conexión a Internet. La licencia es del profesor o del autónomo. Los alumnos usan
la de su profesor sin verla.

La licencia tiene una cuota mensual de peticiones, un número máximo de equipos y
una fecha de caducidad. Relieve avisa por voz cuando se acerca la caducidad.

### Introducir la licencia

1. Inicia sesión como profesor o autónomo.
2. Abre el menú **Opciones** y elige **Licencia de Relieve**.
3. Escribe la licencia y acepta.

Resultado: Relieve la comprueba y te dice a nombre de quién está y cuántas
peticiones te quedan este mes.

### Añadir o cambiar el dominio después de instalar

La forma más sencilla es volver a ejecutar el instalador. También puedes hacerlo
a mano:

1. Cierra Relieve.
2. Abre el archivo `config.ini` de la carpeta de instalación:
   - Windows: normalmente `C:\Program Files\Relieve\config.ini`. Abre el Bloc de
     notas como administrador para poder guardar.
   - Linux: `~/.local/share/relieve/config.ini`, o `/opt/relieve/config.ini` si
     se instaló como administrador.
3. En la sección `[ia]`, escribe el dominio en una línea que no empiece por punto
   y coma ni por espacios:

   ```ini
   [ia]
   url = https://ia.su-dominio.com
   ```

4. Guarda el archivo y abre Relieve.

### Crear un ejercicio con IA para tu lista

1. En la pestaña **Ejercicios**, pulsa **Nuevo**.
2. Escribe el **Nombre** y elige el **Nivel**.
3. Escribe en **Instrucciones** lo que quieres, por ejemplo «solo las letras f y
   j». El **Tema** es opcional.
4. Pulsa **Generar con IA** y espera.
5. Revisa el texto y corrígelo si hace falta. Tus instrucciones se sustituyen por
   la explicación que oirá quien practique.
6. Pulsa **Aceptar**.

### Practicar un ejercicio rápido con IA

1. En la lista de lecciones, pulsa **Ejercicio con IA**. Los alumnos solo ven
   este botón si su profesor lo permite.
2. Escribe un tema o deja el campo vacío, y acepta.

Resultado: comienza la práctica. El ejercicio es de un solo uso y no queda en la
lista.

### Gastar menos cuota

En el menú **Opciones**, deja marcado **Ahorro de peticiones de IA**. Relieve
reutiliza textos ya generados cuando tiene suficientes para la misma petición.

## 9. Ajustar la voz

Estos ajustes se guardan en cada equipo, no en tu cuenta.

### Cambiar de voz

1. Pulsa Ctrl+Mayús+V, o elige **Cambiar voz** en el menú **Opciones**.
2. Elige una voz con las flechas y acepta.

### Cambiar el volumen, la velocidad y el tono

1. Pulsa Ctrl+Mayús+A, o elige **Ajustes de voz** en el menú **Opciones**.
2. Cambia cada valor con las flechas. Pasa de uno a otro con Tab.
3. Pulsa **Aceptar**.

## 10. Atajos de teclado y lector de pantalla

| Atajo | Dónde | Qué hace |
|---|---|---|
| Control | En cualquier pantalla | Calla la voz |
| Ctrl+Mayús+V | En cualquier pantalla | Cambia de voz |
| Ctrl+Mayús+A | En cualquier pantalla | Abre los ajustes de voz |
| Ctrl+Tab | Profesor y autónomo | Pasa a la pestaña siguiente |
| Ctrl+Mayús+Tab | Profesor y autónomo | Pasa a la pestaña anterior |
| Ctrl+1, Ctrl+2, Ctrl+3 | Profesor y autónomo | Va a esa pestaña |
| Enter | Lista de lecciones | Comienza la práctica |
| Espacio | Lecciones habilitadas y casillas | Marca o desmarca |
| F1 | Práctica | Repite lo pendiente |
| F2 | Práctica | Dice el siguiente carácter |
| F3 | Práctica | Lee la palabra actual |
| Ctrl y más, Ctrl y menos | Práctica | Cambia el tamaño de la letra |
| Ctrl+H | Práctica | Activa o quita el alto contraste |
| Escape | Práctica | Sale de la práctica |

Relieve usa controles nativos del sistema para que los lean lectores de pantalla
como NVDA, JAWS, Narrador y Orca. Tiene además voz propia, así que a veces oirás
las dos. Si se pisan durante la práctica, puedes silenciar la voz de tu lector.
En NVDA, la tecla NVDA+S cambia el modo de voz.

Para abrir este manual desde Relieve, elige **Manual de usuario** en el menú
**Ayuda**.

## 11. Respaldar tus datos

En el uso personal, tus usuarios, ejercicios y progreso están en un solo archivo:

- Windows: `C:\Users\TuUsuario\.relieve\datos.db`
- Linux: `~/.relieve/datos.db`

Para hacer una copia:

1. Cierra Relieve.
2. Copia la carpeta `.relieve` completa a otro lugar, como una memoria USB.

Para recuperarla, cierra Relieve y pon la carpeta copiada en el mismo sitio.
**Advertencia:** reemplaza los datos actuales.

En el uso institucional, los datos están en el servidor. La copia la hace quien lo
administra.

## 12. Solución de problemas

### No se oye la voz

- Revisa el volumen del equipo y el de **Opciones, Ajustes de voz**.
- En Windows, comprueba que haya una voz instalada en la configuración de hora e
  idioma, apartado de voz.
- En Linux, instala `espeak-ng`.

### Dice «Credenciales incorrectas»

Revisa el nombre, la contraseña y la tecla Bloq Mayús. Si eres alumno, pide a tu
profesor que te cambie la contraseña. Si eres profesor o autónomo, consulta
[Recuperar tu cuenta](#recuperar-tu-cuenta-si-olvidas-la-contraseña).

### No aparece «Crear perfil autónomo»

La instalación es institucional. Pide a tu profesor una cuenta de alumno.

### Falta una lección en la lista

Está deshabilitada o agotaste los intentos. El profesor, o tú si eres autónomo,
puede marcarla en **Lecciones habilitadas**.

### La IA no está disponible

Un profesor o autónomo puede leer el motivo en la pestaña **Ejercicios**:

- **«No están configuradas en este equipo»**: falta el dominio. Consulta
  [Añadir o cambiar el dominio](#añadir-o-cambiar-el-dominio-después-de-instalar).
- **«Falta la licencia de Relieve»**: introdúcela en el menú **Opciones**.

Si el error aparece al generar:

- **«No se pudo conectar con el servidor»**: revisa tu conexión a Internet y que
  el dominio esté bien escrito.
- **Licencia caducada, cuota agotada o demasiados equipos**: contacta con quien
  te entregó la licencia.

### No conecta con la base de datos institucional

Comprueba que el equipo esté en la red del aula. Si el problema sigue, pide a
quien administra el servidor que revise los datos de `config.ini`.

### El archivo de ejercicios no se importa

Lee el mensaje: indica qué ejercicio falla. Si dice que el archivo no es válido,
compáralo con el [formato de ejemplo](#escribir-muchos-ejercicios-en-un-archivo).
Lo más frecuente es que falte una coma o unas comillas.

## 13. Glosario

- **Cuota**: peticiones de IA que puedes hacer cada mes.
- **Dominio**: dirección del servidor de IA, como `ia.su-dominio.com`.
- **Lección o ejercicio**: texto que se practica. Los dos nombres significan lo
  mismo.
- **Licencia de IA**: clave que empieza por `REL-` y activa la IA. Es distinta de
  la licencia de uso del programa, la GNU GPL versión 2.
- **Nivel**: grupo de lecciones de dificultad parecida.
- **PPM**: palabras por minuto.

## 14. Soporte

- Problemas con la licencia de IA o su dominio: contacta con quien te los
  entregó.
- Errores del programa: descríbelos en la
  [página de incidencias de Relieve en GitHub](https://github.com/agustinm411/teclado-r-pido/issues).
  Es pública y necesitas una cuenta de GitHub.

Indica la versión de Relieve, tu sistema operativo, tu lector de pantalla, qué
hacías y el mensaje exacto. **No incluyas contraseñas, licencias ni nombres de
alumnos.**
