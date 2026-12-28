@echo off
rem Construye el instalador de Relieve para Windows.
rem
rem Requisitos:
rem   - Rust: https://rustup.rs
rem   - Visual Studio Build Tools con "Desarrollo para el escritorio con C++" y CMake
rem   - Inno Setup 6: https://jrsoftware.org/isinfo.php
rem
rem Resultado: rust\installer\windows\salida\Relieve-<version>-instalador.exe

cd /d "%~dp0"

echo === Paso 1: compilar la aplicacion ===
rem crt-static: el ejecutable no depende de Visual C++ Redistributable.
set "RUSTFLAGS=-C target-feature=+crt-static"
pushd ..\..
cargo build --release --locked -p relieve || (popd & exit /b 1)
popd
if not exist dist mkdir dist
copy /y ..\..\target\release\relieve.exe dist\Relieve.exe || exit /b 1
copy /y ..\..\..\LICENSE dist\LICENSE.txt || exit /b 1
copy /y ..\..\..\docs\manual-de-usuario.html dist\Manual.html || exit /b 1

echo === Paso 2: generar el instalador con Inno Setup ===
set "ISCC=%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe"
if not exist "%ISCC%" set "ISCC=%ProgramFiles%\Inno Setup 6\ISCC.exe"
if not exist "%ISCC%" (
    echo No se encontro Inno Setup 6 ^(ISCC.exe^). Instalelo desde:
    echo   https://jrsoftware.org/isinfo.php
    exit /b 1
)
"%ISCC%" Relieve.iss || exit /b 1

echo.
echo Instalador generado en rust\installer\windows\salida\
