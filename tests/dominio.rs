//! Pruebas rápidas del dominio con base de datos (sin Excel): equivalen a tests/test_dominio.py.
//! La distribución del detalle y la lectura del listado se prueban en los módulos (formato, listado).

use fcol31::dominio::calculo as C;
use fcol31::dominio::formato as F;
use fcol31::dominio::validacion::{self as V, Listas};
use fcol31::nucleo::{Db, Rutas};
use fcol31::servicios::{self as S, Ctx};
use serde_json::{Map, json};

struct Base {
    _dir: tempfile::TempDir,
    rutas: Rutas,
    db: Db,
}

fn base() -> Base {
    let dir = tempfile::Builder::new().prefix("fcol31_dominio_").tempdir().expect("carpeta temporal");
    let rutas = Rutas::en(dir.path().to_path_buf()).expect("rutas");
    let db = Db::abrir(&rutas.db).expect("base");
    db.iniciar().expect("esquema");
    Base { _dir: dir, rutas, db }
}

fn nov(ctx: &Ctx<'_>, pid: i64, tipo: &str, curso: &str, di: &str, extra: &[(&str, &str)]) -> i64 {
    let mut d = Map::new();
    for (k, v) in [("tipo", tipo), ("fecha", "10-01-2030"), ("codigo", "1"), ("curso", curso), ("di", di)] {
        d.insert(k.into(), json!(v));
    }
    d.insert("nombres".into(), json!(format!("PRUEBA {di}")));
    for (k, v) in extra {
        d.insert((*k).into(), json!(v));
    }
    S::novedades::guardar_novedad(ctx, pid, &d, None).expect("novedad")
}

/// Enero 2030 con matriculados 10 y las novedades de la prueba original.
fn periodo(b: &Base) -> i64 {
    let ctx = Ctx { rutas: &b.rutas, db: &b.db };
    let pid = S::periodos::crear_periodo(&ctx, 2030, 1).expect("período").id;
    let datos: Vec<_> = F::CURSOS.iter().map(|c| json!({"curso": c, "valor": 10})).collect();
    S::periodos::guardar_matriculas(&ctx, pid, &datos).expect("matriculados");
    nov(&ctx, pid, "ingreso", "101", "1", &[("obs_lista", "Tutela")]);
    nov(&ctx, pid, "retiro", "201", "2", &[("obs_lista", "Cambio de ciudad")]);
    nov(&ctx, pid, "cambio", "301", "3", &[("curso_destino", "302")]);
    nov(&ctx, pid, "repitente", "101", "4", &[("obs_lista", "Estudiante antiguo")]);
    nov(&ctx, pid, "pendiente", "401", "5", &[]);
    pid
}

#[test]
fn formula_total_oficial() {
    let b = base();
    let pid = periodo(&b);
    let q = C::cuadro(&b.db, pid).expect("cuadro");
    let c = &q.cursos;
    assert_eq!(c["101"].k, 11); // C + F; E (repitentes) no suma
    assert_eq!(c["201"].k, 9); // C − G
    assert_eq!((c["301"].j(), c["302"].j()), (-1, 1));
    assert_eq!(c["401"].k, 11); // C + D
    assert_eq!(q.total.j(), 0);
}

#[test]
fn detalle_ordenado_y_sin_consolidados_fuera_de_diciembre() {
    let b = base();
    let pid = periodo(&b);
    let t = C::filas_detalle(&b.db, pid).expect("detalle");
    assert_eq!(t["ingreso"].len(), 1);
    assert_eq!(t["cambio"][0].g.as_deref(), Some("Sale de 301 e ingresa a 302"));
    assert!(t["cons_retiro"].is_empty());
}

#[test]
fn curso_inexistente_es_error() {
    let b = base();
    let pid = periodo(&b);
    let ctx = Ctx { rutas: &b.rutas, db: &b.db };
    let nid = nov(&ctx, pid, "ingreso", "Noveno A", "9", &[("obs_lista", "Tutela")]);
    let v = V::validar(&b.db, pid, &Listas::default()).expect("validar");
    let v16 = v.iter().find(|x| x.codigo == "V16").expect("V16");
    assert_eq!((v16.severidad, v16.valor.as_str(), v16.hoja.as_str()), ("error", "Noveno A", F::HOJA_DET));
    S::novedades::eliminar_novedad(&ctx, pid, nid).expect("eliminar");
}

#[test]
fn sin_listado_advierte_v32() {
    let b = base();
    let pid = periodo(&b);
    let v = V::validar(&b.db, pid, &Listas::default()).expect("validar");
    assert!(v.iter().any(|x| x.codigo == "V32"));
}

#[test]
fn solo_el_borrador_es_editable_y_los_errores_son_los_mismos() {
    let b = base();
    let ctx = Ctx { rutas: &b.rutas, db: &b.db };
    let e = S::periodos::crear_periodo(&ctx, 2030, 2).expect_err("sin mes anterior");
    assert_eq!(
        e.mensaje(),
        "Primero debe existir el período del mes anterior (sus totales son los matriculados de este mes)."
    );
    let pid = periodo(&b);
    let e = S::periodos::crear_periodo(&ctx, 2030, 2).expect_err("enero en borrador");
    assert_eq!(
        e.mensaje(),
        "Envíe y apruebe primero el período Enero 2030: sus totales aprobados son los matriculados de este mes."
    );
    let e = C::periodo(&b.db, 999).expect_err("no existe");
    assert_eq!(e.mensaje(), "Período 999 no existe");
    let e = S::versiones::aprobar_y_cerrar(&ctx, pid).expect_err("borrador");
    assert_eq!(e.mensaje(), "Primero envíe la versión a revisión; al aprobarla se cierra y se genera el PDF.");
}
