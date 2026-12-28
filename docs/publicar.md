# Publicar una versión

Las copias instaladas de Relieve buscan una vez al día la última versión de
[Releases](https://github.com/agustinm411/teclado-r-pido/releases) y ofrecen
instalarla. Solo instalan lo que esté firmado con la clave de este proyecto.

## Una sola vez: crear la clave de firma

Necesitas `openssl`. En Windows viene con Git: abre **Git Bash**.

1. Crea la clave privada:

   ```bash
   openssl genpkey -algorithm ed25519 -out relieve-firma.pem
   ```

2. Guarda en el repositorio la pública, que no es secreta:

   ```bash
   openssl pkey -in relieve-firma.pem -pubout -out rust/installer/firma/clave-publica.pem
   ```

3. En GitHub, abre **Settings**, **Secrets and variables**, **Actions**, y pulsa
   **New repository secret**. Nombre: `RELIEVE_CLAVE_FIRMA`. Valor: todo el
   contenido de `relieve-firma.pem`, con sus líneas `BEGIN` y `END`.
4. Guarda una copia de `relieve-firma.pem` fuera del equipo y del repositorio.

**Advertencias:**

- Quien tenga la clave privada puede instalar programas en los equipos de quienes
  usan Relieve. No la envíes por correo ni por chat.
- Si la pierdes, las copias instaladas no aceptarán versiones nuevas: habrá que
  instalarlas a mano una vez.

## Con cada versión

1. Sube el número en `rust/Cargo.toml` (`version`, con la forma `2.1.0`) y ejecuta
   `cargo update --workspace` dentro de `rust`.
2. Escribe las novedades en `CHANGELOG.md`, bajo `## 2.1.0 — fecha`. Relieve las
   lee en voz alta: usa frases cortas.
3. Lleva los cambios a la rama `main`.
4. En GitHub, abre **Actions**, **Publicar versión**, **Run workflow**.

Resultado: en unos minutos aparece la versión en Releases con los instaladores de
Windows y Linux. También puedes subir una etiqueta como `v2.1.0` en vez del paso 4.

Si falta algo, el flujo se detiene antes de compilar y dice qué es.

## Aulas con MariaDB

Si la versión nueva cambia el esquema de la base, el primer equipo que la abra
necesita permiso para modificarlo. Indícalo en las novedades.
