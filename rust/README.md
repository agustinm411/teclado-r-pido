# Relieve (Rust)

Mecanografía en español, accesible para personas ciegas o con baja visión. Los
perfiles, los tipos de uso y las licencias se explican en el [README principal](../README.md).

## Estructura

```
nucleo/      Datos, reglas y servicios, sin interfaz
  src/modelos/        SQLite y MariaDB
  src/controladores/  Permisos, práctica, ejercicios
  src/servicios/      Voz, cliente de IA, contraseñas, importar y exportar
relieve/     Aplicación de escritorio (wxWidgets mediante wxDragon)
servidor/    Servidor de IA (relieve-ia) y administración de licencias (admin)
installer/   Instaladores de Linux y Windows
pruebas/     Prueba automática de la interfaz
```

La interfaz usa controles nativos del sistema, los que mejor leen NVDA, JAWS,
Narrador y Orca.

## Compilar y ejecutar

En Debian o Ubuntu:

```bash
sudo apt install build-essential cmake pkg-config libclang-dev libgtk-3-dev espeak-ng
```

En Windows: [Rust](https://rustup.rs), Visual Studio Build Tools con «Desarrollo
para el escritorio con C++» y CMake.

```bash
cargo run --release -p relieve
```

La primera compilación descarga y compila wxWidgets: tarda varios minutos.

`relieve --comprobar-bd` prueba la conexión con la base de datos sin abrir
ventanas.

## Instaladores

- **Linux**: `installer/linux/instalar.sh`, interactivo o con opciones
  (`--ayuda` las muestra).
- **Windows**: `installer\windows\construir.bat` genera el instalador con Inno
  Setup 6.

GitHub Actions compila y prueba las versiones de Windows y Linux con cada cambio en
`rust/` (`.github/workflows/`). El ejecutable y los instaladores quedan en
«Artifacts», al final de cada ejecución; hay que iniciar sesión en GitHub.

## Pruebas

```bash
cargo test -p relieve-nucleo -p relieve-servidor
```

Con `RELIEVE_PRUEBAS_MOTOR=mariadb` las del núcleo usan MariaDB, con los mismos
permisos que indica el README principal.

La prueba de la interfaz maneja la aplicación con el teclado y la lee con la API
de los lectores de pantalla. Las instrucciones están al principio de
`pruebas/interfaz.py`. `pruebas/actualizacion.py` prueba la actualización completa
en Linux. Para ejecutarlas a la vez, da a cada una su propio `XDG_RUNTIME_DIR` y
`XDG_CACHE_HOME`.

`cargo run -p relieve --example prueba_accesible` abre una ventana con un
control de cada tipo, para revisarlos con un lector de pantalla.

## Sin comprobar

- **Windows con lector de pantalla**: falta usarla con NVDA y JAWS y oír la voz
  SAPI. El manejo de los diálogos solo se probó en Wine.
- **Orca**: se comprobó lo que recibe el lector, no cómo lo lee.
- **IA real**: se probó con una API de Anthropic de imitación.
