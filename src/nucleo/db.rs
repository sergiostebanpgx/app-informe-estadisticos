//! Almacenamiento local (SQLite): configuración, períodos, novedades, versiones cerradas y auditoría.
//! El esquema y el archivo (`datos/estadisticos.db`) son los mismos de la versión anterior.

use std::path::Path;
use std::time::Duration;

use indexmap::IndexMap;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, Params, Row};
use serde_json::{Map, Value};

use super::errores::Resultado;
use super::json_py;

const ESQUEMA: &str = r#"
CREATE TABLE IF NOT EXISTS config (clave TEXT PRIMARY KEY, valor TEXT);

CREATE TABLE IF NOT EXISTS periodo (
    id INTEGER PRIMARY KEY,
    anio INTEGER NOT NULL,
    mes INTEGER NOT NULL CHECK (mes BETWEEN 1 AND 12),
    fecha_corte TEXT NOT NULL,
    estado TEXT NOT NULL DEFAULT 'borrador',       -- borrador | cerrado | importado
    version INTEGER NOT NULL DEFAULT 0,
    origen TEXT NOT NULL DEFAULT 'app',            -- app | importado
    creado TEXT NOT NULL,
    actualizado TEXT NOT NULL,
    UNIQUE (anio, mes)
);

-- Matriculados (columna C). valor NULL = se toma automáticamente del TOTAL del mes anterior.
CREATE TABLE IF NOT EXISTS matricula (
    periodo_id INTEGER NOT NULL REFERENCES periodo(id) ON DELETE CASCADE,
    curso TEXT NOT NULL,
    valor INTEGER,
    justificacion TEXT,
    auto INTEGER NOT NULL DEFAULT 0,               -- 1 = valor congelado al cerrar, venía del mes anterior
    simat INTEGER,
    syscolegios INTEGER,
    PRIMARY KEY (periodo_id, curso)
);

-- Cuadros cargados desde archivos F-COL-31 ya reportados (punto de partida del histórico)
CREATE TABLE IF NOT EXISTS conteo_importado (
    periodo_id INTEGER NOT NULL REFERENCES periodo(id) ON DELETE CASCADE,
    curso TEXT NOT NULL,
    c INTEGER, d INTEGER, e INTEGER, f INTEGER, g INTEGER, h INTEGER, i INTEGER, j INTEGER,
    PRIMARY KEY (periodo_id, curso)
);

CREATE TABLE IF NOT EXISTS novedad (
    id INTEGER PRIMARY KEY,
    periodo_id INTEGER NOT NULL REFERENCES periodo(id) ON DELETE CASCADE,
    tipo TEXT NOT NULL,          -- ingreso | retiro | desercion | cambio | repitente | pendiente | reprobado | extranjero
    fecha TEXT,
    codigo TEXT,
    curso TEXT,
    curso_destino TEXT,
    nombres TEXT,
    di TEXT,
    obs_lista TEXT,
    obs_detalle TEXT,
    alianza_colegio TEXT,
    nacionalidad TEXT,
    creado TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS ix_novedad_periodo ON novedad(periodo_id, tipo);

CREATE TABLE IF NOT EXISTS generacion (
    id INTEGER PRIMARY KEY,
    periodo_id INTEGER NOT NULL REFERENCES periodo(id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    fecha TEXT NOT NULL,
    archivo TEXT NOT NULL,
    pdf TEXT,
    sha256 TEXT NOT NULL,
    huella_datos TEXT NOT NULL,
    resultado TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS version_cerrada (
    id INTEGER PRIMARY KEY,
    periodo_id INTEGER NOT NULL REFERENCES periodo(id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    fecha_cierre TEXT NOT NULL,
    archivo TEXT,
    pdf TEXT,
    sha256 TEXT,
    snapshot TEXT NOT NULL,
    UNIQUE (periodo_id, version)
);

-- Listado general de estudiantes de Syscolegios cargado para un período (ADR-001)
CREATE TABLE IF NOT EXISTS listado (
    id INTEGER PRIMARY KEY,
    periodo_id INTEGER NOT NULL UNIQUE REFERENCES periodo(id) ON DELETE CASCADE,
    archivo TEXT,                -- copia del archivo original (ruta relativa a reportes/)
    nombre_original TEXT,
    hoja TEXT,
    fecha_generacion TEXT,       -- "GENERADO EL ..." del título del listado
    sha256 TEXT,
    total INTEGER NOT NULL,
    cargado TEXT NOT NULL,
    errores TEXT,                -- filas del listado que no se pudieron leer (JSON)
    columnas TEXT                -- columnas presentes en el archivo (JSON): edad, genero, estado…
);

CREATE TABLE IF NOT EXISTS listado_estudiante (
    listado_id INTEGER NOT NULL REFERENCES listado(id) ON DELETE CASCADE,
    curso TEXT NOT NULL,
    doc TEXT NOT NULL,
    apellidos TEXT,
    nombres TEXT,
    codigo TEXT,
    edad INTEGER,
    genero TEXT,                 -- F | M | (vacío)
    estado TEXT                  -- activo | pendiente (no legalizado) | retirado | otro
);
CREATE INDEX IF NOT EXISTS ix_listado_est ON listado_estudiante(listado_id, doc);

CREATE TABLE IF NOT EXISTS auditoria (
    id INTEGER PRIMARY KEY,
    fecha TEXT NOT NULL,
    periodo_id INTEGER,
    accion TEXT NOT NULL,
    detalle TEXT
);
"#;

pub const CONFIG_POR_DEFECTO: [(&str, &str); 9] = [
    ("colegio_nombre", "LAS MARGARITAS"),
    ("colegio_corto", "MARGARITAS"),
    ("rector_nombre", ""),
    ("rector_cargo", ""),
    ("secretaria_nombre", ""),
    ("secretaria_cargo", ""),
    ("oferta", "520"),
    ("colchon", "5"),
    ("maximo", "525"),
];

/// Configuración del colegio (clave → valor), en el orden en que la devuelve SQLite.
pub type Config = IndexMap<String, String>;

/// Fecha y hora local con segundos, formato ISO (datetime.now().isoformat(timespec="seconds")).
pub fn ahora() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// Una conexión a la base. Cada petición abre la suya (como la versión anterior); las sentencias
/// sueltas se confirman al ejecutarse y los bloques de varias van en una transacción.
pub struct Db {
    con: Connection,
}

impl Db {
    pub fn abrir(ruta: &Path) -> Resultado<Db> {
        let con = Connection::open(ruta)?;
        con.busy_timeout(Duration::from_secs(30))?;
        con.pragma_update(None, "foreign_keys", "ON")?;
        Ok(Db { con })
    }

    pub fn con(&self) -> &Connection {
        &self.con
    }

    /// Crea las tablas, aplica las migraciones de bases anteriores y la configuración por defecto.
    pub fn iniciar(&self) -> Resultado<()> {
        self.transaccion(|con| {
            con.execute_batch(ESQUEMA)?;
            for (tabla, columna, tipo) in [("listado", "columnas", "TEXT"), ("listado_estudiante", "estado", "TEXT")] {
                let mut st = con.prepare(&format!("PRAGMA table_info({tabla})"))?;
                let existe = st
                    .query_map([], |r| r.get::<_, String>(1))?
                    .collect::<Result<Vec<_>, _>>()?
                    .iter()
                    .any(|c| c == columna);
                if !existe {
                    con.execute(&format!("ALTER TABLE {tabla} ADD COLUMN {columna} {tipo}"), [])?;
                }
            }
            con.execute("UPDATE listado_estudiante SET estado='activo' WHERE estado IS NULL", [])?;
            for (k, v) in CONFIG_POR_DEFECTO {
                con.execute("INSERT OR IGNORE INTO config (clave, valor) VALUES (?, ?)", (k, v))?;
            }
            Ok(())
        })
    }

    /// Ejecuta `f` dentro de una transacción: confirma si termina bien y deshace si falla.
    pub fn transaccion<T>(&self, f: impl FnOnce(&Connection) -> Resultado<T>) -> Resultado<T> {
        let tx = self.con.unchecked_transaction()?;
        let r = f(&tx)?;
        tx.commit()?;
        Ok(r)
    }

    /// Ejecuta una sentencia y devuelve el último id insertado.
    pub fn ejecutar(&self, sql: &str, params: impl Params) -> Resultado<i64> {
        self.con.execute(sql, params)?;
        Ok(self.con.last_insert_rowid())
    }

    /// Filas como objetos JSON con las columnas en orden (dict(row)).
    pub fn filas_json(&self, sql: &str, params: impl Params) -> Resultado<Vec<Map<String, Value>>> {
        let mut st = self.con.prepare(sql)?;
        let nombres: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
        let mut filas = st.query(params)?;
        let mut out = Vec::new();
        while let Some(r) = filas.next()? {
            out.push(fila_a_json(r, &nombres)?);
        }
        Ok(out)
    }

    pub fn fila_json(&self, sql: &str, params: impl Params) -> Resultado<Option<Map<String, Value>>> {
        Ok(self.filas_json(sql, params)?.into_iter().next())
    }

    pub fn auditar(&self, accion: &str, periodo_id: Option<i64>, detalle: Option<&Value>) -> Resultado<()> {
        self.ejecutar(
            "INSERT INTO auditoria (fecha, periodo_id, accion, detalle) VALUES (?,?,?,?)",
            (ahora(), periodo_id, accion, detalle.map(|d| json_py::dumps(d, false))),
        )?;
        Ok(())
    }

    pub fn config(&self) -> Resultado<Config> {
        let mut st = self.con.prepare("SELECT clave, valor FROM config")?;
        let filas =
            st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default())))?;
        Ok(filas.collect::<Result<_, _>>()?)
    }

    /// Guarda solo las claves conocidas, recortadas (guardar_config).
    pub fn guardar_config(&self, datos: &Map<String, Value>) -> Resultado<()> {
        self.transaccion(|con| {
            for (k, v) in datos {
                if CONFIG_POR_DEFECTO.iter().any(|(c, _)| c == k) {
                    let valor = super::texto::recortar(&super::texto::str_py(v)).to_string();
                    con.execute("INSERT OR REPLACE INTO config (clave, valor) VALUES (?, ?)", (k, valor))?;
                }
            }
            Ok(())
        })?;
        self.auditar("config", None, Some(&Value::Object(datos.clone())))
    }
}

fn fila_a_json(r: &Row<'_>, nombres: &[String]) -> Resultado<Map<String, Value>> {
    let mut m = Map::with_capacity(nombres.len());
    for (i, n) in nombres.iter().enumerate() {
        let v = match r.get_ref(i)? {
            ValueRef::Null | ValueRef::Blob(_) => Value::Null,
            ValueRef::Integer(x) => Value::from(x),
            ValueRef::Real(x) => Value::from(x),
            ValueRef::Text(t) => Value::from(String::from_utf8_lossy(t).into_owned()),
        };
        m.insert(n.clone(), v);
    }
    Ok(m)
}
