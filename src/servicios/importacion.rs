//! Importación de un F-COL-31 ya reportado:
//! * **aprobado**: solo el cuadro, de solo lectura, como punto de partida del histórico;
//! * **enviado, en revisión** (ADR-002): el cuadro y su «Detalle novedades» se convierten en un período
//!   normal, enviado en la versión del archivo, para poder aprobarlo y cerrarlo o registrar ajustes.

use indexmap::IndexMap;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

use super::{Ctx, Json, syscolegios, versiones};
use crate::dominio::calculo::{self as R};
use crate::dominio::formato as F;
use crate::dominio::mensajes::ERROR;
use crate::dominio::validacion as V;
use crate::excel::detalle::{self, NovedadLeida};
use crate::excel::generador;
use crate::excel::plantilla::sha256;
use crate::nucleo::db::ahora;
use crate::nucleo::texto::{capitalizar, iso, normalizar, recortar};
use crate::nucleo::{Error, Resultado, json_py};
use crate::xlsx::{Libro, Valor};

/// Archivo del listado de Syscolegios que acompaña la importación: (ruta, nombre original).
pub type ListadoAdjunto<'a> = Option<(&'a Path, &'a str)>;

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

/// El cuadro «Estadístico» leído de un archivo.
struct CuadroLeido {
    encabezado: String,
    /// curso → C, D, E, F, G, H, I, J (en el orden en que aparecen en el archivo).
    datos: Vec<(&'static str, [i64; 8])>,
    avisos: Vec<String>,
}

fn leer_cuadro(libro: &Libro) -> Resultado<CuadroLeido> {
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
    let mut datos: Vec<(&'static str, [i64; 8])> = Vec::new();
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
    Ok(CuadroLeido { encabezado, datos, avisos })
}

fn ya_existe(ctx: &Ctx<'_>, anio: i64, mes: i64) -> Resultado<()> {
    if R::periodo_por_mes(ctx.db, anio, mes)?.is_some() {
        return Err(Error::negocio(format!("El período {} {anio} ya existe.", capitalizar(F::mes_nombre(mes)))));
    }
    Ok(())
}

/// Guarda el listado de Syscolegios: el archivo adjunto o, si no hay, la hoja «Reporte Syscolegios» del
/// propio F-COL-31. Un error del adjunto se informa como aviso (el período ya quedó creado).
fn guardar_listado(
    ctx: &Ctx<'_>,
    pid: i64,
    ruta: &Path,
    nombre: &str,
    adjunto: ListadoAdjunto<'_>,
    avisos: &mut Vec<String>,
) -> Value {
    match adjunto {
        Some((r, n)) => syscolegios::guardar_listado(ctx, pid, r, n).unwrap_or_else(|e| {
            avisos.push(format!("No se pudo cargar el listado de Syscolegios: {e}"));
            Value::Null
        }),
        None => syscolegios::guardar_listado(ctx, pid, ruta, nombre).unwrap_or(Value::Null),
    }
}

/// Carga el cuadro Estadístico de un F-COL-31 ya reportado (aprobado) como punto de partida del histórico.
pub fn importar_cuadro(
    ctx: &Ctx<'_>,
    ruta: &Path,
    anio: i64,
    mes: i64,
    nombre: Option<&str>,
    listado: ListadoAdjunto<'_>,
) -> Json {
    let db = ctx.db;
    ya_existe(ctx, anio, mes)?;
    let libro = Libro::abrir(ruta).map_err(|e| Error::negocio(format!("No se pudo leer el archivo: {e}")))?;
    let CuadroLeido { encabezado, datos, mut avisos } = leer_cuadro(&libro)?;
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
    let listado = guardar_listado(ctx, pid, ruta, nombre.unwrap_or(&nombre_archivo), listado, &mut avisos);
    let q = R::cuadro(db, pid)?;
    Ok(json!({"periodo_id": pid, "total": q.total, "encabezado": encabezado, "avisos": avisos, "listado": listado}))
}

static VERSION_EN_NOMBRE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i)_V(\d+)(?:\D|$)").ok());

/// Versión del archivo enviado: la indicada, la del nombre («…_V1.xlsx») o 1.
fn version_del_archivo(nombre: &str, indicada: Option<i64>) -> i64 {
    indicada.filter(|v| (0..=99).contains(v)).unwrap_or_else(|| {
        VERSION_EN_NOMBRE
            .as_ref()
            .and_then(|re| re.captures(nombre))
            .and_then(|c| c.get(1))
            .and_then(|m| m.as_str().parse().ok())
            .unwrap_or(1)
    })
}

fn titulo_tabla(tipo: &str) -> &'static str {
    F::tabla(tipo).map_or("", |t| t.titulo)
}

/// Importa un F-COL-31 enviado y todavía en revisión (ADR-002): crea el período con sus matriculados y
/// las novedades de su detalle, lo deja **enviado** en la versión del archivo con ese mismo archivo como
/// la versión enviada, y devuelve un informe de coherencia.
pub fn importar_enviado(
    ctx: &Ctx<'_>,
    ruta: &Path,
    anio: i64,
    mes: i64,
    nombre: Option<&str>,
    version: Option<i64>,
    listado: ListadoAdjunto<'_>,
) -> Json {
    let db = ctx.db;
    ya_existe(ctx, anio, mes)?;
    let libro = Libro::abrir(ruta).map_err(|e| Error::negocio(format!("No se pudo leer el archivo: {e}")))?;
    let cuadro = leer_cuadro(&libro)?;
    let det = detalle::leer_detalle(&libro)?;
    let nombre_original = nombre
        .map(str::to_string)
        .unwrap_or_else(|| ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    let version = version_del_archivo(&nombre_original, version);
    let fc = iso(F::ultimo_dia_mes(anio as i32, mes as u32));

    // 1. El período en borrador con los matriculados del archivo y las novedades de su detalle
    let pid = db.transaccion(|con| {
        con.execute(
            "INSERT INTO periodo (anio, mes, fecha_corte, estado, version, origen, creado, actualizado) VALUES (?,?,?,?,?,?,?,?)",
            (anio, mes, &fc, "borrador", version, "archivo", ahora(), ahora()),
        )?;
        let pid = con.last_insert_rowid();
        for (curso, v) in &cuadro.datos {
            con.execute(
                "INSERT INTO matricula (periodo_id, curso, valor, justificacion, auto, simat, syscolegios) VALUES (?,?,?,NULL,0,NULL,NULL)",
                (pid, curso, v[0]),
            )?;
        }
        for n in &det.novedades {
            con.execute(
                "INSERT INTO novedad (periodo_id, tipo, fecha, codigo, curso, curso_destino, nombres, di, obs_lista, obs_detalle, \
                 alianza_colegio, nacionalidad, creado) VALUES (?,?,?,?,?,?,?,?,?,?,NULL,NULL,?)",
                (pid, n.tipo, &n.fecha, &n.codigo, &n.curso, &n.curso_destino, &n.nombres, &n.di, &n.obs_lista, &n.obs_detalle, ahora()),
            )?;
        }
        Ok(pid)
    })?;
    let mut avisos_listado = Vec::new();
    let listado = guardar_listado(ctx, pid, ruta, &nombre_original, listado, &mut avisos_listado);

    // 2. El archivo tal como se envió, con el nombre oficial de su versión y en solo lectura
    let p = R::periodo(db, pid)?;
    let destino = generador::ruta_salida(db, ctx.rutas, &p, ".xlsx")?;
    if destino.exists() {
        let mut permisos = fs::metadata(&destino)?.permissions();
        #[expect(clippy::permissions_set_readonly_false, reason = "Windows: quitar el atributo de solo lectura")]
        permisos.set_readonly(false);
        fs::set_permissions(&destino, permisos)?;
    }
    fs::copy(ruta, &destino)?;
    let archivo = ctx.rutas.relativa_a_reportes(&destino)?;
    let hojas = libro.nombres();
    let hojas_soporte: Vec<&str> = ["Conteo", "Genero", "Edad"]
        .into_iter()
        .filter(|h| hojas.iter().any(|x| normalizar(Some(x)) == normalizar(Some(h))))
        .collect();
    let mut tablas: Vec<&str> = Vec::new();
    for t in &F::TABLAS {
        if det.novedades.iter().any(|n| n.tipo == t.clave) {
            tablas.push(titulo_tabla(t.clave));
        }
    }
    let resultado = json!({
        "paginas_detalle": null, "paginas_estadistico": null, "filas_insertadas": 0,
        "tablas_detalle": tablas, "hojas_soporte": hojas_soporte,
        "detalle_vacio": det.novedades.is_empty(), "avisos": [],
        "verificaciones": [format!("Archivo enviado fuera de la herramienta («{nombre_original}»), importado sin cambios.")],
        "importado_de": nombre_original,
    });
    let hash = sha256(&destino)?;
    db.ejecutar(
        "INSERT INTO generacion (periodo_id, version, fecha, archivo, pdf, sha256, huella_datos, resultado) VALUES (?,?,?,?,?,?,?,?)",
        (pid, version, ahora(), &archivo, None::<String>, &hash, generador::huella_datos(db, pid)?, json_py::dumps(&resultado, false)),
    )?;

    // 3. Enviado: la versión queda congelada, igual que al enviar desde la herramienta
    let q = R::cuadro(db, pid)?;
    let snapshot = json!({
        "periodo": p, "cuadro": q.cursos, "total": q.total, "novedades": R::novedades(db, pid, None)?,
        "detalle": R::filas_detalle(db, pid)?, "config": db.config()?, "generacion": resultado,
    });
    db.transaccion(|con| {
        con.execute(
            "INSERT INTO version_cerrada (periodo_id, version, fecha_cierre, archivo, pdf, sha256, snapshot) VALUES (?,?,?,?,?,?,?)",
            (pid, version, ahora(), &archivo, None::<String>, &hash, serde_json::to_string(&snapshot)?),
        )?;
        con.execute("UPDATE periodo SET estado='enviado', actualizado=? WHERE id=?", (ahora(), pid))?;
        Ok(())
    })?;
    versiones::solo_lectura(&destino)?;

    // 4. Informe de coherencia
    let mut informe = coherencia(&cuadro, &det.novedades, q.total.k());
    informe.extend(det.avisos.iter().cloned());
    informe.extend(cuadro.avisos.iter().cloned());
    informe.extend(avisos_listado);
    let validacion = V::validar(db, pid, &ctx.listas())?;
    let errores = validacion.iter().filter(|v| v.severidad == ERROR).count();
    let advertencias = validacion.len() - errores;
    if errores + advertencias > 0 {
        informe.push(format!(
            "Validación del formato: {errores} error(es) y {advertencias} advertencia(s). Revíselos en la pestaña Validación del período."
        ));
    }
    db.auditar(
        "importar_enviado",
        Some(pid),
        Some(&json!({"archivo": nombre_original, "version": version, "novedades": det.novedades.len(), "informe": informe})),
    )?;
    Ok(json!({
        "periodo_id": pid, "version": version, "total": q.total, "encabezado": cuadro.encabezado,
        "novedades": det.novedades.len(), "avisos": informe, "listado": listado,
    }))
}

/// Compara el cuadro del archivo con lo que resulta de su propio detalle, curso por curso.
fn coherencia(cuadro: &CuadroLeido, novedades: &[NovedadLeida], k_calculado: i64) -> Vec<String> {
    let conteo = detalle::conteo_por_curso(novedades);
    // Columnas del cuadro (índices en C..J) y del conteo del detalle (D, E, F, G, H, J)
    let cols = [("D", 1, 0), ("E", 2, 1), ("F", 3, 2), ("G", 4, 3), ("H", 5, 4), ("J", 7, 5)];
    let mut out = Vec::new();
    let k_archivo: i64 = cuadro.datos.iter().map(|(_, v)| v[0] + v[1] + v[3] - v[4] - v[5] + v[7]).sum();
    let mut diferencias = Vec::new();
    for (curso, v) in &cuadro.datos {
        let d = conteo.get(*curso).copied().unwrap_or([0; 6]);
        for (col, i_cuadro, i_det) in cols {
            if v[i_cuadro] != d[i_det] {
                diferencias.push(format!(
                    "Curso {curso} · {} ({col}): el cuadro dice {} y el detalle tiene {}.",
                    F::nombre_columna(col),
                    v[i_cuadro],
                    d[i_det]
                ));
            }
        }
    }
    if diferencias.is_empty() {
        out.push(format!("El detalle coincide con el cuadro del archivo en los 41 cursos (TOTAL {k_archivo})."));
    } else {
        out.push(format!(
            "El cuadro del archivo da TOTAL {k_archivo}; calculado desde su detalle da {k_calculado}. Diferencias:"
        ));
        out.extend(diferencias);
    }
    out
}
