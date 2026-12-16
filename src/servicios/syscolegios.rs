//! Casos de uso del listado de Syscolegios: cargarlo, registrar las novedades sugeridas y calcular
//! los matriculados de enero (ADR-001).

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;

use indexmap::IndexMap;
use serde_json::{Map, Value, json};

use super::novedades::guardar_novedad;
use super::periodos::guardar_matriculas;
use super::{Ctx, Json};
use crate::dominio::calculo::{self as R};
use crate::dominio::conciliacion::{self as CO, nombre_completo};
use crate::dominio::formato as F;
use crate::excel::listado::leer_listado;
use crate::excel::plantilla::sha256;
use crate::nucleo::db::ahora;
use crate::nucleo::texto::normalizar;
use crate::nucleo::{Error, json_py};

fn contar<'a>(it: impl Iterator<Item = &'a str>) -> IndexMap<String, i64> {
    let mut m = IndexMap::new();
    for k in it {
        *m.entry(k.to_string()).or_insert(0) += 1;
    }
    m
}

pub fn guardar_listado(ctx: &Ctx<'_>, pid: i64, ruta: &Path, nombre_original: &str) -> Json {
    let db = ctx.db;
    let p = R::periodo(db, pid)?;
    if p.estado != "borrador" && p.estado != "importado" {
        return Err(Error::negocio(
            "La versión está enviada o cerrada: el listado ya no se puede cambiar. Si hay ajustes, ábralos primero.",
        ));
    }
    let mut datos = leer_listado(ruta)?;
    let mut columnas: BTreeSet<String> = datos.columnas.iter().cloned().collect();

    // Syscolegios tiene dos exportaciones que se complementan: el «Reporte mensual de matrículas» (hoja BD)
    // trae el Estado pero no edad ni género, y el «Listado general de estudiantes» trae edad y género pero
    // no el estado. Si ya hay un listado del mismo mes, se completa lo que falte por documento.
    let mut complementados = 0;
    if let Some(anterior) = CO::listado_de(db, pid)? {
        let mut previos: HashMap<String, &CO::Estudiante> = HashMap::new();
        for e in &anterior.estudiantes {
            previos.insert(normalizar(Some(&e.doc)), e);
        }
        let mut cols_ant: BTreeSet<String> =
            serde_json::from_str::<Vec<String>>(anterior.columnas.as_deref().unwrap_or("[]"))
                .unwrap_or_default()
                .into_iter()
                .collect();
        if cols_ant.is_empty() {
            cols_ant = ["edad", "genero"].iter().map(|s| (*s).to_string()).collect();
        }
        for e in &mut datos.estudiantes {
            let Some(a) = previos.get(&normalizar(Some(&e.doc))) else { continue };
            let mut cambio = false;
            if !columnas.contains("edad") && cols_ant.contains("edad") && a.edad.is_some() {
                e.edad = a.edad;
                cambio = true;
            }
            if !columnas.contains("genero")
                && cols_ant.contains("genero")
                && let Some(g) = a.genero.as_ref().filter(|g| !g.is_empty())
            {
                e.genero = g.clone();
                cambio = true;
            }
            if !columnas.contains("estado") && cols_ant.contains("estado") && !a.estado.is_empty() {
                e.estado = a.estado.clone();
                cambio = true;
            }
            complementados += i64::from(cambio);
        }
        if complementados > 0 {
            for c in ["edad", "genero", "estado"] {
                if cols_ant.contains(c) {
                    columnas.insert(c.to_string());
                }
            }
        }
    }

    let estados = contar(datos.estudiantes.iter().map(|e| e.estado.as_str()));
    let vigentes = estados.get("activo").copied().unwrap_or(0) + estados.get("pendiente").copied().unwrap_or(0);
    let carpeta = ctx
        .rutas
        .reportes_dir
        .join(p.anio.to_string())
        .join(format!("{:02}_{}", p.mes, F::mes_nombre(p.mes)))
        .join("soportes");
    fs::create_dir_all(&carpeta)?;
    let marca = datos
        .fecha_generacion
        .clone()
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d %H%M%S").to_string())
        .replace(':', "")
        .replace(' ', "_");
    let sufijo = Path::new(nombre_original)
        .extension()
        .filter(|e| !e.is_empty())
        .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
        .unwrap_or_else(|| ".xlsx".into());
    let copia = carpeta.join(format!("LISTADO_SYSCOLEGIOS_{marca}{sufijo}"));
    let mismo = match (ruta.canonicalize(), copia.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if !mismo {
        fs::copy(ruta, &copia)?;
    }
    let copia_rel = ctx.rutas.relativa_a_reportes(&copia)?;
    let hash = sha256(&copia)?;
    let columnas_v: Vec<String> = columnas.iter().cloned().collect();
    db.transaccion(|con| {
        con.execute("DELETE FROM listado WHERE periodo_id=?", [pid])?;
        con.execute(
            "INSERT INTO listado (periodo_id, archivo, nombre_original, hoja, fecha_generacion, sha256, total, \
             cargado, errores, columnas) VALUES (?,?,?,?,?,?,?,?,?,?)",
            (
                pid,
                &copia_rel,
                nombre_original,
                &datos.hoja,
                &datos.fecha_generacion,
                &hash,
                vigentes,
                ahora(),
                json_py::dumps(&json!(datos.errores), false),
                json_py::dumps(&json!(columnas_v), false),
            ),
        )?;
        let lid = con.last_insert_rowid();
        let mut st = con.prepare(
            "INSERT INTO listado_estudiante (listado_id, curso, doc, apellidos, nombres, codigo, edad, genero, estado) \
             VALUES (?,?,?,?,?,?,?,?,?)",
        )?;
        for e in &datos.estudiantes {
            st.execute((lid, &e.curso, &e.doc, &e.apellidos, &e.nombres, &e.codigo, e.edad, &e.genero, &e.estado))?;
        }
        Ok(())
    })?;
    db.auditar(
        "listado",
        Some(pid),
        Some(&json!({
            "archivo": nombre_original, "filas": datos.estudiantes.len(), "vigentes": vigentes,
            "estados": estados, "errores": datos.errores.len(), "complementados": complementados,
        })),
    )?;
    Ok(json!({
        "total": vigentes, "filas": datos.estudiantes.len(), "estados": estados,
        "fecha_generacion": datos.fecha_generacion, "hoja": datos.hoja, "errores": datos.errores,
        "columnas": columnas_v, "complementados": complementados,
    }))
}

// ----------------------------------------------------------------- acciones
/// Crea las novedades sugeridas con los datos de Syscolegios (fecha y motivo se completan después).
pub fn registrar_sugerencias(ctx: &Ctx<'_>, pid: i64, tipo: &Value, docs: &[Value]) -> Json {
    let c = CO::conciliar(ctx.db, pid)?;
    let tipo_txt = tipo.as_str().unwrap_or("");
    let mut por_doc: HashMap<String, &CO::Sugerido> = HashMap::new();
    if let Some(lista) = c.sugerencias.get(tipo_txt) {
        for e in lista {
            por_doc.insert(normalizar(Some(&e.est.doc)), e);
        }
    }
    let mut creados = 0;
    for d in docs {
        let Some(s) = d.as_str().and_then(|d| por_doc.get(&normalizar(Some(d)))) else { continue };
        let e = &s.est;
        let mut datos = Map::new();
        let poner = |m: &mut Map<String, Value>, k: &str, v: Value| {
            m.insert(k.to_string(), v);
        };
        poner(&mut datos, "tipo", json!(tipo_txt));
        match tipo_txt {
            "ingreso" | "retiro" => poner(&mut datos, "curso", json!(e.curso)),
            "cambio" => {
                poner(&mut datos, "curso", json!(s.curso_anterior));
                poner(&mut datos, "curso_destino", json!(e.curso));
            }
            "repitente" => {
                poner(&mut datos, "curso", json!(e.curso));
                poner(&mut datos, "obs_lista", json!("Estudiante antiguo"));
                poner(
                    &mut datos,
                    "obs_detalle",
                    json!(format!("En {} el año anterior", s.curso_anterior.clone().unwrap_or_else(|| "None".into()))),
                );
            }
            "pendiente" => {
                poner(&mut datos, "curso", json!(e.curso));
                poner(&mut datos, "obs_lista", json!("No legalizado en Syscolegios"));
            }
            otro => return Err(Error::negocio(format!("Tipo de sugerencia inválido: {otro}"))),
        }
        poner(&mut datos, "codigo", json!(e.codigo));
        poner(&mut datos, "nombres", json!(nombre_completo(e)));
        poner(&mut datos, "di", json!(e.doc));
        guardar_novedad(ctx, pid, &datos, None)?;
        creados += 1;
    }
    Ok(json!({"creados": creados}))
}

/// Enero: matriculados iniciales tales que el TOTAL de cada curso coincida con Syscolegios.
/// C = estudiantes en Syscolegios − D − F + G + H − J (según las novedades ya registradas).
pub fn matriculados_desde_listado(ctx: &Ctx<'_>, pid: i64) -> Json {
    let db = ctx.db;
    let p = R::periodo(db, pid)?;
    let lst =
        CO::listado_de(db, pid)?.ok_or_else(|| Error::negocio("Primero cargue el listado de Syscolegios del mes."))?;
    let conteo = contar(lst.estudiantes.iter().map(|e| e.curso.as_str()));
    let q = R::cuadro(db, pid)?;
    let mut datos = Vec::new();
    let mut negativos = Vec::new();
    for curso in F::CURSOS {
        let c = &q.cursos[curso];
        let n = conteo.get(curso).copied().unwrap_or(0);
        let mut valor = n - c.d() - c.f() + c.g() + c.h() - c.j();
        if valor < 0 {
            negativos.push(curso);
            valor = 0;
        }
        datos.push(json!({
            "curso": curso, "valor": valor,
            "justificacion": if p.mes == 1 { Value::Null } else { json!("Calculado desde el listado de Syscolegios") },
            "simat": c.simat, "syscolegios": n,
        }));
    }
    guardar_matriculas(ctx, pid, &datos)?;
    Ok(json!({"cursos": datos.len(), "negativos": negativos}))
}
