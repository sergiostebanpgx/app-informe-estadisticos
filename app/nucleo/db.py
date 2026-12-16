"""Almacenamiento local (SQLite): configuración, períodos, novedades, versiones cerradas y auditoría."""
from __future__ import annotations

import datetime as dt
import json
import sqlite3
from contextlib import contextmanager

from .rutas import DB_PATH

ESQUEMA = """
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
"""

CONFIG_POR_DEFECTO = {
    "colegio_nombre": "LAS MARGARITAS",
    "colegio_corto": "MARGARITAS",
    "rector_nombre": "",
    "rector_cargo": "",
    "secretaria_nombre": "",
    "secretaria_cargo": "",
    "oferta": "520",
    "colchon": "5",
    "maximo": "525",
}


def ahora() -> str:
    return dt.datetime.now().isoformat(timespec="seconds")


@contextmanager
def conexion():
    con = sqlite3.connect(DB_PATH, timeout=30)
    con.row_factory = sqlite3.Row
    con.execute("PRAGMA foreign_keys = ON")
    try:
        yield con
        con.commit()
    except Exception:
        con.rollback()
        raise
    finally:
        con.close()


def iniciar():
    with conexion() as con:
        con.executescript(ESQUEMA)
        # Migraciones de bases creadas con versiones anteriores
        for tabla, columna, tipo in (("listado", "columnas", "TEXT"), ("listado_estudiante", "estado", "TEXT")):
            if columna not in {r[1] for r in con.execute(f"PRAGMA table_info({tabla})")}:
                con.execute(f"ALTER TABLE {tabla} ADD COLUMN {columna} {tipo}")
        con.execute("UPDATE listado_estudiante SET estado='activo' WHERE estado IS NULL")
        for k, v in CONFIG_POR_DEFECTO.items():
            con.execute("INSERT OR IGNORE INTO config (clave, valor) VALUES (?, ?)", (k, v))


def filas(sql, params=()) -> list[dict]:
    with conexion() as con:
        return [dict(r) for r in con.execute(sql, params)]


def fila(sql, params=()) -> dict | None:
    r = filas(sql, params)
    return r[0] if r else None


def ejecutar(sql, params=()) -> int:
    with conexion() as con:
        cur = con.execute(sql, params)
        return cur.lastrowid


def auditar(accion: str, periodo_id: int | None = None, detalle=None):
    ejecutar("INSERT INTO auditoria (fecha, periodo_id, accion, detalle) VALUES (?,?,?,?)",
             (ahora(), periodo_id, accion, json.dumps(detalle, ensure_ascii=False) if detalle is not None else None))


def config() -> dict:
    return {r["clave"]: r["valor"] for r in filas("SELECT clave, valor FROM config")}


def guardar_config(datos: dict):
    with conexion() as con:
        for k, v in datos.items():
            if k in CONFIG_POR_DEFECTO:
                con.execute("INSERT OR REPLACE INTO config (clave, valor) VALUES (?, ?)", (k, str(v).strip()))
    auditar("config", detalle=datos)
