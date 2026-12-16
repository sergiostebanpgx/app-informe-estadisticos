//! Prueba integral del Estadístico F-COL-31 (versión Rust de tests/prueba_integral.py).
//!
//! Ejecuta un año escolar completo sobre una carpeta temporal (no toca los datos reales):
//!   * importa el cuadro REAL de diciembre 2025 (docs/) como punto de partida,
//!   * registra novedades de enero a diciembre 2026, genera y cierra cada mes,
//!   * prueba cada regla de validación con datos erróneos,
//!   * prueba que el verificador de fidelidad detecta alteraciones del formato,
//!   * crea una corrección (V1) y comprueba que la V0 cerrada no cambia,
//!   * concilia con un listado de Syscolegios y genera las hojas de soporte.
//!
//! Usa Microsoft Excel y tarda varios minutos, por eso no corre con `cargo test`:
//!     cargo test --release --test integral -- --ignored --nocapture
//! Resultado: docs/evidencias/REPORTE_PRUEBAS.md y docs/evidencias/archivos_prueba/

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use fcol31::dominio::calculo as R;
use fcol31::dominio::conciliacion as SY;
use fcol31::dominio::formato as F;
use fcol31::dominio::validacion as V;
use fcol31::excel::{com, fidelidad, generador, plantilla};
use fcol31::nucleo::rutas::PLANTILLA_ORIGINAL_NOMBRE;
use fcol31::nucleo::{Db, Rutas};
use fcol31::servicios::{self as S, Ctx};
use fcol31::xlsx::{Libro, Valor};
use serde_json::{Map, Value, json};

type Prueba = Result<String, String>;
type Caso = (&'static str, fn(&Entorno) -> Prueba);

macro_rules! afirmar {
    ($cond:expr, $($msg:tt)+) => {
        if !$cond {
            return Err(format!($($msg)+));
        }
    };
}

fn e<T, E: std::fmt::Display>(r: Result<T, E>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}

struct Entorno {
    raiz: PathBuf,
    rutas: Rutas,
    db: Db,
    dic_real: PathBuf,
    archivos: PathBuf,
}

impl Entorno {
    fn ctx(&self) -> Ctx<'_> {
        Ctx { rutas: &self.rutas, db: &self.db }
    }

    #[expect(clippy::too_many_arguments, reason = "mismos datos que el ayudante nov() de la prueba original")]
    fn nov(
        &self,
        pid: i64,
        tipo: &str,
        fecha: &str,
        curso: &str,
        nombre: &str,
        di: &str,
        extra: &[(&str, &str)],
    ) -> Result<i64, String> {
        let mut d = Map::new();
        d.insert("tipo".into(), json!(tipo));
        d.insert("fecha".into(), json!(fecha));
        let codigo = 900 + di.parse::<i64>().unwrap_or(0) % 100;
        d.insert("codigo".into(), json!(codigo.to_string()));
        d.insert("curso".into(), json!(curso));
        d.insert("nombres".into(), json!(nombre));
        d.insert("di".into(), json!(di));
        for (k, v) in extra {
            d.insert((*k).into(), json!(v));
        }
        e(S::novedades::guardar_novedad(&self.ctx(), pid, &d, None))
    }

    fn generar(&self, pid: i64) -> Result<Value, String> {
        e(generador::generar(&self.db, &self.rutas, &self.ctx().listas(), pid))
    }

    fn generar_y_cerrar(&self, pid: i64) -> Result<Value, String> {
        let r = self.generar(pid)?;
        if r["ok"] != json!(true) {
            let v: Vec<String> = r["validaciones"]
                .as_array()
                .map(|a| a.iter().take(5).map(|v| format!("{} {} {}", v["codigo"], v["celda"], v["regla"])).collect())
                .unwrap_or_default();
            return Err(format!("Generación falló: {} {v:?}", r["mensaje"]));
        }
        afirmar!(
            r["paginas_estadistico"] == json!(1),
            "Estadístico debe quedar en 1 página ({})",
            r["paginas_estadistico"]
        );
        let c = e(S::versiones::cerrar_periodo(&self.ctx(), pid))?;
        let pdf = c["pdf"].as_str().unwrap_or("");
        afirmar!(!pdf.is_empty() && self.rutas.reportes_dir.join(pdf).exists(), "El PDF debe generarse al cerrar");
        Ok(r)
    }

    fn codigos(&self, pid: i64) -> Result<HashSet<(String, String)>, String> {
        Ok(e(V::validar(&self.db, pid, &self.ctx().listas()))?
            .into_iter()
            .map(|v| (v.severidad.to_string(), v.codigo.to_string()))
            .collect())
    }

    fn pid(&self, anio: i64, mes: i64) -> Result<i64, String> {
        e(R::periodo_por_mes(&self.db, anio, mes))?.map(|p| p.id).ok_or_else(|| format!("No existe {mes}/{anio}"))
    }

    fn copiar(&self, origen: &Path) -> Result<(), String> {
        let destino = self.archivos.join(origen.file_name().unwrap_or_default());
        e(fs::copy(origen, destino)).map(|_| ())
    }

    fn archivo(&self, rel: &Value) -> PathBuf {
        self.rutas.reportes_dir.join(rel.as_str().unwrap_or(""))
    }
}

fn matriculas(ctx: &Ctx<'_>, pid: i64, datos: Vec<Value>) -> Result<(), String> {
    e(S::periodos::guardar_matriculas(ctx, pid, &datos))
}

fn texto(v: &Valor) -> String {
    match v {
        Valor::Vacio => String::new(),
        o => o.to_string(),
    }
}

// ====================================================================== pruebas
fn p01(en: &Entorno) -> Prueba {
    let original = e(en.rutas.plantilla_original())?;
    let antes = e(plantilla::sha256(&original))?;
    e(plantilla::preparar(&en.rutas, true))?;
    afirmar!(e(plantilla::sha256(&original))? == antes, "El formato original cambió");
    let mut permitidas: HashMap<String, HashSet<String>> = HashMap::new();
    for (h, rg) in F::CELDAS_EJEMPLO {
        permitidas.entry(h.into()).or_default().extend(fcol31::xlsx::coord::celdas_de(rg));
    }
    let op = fidelidad::Opciones { permitidas, ..Default::default() };
    let difs =
        e(fidelidad::comparar(&e(Libro::abrir(&original))?, &e(Libro::abrir(&en.rutas.plantilla_limpia))?, &op))?;
    afirmar!(difs.is_empty(), "Diferencias: {:?}", &difs[..difs.len().min(3)]);
    let libro = e(Libro::abrir(&en.rutas.plantilla_limpia))?;
    let est = e(libro.hoja(F::HOJA_EST))?;
    afirmar!(est.valor("C39").es_vacio() && est.valor("G39").es_vacio(), "C39/G39 no se limpiaron");
    afirmar!(e(libro.hoja(F::HOJA_DET))?.valor("G11").es_vacio(), "G11 no se limpió");
    Ok(format!("SHA-256 original {}… sin cambios; 0 diferencias de formato", &antes[..12]))
}

fn p02(en: &Entorno) -> Prueba {
    e(en.db.iniciar())?;
    let cfg = json!({"rector_nombre": "Nombre Rectora Prueba", "rector_cargo": "Rectora",
                     "secretaria_nombre": "Nombre Secretario Prueba", "secretaria_cargo": "Secretario Académico"});
    e(en.db.guardar_config(cfg.as_object().unwrap_or(&Map::new())))?;
    let r = e(S::importacion::importar_cuadro(&en.ctx(), &en.dic_real, 2025, 12, None, None))?;
    let t = &r["total"];
    afirmar!(t["C"] == json!(522) && t["G"] == json!(9) && t["K"] == json!(513), "Totales importados {t}");
    afirmar!(r["avisos"].as_array().is_some_and(Vec::is_empty), "Avisos: {}", r["avisos"]);
    Ok("C=522, G=9, K=513 (igual al TOTAL del archivo enviado)".into())
}

fn p03(en: &Entorno) -> Prueba {
    let ctx = en.ctx();
    let pid = e(S::periodos::crear_periodo(&ctx, 2026, 1))?.id;
    let dic = e(R::cuadro(&en.db, en.pid(2025, 12)?))?.cursos;
    matriculas(&ctx, pid, F::CURSOS.iter().map(|c| json!({"curso": c, "valor": dic[c].k})).collect())?;
    // 12 ingresos en Jd01 (la tabla trae 3 filas: se insertan 9) y 2 en 101
    for i in 0..12 {
        en.nov(
            pid,
            "ingreso",
            &format!("{}-01-2026", 10 + i),
            "Jd01",
            &format!("APELLIDO{:02} PRUEBA NOMBRE", 12 - i),
            &(3000 + i).to_string(),
            &[("obs_lista", "Asignación SED")],
        )?;
    }
    en.nov(
        pid,
        "ingreso",
        "20-01-2026",
        "101",
        "ZAPATA PRUEBA ANA",
        "3100",
        &[("obs_lista", "Tutela"), ("obs_detalle", "Soporte adjunto")],
    )?;
    en.nov(
        pid,
        "ingreso",
        "21-01-2026",
        "101",
        "ALVAREZ PRUEBA LUIS",
        "3101",
        &[("obs_lista", "Reintegro"), ("nacionalidad", "Venezolana"), ("alianza_colegio", "Jaime Garzón")],
    )?;
    en.nov(pid, "repitente", "21-01-2026", "101", "ALVAREZ PRUEBA LUIS", "3101", &[("obs_lista", "Estudiante nuevo")])?;
    en.nov(pid, "cambio", "22-01-2026", "Jd01", "MORA PRUEBA EVA", "3200", &[("curso_destino", "Jd02")])?;
    en.nov(
        pid,
        "pendiente",
        "31-01-2026",
        "501",
        "RUIZ PRUEBA TEO",
        "3300",
        &[("obs_lista", "Pendiente firma acudiente")],
    )?;
    en.nov(pid, "pendiente", "31-01-2026", "301", "CANO PRUEBA SOL", "3301", &[])?;
    en.nov(pid, "extranjero", "15-01-2026", "701", "PAZ PRUEBA EDUARDO", "4899000", &[("nacionalidad", "Venezolana")])?;
    let q = e(R::cuadro(&en.db, pid))?;
    let c = &q.cursos;
    afirmar!(c["Jd01"].f() == 12 && c["Jd01"].j() == -1 && c["Jd02"].j() == 1, "Columnas F/J de Jd01-Jd02");
    afirmar!(c["Jd01"].k == dic["Jd01"].k + 12 - 1, "Fórmula K = C+D+F−G−H+J");
    afirmar!(c["101"].e() == 1 && c["101"].k == dic["101"].k + 2, "Repitentes (E) no suman al TOTAL");
    afirmar!(c["501"].d() == 1 && c["501"].k == dic["501"].k + 1, "Antiguos pendientes (D) suman");
    afirmar!(q.total.j() == 0, "Σ J = 0");
    let r = en.generar_y_cerrar(pid)?;
    let archivo = en.archivo(&r["archivo"]);
    let libro = e(Libro::abrir(&archivo))?;
    let (est, det) = (e(libro.hoja(F::HOJA_EST))?, e(libro.hoja(F::HOJA_DET))?);
    afirmar!(
        est.valor("D1")
            == Valor::Texto("COLEGIO LAS MARGARITAS IED\nINFORME ESTADÍSTICO MES DE ENERO\nFECHA (31-01-2026)".into()),
        "Encabezado D1: {:?}",
        est.valor("D1")
    );
    afirmar!(det.valor("E2") == est.valor("D1"), "Encabezado del detalle = estadístico");
    let nombres: Vec<String> = (11..25).map(|r| texto(&det.valor(&format!("E{r}")))).collect();
    afirmar!(
        nombres[0] == "APELLIDO01 PRUEBA NOMBRE"
            && nombres[11] == "APELLIDO12 PRUEBA NOMBRE"
            && nombres[12] == "ALVAREZ PRUEBA LUIS",
        "Orden por curso y apellido: {nombres:?}"
    );
    let consecutivos: Vec<i64> =
        (11..25).filter_map(|r| det.valor(&format!("A{r}")).numero().map(|x| x as i64)).collect();
    afirmar!(consecutivos == (1..=14).collect::<Vec<_>>(), "Consecutivos 1..14: {consecutivos:?}");
    afirmar!(texto(&det.valor("B11")) == "21-01-2026", "Fecha DD-MM-AAAA ({:?})", det.valor("B11"));
    afirmar!(
        r["filas_insertadas"] == json!(12),
        "Filas insertadas {} (11 ingresos + 1 pendiente)",
        r["filas_insertadas"]
    );
    // Pedidos del colegio: sin nota de Syscolegios, sin colores, solo tablas con información
    afirmar!(est.valor("B4").es_vacio() && det.valor("B5").es_vacio(), "La nota amarilla de Syscolegios no debe ir");
    let sin_relleno = |coord: &str| {
        let (f, c) = fcol31::xlsx::coord::celda(coord).unwrap_or((1, 1));
        let xf = est.celdas.get(&(f, c)).map(|x| x.estilo);
        let x = xf.map(|i| libro.estilos.xf(i)).unwrap_or_default();
        !matches!(libro.estilos.relleno(x.relleno), fcol31::xlsx::estilos::Relleno::Patron { tipo: Some(_), .. })
    };
    afirmar!(sin_relleno("B4") && sin_relleno("D47"), "Sin rellenos de color (B4, D47)");
    let titulos: Vec<String> = (1..=det.maximos().0)
        .filter_map(|r| det.valor(&format!("A{r}")).texto().map(str::to_string))
        .filter(|t| t.starts_with("Novedades") || t.starts_with("Consolidado"))
        .collect();
    afirmar!(
        titulos
            == [
                "Novedades ingresos:",
                "Novedades cambio grado / curso:",
                "Novedades estudiantes repitentes:",
                "Novedades estudiantes antiguos pendientes por formalizar matrícula:"
            ],
        "Solo tablas con información: {titulos:?}"
    );
    let alto = est.config_pagina.iter().find(|(k, _)| k == "fitToHeight").map(|(_, v)| v.as_str());
    afirmar!(est.ajuste_a_pagina && matches!(alto, None | Some("1")), "Estadístico en 1 página");
    en.copiar(&archivo)?;
    Ok(format!(
        "{}: 12 filas insertadas, orden correcto, {} tablas con información, sin colores ni nota; Estadístico 1 página, Detalle {}",
        archivo.file_name().unwrap_or_default().to_string_lossy(),
        titulos.len(),
        r["paginas_detalle"]
    ))
}

fn p04(en: &Entorno) -> Prueba {
    let ctx = en.ctx();
    let pid = e(S::periodos::crear_periodo(&ctx, 2030, 1))?.id;
    afirmar!(en.codigos(pid)?.contains(&("error".into(), "V06".into())), "V06 matriculados vacíos");
    matriculas(&ctx, pid, F::CURSOS.iter().map(|c| json!({"curso": c, "valor": 1})).collect())?;
    let n1 = en.nov(pid, "retiro", "05-01-2030", "Noveno A", "PRUEBA CURSO MALO", "1", &[])?;
    let n2 = en.nov(pid, "retiro", "06-01-2030", "101", "PRUEBA LISTA", "2", &[("obs_lista", "Se fue")])?;
    en.nov(pid, "retiro", "07-01-2030", "101", "PRUEBA DOBLE", "2", &[("obs_lista", "Otro")])?;
    en.nov(pid, "ingreso", "15-02-2030", "201", "PRUEBA FECHA", "3", &[("obs_lista", "Tutela")])?;
    en.nov(pid, "repitente", "10-01-2030", "301", "PRUEBA REP A", "4", &[])?;
    en.nov(pid, "repitente", "10-01-2030", "301", "PRUEBA REP B", "5", &[])?;
    en.nov(pid, "reprobado", "10-01-2030", "401", "PRUEBA REPROB", "6", &[])?;
    en.nov(pid, "cambio", "10-01-2030", "501", "PRUEBA CAMBIO", "7", &[("curso_destino", "501")])?;
    let mut d = Map::new();
    for (k, v) in [("tipo", "desercion"), ("fecha", "10-01-2030"), ("curso", "601"), ("nombres", ""), ("di", "8")] {
        d.insert(k.into(), json!(v));
    }
    e(S::novedades::guardar_novedad(&ctx, pid, &d, None))?;
    let cod = en.codigos(pid)?;
    let mut casos = Vec::new();
    for (sev, c) in [
        ("error", "V16"),
        ("error", "V17"),
        ("error", "V18"),
        ("error", "V20"),
        ("error", "V05"),
        ("error", "V15"),
        ("error", "V09"),
        ("error", "V11"),
        ("advertencia", "V22"),
    ] {
        afirmar!(cod.contains(&(sev.into(), c.into())), "No se detectó ({sev}, {c}). Detectados: {cod:?}");
        casos.push(c);
    }
    let vs = e(V::validar(&en.db, pid, &ctx.listas()))?;
    let v = vs.iter().find(|x| x.codigo == "V16" && x.valor == "Noveno A").ok_or("V16 sin «Noveno A»")?;
    afirmar!(
        v.hoja == F::HOJA_DET && v.celda.starts_with('D') && !v.correccion.is_empty(),
        "Mensaje con hoja/celda/corrección"
    );
    let r = en.generar(pid)?;
    afirmar!(
        r["ok"] == json!(false) && r["validaciones"].as_array().is_some_and(|a| !a.is_empty()),
        "Con errores no se debe generar"
    );
    e(S::novedades::eliminar_novedad(&ctx, pid, n1))?;
    e(S::novedades::eliminar_novedad(&ctx, pid, n2))?;
    e(S::periodos::eliminar_periodo(&ctx, pid))?;
    casos.sort();
    casos.dedup();
    Ok(format!("Detectadas: {}; la generación se bloquea con errores", casos.join(", ")))
}

fn p05(en: &Entorno) -> Prueba {
    let ctx = en.ctx();
    let ene = e(R::cuadro(&en.db, en.pid(2026, 1)?))?.cursos;
    let pid = e(S::periodos::crear_periodo(&ctx, 2026, 2))?.id;
    let c = e(R::cuadro(&en.db, pid))?.cursos;
    afirmar!(F::CURSOS.iter().all(|k| c[k].c == Some(ene[k].k)), "C(feb) ≠ K(ene)");
    let k201 = ene["201"].k;
    matriculas(&ctx, pid, vec![json!({"curso": "201", "valor": k201 + 1})])?;
    afirmar!(en.codigos(pid)?.contains(&("error".into(), "V10".into())), "V10 sin justificación");
    matriculas(
        &ctx,
        pid,
        vec![json!({"curso": "201", "valor": k201 + 1, "justificacion": "Ajuste confirmado con SIMAT"})],
    )?;
    let cod = en.codigos(pid)?;
    afirmar!(
        cod.contains(&("advertencia".into(), "V10".into())) && !cod.contains(&("error".into(), "V10".into())),
        "V10 con justificación"
    );
    matriculas(&ctx, pid, vec![json!({"curso": "201", "valor": null})])?;
    en.nov(
        pid,
        "retiro",
        "10-02-2026",
        "Jd02",
        "LOPEZ PRUEBA MIA",
        "3400",
        &[
            ("obs_lista", "Cambio de establecimiento educativo"),
            ("alianza_colegio", "Jaime Garzón"),
            ("obs_detalle", "Jaime Garzón"),
        ],
    )?;
    // Flujo de versiones: enviar V0 (sin PDF) → piden ajustes → V1 → aprobar y cerrar (PDF de la V1)
    let env = e(S::versiones::enviar_version(&ctx, pid))?;
    afirmar!(e(R::periodo(&en.db, pid))?.estado == "enviado", "La V0 debe quedar enviada");
    let v0 = en.archivo(&env["archivo"]);
    afirmar!(!v0.with_extension("pdf").exists(), "No debe haber PDF al enviar");
    let hash_v0 = e(plantilla::sha256(&v0))?;
    e(S::versiones::solicitar_ajustes(&ctx, pid, &json!("Corregir el país del retiro")))?;
    let p = e(R::periodo(&en.db, pid))?;
    afirmar!(p.version == 1 && p.estado == "borrador", "Debe abrirse la V1");
    en.nov(
        pid,
        "retiro",
        "12-02-2026",
        "101",
        "ALVAREZ PRUEBA LUIS",
        "3101",
        &[("obs_lista", "Cambio de país"), ("obs_detalle", "Venezuela")],
    )?;
    let g = en.generar_y_cerrar(pid)?;
    afirmar!(g["archivo"].as_str().is_some_and(|a| a.ends_with("_V1.xlsx")), "Archivo V1: {}", g["archivo"]);
    afirmar!(e(plantilla::sha256(&v0))? == hash_v0, "El Excel V0 enviado no debe cambiar");
    Ok(format!(
        "41 cursos con C = TOTAL de enero; V0 enviada sin PDF → ajustes → V1 aprobada con PDF; total {}",
        e(R::cuadro(&en.db, pid))?.total.k()
    ))
}

fn p06(en: &Entorno) -> Prueba {
    let ctx = en.ctx();
    for mes in 3..=12 {
        let pid = e(S::periodos::crear_periodo(&ctx, 2026, mes))?.id;
        if mes == 5 {
            en.nov(
                pid,
                "desercion",
                "20-05-2026",
                "1001",
                "GOMEZ PRUEBA DESERTOR",
                "3500",
                &[("obs_lista", "Inasistencia (acta adjunta)")],
            )?;
        }
        if mes == 4 || mes == 9 {
            en.nov(
                pid,
                "retiro",
                &format!("15-{mes:02}-2026"),
                "601",
                &format!("RETIRO PRUEBA MES{mes}"),
                &(3600 + mes).to_string(),
                &[("obs_lista", "Cambio de ciudad")],
            )?;
        }
        if mes == 11 {
            for (i, cu) in ["201", "401", "901"].iter().enumerate() {
                let extra: &[(&str, &str)] = if i == 0 { &[("obs_lista", "Extraedad")] } else { &[] };
                en.nov(
                    pid,
                    "reprobado",
                    "26-11-2026",
                    cu,
                    &format!("REPROBADO PRUEBA {i}"),
                    &(3700 + i).to_string(),
                    extra,
                )?;
            }
        }
        if mes == 12 {
            en.nov(
                pid,
                "retiro",
                "05-12-2026",
                "901",
                "REPROBADO PRUEBA 2",
                "3702",
                &[("obs_lista", "Cambio de establecimiento educativo")],
            )?;
            en.nov(pid, "pendiente", "15-12-2026", "1101", "PENDIENTE PRUEBA DIC", "3800", &[])?;
        }
        en.generar_y_cerrar(pid)?;
    }
    let pid = en.pid(2026, 12)?;
    let t = e(R::filas_detalle(&en.db, pid))?;
    afirmar!(t["cons_desercion"].len() == 1, "Consolidado desertores = 1");
    afirmar!(t["cons_retiro"].len() == 5, "Consolidado retiros = 5 ({})", t["cons_retiro"].len());
    afirmar!(t["cons_reprobado"].len() == 3, "Consolidado reprobados = 3");
    let rep = t["cons_reprobado"].iter().find(|f| f.f.as_deref() == Some("3702")).ok_or("reprobado 3702")?;
    afirmar!(
        rep.h.as_deref().unwrap_or("").contains("Fecha de retiro: 05-12-2026"),
        "Fecha de retiro del reprobado (Instructivo D82)"
    );
    afirmar!(t["cons_alianza"].len() == 2, "Traslados Alianza = 2");
    let ext: HashMap<&str, &str> =
        t["cons_extranjero"].iter().map(|f| (f.e.as_str(), f.h.as_deref().unwrap_or(""))).collect();
    afirmar!(
        ext.get("ALVAREZ PRUEBA LUIS") == Some(&"Retirado") && ext.get("PAZ PRUEBA EDUARDO") == Some(&"Activo"),
        "Extranjeros {ext:?}"
    );
    afirmar!(e(R::cuadro(&en.db, en.pid(2026, 11)?))?.total.col("I") == 3, "Reprobados en noviembre (columna I)");
    let rel: String = e(en.db.con().query_row(
        "SELECT archivo FROM generacion WHERE periodo_id=? ORDER BY id DESC LIMIT 1",
        [pid],
        |r| r.get(0),
    ))?;
    let archivo = en.rutas.reportes_dir.join(&rel);
    let det = e(e(Libro::abrir(&archivo))?.hoja(F::HOJA_DET))?;
    let textos: Vec<String> = det.celdas.values().map(|c| texto(&c.valor)).filter(|t| !t.is_empty()).collect();
    afirmar!(textos.iter().any(|t| t.contains("Fecha de retiro: 05-12-2026")), "Fecha de retiro escrita en el archivo");
    afirmar!(textos.iter().any(|t| t.starts_with("Consolidado retiros año 2026")), "Año en títulos de consolidados");
    en.copiar(&archivo)?;
    let serie = e(S::consultas::serie(&ctx, Some(2026)))?;
    let totales: Vec<String> = serie
        .as_array()
        .map(|a| {
            a.iter()
                .map(|s| {
                    format!("{} {}", s["etiqueta"].as_str().unwrap_or("").chars().take(3).collect::<String>(), s["K"])
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(format!("12 meses generados y cerrados; totales: {}", totales.join(", ")))
}

fn p07(en: &Entorno) -> Prueba {
    let ctx = en.ctx();
    let pid = en.pid(2026, 12)?;
    let v0: String =
        e(en.db
            .con()
            .query_row("SELECT archivo FROM version_cerrada WHERE periodo_id=? AND version=0", [pid], |r| r.get(0)))?;
    let v0 = en.rutas.reportes_dir.join(v0);
    let hash_v0 = e(plantilla::sha256(&v0))?;
    let r = e(S::versiones::solicitar_ajustes(&ctx, pid, &json!("La oficina central pidió ajustar un retiro")))?;
    afirmar!(r["version"] == json!(1), "Versión 1");
    en.nov(pid, "retiro", "10-12-2026", "1101", "CORRECCION PRUEBA", "3900", &[("obs_lista", "Cambio de localidad")])?;
    let g = en.generar_y_cerrar(pid)?;
    afirmar!(g["archivo"].as_str().is_some_and(|a| a.ends_with("_V1.xlsx")), "Nombre V1: {}", g["archivo"]);
    afirmar!(e(plantilla::sha256(&v0))? == hash_v0, "El archivo V0 cambió");
    afirmar!(e(fs::metadata(&v0))?.permissions().readonly(), "El archivo V0 debe ser de solo lectura");
    let mut d = Map::new();
    d.insert("tipo".into(), json!("ingreso"));
    d.insert("curso".into(), json!("101"));
    afirmar!(S::novedades::guardar_novedad(&ctx, pid, &d, None).is_err(), "Se pudo modificar un período cerrado");
    let vs: Vec<i64> = e(en
        .db
        .con()
        .prepare("SELECT version FROM version_cerrada WHERE periodo_id=? ORDER BY version")
        .and_then(|mut st| st.query_map([pid], |r| r.get(0))?.collect()))?;
    en.copiar(&en.archivo(&g["archivo"]))?;
    Ok(format!("V0 intacta (SHA-256 {}…, solo lectura); versiones cerradas: {vs:?}", &hash_v0[..12]))
}

fn p08(en: &Entorno) -> Prueba {
    let c = e(S::consultas::comparar(&en.ctx(), en.pid(2025, 12)?, en.pid(2026, 12)?))?;
    let (a, b) = (c["total_a"]["K"].as_i64().unwrap_or(0), c["total_b"]["K"].as_i64().unwrap_or(0));
    afirmar!(c["variacion_total"] == json!(b - a), "Variación total");
    afirmar!(c["filas"].as_array().is_some_and(|f| f.len() == 41), "41 cursos");
    Ok(format!("Dic 2025 {a} → Dic 2026 {b} (variación {:+})", b - a))
}

/// Reescribe un .xlsx quitando de cada hoja las listas desplegables y el encabezado/pie
/// (lo que perdía openpyxl al guardar, causa de que la escritura se haga con Excel).
fn quitar_listas_y_encabezado(origen: &Path, destino: &Path) -> Result<(), String> {
    let mut zin = e(zip::ZipArchive::new(e(fs::File::open(origen))?))?;
    let mut zout = zip::ZipWriter::new(e(fs::File::create(destino))?);
    let re = e(regex::Regex::new(
        r"(?s)<dataValidations.*?</dataValidations>|<extLst>.*?</extLst>|<headerFooter.*?</headerFooter>",
    ))?;
    for i in 0..zin.len() {
        let mut f = e(zin.by_index(i))?;
        let nombre = f.name().to_string();
        let mut datos = Vec::new();
        e(f.read_to_end(&mut datos))?;
        if nombre.starts_with("xl/worksheets/sheet") {
            datos = re.replace_all(&String::from_utf8_lossy(&datos), "").into_owned().into_bytes();
        }
        e(zout.start_file(nombre, zip::write::SimpleFileOptions::default()))?;
        e(zout.write_all(&datos))?;
    }
    e(zout.finish()).map(|_| ())
}

fn p09(en: &Entorno) -> Prueba {
    let rel: String =
        e(en.db.con().query_row("SELECT archivo FROM generacion ORDER BY id DESC LIMIT 1", [], |r| r.get(0)))?;
    let origen = en.rutas.reportes_dir.join(rel);
    let tmp = e(tempfile::tempdir())?;
    let limpia = e(Libro::abrir(&en.rutas.plantilla_limpia))?;
    // a) sin listas desplegables ni encabezado/pie (lo que hacía openpyxl al guardar)
    let a = tmp.path().join("sin_listas.xlsx");
    quitar_listas_y_encabezado(&origen, &a)?;
    let mut perm = HashMap::new();
    perm.insert(F::HOJA_EST.to_string(), HashSet::from(["*".to_string()]));
    let da = e(fidelidad::comparar(
        &limpia,
        &e(Libro::abrir(&a))?,
        &fidelidad::Opciones { permitidas: perm, ..Default::default() },
    ))?;
    let aspectos: HashSet<String> = da.iter().map(|d| d.aspecto.clone()).collect();
    afirmar!(
        aspectos.iter().any(|x| x.contains("lista")) && aspectos.iter().any(|x| x.contains("encabezado")),
        "Sin listas: {aspectos:?}"
    );
    // b) alterar una fórmula oficial y escribir fuera del formato
    let b = tmp.path().join("alterado.xlsx");
    e(fs::copy(&en.rutas.plantilla_limpia, &b))?;
    e(com::ejecutar(&json!({"archivo": b.to_string_lossy(), "guardar": true, "escribir": [
        {"hoja": F::HOJA_EST, "celda": "K10", "valor": 5, "texto": false},
        {"hoja": F::HOJA_EST, "celda": "M60", "valor": "nota", "texto": false}]})))?;
    let db_ = e(fidelidad::comparar(&limpia, &e(Libro::abrir(&b))?, &fidelidad::Opciones::default()))?;
    let celdas: HashSet<(String, String)> = db_.iter().map(|d| (d.celda.clone(), d.aspecto.clone())).collect();
    afirmar!(
        celdas.contains(&("K10".into(), "fórmula oficial".into())) && celdas.iter().any(|(c, _)| c == "M60"),
        "Alteraciones: {celdas:?}"
    );
    let mut lista: Vec<String> = aspectos.into_iter().collect();
    lista.sort();
    Ok(format!("sin listas ni encabezado → {lista:?}; fórmula K10 alterada y texto en M60 detectados"))
}

fn p10(en: &Entorno) -> Prueba {
    let mut archivos: Vec<PathBuf> = e(fs::read_dir(&en.archivos))?
        .filter_map(|x| x.ok().map(|x| x.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "xlsx"))
        .collect();
    archivos.sort();
    afirmar!(!archivos.is_empty(), "No hay archivos de prueba");
    let mut detalles = Vec::new();
    for a in &archivos {
        let res = e(com::ejecutar(&json!({"archivo": a.to_string_lossy(), "guardar": false,
            "leer": [{"clave": "k", "hoja": F::HOJA_EST, "rango": "K47"}, {"clave": "hojas", "hoja": F::HOJA_EST, "rango": "D1"}]})))?;
        let k = res["lecturas"]["k"][0][0].as_f64().unwrap_or(-1.0) as i64;
        let libro = e(Libro::abrir(a))?;
        let oficiales: Vec<String> = libro.nombres().into_iter().filter(|s| F::HOJAS.contains(&s.as_str())).collect();
        let oculta = libro.hojas.iter().any(|h| h.nombre == F::HOJA_LISTAS && h.estado == "hidden");
        afirmar!(oficiales == F::HOJAS && oculta, "Hojas oficiales y Hoja1 oculta: {:?}", libro.nombres());
        detalles.push(format!("{}: K47={k}", a.file_name().unwrap_or_default().to_string_lossy()));
    }
    Ok(detalles.join("; "))
}

/// Escribe un .xlsx mínimo (una hoja, textos en línea) para probar la lectura del listado.
fn escribir_xlsx(ruta: &Path, filas: &[Vec<Value>]) -> Result<(), String> {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut hoja = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
    );
    for (i, f) in filas.iter().enumerate() {
        hoja.push_str(&format!(r#"<row r="{}">"#, i + 1));
        for (j, v) in f.iter().enumerate() {
            let r = format!("{}{}", fcol31::xlsx::coord::letra(j as u32 + 1), i + 1);
            match v {
                Value::Number(n) => hoja.push_str(&format!(r#"<c r="{r}"><v>{n}</v></c>"#)),
                Value::String(s) => {
                    hoja.push_str(&format!(r#"<c r="{r}" t="inlineStr"><is><t>{}</t></is></c>"#, esc(s)))
                }
                _ => {}
            }
        }
        hoja.push_str("</row>");
    }
    hoja.push_str("</sheetData></worksheet>");
    let partes = [
        ("[Content_Types].xml", r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#.to_string()),
        ("_rels/.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.to_string()),
        ("xl/workbook.xml", r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sheet" sheetId="1" r:id="rId1"/></sheets></workbook>"#.to_string()),
        ("xl/_rels/workbook.xml.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#.to_string()),
        ("xl/worksheets/sheet1.xml", hoja),
    ];
    let mut z = zip::ZipWriter::new(e(fs::File::create(ruta))?);
    for (n, c) in partes {
        e(z.start_file(n, zip::write::SimpleFileOptions::default()))?;
        e(z.write_all(c.as_bytes()))?;
    }
    e(z.finish()).map(|_| ())
}

fn p11(en: &Entorno) -> Prueba {
    let ctx = en.ctx();
    // Diciembre real con su listado (hoja «Reporte Syscolegios») como punto de partida, en un año aparte
    let nombre = en.dic_real.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let r = e(S::importacion::importar_cuadro(&ctx, &en.dic_real, 2040, 12, Some(&nombre), None))?;
    afirmar!(r["listado"]["total"] == json!(513), "Listado de diciembre importado: {}", r["listado"]);
    let dic_pid = en.pid(2040, 12)?;
    let lst_dic = e(SY::listado_de(&en.db, dic_pid))?.ok_or("sin listado de diciembre")?;
    let q_dic = e(R::cuadro(&en.db, dic_pid))?.cursos;
    let mut c_dic: HashMap<&str, i64> = HashMap::new();
    for est in &lst_dic.estudiantes {
        *c_dic.entry(est.curso.as_str()).or_default() += 1;
    }
    afirmar!(
        F::CURSOS.iter().all(|k| c_dic.get(k).copied().unwrap_or(0) == q_dic[k].k),
        "Listado real de diciembre = cuadro de diciembre"
    );
    // Enero simulado desde el listado real: promoción, 11° graduados, 7 repitentes, 1 retiro, 39 ingresos.
    // Los repitentes y el retirado se eligen por posición (los primeros que no son de 11°): el repositorio
    // no guarda documentos de estudiantes reales.
    let no_once: Vec<&str> =
        lst_dic.estudiantes.iter().filter(|e| !e.curso.starts_with("11")).map(|e| e.doc.as_str()).collect();
    afirmar!(no_once.len() > 8, "El listado de diciembre debe tener estudiantes fuera de 11°");
    let repro: HashSet<&str> = no_once[..7].iter().copied().collect();
    let retirado = no_once[7];
    let promover = |cu: &str| -> Option<String> {
        if let Some(r) = cu.strip_prefix("Jd") {
            return Some(format!("Tr{r}"));
        }
        if cu.starts_with("Tr") {
            return Some("101".into());
        }
        let g: i64 = cu[..cu.len() - 2].parse().unwrap_or(0);
        (g != 11).then(|| format!("{}01", g + 1))
    };
    let mut filas = vec![
        vec![json!("LISTADO GENERAL DE ESTUDIANTES GENERADO EL 2041-01-30 10:15:00")],
        ["Curso", "Doc", "Apellidos", "Nombres", "Codigo", "Edad del Estudiante", "Género del Estudiante"]
            .iter()
            .map(|x| json!(x))
            .collect(),
    ];
    for est in &lst_dic.estudiantes {
        if est.doc == retirado {
            continue;
        }
        let cu = if repro.contains(est.doc.as_str()) { Some(est.curso.clone()) } else { promover(&est.curso) };
        if let Some(cu) = cu {
            filas.push(vec![
                json!(cu),
                json!(est.doc),
                json!(est.apellidos),
                json!(est.nombres),
                json!(est.codigo),
                json!(est.edad.unwrap_or(0) + 1),
                json!(if est.genero.as_deref() == Some("F") { "Femenino" } else { "Masculino" }),
            ]);
        }
    }
    for i in 0..39 {
        filas.push(vec![
            json!(if i < 20 { "Jd01" } else { "Jd02" }),
            json!(format!("99000{i:04}")),
            json!(format!("NUEVO{i:02} PRUEBA")),
            json!("ESTUDIANTE"),
            json!(format!("{}", 1100 + i)),
            json!(4 + i % 2),
            json!(if i % 2 == 1 { "Femenino" } else { "Masculino" }),
        ]);
    }
    let ruta = en.rutas.base.join("listado_enero.xlsx");
    escribir_xlsx(&ruta, &filas)?;
    let pid = e(S::periodos::crear_periodo(&ctx, 2041, 1))?.id;
    let g = e(S::syscolegios::guardar_listado(&ctx, pid, &ruta, "listado_enero.xlsx"))?;
    afirmar!(g["total"] == json!(519), "Listado de enero (519): {}", g["total"]);
    let c = e(SY::conciliar(&en.db, pid))?;
    let n: HashMap<&str, usize> = c.sugerencias.iter().map(|(k, v)| (*k, v.len())).collect();
    let esperado: HashMap<&str, usize> =
        [("ingreso", 39), ("retiro", 1), ("cambio", 0), ("repitente", 7), ("pendiente", 0)].into();
    afirmar!(c.graduados == 32 && n == esperado, "Sugerencias {n:?}, graduados {}", c.graduados);
    for tipo in ["ingreso", "retiro", "repitente"] {
        let docs: Vec<Value> = c.sugerencias[tipo].iter().map(|s| json!(s.est.doc)).collect();
        e(S::syscolegios::registrar_sugerencias(&ctx, pid, &json!(tipo), &docs))?;
    }
    for nv in e(R::novedades(&en.db, pid, None))? {
        let mut d = match e(serde_json::to_value(&nv))? {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        d.insert("fecha".into(), json!("20-01-2041"));
        if nv.tipo == "ingreso" || nv.tipo == "retiro" {
            d.insert(
                "obs_lista".into(),
                json!(if nv.tipo == "ingreso" { "Asignación SED" } else { "Cambio de ciudad" }),
            );
        }
        e(S::novedades::guardar_novedad(&ctx, pid, &d, Some(nv.id)))?;
    }
    e(S::syscolegios::matriculados_desde_listado(&ctx, pid))?;
    let q = e(R::cuadro(&en.db, pid))?.total;
    afirmar!(
        q.col("C") == 481 && q.k() == 519,
        "Matriculados desde Syscolegios: C={} K={} (enero real: C=481)",
        q.col("C"),
        q.k()
    );
    let sy = ["V27", "V28", "V29", "V30", "V31", "V32"];
    let avisos: Vec<String> = e(V::validar(&en.db, pid, &ctx.listas()))?
        .into_iter()
        .filter(|v| sy.contains(&v.codigo))
        .map(|v| format!("{} {}", v.codigo, v.campo))
        .collect();
    afirmar!(avisos.is_empty(), "Todo debe coincidir con Syscolegios: {:?}", &avisos[..avisos.len().min(5)]);
    // Una diferencia a propósito: un retiro de alguien que sigue activo → advertencias V29 y V27
    let lst = e(SY::listado_de(&en.db, pid))?.ok_or("sin listado")?;
    let activo = lst.estudiantes.iter().find(|x| x.curso == "301").ok_or("sin estudiantes en 301")?;
    let mut d = Map::new();
    for (k, v) in [("tipo", "retiro"), ("fecha", "25-01-2041"), ("curso", "301"), ("obs_lista", "Cambio de ciudad")] {
        d.insert(k.into(), json!(v));
    }
    d.insert("codigo".into(), json!(activo.codigo));
    d.insert(
        "nombres".into(),
        json!(format!(
            "{} {}",
            activo.apellidos.clone().unwrap_or_default(),
            activo.nombres.clone().unwrap_or_default()
        )),
    );
    d.insert("di".into(), json!(activo.doc));
    let nid = e(S::novedades::guardar_novedad(&ctx, pid, &d, None))?;
    let cod: HashSet<&str> = e(V::validar(&en.db, pid, &ctx.listas()))?
        .into_iter()
        .filter(|v| v.severidad == "advertencia")
        .map(|v| v.codigo)
        .collect();
    afirmar!(cod.contains("V27") && cod.contains("V29"), "Debe advertir V27 y V29: {cod:?}");
    e(S::novedades::eliminar_novedad(&ctx, pid, nid))?;
    // Generación con hojas de soporte y PDF de cierre con las 3 hojas
    let g = en.generar(pid)?;
    afirmar!(
        g["ok"] == json!(true) && g["hojas_soporte"] == json!(["Conteo", "Genero", "Edad"]),
        "Generación: {} {}",
        g["mensaje"],
        g["hojas_soporte"]
    );
    let libro = e(Libro::abrir(&en.archivo(&g["archivo"])))?;
    let nombres = libro.nombres();
    afirmar!(nombres[..5] == [F::HOJA_EST, F::HOJA_DET, "Conteo", "Genero", "Edad"], "Hojas: {nombres:?}");
    afirmar!(
        e(libro.hoja("Conteo"))?.valor("D1") == e(libro.hoja(F::HOJA_EST))?.valor("D1"),
        "Encabezado de las hojas de soporte = F-COL-31"
    );
    let cerrado = e(S::versiones::cerrar_periodo(&ctx, pid))?;
    let pdf = e(fs::read(en.archivo(&cerrado["pdf"])))?;
    let paginas = e(regex::bytes::Regex::new(r"/Type\s*/Page[^s]"))?.find_iter(&pdf).count();
    afirmar!(paginas >= 5, "El PDF debe incluir Estadístico, Detalle y 3 soportes ({paginas} páginas)");
    en.copiar(&en.archivo(&g["archivo"]))?;
    Ok(format!(
        "Dic. real: listado 513 = cuadro; enero: 39 ingresos, 1 retiro, 7 repitentes, 32 graduados detectados; C=481 desde Syscolegios; \
         diferencias V27/V29 advertidas; Excel con Conteo/Género/Edad; PDF de {paginas} páginas"
    ))
}

#[test]
#[ignore = "usa Microsoft Excel y tarda varios minutos: cargo test --release --test integral -- --ignored --nocapture"]
fn prueba_integral() {
    let raiz = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let base = tempfile::Builder::new().prefix("fcol31_prueba_").tempdir().expect("carpeta temporal");
    fs::create_dir_all(base.path().join("plantilla")).expect("plantilla/");
    fs::copy(raiz.join(PLANTILLA_ORIGINAL_NOMBRE), base.path().join(PLANTILLA_ORIGINAL_NOMBRE))
        .expect("formato oficial");
    let limpia = raiz.join("plantilla").join("F-COL-31_V3_plantilla_limpia.xlsx");
    if limpia.exists() {
        fs::copy(&limpia, base.path().join("plantilla").join("F-COL-31_V3_plantilla_limpia.xlsx"))
            .expect("plantilla limpia");
    }
    let rutas = Rutas::en(base.path().to_path_buf()).expect("rutas");
    let db = Db::abrir(&rutas.db).expect("base de datos");
    db.iniciar().expect("esquema");
    let dic_real = fs::read_dir(raiz.join("docs"))
        .expect("docs/")
        .filter_map(|x| x.ok().map(|x| x.path()))
        .find(|p| p.to_string_lossy().contains("DICIEMBRE_MARGARITAS") && p.extension().is_some_and(|x| x == "xlsx"))
        .expect("cuadro real de diciembre 2025 en docs/");
    let salida = raiz.join("docs").join("evidencias");
    let archivos = salida.join("archivos_prueba");
    if archivos.exists() {
        for f in fs::read_dir(&archivos).expect("archivos_prueba").flatten() {
            let mut p = f.metadata().expect("metadatos").permissions();
            #[expect(
                clippy::permissions_set_readonly_false,
                reason = "solo en Windows: quitar el atributo de solo lectura"
            )]
            p.set_readonly(false);
            let _ = fs::set_permissions(f.path(), p);
        }
        fs::remove_dir_all(&archivos).expect("limpiar archivos_prueba");
    }
    fs::create_dir_all(&archivos).expect("archivos_prueba");
    let en = Entorno { raiz, rutas, db, dic_real, archivos };

    let pruebas: Vec<Caso> = vec![
        ("P01 Plantilla de trabajo: solo cambian las 5 celdas de ejemplo; el original queda intacto", p01),
        ("P02 Importación del cuadro REAL de diciembre 2025", p02),
        ("P03 Enero 2026: cálculo del cuadro, inserción de filas, orden y listas desplegables", p03),
        ("P04 Validaciones: cada regla detecta su error (datos erróneos a propósito)", p04),
        ("P05 Febrero: matriculados = TOTAL de enero (automático) y V10 exige justificación", p05),
        ("P06 Marzo a diciembre: año completo con deserción, reprobados (nov.) y consolidados (dic.)", p06),
        ("P07 Corrección: la versión V0 cerrada no cambia y se crea V1 con su propio archivo", p07),
        ("P08 Comparación entre períodos", p08),
        ("P09 El verificador de fidelidad detecta alteraciones (no es una verificación vacía)", p09),
        ("P11 Listado de Syscolegios: conciliación, sugerencias, matriculados de enero y hojas de soporte", p11),
        ("P10 Los archivos generados abren normalmente en Microsoft Excel", p10),
    ];
    let inicio = Instant::now();
    let mut resultados = Vec::new();
    for (nombre, f) in pruebas {
        let t = Instant::now();
        let r = f(&en);
        let seg = (t.elapsed().as_secs_f64() * 10.0).round() / 10.0;
        match &r {
            Ok(d) => println!("[OK]    {nombre} ({seg:.0}s) {d}"),
            Err(d) => println!("[FALLA] {nombre}: {d}"),
        }
        resultados.push(json!({"prueba": nombre, "ok": r.is_ok(), "detalle": r.unwrap_or_else(|x| x), "seg": seg}));
    }
    let ok = resultados.iter().filter(|r| r["ok"] == json!(true)).count();
    let mut lineas = vec![
        "# Reporte de pruebas – Estadístico F-COL-31 (versión Rust)".to_string(),
        String::new(),
        format!(
            "Fecha: {} · Duración: {:.0} s · Resultado: **{ok} de {} pruebas superadas**",
            chrono::Local::now().format("%d-%m-%Y %H:%M"),
            inicio.elapsed().as_secs_f64(),
            resultados.len()
        ),
        String::new(),
        "Ejecutado con `cargo test --release --test integral -- --ignored` sobre una carpeta temporal (no usa los datos reales).".into(),
        format!("Punto de partida: cuadro real de diciembre 2025 (`{}`).", en.dic_real.file_name().unwrap_or_default().to_string_lossy()),
        "Los archivos Excel generados en la prueba están en `docs/evidencias/archivos_prueba/`.".into(),
        String::new(),
        "| # | Prueba | Resultado | Tiempo | Detalle |".into(),
        "|---|---|---|---|---|".into(),
    ];
    for r in &resultados {
        let p = r["prueba"].as_str().unwrap_or("");
        let det: String =
            r["detalle"].as_str().unwrap_or("").replace('|', "/").replace('\n', " ").chars().take(400).collect();
        let estado = if r["ok"] == json!(true) { "✅ OK" } else { "❌ FALLA" };
        lineas.push(format!("| {} | {} | {estado} | {} s | {det} |", &p[..3], &p[4..], r["seg"]));
    }
    fs::write(salida.join("REPORTE_PRUEBAS.md"), lineas.join("\n") + "\n").expect("reporte");
    fs::write(salida.join("resultado_pruebas.json"), serde_json::to_string_pretty(&resultados).unwrap_or_default())
        .expect("json");
    println!("\n{ok}/{} pruebas OK. Reporte: {}", resultados.len(), salida.join("REPORTE_PRUEBAS.md").display());
    let _ = &en.raiz;
    assert_eq!(ok, resultados.len(), "fallaron pruebas de la prueba integral");
}
