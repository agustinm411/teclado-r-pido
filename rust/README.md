# Relieve (Rust)

Mecanografía en español, accesible para personas ciegas o con baja visión. Es la
versión 2 de Casimiro, escrita en Rust. El nombre recuerda las marcas en relieve
de la F y la J, que indican dónde poner los dedos sin mirar; Casimiro sigue siendo
el profe que guía las prácticas. Hace lo mismo que la versión en Python y usa sus
mismos datos. Lo que cambia está en [MIGRACION.md](MIGRACION.md); los perfiles,
los tipos de uso y las licencias se explican en el [README principal](../README.md).

## Estructura

```
nucleo/      Datos, reglas y servicios, sin interfaz
  src/modelos/        SQLite y MariaDB
  src/controladores/  Permisos, práctica, ejercicios
  src/servicios/      Voz, cliente de IA, contraseñas, importar y exportar
relieve/     Aplicación de escritorio (wxWidgets mediante wxDragon)
servidor/    Servidor de IA (casimiro-ia) y administración de licencias (admin)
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

- **Linux**: `installer/linux/instalar.sh`, con las opciones de siempre
  (`--ayuda` las muestra). Ya no hace falta Python.
- **Windows**: `installer\windows\construir.bat` genera el instalador con Inno
  Setup 6. Actualiza la instalación de la versión en Python.

GitHub Actions compila y prueba la versión de Windows con cada cambio en `rust/`
(`.github/workflows/windows.yml`). El ejecutable y el instalador quedan en
«Artifacts», al final de cada ejecución; hay que iniciar sesión en GitHub.

## Pruebas

```bash
cargo test -p casimiro-nucleo -p casimiro-servidor
```

Con `CASIMIRO_PRUEBAS_MOTOR=mariadb` las del núcleo usan MariaDB, con los mismos
permisos que indica el README principal.

La prueba de la interfaz maneja la aplicación con el teclado y la lee con la API
de los lectores de pantalla. Las instrucciones están al principio de
`pruebas/interfaz.py`.

`cargo run -p relieve --example prueba_accesible` abre una ventana con un
control de cada tipo, para revisarlos con un lector de pantalla.
