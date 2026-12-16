//! Casos de uso de los períodos: crear, consultar, fecha de corte y matriculados.

use serde_json::{Map, Value, json};

use super::{Ctx, Json};
use crate::dominio::calculo::{self as R, Memo, Periodo};
use crate::dominio::formato as F;
use crate::excel::generador::huella_datos;
use crate::nucleo::db::ahora;
use crate::nucleo::texto::{capitalizar, int_texto, iso, parse_fecha, recortar, str_py};
use crate::nucleo::{Error, Resultado};

pub const CAMPOS_NOVEDAD: [&str; 11] = [
    "tipo",
    "fecha",
    "codigo",
    "curso",
    "curso_destino",
    "nombres",
    "di",
    "obs_lista",
    "obs_detalle",
    "alianza_colegio",
    "nacionalidad",
];

/// El período existe y está en borrador (solo el borrador se puede modificar).
pub fn editable(ctx: &Ctx<'_>, pid: i64) -> Resultado<Periodo> {
    let p = R::periodo(ctx.db, pid)?;
    if p.estado != "borrador" {
        return Err(Error::negocio(
            "Esta versión ya fue enviada y no se puede modificar. Si piden ajustes, use «Registrar ajustes solicitados» para abrir la versión siguiente.",
        ));
    }
    Ok(p)
}

// ----------------------------------------------------------------- períodos
pub fn listar_periodos(ctx: &Ctx<'_>) -> Resultado<Vec<Value>> {
    let db = ctx.db;
    // Consulta sin escrituras: los cuadros de meses anteriores se calculan una sola vez
    let mut memo = Memo::new();
    let mut out = Vec::new();
    for p in R::periodos(db, "SELECT * FROM periodo ORDER BY anio DESC, mes DESC", [])? {
        let q = R::cuadro_memo(db, p.id, &mut memo)?;
        let gen_ = db.fila_json("SELECT * FROM generacion WHERE periodo_id=? ORDER BY id DESC LIMIT 1", [p.id])?;
        let cerradas = db.filas_json(
            "SELECT version, archivo, pdf, fecha_cierre FROM version_cerrada WHERE periodo_id=? ORDER BY version",
            [p.id],
        )?;
        let n: i64 = db.con().query_row("SELECT COUNT(*) n FROM novedad WHERE periodo_id=?", [p.id], |r| r.get(0))?;
        let mut m = p.con_etiqueta();
        m.insert("total".into(), json!(q.total.k()));
        m.insert("novedades".into(), json!(n));
        m.insert("ultima_generacion".into(), json!(gen_));
        m.insert("versiones_cerradas".into(), json!(cerradas));
        out.push(Value::Object(m));
    }
    Ok(out)
}

pub fn crear_periodo(ctx: &Ctx<'_>, anio: i64, mes: i64) -> Resultado<Periodo> {
    let db = ctx.db;
    if !((2000..=2100).contains(&anio) && (1..=12).contains(&mes)) {
        return Err(Error::negocio("Año o mes inválido."));
    }
    if R::periodo_por_mes(db, anio, mes)?.is_some() {
        return Err(Error::negocio(format!(
            "El período {} {anio} ya existe: ábralo desde la lista.",
            capitalizar(F::mes_nombre(mes))
        )));
    }
    let (aa, ma) = R::mes_anterior(anio, mes);
    let ant = R::periodo_por_mes(db, aa, ma)?;
    if mes != 1 {
        match &ant {
            None => {
                return Err(Error::negocio(
                    "Primero debe existir el período del mes anterior (sus totales son los matriculados de este mes).",
                ));
            }
            // Solo un mes aprobado (cerrado y congelado) da los matriculados del siguiente
            Some(a) if a.estado != "cerrado" => {
                let que = match a.estado.as_str() {
                    "borrador" => "Envíe y apruebe primero el período",
                    "importado" => "Revise y apruebe primero el cuadro importado de",
                    _ => "Apruebe primero el período",
                };
                return Err(Error::negocio(format!(
                    "{que} {}: sus totales aprobados son los matriculados de este mes.",
                    a.etiqueta()
                )));
            }
            _ => {}
        }
    }
    let fc = iso(F::ultimo_dia_mes(anio as i32, mes as u32));
    let pid = db.ejecutar(
        "INSERT INTO periodo (anio, mes, fecha_corte, estado, version, origen, creado, actualizado) VALUES (?,?,?,?,?,?,?,?)",
        (anio, mes, fc, "borrador", 0, "app", ahora(), ahora()),
    )?;
    db.auditar("crear_periodo", Some(pid), Some(&json!({"anio": anio, "mes": mes})))?;
    R::periodo(db, pid)
}

pub fn actualizar_fecha_corte(ctx: &Ctx<'_>, pid: i64, fecha: &str) -> Resultado<()> {
    editable(ctx, pid)?;
    let d = parse_fecha(Some(fecha)).ok_or_else(|| Error::negocio("Fecha inválida."))?;
    ctx.db.ejecutar("UPDATE periodo SET fecha_corte=?, actualizado=? WHERE id=?", (iso(d), ahora(), pid))?;
    ctx.db.auditar("fecha_corte", Some(pid), Some(&json!({"fecha": iso(d)})))
}

pub fn eliminar_periodo(ctx: &Ctx<'_>, pid: i64) -> Resultado<()> {
    let db = ctx.db;
    let p = R::periodo(db, pid)?;
    // Se pueden quitar: un borrador que nunca se envió, un cuadro importado que aún no se aprueba y una
    // versión enviada que se importó de un archivo y aún no tiene ajustes ni cierre (para volver a
    // importarla). Lo aprobado queda congelado.
    let versiones: i64 =
        db.con().query_row("SELECT COUNT(*) FROM version_cerrada WHERE periodo_id=?", [pid], |r| r.get(0))?;
    let eliminable = (p.estado == "borrador" && p.version == 0)
        || (p.origen == "importado" && p.estado == "importado")
        || (p.origen == "archivo" && p.estado == "enviado" && versiones == 1);
    if !eliminable {
        return Err(Error::negocio(
            "Solo se puede eliminar un período en borrador que nunca se haya enviado, un cuadro importado sin aprobar o una versión importada que aún no tiene ajustes ni cierre. Lo aprobado queda congelado.",
        ));
    }
    let (sa, sm) = if p.mes == 12 { (p.anio + 1, 1) } else { (p.anio, p.mes + 1) };
    if R::periodo_por_mes(db, sa, sm)?.is_some() {
        return Err(Error::negocio("No se puede eliminar: existe el período siguiente."));
    }
    db.ejecutar("DELETE FROM periodo WHERE id=?", [pid])?;
    db.auditar("eliminar_periodo", Some(pid), Some(&json!({"anio": p.anio, "mes": p.mes})))
}

pub fn detalle_periodo(ctx: &Ctx<'_>, pid: i64) -> Json {
    let db = ctx.db;
    let p = R::periodo(db, pid)?;
    let q = R::cuadro(db, pid)?;
    let (aa, ma) = R::mes_anterior(p.anio, p.mes);
    let ant = R::periodo_por_mes(db, aa, ma)?;
    let mut gen_ = db.fila_json(
        "SELECT * FROM generacion WHERE periodo_id=? AND version=? ORDER BY id DESC LIMIT 1",
        [pid, p.version],
    )?;
    if let Some(g) = gen_.as_mut() {
        let resultado = g.get("resultado").and_then(Value::as_str).map(serde_json::from_str::<Value>).transpose()?;
        g.insert("resultado".into(), resultado.unwrap_or(Value::Null));
        let vigente = if p.estado == "borrador" {
            g.get("huella_datos").and_then(Value::as_str) == Some(huella_datos(db, pid)?.as_str())
        } else {
            true
        };
        g.insert("vigente".into(), json!(vigente));
    }
    let mut m = Map::new();
    m.insert("periodo".into(), Value::Object(p.con_etiqueta()));
    m.insert("anterior".into(), ant.map_or(Value::Null, |a| Value::Object(a.con_etiqueta())));
    m.insert("cuadro".into(), serde_json::to_value(&q.cursos)?);
    m.insert("total".into(), serde_json::to_value(q.total)?);
    m.insert("novedades".into(), serde_json::to_value(R::novedades(db, pid, None)?)?);
    m.insert("generacion".into(), json!(gen_));
    m.insert(
        "versiones_cerradas".into(),
        json!(db.filas_json(
            "SELECT id, version, fecha_cierre, archivo, pdf, sha256 FROM version_cerrada WHERE periodo_id=? ORDER BY version",
            [pid],
        )?),
    );
    m.insert("editable".into(), json!(p.estado == "borrador"));
    Ok(Value::Object(m))
}

// ----------------------------------------------------------------- matriculados
fn entero(v: Option<&Value>, campo: &str, curso: &str) -> Resultado<Option<i64>> {
    let v = match v {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(s)) if s.is_empty() => return Ok(None),
        Some(v) => v,
    };
    let texto = str_py(v);
    let n = int_texto(&texto)
        .ok_or_else(|| Error::negocio(format!("{campo} de {curso}: '{texto}' no es un número entero.")))?;
    if n < 0 {
        return Err(Error::negocio(format!("{campo} de {curso}: no se permiten valores negativos.")));
    }
    Ok(Some(n))
}

/// datos: [{curso, valor (None = automático), justificacion, simat, syscolegios}].
pub fn guardar_matriculas(ctx: &Ctx<'_>, pid: i64, datos: &[Value]) -> Resultado<()> {
    editable(ctx, pid)?;
    ctx.db.transaccion(|con| {
        for d in datos {
            let curso = match d.get("curso") {
                Some(Value::String(s)) if F::orden_curso(s).is_some() => s.clone(),
                otro => {
                    let txt = otro.map_or_else(|| "None".into(), str_py);
                    return Err(Error::negocio(format!("Curso inválido: {txt}")));
                }
            };
            let justificacion = match d.get("justificacion") {
                None | Some(Value::Null) => None,
                Some(Value::String(s)) if s.is_empty() => None,
                Some(v) => Some(recortar(&str_py(v)).to_string()).filter(|s| !s.is_empty()),
            };
            con.execute(
                "INSERT INTO matricula (periodo_id, curso, valor, justificacion, auto, simat, syscolegios) \
                 VALUES (?,?,?,?,0,?,?) ON CONFLICT(periodo_id, curso) DO UPDATE SET valor=excluded.valor, \
                 justificacion=excluded.justificacion, auto=0, simat=excluded.simat, syscolegios=excluded.syscolegios",
                (
                    pid,
                    &curso,
                    entero(d.get("valor"), "Matriculados", &curso)?,
                    justificacion,
                    entero(d.get("simat"), "SIMAT", &curso)?,
                    entero(d.get("syscolegios"), "Syscolegios", &curso)?,
                ),
            )?;
        }
        con.execute("UPDATE periodo SET actualizado=? WHERE id=?", (ahora(), pid))?;
        Ok(())
    })?;
    ctx.db.auditar("matriculados", Some(pid), Some(&json!({"cursos": datos.len()})))
}
