//! Conciliación con el listado de Syscolegios y datos de las hojas de soporte (ADR-001).
//!
//! Compara el listado del período con el cuadro, las novedades registradas y el listado del mes anterior.
//! Toda diferencia es una ADVERTENCIA (nunca se corrige sola).

use std::collections::{BTreeMap, HashMap, HashSet};

use indexmap::{IndexMap, IndexSet};
use rusqlite::OptionalExtension;
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::calculo::{self as C, Novedad, hay, nombre_tipo};
use super::formato as F;
use super::mensajes::{ADVERTENCIA, Item, Ref, item};
use crate::nucleo::texto::{capitalizar, normalizar};
use crate::nucleo::{Db, Resultado};

pub const GRADOS: [&str; 13] = [
    "Jardín",
    "Transición",
    "Primero",
    "Segundo",
    "Tercero",
    "Cuarto",
    "Quinto",
    "Sexto",
    "Séptimo",
    "Octavo",
    "Noveno",
    "Décimo",
    "Undécimo",
];
/// Columnas de edad del soporte que usa el colegio.
pub const EDAD_MIN: i64 = 4;
pub const EDAD_MAX: i64 = 20;

/// 0 = Jardín, 1 = Transición, 2 = Primero … 12 = Undécimo.
pub fn grado(curso: &str) -> i64 {
    if curso.starts_with("Jd") {
        return 0;
    }
    if curso.starts_with("Tr") {
        return 1;
    }
    let n = curso.len().saturating_sub(2);
    curso.get(..n).and_then(|s| s.parse::<i64>().ok()).map_or(0, |g| g + 1)
}

pub fn nombre_grado(curso: &str) -> &'static str {
    GRADOS[grado(curso).clamp(0, 12) as usize]
}

/// Un estudiante del listado de Syscolegios.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Estudiante {
    pub curso: String,
    pub doc: String,
    pub apellidos: Option<String>,
    pub nombres: Option<String>,
    pub codigo: Option<String>,
    pub edad: Option<i64>,
    pub genero: Option<String>,
    pub estado: String,
}

/// Listado cargado para un período, con los estudiantes separados por estado.
#[derive(Debug, Clone)]
pub struct Listado {
    pub id: i64,
    pub archivo: Option<String>,
    pub nombre_original: Option<String>,
    pub hoja: Option<String>,
    pub fecha_generacion: Option<String>,
    pub total: i64,
    pub cargado: String,
    pub errores: Option<String>,
    pub columnas: Option<String>,
    pub todos: Vec<Estudiante>,
    /// Vigentes = activos + no legalizados (antiguos pendientes por formalizar, que también suman al
    /// TOTAL del cuadro en la columna D). Los retirados y otros estados no se cuentan.
    pub estudiantes: Vec<Estudiante>,
    pub retirados: Vec<Estudiante>,
    pub lista_columnas: Vec<String>,
}

pub fn listado_de(db: &Db, pid: i64) -> Resultado<Option<Listado>> {
    let meta = db
        .con()
        .query_row(
            "SELECT id, archivo, nombre_original, hoja, fecha_generacion, total, cargado, errores, columnas \
             FROM listado WHERE periodo_id=?",
            [pid],
            |r| {
                Ok(Listado {
                    id: r.get(0)?,
                    archivo: r.get(1)?,
                    nombre_original: r.get(2)?,
                    hoja: r.get(3)?,
                    fecha_generacion: r.get(4)?,
                    total: r.get(5)?,
                    cargado: r.get(6)?,
                    errores: r.get(7)?,
                    columnas: r.get(8)?,
                    todos: Vec::new(),
                    estudiantes: Vec::new(),
                    retirados: Vec::new(),
                    lista_columnas: Vec::new(),
                })
            },
        )
        .optional()?;
    let Some(mut meta) = meta else { return Ok(None) };
    let mut st = db.con().prepare(
        "SELECT curso, doc, apellidos, nombres, codigo, edad, genero, COALESCE(estado, 'activo') AS estado \
         FROM listado_estudiante WHERE listado_id=? ORDER BY rowid",
    )?;
    meta.todos = st
        .query_map([meta.id], |r| {
            Ok(Estudiante {
                curso: r.get(0)?,
                doc: r.get(1)?,
                apellidos: r.get(2)?,
                nombres: r.get(3)?,
                codigo: r.get(4)?,
                edad: r.get(5)?,
                genero: r.get(6)?,
                estado: r.get(7)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let vigente = |e: &Estudiante| matches!(e.estado.as_str(), "activo" | "pendiente");
    meta.estudiantes = meta.todos.iter().filter(|e| vigente(e)).cloned().collect();
    meta.retirados = meta.todos.iter().filter(|e| !vigente(e)).cloned().collect();
    let cols: Option<Vec<String>> = serde_json::from_str(meta.columnas.as_deref().unwrap_or("null")).unwrap_or(None);
    meta.lista_columnas = cols.unwrap_or_else(|| ["codigo", "edad", "genero", "nombres"].map(String::from).to_vec());
    Ok(Some(meta))
}

// ----------------------------------------------------------------- conciliación
pub fn nombre_completo(e: &Estudiante) -> String {
    [e.apellidos.as_deref(), e.nombres.as_deref()]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn mismo_codigo(a: &str, b: &str) -> bool {
    let n = |s: &str| {
        let t = s.trim_start_matches('0');
        if t.is_empty() { "0".to_string() } else { t.to_string() }
    };
    n(a) == n(b)
}

/// Estudiante sugerido para registrar como novedad (con su curso del mes anterior si aplica).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Sugerido {
    #[serde(flatten)]
    pub est: Estudiante,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub curso_anterior: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PorCurso {
    pub curso: &'static str,
    pub syscolegios: i64,
    pub cuadro: Option<i64>,
    pub diferencia: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Conciliacion {
    pub listado: Option<Map<String, Value>>,
    pub anterior: Option<Map<String, Value>>,
    pub por_curso: Vec<PorCurso>,
    pub sugerencias: IndexMap<&'static str, Vec<Sugerido>>,
    pub advertencias: Vec<Item>,
    pub graduados: i64,
}

fn contar<'a>(it: impl Iterator<Item = &'a str>) -> IndexMap<String, i64> {
    let mut m = IndexMap::new();
    for k in it {
        *m.entry(k.to_string()).or_insert(0) += 1;
    }
    m
}

/// Compara el listado del período con el cuadro, las novedades y el listado del mes anterior.
pub fn conciliar(db: &Db, pid: i64) -> Resultado<Conciliacion> {
    let p = C::periodo(db, pid)?;
    let mut res = Conciliacion {
        listado: None,
        anterior: None,
        por_curso: Vec::new(),
        sugerencias: IndexMap::new(),
        advertencias: Vec::new(),
        graduados: 0,
    };
    let Some(lst) = listado_de(db, pid)? else { return Ok(res) };
    let (aa, ma) = C::mes_anterior(p.anio, p.mes);
    let ant_p = C::periodo_por_mes(db, aa, ma)?;
    let ant = match &ant_p {
        Some(a) => listado_de(db, a.id)?,
        None => None,
    };
    let estados = contar(lst.todos.iter().map(|e| e.estado.as_str()));
    let mut l = Map::new();
    l.insert("archivo".into(), json!(lst.archivo));
    l.insert("nombre_original".into(), json!(lst.nombre_original));
    l.insert("fecha_generacion".into(), json!(lst.fecha_generacion));
    l.insert("total".into(), json!(lst.total));
    l.insert("cargado".into(), json!(lst.cargado));
    l.insert("filas".into(), json!(lst.todos.len()));
    l.insert("activos".into(), json!(estados.get("activo").copied().unwrap_or(0)));
    l.insert("pendientes".into(), json!(estados.get("pendiente").copied().unwrap_or(0)));
    l.insert("excluidos".into(), json!(lst.retirados.len()));
    l.insert("columnas".into(), json!(lst.lista_columnas));
    l.insert("estados_excluidos".into(), json!(contar(lst.retirados.iter().map(|e| e.estado.as_str()))));
    res.listado = Some(l);
    let etiqueta_ant = ant_p.as_ref().map(C::Periodo::etiqueta).unwrap_or_default();
    if let Some(a) = &ant {
        let mut m = Map::new();
        m.insert("periodo".into(), json!(etiqueta_ant));
        m.insert("fecha_generacion".into(), json!(a.fecha_generacion));
        m.insert("total".into(), json!(a.total));
        res.anterior = Some(m);
    }

    let (est, det) = (F::HOJA_EST, F::HOJA_DET);
    let adv = &mut res.advertencias;
    let ref_sys = || Ref::vista("syscolegios").fin();

    let mut cur: IndexMap<String, Estudiante> = IndexMap::new();
    for e in &lst.estudiantes {
        cur.insert(normalizar(Some(&e.doc)), e.clone());
    }
    let conteo = contar(lst.estudiantes.iter().map(|e| e.curso.as_str()));

    // V31: calidad del propio listado
    let errores_lectura: Vec<String> = serde_json::from_str(lst.errores.as_deref().unwrap_or("[]")).unwrap_or_default();
    if !errores_lectura.is_empty() {
        let muestra = errores_lectura.iter().take(3).cloned().collect::<Vec<_>>().join("; ");
        adv.push(item(
            ADVERTENCIA,
            "V31",
            "Syscolegios",
            "-",
            "Filas del listado no leídas",
            errores_lectura.len().to_string(),
            format!(
                "Algunas filas del listado no se pudieron leer: {muestra}{}",
                if errores_lectura.len() > 3 { "…" } else { "" }
            ),
            "Corrija esas filas en Syscolegios (curso o documento) y vuelva a cargar el listado.",
            ref_sys(),
        ));
    }
    let tiene = |c: &str| lst.lista_columnas.iter().any(|x| x == c);
    let faltan_cols: Vec<&str> = ["edad", "genero"].into_iter().filter(|c| !tiene(c)).collect();
    if !faltan_cols.is_empty() {
        let nombres: Vec<&str> = faltan_cols.iter().map(|c| if *c == "edad" { "edad" } else { "género" }).collect();
        adv.push(item(
            ADVERTENCIA,
            "V31",
            "Syscolegios",
            "-",
            "Edad y género",
            "no vienen en el archivo",
            format!(
                "El archivo cargado ({}) no trae {}: no se pueden generar las hojas de soporte de Género y Edad.",
                C::texto_py(&lst.nombre_original),
                nombres.join(" ni ")
            ),
            "Cargue también el «Listado general de estudiantes» del mismo mes (con Edad y Género); la herramienta lo combina automáticamente con este archivo.",
            ref_sys(),
        ));
    }
    let sin_genero: Vec<&Estudiante> =
        if tiene("genero") { lst.estudiantes.iter().filter(|e| !hay(&e.genero)).collect() } else { Vec::new() };
    let sin_edad: Vec<&Estudiante> =
        if tiene("edad") { lst.estudiantes.iter().filter(|e| e.edad.is_none()).collect() } else { Vec::new() };
    for (faltan, campo) in [(&sin_genero, "género"), (&sin_edad, "edad")] {
        if let Some(primero) = faltan.first() {
            adv.push(item(
                ADVERTENCIA,
                "V31",
                "Syscolegios",
                "-",
                format!("Estudiantes sin {campo}"),
                faltan.len().to_string(),
                format!(
                    "{} estudiante(s) no tienen {campo} en Syscolegios (ej.: {}); no se cuentan en la hoja de soporte de {campo}.",
                    faltan.len(),
                    nombre_completo(primero)
                ),
                format!("Complete el {campo} en Syscolegios y vuelva a cargar el listado."),
                ref_sys(),
            ));
        }
    }

    // V27: TOTAL por curso del cuadro = estudiantes del curso en Syscolegios
    let q = C::cuadro(db, pid)?;
    for curso in F::CURSOS {
        let c = &q.cursos[curso];
        let k = c.c.map(|_| c.k);
        let n = conteo.get(curso).copied().unwrap_or(0);
        if k.is_some_and(|k| k != 0) || n != 0 {
            res.por_curso.push(PorCurso { curso, syscolegios: n, cuadro: k, diferencia: k.map(|k| k - n) });
        }
        if let Some(k) = k
            && k != n
        {
            let pend = lst.estudiantes.iter().filter(|e| e.curso == curso && e.estado == "pendiente").count() as i64;
            let detalle =
                if pend != 0 { format!(" ({} activos + {pend} no legalizados)", n - pend) } else { String::new() };
            let generado = match &lst.fecha_generacion {
                Some(f) if !f.is_empty() => format!("generado {f}"),
                _ => "sin fecha de generación".into(),
            };
            adv.push(item(
                ADVERTENCIA,
                "V27",
                est,
                format!("K{}", F::fila_curso(curso)),
                format!("TOTAL {curso}"),
                k.to_string(),
                format!(
                    "Syscolegios tiene {n} estudiante(s) vigentes en {curso}{detalle} y el cuadro {k} (listado {generado})."
                ),
                "Revise matriculados y novedades del curso hasta que coincidan, o confirme que el listado se descargó en la fecha de corte.",
                Ref::vista("syscolegios").curso(curso).fin(),
            ));
        }
    }
    if q.total.k() != lst.total && q.cursos.values().all(|c| c.c.is_some()) {
        adv.push(item(
            ADVERTENCIA,
            "V27",
            est,
            "K47",
            "TOTAL general",
            q.total.k().to_string(),
            format!("El total del cuadro ({}) no coincide con Syscolegios ({}).", q.total.k(), lst.total),
            "Corrija las diferencias por curso.",
            ref_sys(),
        ));
    }

    // Novedades registradas: tipo → documento → novedad (la última de cada documento)
    let mut nov: IndexMap<String, IndexMap<String, Novedad>> = IndexMap::new();
    for n in C::novedades(db, pid, None)? {
        if hay(&n.di) {
            let doc = normalizar(n.di.as_deref());
            nov.entry(n.tipo.clone()).or_default().insert(doc, n);
        }
    }
    let vacio: IndexMap<String, Novedad> = IndexMap::new();
    let de = |t: &str| nov.get(t).unwrap_or(&vacio);
    let reg = |tipos: &[&str]| -> HashSet<String> { tipos.iter().flat_map(|t| de(t).keys().cloned()).collect() };
    let ref_nov = |tipo: &str, id: i64| Ref::vista("novedades").tipo(tipo).id(id).fin();

    // V31: datos de las novedades frente a Syscolegios (curso, nombre, código)
    for (tipo, por_doc) in &nov {
        for (doc, n) in por_doc {
            let Some(e) = cur.get(doc) else { continue };
            let esperado = if tipo == "cambio" { &n.curso_destino } else { &n.curso };
            if matches!(tipo.as_str(), "ingreso" | "repitente" | "cambio" | "extranjero")
                && let Some(esp) = esperado.as_deref().filter(|s| !s.is_empty())
                && esp != e.curso
            {
                adv.push(item(
                    ADVERTENCIA,
                    "V31",
                    det,
                    "-",
                    format!("{}: Curso", nombre_tipo(tipo)),
                    esp,
                    format!("En Syscolegios {} está en el curso {}.", C::texto_py(&n.nombres), e.curso),
                    "Corrija el curso del registro.",
                    ref_nov(tipo, n.id),
                ));
            }
            if hay(&n.nombres) && normalizar(n.nombres.as_deref()) != normalizar(Some(&nombre_completo(e))) {
                adv.push(item(
                    ADVERTENCIA,
                    "V31",
                    det,
                    "-",
                    format!("{}: Apellidos y nombres", nombre_tipo(tipo)),
                    n.nombres.clone().unwrap_or_default(),
                    format!("En Syscolegios el documento {} es «{}».", e.doc, nombre_completo(e)),
                    "Verifique el nombre o el documento.",
                    ref_nov(tipo, n.id),
                ));
            }
            if let (Some(cn), Some(ce)) = (n.codigo.as_deref(), e.codigo.as_deref())
                && !cn.is_empty()
                && !ce.is_empty()
                && !mismo_codigo(cn, ce)
            {
                adv.push(item(
                    ADVERTENCIA,
                    "V31",
                    det,
                    "-",
                    format!("{}: Código", nombre_tipo(tipo)),
                    cn,
                    format!("En Syscolegios el código de {} es {ce}.", nombre_completo(e)),
                    "Corrija el código.",
                    ref_nov(tipo, n.id),
                ));
            }
        }
    }

    // Ingresos registrados que no cuadran con Syscolegios
    let docs_ant: HashSet<String> =
        ant.as_ref().map(|a| a.estudiantes.iter().map(|x| normalizar(Some(&x.doc))).collect()).unwrap_or_default();
    for (doc, n) in de("ingreso") {
        let nombres = n.nombres.clone().unwrap_or_default();
        if !cur.contains_key(doc) {
            adv.push(item(
                ADVERTENCIA,
                "V28",
                det,
                "-",
                "Ingreso",
                nombres,
                "El ingreso registrado no aparece en el listado de Syscolegios.",
                "Verifique el documento o si la matrícula está activa en Syscolegios.",
                ref_nov("ingreso", n.id),
            ));
        } else if ant.is_some() && docs_ant.contains(doc) {
            adv.push(item(
                ADVERTENCIA,
                "V28",
                det,
                "-",
                "Ingreso",
                nombres,
                format!("El estudiante ya estaba en el listado de {etiqueta_ant}: no es un ingreso nuevo."),
                "Revise si corresponde a otro tipo de novedad.",
                ref_nov("ingreso", n.id),
            ));
        }
    }
    // Retiros/deserciones registrados de estudiantes que siguen activos
    for tipo in ["retiro", "desercion"] {
        for (doc, n) in de(tipo) {
            if let Some(e) = cur.get(doc) {
                adv.push(item(
                    ADVERTENCIA,
                    "V29",
                    det,
                    "-",
                    nombre_tipo(tipo),
                    n.nombres.clone().unwrap_or_default(),
                    format!(
                        "Registrado como {} pero sigue activo en Syscolegios ({}).",
                        nombre_tipo(tipo).to_lowercase(),
                        e.curso
                    ),
                    "Retírelo en Syscolegios o corrija el registro.",
                    ref_nov(tipo, n.id),
                ));
            }
        }
    }

    // Antiguos pendientes por formalizar matrícula: «No legalizado» en Syscolegios ↔ columna D del cuadro
    let mut sug: IndexMap<&'static str, Vec<Sugerido>> =
        ["ingreso", "retiro", "cambio", "repitente", "pendiente"].into_iter().map(|t| (t, Vec::new())).collect();
    let orden = |e: &Estudiante| F::orden_curso(&e.curso).unwrap_or(usize::MAX);
    let mut ordenados: Vec<(&String, &Estudiante)> = cur.iter().collect();
    ordenados.sort_by_cached_key(|(_, e)| (orden(e), nombre_completo(e)));
    let reg_pend = reg(&["pendiente"]);
    for (doc, e) in &ordenados {
        if e.estado == "pendiente" && !reg_pend.contains(*doc) {
            empujar(&mut sug, "pendiente", (*e).clone(), None);
            adv.push(item(
                ADVERTENCIA,
                "V30",
                det,
                "-",
                "Antiguo pendiente sin registrar",
                format!("{} ({})", nombre_completo(e), e.curso),
                "Figura como «No legalizado» en Syscolegios: es un antiguo pendiente por formalizar matrícula (columna D).",
                "Regístrelo desde la pestaña Syscolegios → Sugerencias y no lo cuente en matriculados (C).",
                ref_sys(),
            ));
        }
    }
    for (doc, n) in de("pendiente") {
        if cur.get(doc).is_some_and(|e| e.estado == "activo") {
            adv.push(item(
                ADVERTENCIA,
                "V30",
                det,
                "-",
                "Antiguo pendiente",
                n.nombres.clone().unwrap_or_default(),
                "Está registrado como antiguo pendiente, pero en Syscolegios ya figura como Activo (formalizó la matrícula).",
                "Quítelo de antiguos pendientes y cuéntelo en matriculados.",
                ref_nov("pendiente", n.id),
            ));
        }
    }
    let mut retirados_actual: HashMap<String, &Estudiante> = HashMap::new();
    for e in &lst.retirados {
        retirados_actual.insert(normalizar(Some(&e.doc)), e);
    }

    // Comparación con el mes anterior: sugerencias y novedades no registradas
    if let Some(ant) = &ant {
        let mut prev: IndexMap<String, Estudiante> = IndexMap::new();
        for e in &ant.estudiantes {
            prev.insert(normalizar(Some(&e.doc)), e.clone());
        }
        let actual = &cur;
        let enero = p.mes == 1;
        let por_curso_nombre = |e: &Estudiante| (orden(e), nombre_completo(e));

        let mut nuevos: Vec<&String> = actual.keys().filter(|d| !prev.contains_key(*d)).collect();
        nuevos.sort_by_cached_key(|d| por_curso_nombre(&actual[*d]));
        let reg_ing = reg(&["ingreso"]);
        for doc in nuevos {
            if !reg_ing.contains(doc) {
                let e = &actual[doc];
                empujar(&mut sug, "ingreso", e.clone(), None);
                adv.push(item(
                    ADVERTENCIA,
                    "V28",
                    det,
                    "-",
                    "Ingreso sin registrar",
                    format!("{} ({})", nombre_completo(e), e.curso),
                    "El estudiante es nuevo en Syscolegios respecto al mes anterior y no tiene ingreso registrado.",
                    "Regístrelo desde la pestaña Syscolegios → Sugerencias.",
                    ref_sys(),
                ));
            }
        }
        let mut salidas: Vec<&String> = prev.keys().filter(|d| !actual.contains_key(*d)).collect();
        salidas.sort_by_cached_key(|d| por_curso_nombre(&prev[*d]));
        let tipos_salida: &[&str] =
            if enero { &["retiro", "desercion", "pendiente"] } else { &["retiro", "desercion"] };
        let reg_sal = reg(tipos_salida);
        for doc in salidas {
            let e = &prev[doc];
            if enero && grado(&e.curso) == 12 {
                res.graduados += 1; // Undécimo de diciembre: graduados
                continue;
            }
            if !reg_sal.contains(doc) {
                empujar(&mut sug, "retiro", e.clone(), None);
                let r = retirados_actual.get(doc);
                let estado_txt =
                    r.map(|r| format!(" En Syscolegios figura como «{}».", capitalizar(&r.estado))).unwrap_or_default();
                let nota = if r.is_some() {
                    " Si el retiro ocurrió después de descargar el listado del mes anterior, ya se reportó ese mes."
                } else {
                    ""
                };
                let falta = if enero {
                    "retiro, deserción ni antiguo pendiente registrado."
                } else {
                    "retiro ni deserción registrados."
                };
                adv.push(item(
                    ADVERTENCIA,
                    "V29",
                    det,
                    "-",
                    "Salida sin registrar",
                    format!("{} ({})", nombre_completo(e), e.curso),
                    format!(
                        "El estudiante estaba vigente en el listado de {etiqueta_ant} y este mes no; no tiene {falta}{estado_txt}{nota}"
                    ),
                    "Regístrelo desde la pestaña Syscolegios → Sugerencias (o verifique Syscolegios).",
                    ref_sys(),
                ));
            }
        }
        let mut comunes: Vec<&String> = actual.keys().filter(|d| prev.contains_key(*d)).collect();
        comunes.sort_by_key(|d| orden(&actual[*d]));
        let reg_rep = reg(&["repitente"]);
        for doc in comunes {
            let (a, e) = (&prev[doc], &actual[doc]);
            if enero {
                let salto = grado(&e.curso) - grado(&a.curso);
                if salto == 0 && !reg_rep.contains(doc) {
                    empujar(&mut sug, "repitente", e.clone(), Some(a.curso.clone()));
                    adv.push(item(
                        ADVERTENCIA,
                        "V30",
                        det,
                        "-",
                        "Repitente sin registrar",
                        format!("{} ({})", nombre_completo(e), e.curso),
                        format!("En diciembre estaba en {} y en enero sigue en el mismo grado.", a.curso),
                        "Regístrelo como repitente desde la pestaña Syscolegios → Sugerencias.",
                        ref_sys(),
                    ));
                } else if salto != 0 && salto != 1 {
                    adv.push(item(
                        ADVERTENCIA,
                        "V30",
                        det,
                        "-",
                        "Grado inusual",
                        format!("{}: {} → {}", nombre_completo(e), a.curso, e.curso),
                        "El cambio de grado entre diciembre y enero no es la promoción normal.",
                        "Verifique el curso en Syscolegios (o regístrelo como cambio de grado).",
                        ref_sys(),
                    ));
                }
            } else if a.curso != e.curso {
                match de("cambio").get(doc) {
                    None => {
                        empujar(&mut sug, "cambio", e.clone(), Some(a.curso.clone()));
                        adv.push(item(
                            ADVERTENCIA,
                            "V30",
                            det,
                            "-",
                            "Cambio de curso sin registrar",
                            format!("{}: {} → {}", nombre_completo(e), a.curso, e.curso),
                            "El estudiante cambió de curso en Syscolegios y no tiene el cambio registrado.",
                            "Regístrelo desde la pestaña Syscolegios → Sugerencias.",
                            ref_sys(),
                        ));
                    }
                    Some(n) if n.curso.as_deref() != Some(a.curso.as_str()) => {
                        adv.push(item(
                            ADVERTENCIA,
                            "V30",
                            det,
                            "-",
                            "Cambio de curso: origen",
                            n.curso.clone().unwrap_or_default(),
                            format!("Según Syscolegios sale de {}.", a.curso),
                            "Corrija el curso de origen.",
                            ref_nov("cambio", n.id),
                        ));
                    }
                    Some(_) => {}
                }
            }
        }
        if enero {
            for (doc, n) in de("repitente") {
                if let (Some(pv), Some(ac)) = (prev.get(doc), actual.get(doc))
                    && grado(&ac.curso) != grado(&pv.curso)
                {
                    adv.push(item(
                        ADVERTENCIA,
                        "V30",
                        det,
                        "-",
                        "Repitente",
                        n.nombres.clone().unwrap_or_default(),
                        format!("En Syscolegios pasó de {} a {} (fue promovido).", pv.curso, ac.curso),
                        "Verifique si realmente repite el grado.",
                        ref_nov("repitente", n.id),
                    ));
                }
            }
        }
    }
    res.sugerencias = sug;
    Ok(res)
}

fn empujar(
    sug: &mut IndexMap<&'static str, Vec<Sugerido>>,
    tipo: &str,
    est: Estudiante,
    curso_anterior: Option<String>,
) {
    if let Some(v) = sug.get_mut(tipo) {
        v.push(Sugerido { est, curso_anterior });
    }
}

/// Advertencias de conciliación para la validación general (V27–V32).
pub fn advertencias(db: &Db, pid: i64) -> Resultado<Vec<Item>> {
    let p = C::periodo(db, pid)?;
    if p.origen == "importado" {
        return Ok(Vec::new());
    }
    let hay_listado =
        db.con().query_row("SELECT 1 FROM listado WHERE periodo_id=?", [pid], |_| Ok(())).optional()?.is_some();
    if !hay_listado {
        return Ok(vec![item(
            ADVERTENCIA,
            "V32",
            "Syscolegios",
            "-",
            "Listado de Syscolegios",
            "(no cargado)",
            "Sin el listado del mes no se concilia con Syscolegios ni se generan las hojas de soporte (Conteo, Género y Edad).",
            "Cargue el listado general de estudiantes en la pestaña Syscolegios.",
            Ref::vista("syscolegios").fin(),
        )]);
    }
    Ok(conciliar(db, pid)?.advertencias)
}

// ----------------------------------------------------------------- soportes
/// Datos de las hojas de soporte (Conteo, Género y Edad) desde el listado del período.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DatosSoporte {
    pub fecha_generacion: Option<String>,
    pub total: i64,
    /// (curso, activos, no legalizados): el total del curso es la suma, igual que el TOTAL del cuadro.
    pub conteo: Vec<(String, i64, i64)>,
    pub con_pendientes: bool,
    /// Si el archivo no trae género o edad, esas hojas no se generan (se advierte en la conciliación).
    pub genero: Option<Vec<(String, i64, i64)>>,
    pub edades: Vec<i64>,
    pub edad: Option<Vec<(String, Vec<i64>)>>,
    pub sin_genero: i64,
    pub sin_edad: i64,
}

pub fn datos_soporte(db: &Db, pid: i64) -> Resultado<Option<DatosSoporte>> {
    let Some(lst) = listado_de(db, pid)? else { return Ok(None) };
    let est = &lst.estudiantes;
    let conteo = contar(est.iter().map(|e| e.curso.as_str()));
    let pendientes = contar(est.iter().filter(|e| e.estado == "pendiente").map(|e| e.curso.as_str()));
    let con_genero = lst.lista_columnas.iter().any(|c| c == "genero");
    let con_edad = lst.lista_columnas.iter().any(|c| c == "edad");
    let mut por_grado: BTreeMap<i64, [i64; 3]> = BTreeMap::new(); // F, M, sin género
    let mut edades: BTreeMap<i64, IndexMap<i64, i64>> = BTreeMap::new();
    let mut presentes: IndexSet<i64> = IndexSet::new();
    for e in est {
        let g = grado(&e.curso);
        let slot = match e.genero.as_deref() {
            Some("F") => 0,
            Some("M") => 1,
            _ => 2,
        };
        por_grado.entry(g).or_insert([0; 3])[slot] += 1;
        if let Some(x) = e.edad {
            *edades.entry(g).or_default().entry(x).or_insert(0) += 1;
            presentes.insert(x);
        }
    }
    let emin = presentes.iter().copied().chain([EDAD_MIN]).min().unwrap_or(EDAD_MIN);
    let emax = presentes.iter().copied().chain([EDAD_MAX]).max().unwrap_or(EDAD_MAX);
    let sin_genero = por_grado.values().map(|v| v[2]).sum();
    let sin_edad = est.iter().filter(|e| e.edad.is_none()).count() as i64;
    let pend = |c: &str| pendientes.get(c).copied().unwrap_or(0);
    let rango: Vec<i64> = (emin..=emax).collect();
    Ok(Some(DatosSoporte {
        fecha_generacion: lst.fecha_generacion.clone(),
        total: est.len() as i64,
        conteo: F::CURSOS
            .iter()
            .filter_map(|c| conteo.get(*c).filter(|n| **n != 0).map(|n| ((*c).to_string(), n - pend(c), pend(c))))
            .collect(),
        con_pendientes: pendientes.values().sum::<i64>() > 0,
        genero: con_genero.then(|| {
            (0..GRADOS.len() as i64)
                .map(|g| {
                    let v = por_grado.get(&g).copied().unwrap_or([0; 3]);
                    (GRADOS[g as usize].to_string(), v[0], v[1])
                })
                .collect()
        }),
        edad: con_edad.then(|| {
            (0..GRADOS.len() as i64)
                .map(|g| {
                    let c = edades.get(&g);
                    (
                        GRADOS[g as usize].to_string(),
                        rango.iter().map(|x| c.and_then(|c| c.get(x)).copied().unwrap_or(0)).collect(),
                    )
                })
                .collect()
        }),
        edades: rango,
        sin_genero,
        sin_edad,
    }))
}
