//! Importación de un F-COL-31 enviado y en revisión (ADR-002), sin Excel: se arma un archivo de ejemplo
//! con su cuadro y su detalle, se importa como versión enviada y se recorre el flujo de ajustes.

use std::fs;
use std::io::Write;
use std::path::Path;

use fcol31::dominio::calculo as R;
use fcol31::dominio::formato as F;
use fcol31::nucleo::{Db, Rutas};
use fcol31::servicios::{self as S, Ctx};
use fcol31::xlsx::coord::letra;
use serde_json::json;

enum Celda<'a> {
    T(&'a str),
    N(i64),
}

fn hoja(filas: &[(u32, Vec<(u32, Celda<'_>)>)]) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;");
    let mut x = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
    );
    for (r, celdas) in filas {
        x.push_str(&format!(r#"<row r="{r}">"#));
        for (c, v) in celdas {
            let rf = format!("{}{r}", letra(*c));
            match v {
                Celda::T(s) => x.push_str(&format!(r#"<c r="{rf}" t="inlineStr"><is><t>{}</t></is></c>"#, esc(s))),
                Celda::N(n) => x.push_str(&format!(r#"<c r="{rf}"><v>{n}</v></c>"#)),
            }
        }
        x.push_str("</row>");
    }
    x + "</sheetData></worksheet>"
}

/// F-COL-31 mínimo: «Estadístico» con los 41 cursos y «Detalle novedades» con ingresos y un retiro.
fn archivo(ruta: &Path, f_101: i64) {
    let mut est = vec![(4u32, vec![(4u32, Celda::T("COLEGIO PRUEBA IED\nINFORME ESTADÍSTICO MES DE ENERO"))])];
    for (i, c) in F::CURSOS.iter().enumerate() {
        let (cc, f, g) = (10, if *c == "101" { f_101 } else { 0 }, if *c == "201" { 1 } else { 0 });
        est.push((
            6 + i as u32,
            vec![(2, Celda::T(c)), (3, Celda::N(cc)), (6, Celda::N(f)), (7, Celda::N(g)), (11, Celda::N(cc + f - g))],
        ));
    }
    let det = vec![
        (8, vec![(1, Celda::T("Novedades ingresos:"))]),
        (
            10,
            vec![
                (2, Celda::T("Fecha")),
                (3, Celda::T("Código")),
                (4, Celda::T("Curso")),
                (5, Celda::T("Apellidos y nombres")),
            ],
        ),
        (
            11,
            vec![
                (1, Celda::N(1)),
                (2, Celda::T("20-01-2030")),
                (3, Celda::N(1)),
                (4, Celda::N(101)),
                (5, Celda::T("PRUEBA UNO")),
                (6, Celda::N(1001)),
                (7, Celda::T("Tutela")),
            ],
        ),
        (
            12,
            vec![
                (1, Celda::N(2)),
                (2, Celda::T("21-01-2030")),
                (3, Celda::N(2)),
                (4, Celda::T("101")),
                (5, Celda::T("PRUEBA DOS")),
                (6, Celda::N(1002)),
                (7, Celda::T("Tutela")),
            ],
        ),
        (14, vec![(1, Celda::T("Novedades retiros:"))]),
        (16, vec![(2, Celda::T("Fecha")), (3, Celda::T("Código")), (4, Celda::T("Curso"))]),
        (
            17,
            vec![
                (1, Celda::N(1)),
                (2, Celda::T("22-01-2030")),
                (3, Celda::N(3)),
                (4, Celda::T("201")),
                (5, Celda::T("PRUEBA TRES")),
                (6, Celda::N(1003)),
                (7, Celda::T("Cambio de ciudad")),
            ],
        ),
        (20, vec![(2, Celda::T("Esta línea es para la firma")), (6, Celda::T("Esta línea es para la firma"))]),
        (21, vec![(2, Celda::T("Nombre Rectora")), (6, Celda::T("Nombre Secretario"))]),
    ];
    let wb = r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Estadístico" sheetId="1" r:id="rId1"/><sheet name="Detalle novedades" sheetId="2" r:id="rId2"/></sheets></workbook>"#;
    let rels = r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#;
    let raiz = r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
    let mut z = zip::ZipWriter::new(fs::File::create(ruta).expect("crear archivo"));
    for (n, c) in [
        ("_rels/.rels", raiz.to_string()),
        ("xl/workbook.xml", wb.to_string()),
        ("xl/_rels/workbook.xml.rels", rels.to_string()),
        ("xl/worksheets/sheet1.xml", hoja(&est)),
        ("xl/worksheets/sheet2.xml", hoja(&det)),
    ] {
        z.start_file(n, zip::write::SimpleFileOptions::default()).expect("parte");
        z.write_all(c.as_bytes()).expect("escribir");
    }
    z.finish().expect("cerrar zip");
}

#[test]
fn importa_una_version_enviada_y_sigue_el_flujo_de_ajustes() {
    let dir = tempfile::tempdir().expect("carpeta");
    let rutas = Rutas::en(dir.path().to_path_buf()).expect("rutas");
    let db = Db::abrir(&rutas.db).expect("base");
    db.iniciar().expect("esquema");
    let ctx = Ctx { rutas: &rutas, db: &db };
    // El cuadro del archivo dice 3 ingresos en 101, pero su detalle tiene 2: el informe debe decirlo
    let ruta = dir.path().join("20300131_ESTADISTICO_ENERO_PRUEBA_V1.xlsx");
    archivo(&ruta, 3);
    let r = S::importacion::importar_enviado(
        &ctx,
        &ruta,
        2030,
        1,
        Some("20300131_ESTADISTICO_ENERO_PRUEBA_V1.xlsx"),
        None,
        None,
    )
    .expect("importar");
    let pid = r["periodo_id"].as_i64().expect("id");
    assert_eq!(r["version"], json!(1), "la versión sale del nombre del archivo");
    assert_eq!(r["novedades"], json!(3), "2 ingresos y 1 retiro; las filas de firmas no son novedades");
    let avisos: Vec<String> =
        r["avisos"].as_array().expect("avisos").iter().map(|a| a.as_str().unwrap_or("").to_string()).collect();
    assert!(
        avisos.iter().any(|a| a.contains("Curso 101 · Ingresos (F): el cuadro dice 3 y el detalle tiene 2")),
        "{avisos:?}"
    );
    assert!(avisos[0].contains("TOTAL 412") && avisos[0].contains("da 411"), "{avisos:?}");

    // Enviado en V1, con el archivo como versión enviada (solo lectura)
    let p = R::periodo(&db, pid).expect("período");
    assert_eq!((p.estado.as_str(), p.version, p.origen.as_str()), ("enviado", 1, "archivo"));
    let q = R::cuadro(&db, pid).expect("cuadro");
    assert_eq!((q.cursos["101"].f(), q.cursos["201"].g(), q.total.k()), (2, 1, 411));
    let archivo: String = db
        .con()
        .query_row("SELECT archivo FROM version_cerrada WHERE periodo_id=? AND version=1", [pid], |r| r.get(0))
        .expect("versión enviada");
    let copia = rutas.reportes_dir.join(&archivo);
    assert!(fs::metadata(&copia).expect("copia").permissions().readonly());
    assert_eq!(fs::read(&copia).expect("leer"), fs::read(&ruta).expect("leer"), "el archivo enviado queda tal cual");

    // No se puede editar; tampoco importar el mismo mes otra vez
    assert!(S::novedades::eliminar_novedad(&ctx, pid, 1).is_err());
    assert!(S::importacion::importar_enviado(&ctx, &ruta, 2030, 1, None, None, None).is_err());

    // Ajustes: abre el V2 en borrador con las novedades del V1
    let a = S::versiones::solicitar_ajustes(&ctx, pid, &json!("Corregir ingresos de 101")).expect("ajustes");
    assert_eq!(a["version"], json!(2));
    let p = R::periodo(&db, pid).expect("período");
    assert_eq!((p.estado.as_str(), p.version), ("borrador", 2));
    assert_eq!(R::novedades(&db, pid, None).expect("novedades").len(), 3);
    // Con ajustes ya no se puede quitar (hay que seguir el flujo de versiones)
    assert!(S::periodos::eliminar_periodo(&ctx, pid).is_err());
}

#[test]
fn una_version_importada_sin_ajustes_se_puede_quitar() {
    let dir = tempfile::tempdir().expect("carpeta");
    let rutas = Rutas::en(dir.path().to_path_buf()).expect("rutas");
    let db = Db::abrir(&rutas.db).expect("base");
    db.iniciar().expect("esquema");
    let ctx = Ctx { rutas: &rutas, db: &db };
    let ruta = dir.path().join("enero.xlsx");
    archivo(&ruta, 2);
    let r = S::importacion::importar_enviado(&ctx, &ruta, 2030, 1, None, Some(3), None).expect("importar");
    assert_eq!(r["version"], json!(3), "versión indicada en el formulario");
    assert!(r["avisos"][0].as_str().unwrap_or("").contains("coincide"), "{}", r["avisos"]);
    let pid = r["periodo_id"].as_i64().expect("id");
    S::periodos::eliminar_periodo(&ctx, pid).expect("quitar");
    // Y se puede volver a importar, aunque la copia anterior quedó en solo lectura
    S::importacion::importar_enviado(&ctx, &ruta, 2030, 1, None, Some(3), None).expect("reimportar");
}

#[test]
fn un_cuadro_importado_se_aprueba_queda_congelado_y_es_la_base_del_mes_siguiente() {
    let dir = tempfile::tempdir().expect("carpeta");
    let rutas = Rutas::en(dir.path().to_path_buf()).expect("rutas");
    let db = Db::abrir(&rutas.db).expect("base");
    db.iniciar().expect("esquema");
    let ctx = Ctx { rutas: &rutas, db: &db };
    let ruta = dir.path().join("enero.xlsx");
    archivo(&ruta, 2);
    let r = S::importacion::importar_cuadro(&ctx, &ruta, 2030, 1, None, None).expect("importar");
    let pid = r["periodo_id"].as_i64().expect("id");
    assert_eq!(R::periodo(&db, pid).expect("período").estado, "importado", "queda pendiente de aprobar");

    // Sin aprobar no es base del mes siguiente, ni admite ajustes
    let e = S::periodos::crear_periodo(&ctx, 2030, 2).expect_err("sin aprobar");
    assert_eq!(
        e.mensaje(),
        "Revise y apruebe primero el cuadro importado de Enero 2030: sus totales aprobados son los matriculados de este mes."
    );
    assert!(S::versiones::solicitar_ajustes(&ctx, pid, &json!("x")).is_err());

    // Aprobado: cerrado y congelado (no se elimina ni se aprueba otra vez)
    S::versiones::aprobar_y_cerrar(&ctx, pid).expect("aprobar");
    assert_eq!(R::periodo(&db, pid).expect("período").estado, "cerrado");
    assert!(S::periodos::eliminar_periodo(&ctx, pid).is_err());
    assert!(S::versiones::aprobar_y_cerrar(&ctx, pid).is_err());

    // Febrero toma como matriculados el TOTAL aprobado de enero
    let k_ene = R::cuadro(&db, pid).expect("cuadro");
    let feb = S::periodos::crear_periodo(&ctx, 2030, 2).expect("febrero").id;
    let q = R::cuadro(&db, feb).expect("cuadro");
    assert!(F::CURSOS.iter().all(|c| q.cursos[c].c == Some(k_ene.cursos[c].k)), "C(feb) = K(ene)");
}

#[test]
fn una_version_enviada_debe_aprobarse_antes_del_mes_siguiente() {
    let dir = tempfile::tempdir().expect("carpeta");
    let rutas = Rutas::en(dir.path().to_path_buf()).expect("rutas");
    let db = Db::abrir(&rutas.db).expect("base");
    db.iniciar().expect("esquema");
    let ctx = Ctx { rutas: &rutas, db: &db };
    let ruta = dir.path().join("enero.xlsx");
    archivo(&ruta, 2);
    S::importacion::importar_enviado(&ctx, &ruta, 2030, 1, None, None, None).expect("importar");
    let e = S::periodos::crear_periodo(&ctx, 2030, 2).expect_err("en revisión");
    assert_eq!(
        e.mensaje(),
        "Apruebe primero el período Enero 2030: sus totales aprobados son los matriculados de este mes."
    );
}
