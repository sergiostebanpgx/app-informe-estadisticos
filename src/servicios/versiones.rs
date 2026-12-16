//! Versiones del reporte: enviar a revisión, registrar ajustes (V1, V2…), aprobar y cerrar (PDF).

use std::fs;
use std::path::Path;

use serde_json::{Map, Value, json};

use super::periodos::editable;
use super::{Ctx, Json};
use crate::dominio::calculo::{self as R};
use crate::dominio::mensajes::ERROR;
use crate::dominio::validacion as V;
use crate::excel::generador::{self, huella_datos};
use crate::nucleo::db::ahora;
use crate::nucleo::{Error, Resultado};

/// Deja el archivo en solo lectura (las versiones enviadas no cambian).
pub(crate) fn solo_lectura(ruta: &Path) -> Resultado<()> {
    if ruta.exists() {
        let mut permisos = fs::metadata(ruta)?.permissions();
        permisos.set_readonly(true);
        fs::set_permissions(ruta, permisos)?;
    }
    Ok(())
}

fn ultima_generacion(ctx: &Ctx<'_>, pid: i64, version: i64) -> Resultado<Option<Map<String, Value>>> {
    ctx.db
        .fila_json("SELECT * FROM generacion WHERE periodo_id=? AND version=? ORDER BY id DESC LIMIT 1", [pid, version])
}

fn texto(m: &Map<String, Value>, k: &str) -> String {
    m.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

/// Marca la versión actual como ENVIADA a revisión: congela sus datos y su Excel.
///
/// Si los datos cambiaron desde la última generación (o no se ha generado), genera el Excel primero
/// (un solo clic). No genera PDF: el PDF se genera al aprobar y cerrar.
pub fn enviar_version(ctx: &Ctx<'_>, pid: i64) -> Json {
    let db = ctx.db;
    let p = editable(ctx, pid)?;
    let listas = ctx.listas();
    let errores = V::validar(db, pid, &listas)?.into_iter().filter(|v| v.severidad == ERROR).count();
    if errores > 0 {
        return Err(Error::negocio(format!("No se puede enviar: hay {errores} error(es) de validación.")));
    }
    let mut gen_ = ultima_generacion(ctx, pid, p.version)?;
    let vigente = match &gen_ {
        Some(g) => texto(g, "huella_datos") == huella_datos(db, pid)?,
        None => false,
    };
    if !vigente {
        let r = generador::generar(db, ctx.rutas, &listas, pid)?;
        if r.get("ok").and_then(Value::as_bool) != Some(true) {
            let msg = r.get("mensaje").and_then(Value::as_str).filter(|s| !s.is_empty());
            return Err(Error::negocio(msg.unwrap_or("No fue posible generar el Excel.")));
        }
        gen_ = ultima_generacion(ctx, pid, p.version)?;
    }
    let gen_ = gen_.ok_or_else(|| Error::interno("No se encontró la generación"))?;
    let q = R::cuadro(db, pid)?;
    let resultado: Value = serde_json::from_str(&texto(&gen_, "resultado"))?;
    let snapshot = json!({
        "periodo": p, "cuadro": q.cursos, "total": q.total, "novedades": R::novedades(db, pid, None)?,
        "detalle": R::filas_detalle(db, pid)?, "config": db.config()?,
        "generacion": resultado,
    });
    let archivo = texto(&gen_, "archivo");
    db.transaccion(|con| {
        // Se congelan los matriculados tomados del mes anterior: una corrección posterior de otro
        // mes no altera una versión enviada.
        for (curso, c) in &q.cursos {
            if c.c_fuente == "mes anterior" {
                con.execute(
                    "INSERT INTO matricula (periodo_id, curso, valor, auto) VALUES (?,?,?,1) \
                     ON CONFLICT(periodo_id, curso) DO UPDATE SET valor=excluded.valor, auto=1",
                    (pid, curso, c.c),
                )?;
            }
        }
        con.execute(
            "INSERT INTO version_cerrada (periodo_id, version, fecha_cierre, archivo, pdf, sha256, snapshot) VALUES (?,?,?,?,?,?,?)",
            (pid, p.version, ahora(), &archivo, None::<String>, texto(&gen_, "sha256"), serde_json::to_string(&snapshot)?),
        )?;
        con.execute("UPDATE periodo SET estado='enviado', actualizado=? WHERE id=?", (ahora(), pid))?;
        Ok(())
    })?;
    solo_lectura(&ctx.rutas.reportes_dir.join(&archivo))?;
    db.auditar("enviar", Some(pid), Some(&json!({"version": p.version, "archivo": archivo})))?;
    Ok(json!({"version": p.version, "archivo": archivo}))
}

/// La revisión pidió ajustes: se abre la versión siguiente (V1, V2…). La versión enviada no cambia.
pub fn solicitar_ajustes(ctx: &Ctx<'_>, pid: i64, motivo: &Value) -> Json {
    let db = ctx.db;
    let p = R::periodo(db, pid)?;
    if p.origen == "importado" {
        return Err(Error::negocio(
            "Un cuadro importado no tiene versiones: si no corresponde, elimínelo antes de aprobarlo e impórtelo de nuevo.",
        ));
    }
    if p.estado != "enviado" && p.estado != "cerrado" {
        return Err(Error::negocio("Solo se pueden registrar ajustes sobre una versión enviada o cerrada."));
    }
    let motivo_txt = match motivo {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        otro => crate::nucleo::texto::str_py(otro),
    };
    if crate::nucleo::texto::recortar(&motivo_txt).is_empty() {
        return Err(Error::negocio("Escriba qué ajustes solicitaron."));
    }
    db.transaccion(|con| {
        con.execute("UPDATE matricula SET valor=NULL, auto=0 WHERE periodo_id=? AND auto=1", [pid])?;
        con.execute(
            "UPDATE periodo SET estado='borrador', version=version+1, actualizado=? WHERE id=?",
            (ahora(), pid),
        )?;
        Ok(())
    })?;
    let posteriores = R::periodos(
        db,
        "SELECT * FROM periodo WHERE (anio > ? OR (anio = ? AND mes > ?)) AND origen != 'importado'",
        [p.anio, p.anio, p.mes],
    )?;
    db.auditar("ajustes", Some(pid), Some(&json!({"nueva_version": p.version + 1, "motivo": motivo})))?;
    let aviso = if posteriores.is_empty() {
        Value::Null
    } else {
        let lista: Vec<String> = posteriores.iter().map(R::Periodo::etiqueta).collect();
        json!(format!(
            "Existen períodos posteriores ({}). Si el ajuste cambia los totales, revise también esos meses: los enviados conservan sus cifras.",
            lista.join(", ")
        ))
    };
    Ok(json!({"version": p.version + 1, "aviso": aviso}))
}

/// Un cuadro importado se revisó y es el cierre aprobado: queda cerrado y congelado (no se puede
/// eliminar ni cambiar su listado) y sus totales pasan a ser los matriculados del mes siguiente.
fn aprobar_importado(ctx: &Ctx<'_>, p: &R::Periodo) -> Json {
    if p.estado != "importado" {
        return Err(Error::negocio("Este cuadro importado ya está aprobado y congelado."));
    }
    ctx.db.ejecutar("UPDATE periodo SET estado='cerrado', actualizado=? WHERE id=?", (ahora(), p.id))?;
    ctx.db.auditar("aprobar_importado", Some(p.id), None)?;
    Ok(json!({"version": p.version, "archivo": Value::Null, "pdf": Value::Null}))
}

/// La versión enviada fue aprobada: se genera el PDF definitivo y el período queda cerrado.
pub fn aprobar_y_cerrar(ctx: &Ctx<'_>, pid: i64) -> Json {
    let db = ctx.db;
    let p = R::periodo(db, pid)?;
    if p.origen == "importado" {
        return aprobar_importado(ctx, &p);
    }
    if p.estado != "enviado" {
        return Err(Error::negocio("Primero envíe la versión a revisión; al aprobarla se cierra y se genera el PDF."));
    }
    let v = db
        .fila_json("SELECT * FROM version_cerrada WHERE periodo_id=? AND version=?", [pid, p.version])?
        .filter(|v| !texto(v, "archivo").is_empty())
        .ok_or_else(|| Error::negocio("No se encontró el Excel de la versión enviada."))?;
    let snapshot: Value = serde_json::from_str(&texto(&v, "snapshot"))?;
    let info = snapshot.get("generacion").cloned().unwrap_or(json!({}));
    let detalle_vacio = info.get("detalle_vacio").and_then(Value::as_bool).unwrap_or(false);
    let hojas: Vec<String> = info
        .get("hojas_soporte")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let archivo = texto(&v, "archivo");
    let pdf_rel = generador::exportar_pdf(ctx.rutas, &archivo, detalle_vacio, &hojas)?;
    solo_lectura(&ctx.rutas.reportes_dir.join(&pdf_rel))?;
    let vid = v.get("id").and_then(Value::as_i64).unwrap_or(0);
    db.transaccion(|con| {
        con.execute("UPDATE version_cerrada SET pdf=? WHERE id=?", (&pdf_rel, vid))?;
        con.execute(
            "UPDATE generacion SET pdf=? WHERE periodo_id=? AND version=? AND archivo=?",
            (&pdf_rel, pid, p.version, &archivo),
        )?;
        con.execute("UPDATE periodo SET estado='cerrado', actualizado=? WHERE id=?", (ahora(), pid))?;
        Ok(())
    })?;
    db.auditar("cerrar", Some(pid), Some(&json!({"version": p.version, "pdf": pdf_rel})))?;
    Ok(json!({"version": p.version, "archivo": archivo, "pdf": pdf_rel}))
}

/// Atajo: envía la versión en curso (si está en borrador) y la aprueba y cierra.
pub fn cerrar_periodo(ctx: &Ctx<'_>, pid: i64) -> Json {
    if R::periodo(ctx.db, pid)?.estado == "borrador" {
        enviar_version(ctx, pid)?;
    }
    aprobar_y_cerrar(ctx, pid)
}

pub fn ver_version_cerrada(ctx: &Ctx<'_>, vid: i64) -> Json {
    let mut v = ctx
        .db
        .fila_json("SELECT * FROM version_cerrada WHERE id=?", [vid])?
        .ok_or_else(|| Error::negocio("Versión no encontrada."))?;
    let snapshot: Value = serde_json::from_str(&texto(&v, "snapshot"))?;
    v.insert("snapshot".into(), snapshot);
    Ok(Value::Object(v))
}
