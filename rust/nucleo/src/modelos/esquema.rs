//! Esquemas de ambos motores. Las bases de versiones anteriores se adaptan al
//! abrirlas.
//!
//! Las lecciones comunes (`creada_por` nulo) no se modifican: quien las cambia
//! o las quita las oculta para sí en `lecciones_ocultas` y, si las cambia,
//! recibe una copia propia con `origen_id`.

pub const ESQUEMA_SQLITE: &str = r#"
CREATE TABLE IF NOT EXISTS usuarios (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre TEXT NOT NULL UNIQUE,
    hash_contrasena TEXT NOT NULL,
    salt TEXT NOT NULL,
    tipo TEXT NOT NULL CHECK (tipo IN ('profesor','alumno','autonomo')),
    profesor_id INTEGER,
    ia_habilitada INTEGER NOT NULL DEFAULT 0,
    motivacion_ia INTEGER NOT NULL DEFAULT 0,
    dictado_detallado INTEGER NOT NULL DEFAULT 0,
    licencia TEXT,
    recuperacion TEXT,
    fecha_creacion TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY (profesor_id) REFERENCES usuarios(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS lecciones (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nivel INTEGER NOT NULL,
    nombre TEXT NOT NULL,
    contenido TEXT NOT NULL,
    descripcion TEXT,
    instrucciones TEXT,
    creada_por INTEGER REFERENCES usuarios(id) ON DELETE CASCADE,
    efimera INTEGER NOT NULL DEFAULT 0,
    origen_id INTEGER
);

CREATE TABLE IF NOT EXISTS lecciones_ocultas (
    usuario_id INTEGER NOT NULL,
    leccion_id INTEGER NOT NULL,
    PRIMARY KEY (usuario_id, leccion_id),
    FOREIGN KEY (usuario_id) REFERENCES usuarios(id) ON DELETE CASCADE,
    FOREIGN KEY (leccion_id) REFERENCES lecciones(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS configuracion_alumno (
    alumno_id INTEGER NOT NULL,
    leccion_id INTEGER NOT NULL,
    habilitada INTEGER NOT NULL DEFAULT 1,
    ppm_minimo INTEGER NOT NULL DEFAULT 15,
    precision_minima INTEGER NOT NULL DEFAULT 85,
    aprobaciones_requeridas INTEGER NOT NULL DEFAULT 1,
    intentos_max INTEGER NOT NULL DEFAULT 5,
    avance_automatico INTEGER NOT NULL DEFAULT 1,
    nivel_actual INTEGER NOT NULL DEFAULT 1,
    PRIMARY KEY (alumno_id, leccion_id),
    FOREIGN KEY (alumno_id) REFERENCES usuarios(id) ON DELETE CASCADE,
    FOREIGN KEY (leccion_id) REFERENCES lecciones(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS sesiones (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    usuario_id INTEGER NOT NULL,
    leccion_id INTEGER NOT NULL,
    fecha TEXT NOT NULL DEFAULT (datetime('now')),
    ppm REAL NOT NULL,
    precision_pct REAL NOT NULL,
    duracion_seg REAL NOT NULL,
    aprobada INTEGER NOT NULL,
    FOREIGN KEY (usuario_id) REFERENCES usuarios(id) ON DELETE CASCADE,
    FOREIGN KEY (leccion_id) REFERENCES lecciones(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS preferencias (
    clave TEXT PRIMARY KEY,
    valor TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS cache_ia (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    clave TEXT NOT NULL,
    texto TEXT NOT NULL,
    fecha TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_cache_ia_clave ON cache_ia(clave);

CREATE TABLE IF NOT EXISTS logros (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    usuario_id INTEGER NOT NULL,
    nombre_logro TEXT NOT NULL,
    descripcion TEXT,
    fecha_obtenido TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY (usuario_id) REFERENCES usuarios(id) ON DELETE CASCADE
);
"#;

pub const ESQUEMA_MARIADB: &str = r#"
CREATE TABLE IF NOT EXISTS usuarios (
    id INT AUTO_INCREMENT PRIMARY KEY,
    nombre VARCHAR(190) NOT NULL UNIQUE,
    hash_contrasena TEXT NOT NULL,
    salt TEXT NOT NULL,
    tipo VARCHAR(20) NOT NULL CHECK (tipo IN ('profesor','alumno','autonomo')),
    profesor_id INT NULL,
    ia_habilitada TINYINT(1) NOT NULL DEFAULT 0,
    motivacion_ia TINYINT(1) NOT NULL DEFAULT 0,
    dictado_detallado TINYINT(1) NOT NULL DEFAULT 0,
    licencia VARCHAR(64) NULL,
    recuperacion TEXT,
    fecha_creacion DATETIME(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    FOREIGN KEY (profesor_id) REFERENCES usuarios(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS lecciones (
    id INT AUTO_INCREMENT PRIMARY KEY,
    nivel INT NOT NULL,
    nombre VARCHAR(190) NOT NULL,
    contenido TEXT NOT NULL,
    descripcion TEXT,
    instrucciones TEXT,
    creada_por INT NULL,
    efimera TINYINT(1) NOT NULL DEFAULT 0,
    origen_id INT NULL,
    FOREIGN KEY (creada_por) REFERENCES usuarios(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS lecciones_ocultas (
    usuario_id INT NOT NULL,
    leccion_id INT NOT NULL,
    PRIMARY KEY (usuario_id, leccion_id),
    FOREIGN KEY (usuario_id) REFERENCES usuarios(id) ON DELETE CASCADE,
    FOREIGN KEY (leccion_id) REFERENCES lecciones(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS configuracion_alumno (
    alumno_id INT NOT NULL,
    leccion_id INT NOT NULL,
    habilitada TINYINT(1) NOT NULL DEFAULT 1,
    ppm_minimo INT NOT NULL DEFAULT 15,
    precision_minima INT NOT NULL DEFAULT 85,
    aprobaciones_requeridas INT NOT NULL DEFAULT 1,
    intentos_max INT NOT NULL DEFAULT 5,
    avance_automatico TINYINT(1) NOT NULL DEFAULT 1,
    nivel_actual INT NOT NULL DEFAULT 1,
    PRIMARY KEY (alumno_id, leccion_id),
    FOREIGN KEY (alumno_id) REFERENCES usuarios(id) ON DELETE CASCADE,
    FOREIGN KEY (leccion_id) REFERENCES lecciones(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS sesiones (
    id INT AUTO_INCREMENT PRIMARY KEY,
    usuario_id INT NOT NULL,
    leccion_id INT NOT NULL,
    fecha DATETIME(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    ppm DOUBLE NOT NULL,
    precision_pct DOUBLE NOT NULL,
    duracion_seg DOUBLE NOT NULL,
    aprobada TINYINT(1) NOT NULL,
    FOREIGN KEY (usuario_id) REFERENCES usuarios(id) ON DELETE CASCADE,
    FOREIGN KEY (leccion_id) REFERENCES lecciones(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS preferencias (
    clave VARCHAR(190) PRIMARY KEY,
    valor TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS cache_ia (
    id INT AUTO_INCREMENT PRIMARY KEY,
    clave VARCHAR(190) NOT NULL,
    texto TEXT NOT NULL,
    fecha DATETIME(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    INDEX idx_cache_ia_clave (clave)
);

CREATE TABLE IF NOT EXISTS logros (
    id INT AUTO_INCREMENT PRIMARY KEY,
    usuario_id INT NOT NULL,
    nombre_logro VARCHAR(190) NOT NULL,
    descripcion TEXT,
    fecha_obtenido DATETIME(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    FOREIGN KEY (usuario_id) REFERENCES usuarios(id) ON DELETE CASCADE
);
"#;

