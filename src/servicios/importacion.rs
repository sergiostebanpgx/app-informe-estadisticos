//! Importación del cuadro de un F-COL-31 ya reportado (punto de partida del histórico).

use indexmap::IndexMap;
use std::path::Path;

use serde_json::{Value, json};

use super::{Ctx, Json, syscolegios};
use crate::dominio::calculo::{self as R};
use crate::dominio::formato as F;
use crate::nucleo::Error;
use crate::nucleo::db::ahora;
use crate::nucleo::texto::{capitalizar, iso, normalizar, recortar};
use crate::xlsx::{Libro, Valor};

/// `int(float(v))` de Python sobre el valor de una celda.
fn entero(v: &Valor) -> Option<i64> {
    match v {
        Valor::Entero(i) => Some(*i),
        Valor::Real(x) if x.is_finite() => Some(x.trunc() as i64),
        Valor::Bool(b) => Some(i64::from(*b)),
        Valor::Texto(s) => recortar(s).parse::<f64>().ok().filter(|x| x.is_finite()).map(|x| x.trunc() as i64),
        _ => None,
    }
}

/// Carga el cuadro Estadístico de un F-COL-31 ya reportado como punto de partida del histórico.
pub fn importar_cuadro(ctx: &Ctx<'_>, ruta: &Path, anio: i64, mes: i64, nombre: Option<&str>) -> Json {
    let db = ctx.db;
    if R::periodo_por_mes(db, anio, mes)?.is_some() {
        return Err(Error::negocio(format!("El período {} {anio} ya existe.", capitalizar(F::mes_nombre(mes)))));
    }
    let libro = Libro::abrir(ruta).map_err(|e| Error::negocio(format!("No se pudo leer el archivo: {e}")))?;
    let hoja = libro
        .nombres()
        .into_iter()
        .find(|n| normalizar(Some(n)) == "ESTADISTICO")
        .ok_or_else(|| Error::negocio("El archivo no tiene la hoja 'Estadístico'."))?;
    let ws = libro.hoja(&hoja)?;
    // Filas 1 a 60, columnas A a K, con los valores calculados (data_only)
    let filas: Vec<Vec<Valor>> = (1..=60).map(|f| (1..=11).map(|c| ws.valor_crudo_en(f, c, true)).collect()).collect();
    let encabezado = filas
        .iter()
        .take(4)
        .flatten()
        .find_map(|v| v.texto().filter(|s| s.to_uppercase().contains("INFORME")).map(str::to_string))
        .unwrap_or_default();
    // Localiza cada curso en la columna B (tolera filas desplazadas)
    let mut posiciones: IndexMap<usize, usize> = IndexMap::new(); // orden del curso → fila
    for (idx, f) in filas.iter().enumerate() {
        let b = match &f[1] {
            Valor::Vacio => String::new(),
            v => recortar(&v.to_string()).to_string(),
        };
        if let Some(i) = F::orden_curso(&b) {
            posiciones.insert(i, idx);
        }
    }
    let faltan: Vec<&str> =
        F::CURSOS.iter().enumerate().filter(|(i, _)| !posiciones.contains_key(i)).map(|(_, c)| *c).collect();
    if !faltan.is_empty() {
        return Err(Error::negocio(format!(
            "El cuadro no tiene los cursos del formato V3: {}",
            faltan.iter().take(8).copied().collect::<Vec<_>>().join(", ")
        )));
    }
    let mut datos: Vec<(&str, [i64; 8])> = Vec::new();
    let mut avisos: Vec<String> = Vec::new();
    for (&i, &idx) in &posiciones {
        let curso = F::CURSOS[i];
        let f = &filas[idx];
        let mut valores = [0i64; 8];
        for (j, col) in ["C", "D", "E", "F", "G", "H", "I", "J"].iter().enumerate() {
            let v = &f[j + 2];
            valores[j] = match v {
                Valor::Vacio => 0,
                Valor::Texto(s) if s.is_empty() => 0,
                otro => entero(otro)
                    .ok_or_else(|| Error::negocio(format!("Curso {curso}, columna {col}: '{otro}' no es numérico.")))?,
            };
        }
        let k_calc = valores[0] + valores[1] + valores[3] - valores[4] - valores[5] + valores[7];
        if let Valor::Entero(_) | Valor::Real(_) | Valor::Bool(_) = &f[10]
            && let Some(k_arch) = f[10].numero().map(|x| x.trunc() as i64)
            && k_arch != k_calc
        {
            avisos.push(format!("{curso}: TOTAL del archivo {k_arch} ≠ calculado {k_calc}"));
        }
        datos.push((curso, valores));
    }
    let fc = iso(F::ultimo_dia_mes(anio as i32, mes as u32));
    let pid = db.transaccion(|con| {
        con.execute(
            "INSERT INTO periodo (anio, mes, fecha_corte, estado, version, origen, creado, actualizado) VALUES (?,?,?,?,?,?,?,?)",
            (anio, mes, &fc, "importado", 0, "importado", ahora(), ahora()),
        )?;
        let pid = con.last_insert_rowid();
        for (curso, v) in &datos {
            con.execute(
                "INSERT INTO conteo_importado (periodo_id, curso, c, d, e, f, g, h, i, j) VALUES (?,?,?,?,?,?,?,?,?,?)",
                (pid, curso, v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]),
            )?;
        }
        Ok(pid)
    })?;
    let nombre_archivo = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    db.auditar(
        "importar",
        Some(pid),
        Some(&json!({"archivo": nombre_archivo, "encabezado": encabezado, "avisos": avisos})),
    )?;
    // Si el archivo trae el listado de Syscolegios (hoja «Reporte Syscolegios»), se guarda como listado
    // del período: sirve de base para comparar el mes siguiente (ADR-001).
    let listado: Value =
        syscolegios::guardar_listado(ctx, pid, ruta, nombre.unwrap_or(&nombre_archivo)).unwrap_or(Value::Null);
    let q = R::cuadro(db, pid)?;
    Ok(json!({"periodo_id": pid, "total": q.total, "encabezado": encabezado, "avisos": avisos, "listado": listado}))
}
