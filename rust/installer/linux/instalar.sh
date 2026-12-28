#!/usr/bin/env bash
# Instalador de Relieve para Linux.
#
# Pregunta el tipo de uso y configura el motor de base de datos:
#   - Personal:      SQLite (archivo local, sin servidor).
#   - Institucional: MariaDB (pide los datos de conexión del servidor).
#
# Uso interactivo:      ./instalar.sh
# Uso desatendido:      ./instalar.sh --aceptar-licencia --uso personal
#                       ./instalar.sh --aceptar-licencia --uso institucional --host 10.0.0.5 \
#                           --usuario relieve --contrasena clave --nombre relieve
# Licencia de uso:      --aceptar-licencia   acepta la GNU GPL v2 (archivo LICENSE) sin preguntar;
#                                            obligatoria en el uso desatendido
# Funciones de IA:      --url-ia DOMINIO     dominio del servidor de IA, por ejemplo
#                                            ia.su-dominio.com; sin él no hay funciones de IA
#                       --licencia REL-...   licencia por defecto: la recibe el primer profesor
#                                            o autónomo que entre sin licencia (opcional)
# Al reinstalar se conservan los datos de MariaDB y de IA que no se indiquen.
# Para quitar los de IA, indíquelos vacíos: --url-ia "" --licencia ""
# Otros:                --prefijo DIR        carpeta de instalación
#                       --programa ARCHIVO   ejecutable ya compilado
#                       --actualizar         instala esta versión sin preguntas y con la
#                                            configuración que ya había
#                       --sin-dependencias   no instalar paquetes del sistema
#
# Usa el ejecutable «relieve» que acompañe al instalador o el ya compilado en
# target/release; si no hay ninguno, lo compila con cargo.
set -euo pipefail

USO=""
PREFIJO=""
# Sin valor hasta saber si se indican o si los había en la instalación anterior.
unset HOST PUERTO USUARIO CONTRASENA NOMBRE
LICENCIA=""
LICENCIA_INDICADA=0
URL_IA=""
URL_IA_INDICADA=0
ACEPTA_LICENCIA=0
PROGRAMA=""
SIN_DEPENDENCIAS=0
ACTUALIZAR=0
INTERACTIVO=1

while [[ $# -gt 0 ]]; do
    case "$1" in
        --uso) USO="$2"; INTERACTIVO=0; shift 2 ;;
        --prefijo) PREFIJO="$2"; shift 2 ;;
        --host) HOST="$2"; shift 2 ;;
        --puerto) PUERTO="$2"; shift 2 ;;
        --usuario) USUARIO="$2"; shift 2 ;;
        --contrasena) CONTRASENA="$2"; shift 2 ;;
        --nombre) NOMBRE="$2"; shift 2 ;;
        --licencia) LICENCIA="$2"; LICENCIA_INDICADA=1; shift 2 ;;
        --url-ia) URL_IA="$2"; URL_IA_INDICADA=1; shift 2 ;;
        --aceptar-licencia) ACEPTA_LICENCIA=1; shift ;;
        --programa) PROGRAMA="$2"; shift 2 ;;
        --actualizar) ACTUALIZAR=1; INTERACTIVO=0; ACEPTA_LICENCIA=1; shift ;;
        --sin-dependencias) SIN_DEPENDENCIAS=1; shift ;;
        --ayuda|-h) sed -n '2,/^[^#]/s/^# \{0,1\}//p' "$0"; exit 0 ;;
        *) echo "Opción desconocida: $1 (use --ayuda)" >&2; exit 1 ;;
    esac
done

AQUI="$(cd "$(dirname "$0")" && pwd)"
RAIZ="$(cd "$AQUI/../.." && pwd)"

echo "=============================================="
echo " Instalador de Relieve"
echo "=============================================="

# --- licencia de uso ----------------------------------------------------------

TEXTO_LICENCIA=""
for documento in "$RAIZ/../LICENSE" "$AQUI/LICENSE"; do
    [[ -f "$documento" ]] && TEXTO_LICENCIA="$documento"
done

if [[ "$ACEPTA_LICENCIA" == 0 ]]; then
    if [[ "$INTERACTIVO" == 0 ]]; then
        echo "ERROR: para instalar sin preguntas debe aceptar la licencia GNU GPL v2" >&2
        echo "(archivo LICENSE) con la opción --aceptar-licencia." >&2
        exit 1
    fi
    if [[ -z "$TEXTO_LICENCIA" ]]; then
        echo "ERROR: falta el archivo LICENSE junto al instalador." >&2
        exit 1
    fi
    echo
    echo "Relieve es software libre con la Licencia Pública General de GNU,"
    echo "versión 2 (GNU GPL v2). En resumen: puede usarlo, copiarlo, modificarlo"
    echo "y distribuirlo; si lo distribuye, debe hacerlo con la misma licencia y"
    echo "ofrecer el código fuente. Se entrega SIN NINGUNA GARANTÍA."
    echo "El texto que vale es el de la licencia completa, no este resumen."
    while [[ "$ACEPTA_LICENCIA" == 0 ]]; do
        read -rp "¿Acepta la licencia? s = sí, n = no, l = leer el texto completo: " r
        case "$r" in
            [sS]|[sS][iI]|sí|Sí|SÍ) ACEPTA_LICENCIA=1 ;;
            [nN]|[nN][oO]) echo "No se ha instalado nada."; exit 1 ;;
            [lL]) if command -v less >/dev/null 2>&1; then less "$TEXTO_LICENCIA"; else cat "$TEXTO_LICENCIA"; fi ;;
            *) echo "Responda s, n o l." ;;
        esac
    done
fi

# --- rutas ------------------------------------------------------------------

if [[ -z "$PREFIJO" ]]; then
    if [[ "$(id -u)" == 0 ]]; then
        PREFIJO="/opt/relieve"
    else
        PREFIJO="$HOME/.local/share/relieve"
    fi
fi
if [[ "$(id -u)" == 0 ]]; then
    CARPETA_BIN="/usr/local/bin"
    CARPETA_APPS="/usr/share/applications"
else
    CARPETA_BIN="$HOME/.local/bin"
    CARPETA_APPS="$HOME/.local/share/applications"
fi

# --- valores de la instalación anterior -----------------------------------------

# anterior SECCION CLAVE: valor en el config.ini ya instalado, o nada.
anterior() {
    [[ -r "$PREFIJO/config.ini" ]] || return 0
    awk -v seccion="[$1]" -v clave="$2" '
        { sub(/\r$/, ""); sub(/^\357\273\277/, "") }
        /^\[/ { dentro = (index($0, seccion) == 1); next }
        dentro && match($0, "^" clave "[ \t]*=[ \t]*") {
            valor = substr($0, RLENGTH + 1); sub(/[ \t]+$/, "", valor); print valor; exit
        }' "$PREFIJO/config.ini"
}

MOTOR_ANTERIOR="$(anterior base_de_datos motor)"
RUTA_SQLITE="$(anterior base_de_datos ruta)"
if [[ "$ACTUALIZAR" == 1 ]]; then
    # La licencia de uso ya se aceptó al instalar.
    case "$MOTOR_ANTERIOR" in
        sqlite) USO="personal" ;;
        mariadb) USO="institucional" ;;
        *) echo "ERROR: no hay ninguna instalación de Relieve en $PREFIJO." >&2; exit 1 ;;
    esac
fi
CONTRASENA_ANTERIOR=0
if [[ "$MOTOR_ANTERIOR" == "mariadb" ]]; then
    # Las opciones indicadas tienen prioridad.
    HOST="${HOST-$(anterior base_de_datos host)}"
    PUERTO="${PUERTO-$(anterior base_de_datos puerto)}"
    USUARIO="${USUARIO-$(anterior base_de_datos usuario)}"
    NOMBRE="${NOMBRE-$(anterior base_de_datos nombre)}"
    if [[ -z "${CONTRASENA+x}" ]]; then
        CONTRASENA="$(anterior base_de_datos contrasena)"
        CONTRASENA_ANTERIOR=1
    fi
fi
HOST="${HOST:-127.0.0.1}"
PUERTO="${PUERTO:-3306}"
USUARIO="${USUARIO:-relieve}"
NOMBRE="${NOMBRE:-relieve}"
CONTRASENA="${CONTRASENA-relieve}"

# --- tipo de uso ------------------------------------------------------------

if [[ -z "$USO" ]]; then
    echo
    echo "¿Cómo se usará la aplicación en este equipo?"
    echo "  1) Personal      — un solo equipo. Los datos se guardan en un"
    echo "                     archivo local (SQLite); no necesita servidor."
    echo "  2) Institucional — aula o red. Los datos se guardan en un"
    echo "                     servidor MariaDB compartido."
    ACTUAL=1
    [[ "$MOTOR_ANTERIOR" == "mariadb" ]] && ACTUAL=2
    [[ -n "$MOTOR_ANTERIOR" ]] && echo "Intro conserva el tipo de uso actual ($ACTUAL)."
    read -rp "Elija 1 o 2 [$ACTUAL]: " respuesta
    case "${respuesta:-$ACTUAL}" in
        2) USO="institucional" ;;
        *) USO="personal" ;;
    esac
fi

case "$USO" in
    personal|institucional) ;;
    *) echo "Tipo de uso no válido: $USO (personal o institucional)" >&2; exit 1 ;;
esac

if [[ "$USO" == "institucional" && "$INTERACTIVO" == 1 ]]; then
    echo
    echo "Datos de conexión al servidor MariaDB (Intro acepta el valor entre corchetes):"
    read -rp "  Servidor [$HOST]: " r; HOST="${r:-$HOST}"
    read -rp "  Puerto [$PUERTO]: " r; PUERTO="${r:-$PUERTO}"
    read -rp "  Usuario [$USUARIO]: " r; USUARIO="${r:-$USUARIO}"
    AVISO_CONTRASENA="$CONTRASENA"
    [[ "$CONTRASENA_ANTERIOR" == 1 ]] && AVISO_CONTRASENA="la actual"
    read -rsp "  Contraseña [$AVISO_CONTRASENA]: " r; echo; CONTRASENA="${r:-$CONTRASENA}"
    read -rp "  Base de datos [$NOMBRE]: " r; NOMBRE="${r:-$NOMBRE}"
fi

# --- servidor de IA y licencia de IA --------------------------------------------

# Pone en URL_IA la dirección https:// del dominio dado; falla si no es válido.
# La que ya estaba instalada se acepta tal cual.
establecer_url_ia() {
    local dominio etiqueta='[A-Za-z0-9]([A-Za-z0-9-]*[A-Za-z0-9])?'
    dominio="$(echo "$1" | sed 's/^[[:space:]]*//; s/[[:space:]]*$//')"
    if [[ -z "$dominio" || "$dominio" == "$URL_ANTERIOR" ]]; then
        URL_IA="$dominio"
        return 0
    fi
    dominio="$(echo "$dominio" | sed -E 's|^[Hh][Tt][Tt][Pp][Ss]://||; s|/+$||')"
    [[ "$dominio" =~ ^$etiqueta(\.$etiqueta)+(:[0-9]{1,5})?(/[A-Za-z0-9._~/-]*)?$ ]] || return 1
    URL_IA="https://$dominio"
}

AVISO_DOMINIO="Dominio no válido. Escríbalo como ia.su-dominio.com o https://ia.su-dominio.com."
URL_ANTERIOR="$(anterior ia url)"
[[ "$LICENCIA_INDICADA" == 1 ]] || LICENCIA="$(anterior ia licencia)"

if [[ "$URL_IA_INDICADA" == 1 ]]; then
    establecer_url_ia "$URL_IA" || { echo "ERROR: --url-ia: $AVISO_DOMINIO" >&2; exit 1; }
elif [[ "$INTERACTIVO" == 0 ]]; then
    URL_IA="$URL_ANTERIOR"
else
    echo
    echo "Servidor de inteligencia artificial"
    if [[ -n "$URL_ANTERIOR" ]]; then
        echo "Pulse Intro para conservar el dominio actual, o escriba un guion (-) si no"
        echo "usará las funciones de IA."
    else
        echo "Déjelo en blanco si no usará las funciones de IA."
    fi
    while true; do
        read -rp "  Dominio (ejemplo: ia.su-dominio.com)${URL_ANTERIOR:+ [$URL_ANTERIOR]}: " r
        r="${r:-$URL_ANTERIOR}"
        [[ "$r" == "-" ]] && r=""
        establecer_url_ia "$r" && break
        echo "  $AVISO_DOMINIO"
    done
fi

# Sin dominio no hay IA y la licencia no hace falta.
if [[ "$INTERACTIVO" == 1 && "$LICENCIA_INDICADA" == 0 && -n "$URL_IA" ]]; then
    echo
    echo "Licencia de IA: la recibirá el primer profesor (o usuario autónomo) que"
    echo "inicie sesión sin licencia propia. Puede dejarla en blanco e introducirla"
    echo "después desde el menú Opciones."
    read -rp "  Licencia (REL-…)${LICENCIA:+ [$LICENCIA]}: " r; LICENCIA="${r:-$LICENCIA}"
fi
# Sin espacios y en mayúsculas, como la normaliza la aplicación.
LICENCIA="$(echo "$LICENCIA" | tr -d '[:space:]' | tr '[:lower:]' '[:upper:]')"

echo
echo "Instalando en: $PREFIJO (uso $USO)"

# --- programa -----------------------------------------------------------------

if [[ -z "$PROGRAMA" ]]; then
    if [[ -f "$AQUI/relieve" ]]; then
        PROGRAMA="$AQUI/relieve"
    else
        PROGRAMA="$RAIZ/target/release/relieve"
        if command -v cargo >/dev/null 2>&1; then
            echo "Compilando la aplicación (la primera vez tarda varios minutos)…"
            if ! (cd "$RAIZ" && cargo build --release --locked -p relieve); then
                echo "ERROR: no se pudo compilar. En Debian/Ubuntu instale antes:" >&2
                echo "  sudo apt install build-essential cmake pkg-config libclang-dev libgtk-3-dev" >&2
                exit 1
            fi
        fi
    fi
fi
if [[ ! -f "$PROGRAMA" ]]; then
    echo "ERROR: no se encontró el ejecutable de Relieve ni cargo para compilarlo." >&2
    echo "Indique uno ya compilado con --programa ARCHIVO." >&2
    exit 1
fi

mkdir -p "$PREFIJO" "$CARPETA_BIN" "$CARPETA_APPS"
# «install» sustituye el archivo aunque la aplicación esté abierta.
install -m 755 "$PROGRAMA" "$PREFIJO/relieve"
if [[ -n "$TEXTO_LICENCIA" ]]; then
    install -m 644 "$TEXTO_LICENCIA" "$PREFIJO/LICENSE"
fi
for documento in "$RAIZ/../docs/manual-de-usuario.html" "$AQUI/manual-de-usuario.html"; do
    if [[ -f "$documento" ]]; then
        install -m 644 "$documento" "$PREFIJO/manual.html"
    fi
done

# --- síntesis de voz ----------------------------------------------------------
# En Linux la voz sale por espeak-ng (o espeak). Sin él la aplicación arranca
# muda, lo que para un usuario ciego equivale a no arrancar.

if ! command -v espeak-ng >/dev/null 2>&1 && ! command -v espeak >/dev/null 2>&1; then
    INSTALADO=0
    if [[ "$(id -u)" == 0 && "$SIN_DEPENDENCIAS" == 0 ]]; then
        echo "Instalando espeak-ng (síntesis de voz)…"
        if command -v apt-get >/dev/null 2>&1; then
            apt-get install -y espeak-ng >/dev/null && INSTALADO=1
        elif command -v dnf >/dev/null 2>&1; then
            dnf install -y espeak-ng >/dev/null && INSTALADO=1
        elif command -v pacman >/dev/null 2>&1; then
            pacman -S --noconfirm espeak-ng >/dev/null && INSTALADO=1
        elif command -v zypper >/dev/null 2>&1; then
            zypper install -y espeak-ng >/dev/null && INSTALADO=1
        fi
    fi
    if [[ "$INSTALADO" == 0 ]]; then
        echo
        echo "AVISO: no se encontró espeak-ng. Sin él la aplicación NO TENDRÁ VOZ."
        echo "Instálelo con el gestor de paquetes de su distribución, por ejemplo:"
        echo "  sudo apt install espeak-ng      (Debian, Ubuntu)"
        echo "  sudo dnf install espeak-ng      (Fedora)"
        echo
    fi
fi

# --- configuración del motor de base de datos ---------------------------------

# La configuración anterior se conserva por si hay que recuperar algún dato.
[[ -f "$PREFIJO/config.ini" ]] && cp -p "$PREFIJO/config.ini" "$PREFIJO/config.ini.anterior"

if [[ "$USO" == "institucional" ]]; then
    cat > "$PREFIJO/config.ini" <<FIN
; Generado por el instalador de Relieve (uso institucional).
[base_de_datos]
motor = mariadb
host = $HOST
puerto = $PUERTO
usuario = $USUARIO
contrasena = $CONTRASENA
nombre = $NOMBRE
FIN
    # Lo leen todos los usuarios del equipo: la aplicación lo necesita para
    # conectar con el servidor. Con 600 (solo root) los demás usuarios no
    # podían leerlo y la aplicación caía en silencio a una base SQLite local.
    # Nota: cualquier usuario que ejecute la aplicación puede ver estas
    # credenciales; use en el servidor un usuario de MariaDB con permisos
    # limitados a esta base.
    chmod 644 "$PREFIJO/config.ini"
else
    cat > "$PREFIJO/config.ini" <<FIN
; Generado por el instalador de Relieve (uso personal).
[base_de_datos]
motor = sqlite
FIN
    if [[ -n "$RUTA_SQLITE" ]]; then
        echo "ruta = $RUTA_SQLITE" >> "$PREFIJO/config.ini"
    fi
fi

# --- servidor de IA y licencia -------------------------------------------------

{
    echo
    echo "; Funciones de inteligencia artificial (servidor de IA de Relieve)."
    echo "[ia]"
    if [[ -n "$URL_IA" ]]; then
        echo "url = $URL_IA"
    else
        echo "; url = https://ia.su-dominio.com (sin ella, las funciones de IA están desactivadas)"
    fi
    if [[ -n "$LICENCIA" ]]; then
        echo "licencia = $LICENCIA"
    else
        echo "; licencia = REL-… (o introdúzcala desde el menú Opciones)"
    fi
} >> "$PREFIJO/config.ini"

# --- prueba de conexión (solo institucional) -----------------------------------

if [[ "$USO" == "institucional" ]]; then
    echo "Comprobando la conexión con el servidor MariaDB…"
    if ! RELIEVE_BD_CONFIG="$PREFIJO/config.ini" "$PREFIJO/relieve" --comprobar-bd; then
        echo
        echo "AVISO: no se pudo conectar con el servidor. La instalación queda"
        echo "hecha; revise los datos en $PREFIJO/config.ini cuando el"
        echo "servidor esté disponible."
    fi
fi

# --- lanzador y entrada de menú ------------------------------------------------

ln -sfn "$PREFIJO/relieve" "$CARPETA_BIN/relieve"

cat > "$CARPETA_APPS/relieve.desktop" <<FIN
[Desktop Entry]
Type=Application
Name=Relieve
Comment=Mecanografía accesible en español
Exec="$CARPETA_BIN/relieve"
Terminal=false
Categories=Education;Accessibility;
FIN

if [[ -f "$PREFIJO/manual.html" ]]; then
    cat > "$CARPETA_APPS/relieve-manual.desktop" <<FIN
[Desktop Entry]
Type=Application
Name=Manual de Relieve
Comment=Manual de usuario de Relieve
Exec=xdg-open "$PREFIJO/manual.html"
Terminal=false
Categories=Education;Accessibility;
FIN
fi

echo
echo "Instalación terminada."
echo "  Programa:      $CARPETA_BIN/relieve"
echo "  Configuración: $PREFIJO/config.ini"
if [[ -f "$PREFIJO/manual.html" ]]; then
    echo "  Manual:        $PREFIJO/manual.html"
fi
if [[ "$USO" == "personal" ]]; then
    echo "  Datos:         ${RUTA_SQLITE:-~/.relieve/datos.db} (SQLite)"
else
    echo "  Datos:         servidor MariaDB $HOST:$PUERTO, base $NOMBRE"
fi
if [[ -z "$URL_IA" ]]; then
    echo "  Funciones IA:  desactivadas (sin dominio; puede añadirlo en config.ini)"
    exit 0
fi
echo "  Servidor IA:   $URL_IA"
if [[ -n "$LICENCIA" ]]; then
    echo "  Licencia IA:   configurada en config.ini"
else
    echo "  Licencia IA:   sin configurar (menú Opciones > Licencia de Relieve)"
fi
