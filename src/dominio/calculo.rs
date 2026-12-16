//! Cálculo del formato F-COL-31: consultas del período, cuadro estadístico y armado del detalle.
//!
//! Cada regla cita su fuente en el formato oficial (comentario, instrucción o fórmula) o una
//! decisión confirmada por el colegio (docs/FASES_1-4_Diagnostico_y_Propuesta.md, sección 10).

use std::collections::HashMap;

use chrono::Datelike;
use indexmap::IndexMap;
use rusqlite::{OptionalExtension, Row, params_from_iter};
use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

use super::formato::{self as F, Distribucion};
use crate::nucleo::texto::{capitalizar, normalizar, parse_fecha, recortar};
use crate::nucleo::{Db, Error, Resultado};

/// Tipos de novedad (clave → nombre en pantalla), en el orden de la interfaz.
pub const TIPOS: [(&str, &str); 8] = [
    ("ingreso", "Ingresos"),
    ("retiro", "Retiros"),
    ("desercion", "Desertores"),
    ("cambio", "Cambio grado / curso"),
    ("repitente", "Repitentes"),
    ("pendiente", "Antiguos pendientes por formalizar matrícula"),
    ("reprobado", "Reprobados"),
    ("extranjero", "Estudiantes extranjeros"),
];

pub fn nombre_tipo(tipo: &str) -> &'static str {
    TIPOS.iter().find(|(k, _)| *k == tipo).map_or("", |(_, n)| n)
}

pub fn es_tipo(tipo: &str) -> bool {
    TIPOS.iter().any(|(k, _)| *k == tipo)
}

/// Tipo de novedad → columna del cuadro.
pub fn columna_tipo(tipo: &str) -> Option<usize> {
    match tipo {
        "pendiente" => Some(1), // D
        "repitente" => Some(2), // E
        "ingreso" => Some(3),   // F
        "retiro" => Some(4),    // G
        "desercion" => Some(5), // H
        "reprobado" => Some(6), // I
        _ => None,
    }
}

pub const TIPOS_MENSUALES: [&str; 7] =
    ["ingreso", "retiro", "desercion", "cambio", "repitente", "reprobado", "pendiente"];

// ----------------------------------------------------------------- registros
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Periodo {
    pub id: i64,
    pub anio: i64,
    pub mes: i64,
    pub fecha_corte: String,
    pub estado: String,
    pub version: i64,
    pub origen: String,
    pub creado: String,
    pub actualizado: String,
}

impl Periodo {
    fn de_fila(r: &Row<'_>) -> rusqlite::Result<Periodo> {
        Ok(Periodo {
            id: r.get("id")?,
            anio: r.get("anio")?,
            mes: r.get("mes")?,
            fecha_corte: r.get("fecha_corte")?,
            estado: r.get("estado")?,
            version: r.get("version")?,
            origen: r.get("origen")?,
            creado: r.get("creado")?,
            actualizado: r.get("actualizado")?,
        })
    }

    /// «Enero 2026».
    pub fn etiqueta(&self) -> String {
        format!("{} {}", capitalizar(F::mes_nombre(self.mes)), self.anio)
    }

    /// El período con su etiqueta, como objeto JSON ({**p, "etiqueta": …}).
    pub fn con_etiqueta(&self) -> serde_json::Map<String, serde_json::Value> {
        let mut m = match serde_json::to_value(self) {
            Ok(serde_json::Value::Object(m)) => m,
            _ => serde_json::Map::new(),
        };
        m.insert("etiqueta".into(), self.etiqueta().into());
        m
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Novedad {
    pub id: i64,
    pub periodo_id: i64,
    pub tipo: String,
    pub fecha: Option<String>,
    pub codigo: Option<String>,
    pub curso: Option<String>,
    pub curso_destino: Option<String>,
    pub nombres: Option<String>,
    pub di: Option<String>,
    pub obs_lista: Option<String>,
    pub obs_detalle: Option<String>,
    pub alianza_colegio: Option<String>,
    pub nacionalidad: Option<String>,
    pub creado: String,
    /// Mes del período (solo en las consultas del año).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mes: Option<i64>,
}

impl Novedad {
    fn de_fila(r: &Row<'_>, con_mes: bool) -> rusqlite::Result<Novedad> {
        Ok(Novedad {
            id: r.get("id")?,
            periodo_id: r.get("periodo_id")?,
            tipo: r.get("tipo")?,
            fecha: r.get("fecha")?,
            codigo: r.get("codigo")?,
            curso: r.get("curso")?,
            curso_destino: r.get("curso_destino")?,
            nombres: r.get("nombres")?,
            di: r.get("di")?,
            obs_lista: r.get("obs_lista")?,
            obs_detalle: r.get("obs_detalle")?,
            alianza_colegio: r.get("alianza_colegio")?,
            nacionalidad: r.get("nacionalidad")?,
            creado: r.get("creado")?,
            mes: if con_mes { r.get("mes")? } else { None },
        })
    }
}

/// Texto «verdadero» (no vacío), como `if valor:` en la versión anterior.
pub fn hay(v: &Option<String>) -> bool {
    v.as_deref().is_some_and(|s| !s.is_empty())
}

// ----------------------------------------------------------------- consultas
pub fn periodo(db: &Db, pid: i64) -> Resultado<Periodo> {
    db.con()
        .query_row("SELECT * FROM periodo WHERE id=?", [pid], Periodo::de_fila)
        .optional()?
        .ok_or_else(|| Error::negocio(format!("Período {pid} no existe")))
}

pub fn periodo_por_mes(db: &Db, anio: i64, mes: i64) -> Resultado<Option<Periodo>> {
    Ok(db.con().query_row("SELECT * FROM periodo WHERE anio=? AND mes=?", [anio, mes], Periodo::de_fila).optional()?)
}

pub fn periodos(db: &Db, sql: &str, params: impl rusqlite::Params) -> Resultado<Vec<Periodo>> {
    let mut st = db.con().prepare(sql)?;
    let v = st.query_map(params, Periodo::de_fila)?.collect::<Result<_, _>>()?;
    Ok(v)
}

pub fn mes_anterior(anio: i64, mes: i64) -> (i64, i64) {
    if mes == 1 { (anio - 1, 12) } else { (anio, mes - 1) }
}

pub fn novedades(db: &Db, pid: i64, tipo: Option<&str>) -> Resultado<Vec<Novedad>> {
    let mut st;
    let filas = match tipo {
        Some(t) => {
            st = db.con().prepare("SELECT * FROM novedad WHERE periodo_id=? AND tipo=? ORDER BY id")?;
            st.query_map(rusqlite::params![pid, t], |r| Novedad::de_fila(r, false))?.collect::<Result<Vec<_>, _>>()?
        }
        None => {
            st = db.con().prepare("SELECT * FROM novedad WHERE periodo_id=? ORDER BY id")?;
            st.query_map([pid], |r| Novedad::de_fila(r, false))?.collect::<Result<Vec<_>, _>>()?
        }
    };
    Ok(filas)
}

pub fn novedades_anio(db: &Db, anio: i64, tipos: &[&str], hasta_mes: i64) -> Resultado<Vec<Novedad>> {
    let marcas = vec!["?"; tipos.len()].join(",");
    let sql = format!(
        "SELECT n.*, p.mes AS mes FROM novedad n JOIN periodo p ON p.id=n.periodo_id \
         WHERE p.anio=? AND p.mes<=? AND n.tipo IN ({marcas}) ORDER BY p.mes, n.id"
    );
    let mut params: Vec<rusqlite::types::Value> = vec![anio.into(), hasta_mes.into()];
    params.extend(tipos.iter().map(|t| rusqlite::types::Value::Text((*t).to_string())));
    let mut st = db.con().prepare(&sql)?;
    let v = st.query_map(params_from_iter(params), |r| Novedad::de_fila(r, true))?.collect::<Result<_, _>>()?;
    Ok(v)
}

// ----------------------------------------------------------------- cuadro
/// Columnas C a K en orden.
pub const COLS: [&str; 9] = ["C", "D", "E", "F", "G", "H", "I", "J", "K"];

/// Una fila del cuadro estadístico (un curso).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursoCuadro {
    /// Matriculados; None = pendiente (sin valor manual ni mes anterior).
    pub c: Option<i64>,
    /// D, E, F, G, H, I, J (índices 1 a 7 de COLS).
    pub resto: [i64; 7],
    pub k: i64,
    pub c_auto: Option<i64>,
    pub c_manual: Option<i64>,
    pub c_fuente: &'static str,
    pub justificacion: Option<String>,
    pub simat: Option<i64>,
    pub syscolegios: Option<i64>,
    pub k_mes_anterior: Option<i64>,
    importado: bool,
}

impl CursoCuadro {
    /// Valor de una columna (C a K); C vacío cuenta como 0.
    pub fn col(&self, col: &str) -> i64 {
        match col {
            "C" => self.c.unwrap_or(0),
            "K" => self.k,
            _ => COLS.iter().position(|c| *c == col).map_or(0, |i| self.resto[i - 1]),
        }
    }
    pub fn d(&self) -> i64 {
        self.resto[0]
    }
    pub fn e(&self) -> i64 {
        self.resto[1]
    }
    pub fn f(&self) -> i64 {
        self.resto[2]
    }
    pub fn g(&self) -> i64 {
        self.resto[3]
    }
    pub fn h(&self) -> i64 {
        self.resto[4]
    }
    pub fn j(&self) -> i64 {
        self.resto[6]
    }
}

impl Serialize for CursoCuadro {
    /// Mismas claves y orden que el dict de la versión anterior.
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut m = s.serialize_map(None)?;
        m.serialize_entry("C", &self.c)?;
        for (i, col) in COLS[1..8].iter().enumerate() {
            m.serialize_entry(col, &self.resto[i])?;
        }
        if self.importado {
            m.serialize_entry("C_auto", &self.c_auto)?;
            m.serialize_entry("C_fuente", self.c_fuente)?;
            m.serialize_entry("C_manual", &self.c_manual)?;
            m.serialize_entry("justificacion", &self.justificacion)?;
        } else {
            m.serialize_entry("C_auto", &self.c_auto)?;
            m.serialize_entry("C_manual", &self.c_manual)?;
            m.serialize_entry("justificacion", &self.justificacion)?;
            m.serialize_entry("simat", &self.simat)?;
            m.serialize_entry("syscolegios", &self.syscolegios)?;
            m.serialize_entry("K_mes_anterior", &self.k_mes_anterior)?;
            m.serialize_entry("C_fuente", self.c_fuente)?;
        }
        m.serialize_entry("K", &self.k)?;
        m.end()
    }
}

/// Totales del cuadro (fila 47): C a K.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totales(pub [i64; 9]);

impl Totales {
    pub fn col(&self, col: &str) -> i64 {
        COLS.iter().position(|c| *c == col).map_or(0, |i| self.0[i])
    }
    pub fn k(&self) -> i64 {
        self.0[8]
    }
    pub fn j(&self) -> i64 {
        self.0[7]
    }
}

impl Serialize for Totales {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut m = s.serialize_map(Some(9))?;
        for (i, col) in COLS.iter().enumerate() {
            m.serialize_entry(col, &self.0[i])?;
        }
        m.end()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Cuadro {
    pub periodo: Periodo,
    pub cursos: IndexMap<&'static str, CursoCuadro>,
    pub total: Totales,
}

/// Cuadros ya calculados (por id de período) durante una misma consulta sin escrituras.
pub type Memo = HashMap<i64, Cuadro>;

/// Calcula el cuadro estadístico del período.
pub fn cuadro(db: &Db, pid: i64) -> Resultado<Cuadro> {
    cuadro_memo(db, pid, &mut Memo::new())
}

pub fn cuadro_memo(db: &Db, pid: i64, memo: &mut Memo) -> Resultado<Cuadro> {
    if let Some(q) = memo.get(&pid) {
        return Ok(q.clone());
    }
    let p = periodo(db, pid)?;
    let mut cursos: IndexMap<&'static str, CursoCuadro> = F::CURSOS
        .iter()
        .map(|c| {
            (
                *c,
                CursoCuadro {
                    c: Some(0),
                    resto: [0; 7],
                    k: 0,
                    c_auto: None,
                    c_manual: None,
                    c_fuente: "",
                    justificacion: None,
                    simat: None,
                    syscolegios: None,
                    k_mes_anterior: None,
                    importado: false,
                },
            )
        })
        .collect();

    if p.origen == "importado" {
        let mut st = db.con().prepare("SELECT * FROM conteo_importado WHERE periodo_id=?")?;
        let filas = st.query_map([pid], |r| {
            let mut v = [0i64; 8];
            for (i, k) in ["c", "d", "e", "f", "g", "h", "i", "j"].iter().enumerate() {
                v[i] = r.get::<_, Option<i64>>(*k)?.unwrap_or(0);
            }
            Ok((r.get::<_, String>("curso")?, v))
        })?;
        for fila in filas {
            let (curso, v) = fila?;
            let c = cursos.get_mut(curso.as_str()).ok_or_else(|| Error::negocio(curso.clone()))?;
            c.c = Some(v[0]);
            c.resto.copy_from_slice(&v[1..]);
        }
        for c in cursos.values_mut() {
            c.importado = true;
            c.c_auto = None;
            c.c_fuente = "importado";
            c.c_manual = c.c;
            c.justificacion = None;
        }
    } else {
        // Columna C: Matriculados («Iniciales o corte mes anterior», comentario C5)
        let (aa, ma) = mes_anterior(p.anio, p.mes);
        let k_ant: Option<HashMap<&'static str, i64>> = match periodo_por_mes(db, aa, ma)? {
            Some(ant) => Some(cuadro_memo(db, ant.id, memo)?.cursos.iter().map(|(k, c)| (*k, c.k)).collect()),
            None => None,
        };
        struct Mat {
            valor: Option<i64>,
            justificacion: Option<String>,
            auto: bool,
            simat: Option<i64>,
            syscolegios: Option<i64>,
        }
        let mut st = db.con().prepare("SELECT * FROM matricula WHERE periodo_id=?")?;
        let mat: HashMap<String, Mat> = st
            .query_map([pid], |r| {
                Ok((
                    r.get::<_, String>("curso")?,
                    Mat {
                        valor: r.get("valor")?,
                        justificacion: r.get("justificacion")?,
                        auto: r.get::<_, Option<i64>>("auto")?.unwrap_or(0) != 0,
                        simat: r.get("simat")?,
                        syscolegios: r.get("syscolegios")?,
                    },
                ))
            })?
            .collect::<Result<_, _>>()?;
        for (curso, c) in cursos.iter_mut() {
            let m = mat.get(*curso);
            let auto = match &k_ant {
                Some(k) if p.mes != 1 => k.get(curso).copied(),
                _ => None,
            };
            let manual = m.and_then(|m| m.valor);
            c.c_auto = auto;
            c.c_manual = manual;
            c.justificacion = m.and_then(|m| m.justificacion.clone());
            c.simat = m.and_then(|m| m.simat);
            c.syscolegios = m.and_then(|m| m.syscolegios);
            c.k_mes_anterior = k_ant.as_ref().and_then(|k| k.get(curso).copied());
            if manual.is_some() {
                c.c = manual;
                c.c_fuente = if m.is_some_and(|m| m.auto) { "congelado" } else { "manual" };
            } else if auto.is_some() {
                c.c = auto;
                c.c_fuente = "mes anterior";
            } else {
                c.c = None;
                c.c_fuente = "pendiente";
            }
        }
        // Columnas D a J: se calculan desde el detalle de novedades
        for n in novedades(db, pid, None)? {
            let curso = n.curso.as_deref().unwrap_or("");
            if let Some(col) = columna_tipo(&n.tipo)
                && let Some(c) = cursos.get_mut(curso)
            {
                c.resto[col - 1] += 1;
            }
            if n.tipo == "cambio" {
                // Instructivo D17: salida del curso -1, ingreso al curso +1
                if let Some(c) = cursos.get_mut(curso) {
                    c.resto[6] -= 1;
                }
                if let Some(c) = cursos.get_mut(n.curso_destino.as_deref().unwrap_or("")) {
                    c.resto[6] += 1;
                }
            }
        }
    }

    let mut total = Totales::default();
    for c in cursos.values_mut() {
        // Fórmula oficial K = C + D + F - G - H + J (E e I no suman)
        c.k = c.c.unwrap_or(0) + c.d() + c.f() - c.g() - c.h() + c.j();
        total.0[0] += c.c.unwrap_or(0);
        for i in 0..7 {
            total.0[i + 1] += c.resto[i];
        }
        total.0[8] += c.k;
    }
    let res = Cuadro { periodo: p, cursos, total };
    memo.insert(pid, res.clone());
    Ok(res)
}

// ----------------------------------------------------------------- detalle
/// Una fila de una tabla de «Detalle novedades» (columnas B a H del formato).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FilaDetalle {
    pub id: i64,
    pub tipo: String,
    #[serde(rename = "B")]
    pub b: Option<String>,
    #[serde(rename = "C")]
    pub c: Option<String>,
    #[serde(rename = "D")]
    pub d: Option<String>,
    #[serde(rename = "E")]
    pub e: String,
    #[serde(rename = "F")]
    pub f: Option<String>,
    #[serde(rename = "G")]
    pub g: Option<String>,
    #[serde(rename = "H")]
    pub h: Option<String>,
}

fn fila(n: &Novedad, g: Option<String>, h: Option<String>) -> FilaDetalle {
    FilaDetalle {
        id: n.id,
        tipo: n.tipo.clone(),
        b: n.fecha.clone(),
        c: n.codigo.clone(),
        d: n.curso.clone(),
        e: recortar(n.nombres.as_deref().unwrap_or("")).to_string(),
        f: n.di.clone(),
        g,
        h,
    }
}

/// Instructivo A108: por curso (Jd01 … 1103) y dentro de cada curso alfabético por apellidos.
fn ordenar(mut filas: Vec<FilaDetalle>) -> Vec<FilaDetalle> {
    filas.sort_by_cached_key(|f| (f.d.as_deref().and_then(F::orden_curso).unwrap_or(999), normalizar(Some(&f.e))));
    filas
}

pub type Tablas = IndexMap<&'static str, Vec<FilaDetalle>>;

/// Filas que se escriben en cada tabla de «Detalle novedades», ya ordenadas.
pub fn filas_detalle(db: &Db, pid: i64) -> Resultado<Tablas> {
    let p = periodo(db, pid)?;
    let mut tablas: Tablas = F::TABLAS.iter().map(|t| (t.clave, Vec::new())).collect();
    let agregar = |clave: &str, f: FilaDetalle, tablas: &mut Tablas| {
        if let Some(v) = tablas.get_mut(clave) {
            v.push(f);
        }
    };
    for n in novedades(db, pid, None)? {
        match n.tipo.as_str() {
            "ingreso" | "retiro" | "desercion" | "repitente" | "pendiente" => {
                let f = fila(&n, n.obs_lista.clone(), n.obs_detalle.clone());
                agregar(&n.tipo.clone(), f, &mut tablas);
            }
            "cambio" => {
                // Decisión del colegio: Curso = origen; el destino va en Observación
                let g = format!("Sale de {} e ingresa a {}", texto_py(&n.curso), texto_py(&n.curso_destino));
                agregar("cambio", fila(&n, Some(g), n.obs_detalle.clone()), &mut tablas);
            }
            _ => {}
        }
    }

    if p.mes == 12 {
        // Decisión del colegio: los consolidados solo se diligencian en diciembre
        let anio = p.anio;
        let mut fecha_retiro: HashMap<String, Option<String>> = HashMap::new();
        for r in novedades_anio(db, anio, &["retiro", "desercion"], 12)? {
            fecha_retiro.entry(normalizar(r.di.as_deref())).or_insert(r.fecha);
        }
        for n in novedades_anio(db, anio, &["desercion"], 12)? {
            agregar("cons_desercion", fila(&n, n.obs_lista.clone(), n.obs_detalle.clone()), &mut tablas);
        }
        for n in novedades_anio(db, anio, &["retiro"], 12)? {
            agregar("cons_retiro", fila(&n, n.obs_lista.clone(), n.obs_detalle.clone()), &mut tablas);
        }
        for n in novedades_anio(db, anio, &["reprobado"], 12)? {
            // Instructivo D82: si se retiró entre noviembre y diciembre se relaciona la fecha de retiro
            let mut h = n.obs_detalle.clone();
            let fr = fecha_retiro.get(&normalizar(n.di.as_deref())).cloned().flatten();
            if let Some(d) = parse_fecha(fr.as_deref())
                && matches!(d.month(), 11 | 12)
            {
                let previo = match &h {
                    Some(x) if !x.is_empty() => format!("{x}. "),
                    _ => String::new(),
                };
                h = Some(format!("{previo}Fecha de retiro: {}", F::fecha_texto(d)));
            }
            agregar("cons_reprobado", fila(&n, n.obs_lista.clone(), h), &mut tablas);
        }
        for n in novedades_anio(db, anio, &["ingreso", "retiro"], 12)? {
            if hay(&n.alianza_colegio) {
                let ali = texto_py(&n.alianza_colegio);
                let g = if n.tipo == "ingreso" {
                    format!("Viene del colegio Alianza {ali}")
                } else {
                    format!("Se trasladó al colegio Alianza {ali}")
                };
                agregar("cons_alianza", fila(&n, Some(g), n.obs_detalle.clone()), &mut tablas);
            }
        }
        let mut vistos = std::collections::HashSet::new();
        for n in novedades_anio(db, anio, &["extranjero", "ingreso"], 12)? {
            if !hay(&n.nacionalidad) {
                continue;
            }
            let clave = normalizar(n.di.as_deref());
            if !vistos.insert(clave.clone()) {
                continue;
            }
            let estado = if fecha_retiro.contains_key(&clave) { "Retirado" } else { "Activo" };
            agregar("cons_extranjero", fila(&n, n.nacionalidad.clone(), Some(estado.into())), &mut tablas);
        }
    }
    Ok(tablas.into_iter().map(|(k, v)| (k, ordenar(v))).collect())
}

/// `f"{valor}"` de un texto opcional (None se escribe «None», como en la versión anterior).
pub fn texto_py(v: &Option<String>) -> String {
    v.clone().unwrap_or_else(|| "None".into())
}

pub fn distribucion(tablas: &Tablas) -> Distribucion {
    let filas: Vec<(&str, i64)> = tablas.iter().map(|(k, v)| (*k, v.len() as i64)).collect();
    Distribucion::nueva(&filas)
}
