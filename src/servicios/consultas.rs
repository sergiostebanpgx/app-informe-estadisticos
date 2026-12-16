//! Consultas del histórico: comparación entre períodos y serie de totales.

use serde_json::{Map, Value, json};

use super::{Ctx, Json};
use crate::dominio::calculo::{self as R, COLS, Memo};
use crate::dominio::formato as F;

pub fn comparar(ctx: &Ctx<'_>, pid_a: i64, pid_b: i64) -> Json {
    let (a, b) = (R::cuadro(ctx.db, pid_a)?, R::cuadro(ctx.db, pid_b)?);
    let columnas = |c: &R::CursoCuadro| -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("C".into(), json!(c.c));
        for col in &COLS[1..] {
            m.insert((*col).into(), json!(c.col(col)));
        }
        m
    };
    let filas: Vec<Value> = F::CURSOS
        .iter()
        .map(|curso| {
            let (ca, cb) = (&a.cursos[*curso], &b.cursos[*curso]);
            json!({"curso": curso, "a": columnas(ca), "b": columnas(cb), "variacion": cb.k - ca.k})
        })
        .collect();
    Ok(json!({
        "a": a.periodo.etiqueta(), "b": b.periodo.etiqueta(), "filas": filas,
        "total_a": a.total, "total_b": b.total, "variacion_total": b.total.k() - a.total.k(),
    }))
}

pub fn serie(ctx: &Ctx<'_>, anio: Option<i64>) -> Json {
    let periodos = match anio.filter(|a| *a != 0) {
        Some(a) => R::periodos(ctx.db, "SELECT * FROM periodo WHERE anio=? ORDER BY anio, mes", [a])?,
        None => R::periodos(ctx.db, "SELECT * FROM periodo ORDER BY anio, mes", [])?,
    };
    // Consulta sin escrituras: cada cuadro de un mes anterior se calcula una sola vez
    let mut memo = Memo::new();
    let mut out = Vec::new();
    for p in periodos {
        let t = R::cuadro_memo(ctx.db, p.id, &mut memo)?.total;
        let mut m = Map::new();
        m.insert("id".into(), json!(p.id));
        m.insert("etiqueta".into(), json!(p.etiqueta()));
        m.insert("anio".into(), json!(p.anio));
        m.insert("mes".into(), json!(p.mes));
        m.insert("estado".into(), json!(p.estado));
        for (i, col) in COLS.iter().enumerate() {
            m.insert((*col).into(), json!(t.0[i]));
        }
        out.push(Value::Object(m));
    }
    Ok(Value::Array(out))
}
