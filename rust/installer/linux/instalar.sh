#!/usr/bin/env bash
# Instalador de Relieve para Linux.
#
# Pregunta el tipo de uso y configura el motor de base de datos:
#   - Personal:      SQLite (archivo local, sin servidor).
#   - Institucional: MariaDB (pide los datos de conexión del servidor).
#
# Uso interactivo:      ./instalar.sh
# Uso desatendido:      ./instalar.sh --uso personal
#                       ./instalar.sh --uso institucional --host 10.0.0.5 \
#                           --usuario casimiro --contrasena clave --nombre casimiro
# Licencia de IA:       --licencia CAS-...   licencia por defecto: la recibe el primer profesor
#                                            o autónomo que entre sin licencia (opcional)
#                       --url-ia URL         servidor de IA (solo si se indica otro)
# Otros:                --prefijo DIR        carpeta de instalación
#                       --programa ARCHIVO   ejecutable ya compilado
#                       --sin-dependencias   no instalar paquetes del sistema
#
# Usa el ejecutable «relieve» que acompañe al instalador o el ya compilado en
# target/release; si no hay ninguno, lo compila con cargo.
set -euo pipefail

USO=""
PREFIJO=""
HOST="127.0.0.1"
PUERTO="3306"
USUARIO="casimiro"
CONTRASENA="casimiro"
NOMBRE="casimiro"
LICENCIA=""
URL_IA=""
PROGRAMA=""
SIN_DEPENDENCIAS=0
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
        --licencia) LICENCIA="$2"; shift 2 ;;
        --url-ia) URL_IA="$2"; shift 2 ;;
        --programa) PROGRAMA="$2"; shift 2 ;;
        --sin-dependencias) SIN_DEPENDENCIAS=1; shift ;;
        --ayuda|-h) grep '^#' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "Opción desconocida: $1 (use --ayuda)" >&2; exit 1 ;;
    esac
done

AQUI="$(cd "$(dirname "$0")" && pwd)"
RAIZ="$(cd "$AQUI/../.." && pwd)"

echo "=============================================="
echo " Instalador de Relieve"
echo "=============================================="

# --- tipo de uso ------------------------------------------------------------

if [[ -z "$USO" ]]; then
    echo
    echo "¿Cómo se usará la aplicación en este equipo?"
    echo "  1) Personal      — un solo equipo. Los datos se guardan en un"
    echo "                     archivo local (SQLite); no necesita servidor."
    echo "  2) Institucional — aula o red. Los datos se guardan en un"
    echo "                     servidor MariaDB compartido."
    read -rp "Elija 1 o 2 [1]: " respuesta
    case "${respuesta:-1}" in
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
    read -rsp "  Contraseña [$CONTRASENA]: " r; echo; CONTRASENA="${r:-$CONTRASENA}"
    read -rp "  Base de datos [$NOMBRE]: " r; NOMBRE="${r:-$NOMBRE}"
fi

if [[ "$INTERACTIVO" == 1 && -z "$LICENCIA" ]]; then
    echo
    echo "Licencia de Relieve: la recibirá el primer profesor (o usuario autónomo)"
    echo "que inicie sesión sin licencia propia; activa las funciones de IA."
    echo "Puede dejarla en blanco e introducirla después desde el menú Opciones."
    read -rp "  Licencia (CAS-…): " LICENCIA
fi
# Sin espacios y en mayúsculas, como la normaliza la aplicación.
LICENCIA="$(echo "$LICENCIA" | tr -d '[:space:]' | tr '[:lower:]' '[:upper:]')"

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
for documento in "$RAIZ/../LICENSE" "$AQUI/LICENSE"; do
    [[ -f "$documento" ]] && install -m 644 "$documento" "$PREFIJO/LICENSE"
done
# Restos de la versión en Python instalada en la misma carpeta.
if [[ -f "$PREFIJO/main.py" && -f "$PREFIJO/src/views/main_frame.py" ]]; then
    rm -rf "$PREFIJO/src" "$PREFIJO/venv" "$PREFIJO/main.py" "$PREFIJO/requirements.txt" "$PREFIJO/README.md"
fi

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
fi

# --- servidor de IA y licencia -------------------------------------------------

{
    echo
    echo "; Funciones de inteligencia artificial (servidor de IA de Relieve)."
    echo "[ia]"
    if [[ -n "$URL_IA" ]]; then
        echo "url = $URL_IA"
    else
        echo "; url = https://servidor-de-ia (solo si se indica otro servidor)"
    fi
    if [[ -n "$LICENCIA" ]]; then
        echo "licencia = $LICENCIA"
    else
        echo "; licencia = CAS-… (o introdúzcala desde el menú Opciones)"
    fi
} >> "$PREFIJO/config.ini"

# --- prueba de conexión (solo institucional) -----------------------------------

if [[ "$USO" == "institucional" ]]; then
    echo "Comprobando la conexión con el servidor MariaDB…"
    if ! CASIMIRO_BD_CONFIG="$PREFIJO/config.ini" "$PREFIJO/relieve" --comprobar-bd; then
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

echo
echo "Instalación terminada."
if [[ -e "$CARPETA_BIN/casimiro" || -L "$CARPETA_BIN/casimiro" ]]; then
    echo "  Casimiro, la versión anterior, sigue instalada y comparte los mismos datos."
fi
echo "  Programa:      $CARPETA_BIN/relieve"
echo "  Configuración: $PREFIJO/config.ini"
if [[ "$USO" == "personal" ]]; then
    echo "  Datos:         ~/.casimiro/datos.db (SQLite)"
else
    echo "  Datos:         servidor MariaDB $HOST:$PUERTO, base $NOMBRE"
fi
if [[ -n "$LICENCIA" ]]; then
    echo "  Licencia IA:   configurada en config.ini"
else
    echo "  Licencia IA:   sin configurar (menú Opciones > Licencia de Relieve)"
fi
