//! Casos de uso de las novedades por estudiante (registrar, editar, pegar desde Excel, buscar).

use indexmap::IndexMap;
use serde_json::{Map, Value, json};

use super::periodos::{CAMPOS_NOVEDAD, editable};
use super::{Ctx, Json};
use crate::dominio::calculo::{self as R};
use crate::nucleo::db::ahora;
use crate::nucleo::texto::{iso, lineas, normalizar, palabras, parse_fecha, recortar, str_py};
use crate::nucleo::{Error, Resultado};

type Limpia = IndexMap<&'static str, Option<String>>;

fn limpiar_novedad(d: &Map<String, Value>) -> Resultado<Limpia> {
    let mut n: Limpia = CAMPOS_NOVEDAD
        .iter()
        .map(|k| {
            let v = match d.get(*k) {
                None | Some(Value::Null) => None,
                Some(Value::String(s)) if s.is_empty() => None,
                Some(v) => Some(recortar(&str_py(v)).to_string()),
            };
            (*k, v)
        })
        .collect();
    let tipo = n.get("tipo").cloned().flatten();
    if !tipo.as_deref().is_some_and(R::es_tipo) {
        return Err(Error::negocio(format!("Tipo de novedad inválido: {}", tipo.unwrap_or_else(|| "None".into()))));
    }
    if let Some(Some(nombres)) = n.get_mut("nombres")
        && !nombres.is_empty()
    {
        *nombres = palabras(nombres).collect::<Vec<_>>().join(" ");
    }
    if let Some(Some(fecha)) = n.get("fecha").cloned().map(|f| f.filter(|s| !s.is_empty())) {
        let f = parse_fecha(Some(&fecha))
            .ok_or_else(|| Error::negocio(format!("Fecha inválida: {fecha} (use DD-MM-AAAA)")))?;
        n.insert("fecha", Some(iso(f)));
    }
    if let Some(Some(di)) = n.get_mut("di")
        && !di.is_empty()
    {
        *di = di.replace(['.', ' '], "");
    }
    if tipo.as_deref() != Some("cambio") {
        n.insert("curso_destino", None);
    }
    Ok(n)
}

fn como_json(n: &Limpia) -> Map<String, Value> {
    n.iter().map(|(k, v)| ((*k).to_string(), json!(v))).collect()
}

pub fn guardar_novedad(ctx: &Ctx<'_>, pid: i64, d: &Map<String, Value>, nid: Option<i64>) -> Resultado<i64> {
    let db = ctx.db;
    editable(ctx, pid)?;
    let n = limpiar_novedad(d)?;
    let valores: Vec<Option<String>> = CAMPOS_NOVEDAD.iter().map(|k| n.get(k).cloned().flatten()).collect();
    let id = match nid.filter(|x| *x != 0) {
        Some(nid) => {
            let existe = db.fila_json("SELECT * FROM novedad WHERE id=? AND periodo_id=?", [nid, pid])?;
            if existe.is_none() {
                return Err(Error::negocio("La novedad no existe en este período."));
            }
            let sets = CAMPOS_NOVEDAD.iter().map(|k| format!("{k}=?")).collect::<Vec<_>>().join(", ");
            let mut params: Vec<rusqlite::types::Value> = valores.iter().map(|v| v.clone().into()).collect();
            params.push(nid.into());
            db.ejecutar(&format!("UPDATE novedad SET {sets} WHERE id=?"), rusqlite::params_from_iter(params))?;
            let mut det = Map::new();
            det.insert("id".into(), json!(nid));
            det.extend(como_json(&n));
            db.auditar("editar_novedad", Some(pid), Some(&Value::Object(det)))?;
            nid
        }
        None => {
            let cols = CAMPOS_NOVEDAD.join(", ");
            let marcas = vec!["?"; CAMPOS_NOVEDAD.len()].join(", ");
            let mut params: Vec<rusqlite::types::Value> = vec![pid.into()];
            params.extend(valores.iter().map(|v| rusqlite::types::Value::from(v.clone())));
            params.push(ahora().into());
            let nid = db.ejecutar(
                &format!("INSERT INTO novedad (periodo_id, {cols}, creado) VALUES (?, {marcas}, ?)"),
                rusqlite::params_from_iter(params),
            )?;
            let mut det = Map::new();
            det.insert("id".into(), json!(nid));
            det.extend(como_json(&n));
            db.auditar("crear_novedad", Some(pid), Some(&Value::Object(det)))?;
            nid
        }
    };
    db.ejecutar("UPDATE periodo SET actualizado=? WHERE id=?", (ahora(), pid))?;
    Ok(id)
}

pub fn eliminar_novedad(ctx: &Ctx<'_>, pid: i64, nid: i64) -> Resultado<()> {
    let db = ctx.db;
    editable(ctx, pid)?;
    let n = db
        .fila_json("SELECT * FROM novedad WHERE id=? AND periodo_id=?", [nid, pid])?
        .ok_or_else(|| Error::negocio("La novedad no existe en este período."))?;
    db.ejecutar("DELETE FROM novedad WHERE id=?", [nid])?;
    db.auditar("eliminar_novedad", Some(pid), Some(&Value::Object(n)))
}

/// Carga masiva desde filas copiadas de Excel (columnas separadas por tabulador).
///
/// Orden de columnas: Fecha, Código, Curso, Apellidos y nombres, No. DI, Observación, Detalle
/// (para cambios: Fecha, Código, Curso origen, Apellidos y nombres, No. DI, Curso destino, Detalle).
pub fn pegar_novedades(ctx: &Ctx<'_>, pid: i64, tipo: &Value, texto: &str) -> Json {
    editable(ctx, pid)?;
    let mut creados = 0;
    let mut errores = Vec::new();
    for (i, linea) in lineas(texto).into_iter().enumerate().map(|(i, l)| (i + 1, l)) {
        if recortar(linea).is_empty() {
            continue;
        }
        let mut cols: Vec<String> = linea.split('\t').map(|c| recortar(c).to_string()).collect();
        cols.extend(std::iter::repeat_n(String::new(), 7));
        if i == 1 && matches!(normalizar(Some(&cols[0])).as_str(), "FECHA" | "NO" | "#") {
            continue; // fila de encabezados
        }
        let mut d = Map::new();
        d.insert("tipo".into(), tipo.clone());
        for (k, v) in ["fecha", "codigo", "curso", "nombres", "di"].iter().zip(&cols) {
            d.insert((*k).into(), json!(v));
        }
        let tercera = match tipo.as_str() {
            Some("cambio") => "curso_destino",
            Some("extranjero") => "nacionalidad",
            _ => "obs_lista",
        };
        d.insert(tercera.into(), json!(cols[5]));
        d.insert("obs_detalle".into(), json!(cols[6]));
        match guardar_novedad(ctx, pid, &d, None) {
            Ok(_) => creados += 1,
            Err(Error::Negocio(e)) => errores.push(format!("Línea {i}: {e}")),
            Err(e) => return Err(e),
        }
    }
    Ok(json!({"creados": creados, "errores": errores}))
}

pub fn buscar_estudiante(ctx: &Ctx<'_>, di: &str) -> Resultado<Option<Map<String, Value>>> {
    let di = di.replace(['.', ' '], "");
    if di.is_empty() {
        return Ok(None);
    }
    ctx.db.fila_json(
        "SELECT codigo, nombres, curso, curso_destino, tipo, nacionalidad FROM novedad WHERE di=? ORDER BY id DESC LIMIT 1",
        [di],
    )
}
