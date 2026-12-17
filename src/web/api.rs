//! Rutas de la API JSON (mismas URLs, cuerpos y respuestas que la versión anterior).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use base64::Engine;
use serde_json::{Map, Value, json};

use crate::dominio::calculo::{self as R, TIPOS};
use crate::dominio::conciliacion as CO;
use crate::dominio::formato as F;
use crate::dominio::validacion as V;
use crate::excel::{generador, plantilla};
use crate::nucleo::sistema;
use crate::nucleo::texto::{int_py, str_py};
use crate::nucleo::{Db, Error, Resultado, Rutas};
use crate::servicios::{self as S, Ctx};

/// Parámetros de la URL (parse_qs: solo el primer valor de cada clave, sin valores vacíos).
pub type Consulta = HashMap<String, String>;

/// `b["clave"]` del cuerpo (KeyError → 400 con el nombre de la clave).
fn campo<'a>(b: &'a Value, k: &str) -> Resultado<&'a Value> {
    match b {
        Value::Object(m) => m.get(k).ok_or_else(|| Error::negocio(format!("'{k}'"))),
        Value::Array(_) => Err(Error::interno("list indices must be integers or slices, not str")),
        _ => Err(Error::negocio(format!("'{k}'"))),
    }
}

fn opcional<'a>(b: &'a Value, k: &str) -> Option<&'a Value> {
    b.as_object().and_then(|m| m.get(k))
}

fn objeto(b: &Value) -> Resultado<&Map<String, Value>> {
    b.as_object().ok_or_else(|| Error::interno("'list' object has no attribute 'items'"))
}

fn texto(v: &Value) -> Resultado<&str> {
    v.as_str().ok_or_else(|| Error::interno(format!("'{}' object has no attribute 'splitlines'", tipo_py(v))))
}

fn tipo_py(v: &Value) -> &'static str {
    match v {
        Value::Null => "NoneType",
        Value::Bool(_) => "bool",
        Value::Number(n) if n.is_f64() => "float",
        Value::Number(_) => "int",
        Value::String(_) => "str",
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
    }
}

/// base64.b64decode: descarta caracteres fuera del alfabeto y exige el relleno correcto.
fn b64(v: &Value) -> Resultado<Vec<u8>> {
    let s = texto(v)?;
    let limpio: String = s.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=')).collect();
    base64::engine::general_purpose::STANDARD.decode(limpio.as_bytes()).map_err(|_| Error::negocio("Incorrect padding"))
}

fn ultimo_componente(nombre: &str) -> String {
    nombre.rsplit(['/', '\\']).next().unwrap_or(nombre).to_string()
}

fn sufijo(nombre: &str) -> String {
    Path::new(nombre)
        .extension()
        .filter(|e| !e.is_empty())
        .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
        .unwrap_or_default()
}

/// Archivo dentro de `reportes/` (no se aceptan rutas que salgan de la carpeta).
pub fn ruta_reporte(rutas: &Rutas, rel: &str) -> Resultado<PathBuf> {
    let no_encontrado = || Error::negocio("Archivo no encontrado.");
    let base = rutas.reportes_dir.canonicalize().map_err(|_| no_encontrado())?;
    let p = rutas.reportes_dir.join(rel).canonicalize().map_err(|_| no_encontrado())?;
    if p == base || !p.starts_with(&base) {
        return Err(no_encontrado());
    }
    Ok(crate::nucleo::rutas::quitar_prefijo_unc(p))
}

fn estado(ctx: &Ctx<'_>) -> Resultado<Value> {
    let (listas, plantilla_ok) =
        match plantilla::preparar(ctx.rutas, false).and_then(|_| plantilla::leer_listas(&ctx.rutas.plantilla_limpia)) {
            Ok(l) => (serde_json::to_value(l)?, json!(true)),
            Err(e) => (json!({}), json!(e.mensaje())),
        };
    let tipos: Map<String, Value> = TIPOS.iter().map(|(k, v)| ((*k).to_string(), json!(v))).collect();
    Ok(json!({
        "config": ctx.db.config()?,
        "cursos": F::CURSOS.to_vec(),
        "meses": F::MESES,
        "tipos": tipos,
        "listas": listas,
        "plantilla": plantilla_ok,
        "periodos": S::periodos::listar_periodos(ctx)?,
        "version": crate::actualizacion::version_actual(),
        "version_disponible": crate::actualizacion::lista().map(|d| d.version),
    }))
}

fn id(s: &str) -> Resultado<i64> {
    s.parse().map_err(|_| Error::negocio(format!("invalid literal for int() with base 10: '{s}'")))
}

/// Atiende una petición a /api/…; devuelve None si ninguna ruta coincide.
pub fn despachar(rutas: &Rutas, metodo: &str, ruta: &str, q: &Consulta, b: &Value) -> Option<Resultado<Value>> {
    let partes: Vec<&str> = ruta.trim_start_matches('/').split('/').collect();
    let numero = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    // Actualizaciones: no usan la base de datos
    let a_json = |v: crate::actualizacion::Vista| serde_json::to_value(v).map_err(Error::from);
    match (metodo, partes.as_slice()) {
        ("GET", ["api", "actualizaciones"]) => return Some(a_json(crate::actualizacion::vista())),
        ("POST", ["api", "actualizaciones", "buscar"]) => {
            return Some(a_json(crate::actualizacion::buscar_en_segundo_plano()));
        }
        ("POST", ["api", "actualizaciones", "instalar"]) => {
            return Some(crate::actualizacion::instalar_y_reiniciar().and_then(a_json));
        }
        ("POST", ["api", "actualizaciones", "resultado"]) => {
            crate::actualizacion::olvidar_resultado();
            return Some(Ok(json!({"ok": true})));
        }
        _ => {}
    }
    // Coincidencia de la ruta (como las expresiones regulares de la versión anterior)
    let r: &str = match (metodo, partes.as_slice()) {
        ("GET", ["api", "estado"]) => "estado",
        ("POST", ["api", "config"]) => "config",
        ("GET", ["api", "periodos"]) => "periodos",
        ("POST", ["api", "periodos"]) => "crear",
        ("GET", ["api", "periodos", p]) if numero(p) => "periodo",
        ("DELETE", ["api", "periodos", p]) if numero(p) => "eliminar",
        ("POST", ["api", "periodos", p, "fecha"]) if numero(p) => "fecha",
        ("POST", ["api", "periodos", p, "matriculas"]) if numero(p) => "matriculas",
        ("POST", ["api", "periodos", p, "novedades"]) if numero(p) => "nov_crear",
        ("PUT", ["api", "periodos", p, "novedades", n]) if numero(p) && numero(n) => "nov_editar",
        ("DELETE", ["api", "periodos", p, "novedades", n]) if numero(p) && numero(n) => "nov_eliminar",
        ("POST", ["api", "periodos", p, "pegar"]) if numero(p) => "pegar",
        ("GET", ["api", "periodos", p, "validar"]) if numero(p) => "validar",
        ("GET", ["api", "periodos", p, "detalle"]) if numero(p) => "detalle",
        ("POST", ["api", "periodos", p, "generar"]) if numero(p) => "generar",
        ("POST", ["api", "periodos", p, "enviar"]) if numero(p) => "enviar",
        ("POST", ["api", "periodos", p, "ajustes"]) if numero(p) => "ajustes",
        ("POST", ["api", "periodos", p, "aprobar"]) if numero(p) => "aprobar",
        ("GET", ["api", "versiones", v]) if numero(v) => "version",
        ("GET", ["api", "estudiante"]) => "estudiante",
        ("GET", ["api", "comparar"]) => "comparar",
        ("GET", ["api", "serie"]) => "serie",
        ("POST", ["api", "importar"]) => "importar",
        ("POST", ["api", "periodos", p, "listado"]) if numero(p) => "listado",
        ("GET", ["api", "periodos", p, "syscolegios"]) if numero(p) => "syscolegios",
        ("POST", ["api", "periodos", p, "sugerencias"]) if numero(p) => "sugerencias",
        ("POST", ["api", "periodos", p, "matriculas-desde-listado"]) if numero(p) => "matriculas_listado",
        ("POST", ["api", "abrir"]) => "abrir",
        _ => return None,
    };
    Some(atender(rutas, r, &partes, q, b))
}

fn atender(rutas: &Rutas, r: &str, partes: &[&str], q: &Consulta, b: &Value) -> Resultado<Value> {
    let db = Db::abrir(&rutas.db)?;
    let ctx = Ctx { rutas, db: &db };
    let pid = || id(partes.get(2).copied().unwrap_or(""));
    let ok = || json!({"ok": true});
    Ok(match r {
        "estado" => estado(&ctx)?,
        "config" => {
            db.guardar_config(objeto(b)?)?;
            json!({"config": db.config()?})
        }
        "periodos" => json!(S::periodos::listar_periodos(&ctx)?),
        "crear" => {
            let anio = int_py(campo(b, "anio")?)?;
            let mes = int_py(campo(b, "mes")?)?;
            serde_json::to_value(S::periodos::crear_periodo(&ctx, anio, mes)?)?
        }
        "periodo" => S::periodos::detalle_periodo(&ctx, pid()?)?,
        "eliminar" => {
            S::periodos::eliminar_periodo(&ctx, pid()?)?;
            ok()
        }
        "fecha" => {
            let f = str_py(campo(b, "fecha")?);
            S::periodos::actualizar_fecha_corte(&ctx, pid()?, &f)?;
            ok()
        }
        "matriculas" => {
            let datos = campo(b, "datos")?;
            let lista = datos.as_array().cloned().unwrap_or_default();
            S::periodos::guardar_matriculas(&ctx, pid()?, &lista)?;
            S::periodos::detalle_periodo(&ctx, pid()?)?
        }
        "nov_crear" => json!({"id": S::novedades::guardar_novedad(&ctx, pid()?, objeto(b)?, None)?}),
        "nov_editar" => {
            let nid = id(partes.get(4).copied().unwrap_or(""))?;
            json!({"id": S::novedades::guardar_novedad(&ctx, pid()?, objeto(b)?, Some(nid))?})
        }
        "nov_eliminar" => {
            S::novedades::eliminar_novedad(&ctx, pid()?, id(partes.get(4).copied().unwrap_or(""))?)?;
            ok()
        }
        "pegar" => {
            let tipo = campo(b, "tipo")?;
            let t = texto(campo(b, "texto")?)?;
            S::novedades::pegar_novedades(&ctx, pid()?, tipo, t)?
        }
        "validar" => serde_json::to_value(V::validar(&db, pid()?, &ctx.listas())?)?,
        "detalle" => serde_json::to_value(R::filas_detalle(&db, pid()?)?)?,
        "generar" => generador::generar(&db, rutas, &ctx.listas(), pid()?)?,
        "enviar" => S::versiones::enviar_version(&ctx, pid()?)?,
        "ajustes" => {
            let motivo = opcional(b, "motivo").cloned().unwrap_or(json!(""));
            S::versiones::solicitar_ajustes(&ctx, pid()?, &motivo)?
        }
        "aprobar" => S::versiones::aprobar_y_cerrar(&ctx, pid()?)?,
        "version" => S::versiones::ver_version_cerrada(&ctx, id(partes.get(2).copied().unwrap_or(""))?)?,
        "estudiante" => {
            let di = q.get("di").map_or("", String::as_str);
            json!(S::novedades::buscar_estudiante(&ctx, di)?.unwrap_or_default())
        }
        "comparar" => {
            let leer = |k: &str| -> Resultado<i64> {
                let v = q.get(k).ok_or_else(|| Error::negocio(format!("'{k}'")))?;
                int_py(&json!(v))
            };
            S::consultas::comparar(&ctx, leer("a")?, leer("b")?)?
        }
        "serie" => {
            let anio = q.get("anio").map(|a| int_py(&json!(a))).transpose()?;
            S::consultas::serie(&ctx, anio)?
        }
        "importar" => {
            let datos = b64(campo(b, "contenido")?)?;
            let tmp = tempfile::tempdir()?;
            let ruta_tmp = tmp.path().join("importado.xlsx");
            std::fs::write(&ruta_tmp, datos)?;
            let anio = int_py(campo(b, "anio")?)?;
            let mes = int_py(campo(b, "mes")?)?;
            let nombre = opcional(b, "nombre").filter(|v| !v.is_null()).map(str_py);
            // Listado de Syscolegios del mes (opcional) que acompaña el archivo
            let listado = match opcional(b, "listado").filter(|v| v.is_object()) {
                Some(l) => {
                    let n =
                        ultimo_componente(&opcional(l, "nombre").map(str_py).unwrap_or_else(|| "listado.xlsx".into()));
                    let suf = sufijo(&n);
                    let r = tmp.path().join(format!("listado{}", if suf.is_empty() { ".xlsx" } else { &suf }));
                    std::fs::write(&r, b64(campo(l, "contenido")?)?)?;
                    Some((r, n))
                }
                None => None,
            };
            let adjunto = listado.as_ref().map(|(r, n)| (r.as_path(), n.as_str()));
            if opcional(b, "modo").and_then(Value::as_str) == Some("enviado") {
                let version = opcional(b, "version").filter(|v| !v.is_null()).map(int_py).transpose()?;
                S::importacion::importar_enviado(&ctx, &ruta_tmp, anio, mes, nombre.as_deref(), version, adjunto)?
            } else {
                S::importacion::importar_cuadro(&ctx, &ruta_tmp, anio, mes, nombre.as_deref(), adjunto)?
            }
        }
        "listado" => {
            let nombre = match opcional(b, "nombre") {
                Some(Value::String(s)) if !s.is_empty() => s.clone(),
                Some(v) if verdadero(v) && !v.is_string() => {
                    return Err(Error::interno(format!(
                        "expected str, bytes or os.PathLike object, not {}",
                        tipo_py(v)
                    )));
                }
                _ => "listado.xlsx".into(),
            };
            let nombre = ultimo_componente(&nombre);
            let tmp = tempfile::tempdir()?;
            let suf = sufijo(&nombre);
            let ruta_tmp = tmp.path().join(format!("listado{}", if suf.is_empty() { ".xlsx" } else { &suf }));
            std::fs::write(&ruta_tmp, b64(campo(b, "contenido")?)?)?;
            S::syscolegios::guardar_listado(&ctx, pid()?, &ruta_tmp, &nombre)?
        }
        "syscolegios" => {
            let p = pid()?;
            let mut c = serde_json::to_value(CO::conciliar(&db, p)?)?;
            if let Some(m) = c.as_object_mut() {
                m.insert("soporte".into(), serde_json::to_value(CO::datos_soporte(&db, p)?)?);
            }
            c
        }
        "sugerencias" => {
            let tipo = campo(b, "tipo")?;
            let docs = match opcional(b, "docs") {
                Some(Value::Array(a)) => a.clone(),
                _ => Vec::new(),
            };
            S::syscolegios::registrar_sugerencias(&ctx, pid()?, tipo, &docs)?
        }
        "matriculas_listado" => S::syscolegios::matriculados_desde_listado(&ctx, pid()?)?,
        "abrir" => {
            let p = ruta_reporte(rutas, &str_py(campo(b, "archivo")?))?;
            let carpeta = opcional(b, "carpeta").is_some_and(verdadero);
            let objetivo = if carpeta { p.parent().map(Path::to_path_buf).unwrap_or(p) } else { p };
            sistema::abrir(objetivo.as_os_str()).map_err(|e| Error::interno(e.to_string()))?;
            ok()
        }
        _ => return Err(Error::interno("Ruta no encontrada")),
    })
}

/// Verdad de Python (`if valor:`).
fn verdadero(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(m) => !m.is_empty(),
    }
}
