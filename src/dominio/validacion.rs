//! Validaciones del formato F-COL-31 (V05–V22) y conciliación con Syscolegios (V27–V32).
//!
//! Cada regla cita su fuente en el formato oficial (comentario, instrucción o fórmula) o una decisión
//! confirmada por el colegio (docs/FASES_1-4_Diagnostico_y_Propuesta.md, sección 10).

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use serde::Serialize;

use super::calculo::{self as C, TIPOS_MENSUALES, hay, nombre_tipo};
use super::conciliacion;
use super::formato as F;
use super::mensajes::{ADVERTENCIA, ERROR, Item, Ref, item};
use crate::nucleo::texto::{capitalizar, int_texto, normalizar, parse_fecha, recortar};
use crate::nucleo::{Db, Resultado};

/// Catálogos de las listas desplegables del formato (hoja oculta Hoja1).
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct Listas {
    pub motivos_retiro: Vec<String>,
    pub motivos_ingreso: Vec<String>,
}

fn vacio(v: &Option<String>) -> bool {
    recortar(v.as_deref().unwrap_or("")).is_empty()
}

/// Valida el período. `listas` son los catálogos del formato (vacíos si no se pudieron leer).
pub fn validar(db: &Db, pid: i64, listas: &Listas) -> Resultado<Vec<Item>> {
    let p = C::periodo(db, pid)?;
    let cfg = db.config()?;
    let mut out: Vec<Item> = Vec::new();
    let (est, det) = (F::HOJA_EST, F::HOJA_DET);

    if p.origen == "importado" {
        return Ok(out);
    }

    let q = C::cuadro(db, pid)?;
    let cursos = &q.cursos;

    // --- Configuración (textos guía del formato)
    let guias = [
        ("rector_nombre", F::firma_est("nombre_rector"), "Nombre del Rector(a)", "Instructivo fila 19"),
        (
            "secretaria_nombre",
            F::firma_est("nombre_secretaria"),
            "Nombre de Secretaría Académica",
            "Instructivo fila 20",
        ),
        ("rector_cargo", F::firma_est("cargo_rector"), "Cargo Rector / Rectora", "Comentario B55"),
        (
            "secretaria_cargo",
            F::firma_est("cargo_secretaria"),
            "Cargo Secretaria / Secretario Académico",
            "Comentario H55",
        ),
        ("colegio_nombre", F::ENCABEZADO_EST, "Nombre del colegio", "Instructivo fila 7"),
    ];
    for (clave, celda, campo, fuente) in guias {
        if recortar(cfg.get(clave).map_or("", String::as_str)).is_empty() {
            out.push(item(
                ERROR,
                "V12",
                est,
                celda,
                campo,
                "",
                format!("Campo obligatorio sin diligenciar ({fuente})."),
                "Complételo en Configuración.",
                Ref::vista("config").fin(),
            ));
        }
    }

    // --- Fecha de corte
    let fc = parse_fecha(Some(&p.fecha_corte));
    let ultimo = F::ultimo_dia_mes(p.anio as i32, p.mes as u32);
    if fc != Some(ultimo) {
        out.push(item(
            ADVERTENCIA,
            "V14",
            est,
            "D1",
            "Fecha de corte",
            p.fecha_corte.clone(),
            "La fecha de corte debe ser el fin de mes (Instructivo fila 9).",
            format!("Verifique; normalmente es {}.", F::fecha_texto(ultimo)),
            Ref::ninguna(),
        ));
    }

    // --- Cuadro por curso
    for (curso, c) in cursos {
        let fila = F::fila_curso(curso);
        let rc = || Ref::vista("cuadro").curso(curso).fin();
        match c.c {
            None => {
                let msg = if p.mes == 1 {
                    "En enero se diligencian los matriculados iniciales del año."
                } else {
                    "No existe el período del mes anterior para tomar su TOTAL."
                };
                out.push(item(
                    ERROR,
                    "V06",
                    est,
                    format!("C{fila}"),
                    format!("Matriculados {curso}"),
                    "(vacío)",
                    "Matriculados es obligatorio en los 41 cursos; si el curso no existe se escribe 0 (Instructivo A108).",
                    format!("{msg} Escriba el valor (0 si el curso no existe)."),
                    rc(),
                ));
            }
            Some(v) if v < 0 => out.push(item(
                ERROR,
                "V05",
                est,
                format!("C{fila}"),
                format!("Matriculados {curso}"),
                v.to_string(),
                "No se permiten cantidades negativas.",
                "Corrija el valor.",
                rc(),
            )),
            _ => {}
        }
        if c.c_fuente == "manual"
            && let Some(auto) = c.c_auto
            && c.c != Some(auto)
        {
            let valor = c.c.map_or_else(|| "None".into(), |v| v.to_string());
            if vacio(&c.justificacion) {
                out.push(item(
                    ERROR,
                    "V10",
                    est,
                    format!("C{fila}"),
                    format!("Matriculados {curso}"),
                    valor,
                    format!(
                        "Matriculados debe ser el corte del mes anterior (comentario C5): TOTAL anterior = {auto}."
                    ),
                    "Use el valor del mes anterior o escriba la justificación del cambio.",
                    rc(),
                ));
            } else {
                out.push(item(
                    ADVERTENCIA,
                    "V10",
                    est,
                    format!("C{fila}"),
                    format!("Matriculados {curso}"),
                    valor,
                    format!("Difiere del TOTAL del mes anterior ({auto})."),
                    format!("Justificación registrada: {}", c.justificacion.clone().unwrap_or_default()),
                    rc(),
                ));
            }
        }
        if let Some(cv) = c.c {
            if c.k < 0 {
                out.push(item(
                    ERROR,
                    "V05",
                    est,
                    format!("K{fila}"),
                    format!("TOTAL {curso}"),
                    c.k.to_string(),
                    "El TOTAL del curso no puede ser negativo (K = C + D + F − G − H + J).",
                    "Revise retiros, desertores y cambios de curso registrados para este curso.",
                    Ref::vista("novedades").curso(curso).fin(),
                ));
            }
            if c.e() > cv + c.f() {
                out.push(item(
                    ERROR,
                    "V09",
                    est,
                    format!("E{fila}"),
                    format!("Repitentes {curso}"),
                    c.e().to_string(),
                    format!(
                        "Los repitentes hacen parte de los matriculados o de los ingresos (comentario E5): no pueden superar C + F = {}.",
                        cv + c.f()
                    ),
                    "Revise los repitentes registrados o los matriculados del curso.",
                    Ref::vista("novedades").tipo("repitente").fin(),
                ));
            }
        }
        if c.d() != 0 && !matches!(p.mes, 12 | 1) {
            out.push(item(
                ADVERTENCIA,
                "V11",
                est,
                format!("D{fila}"),
                format!("Antiguos pendientes {curso}"),
                c.d().to_string(),
                "Esta información se reporta en diciembre y enero (Instructivo D11).",
                "Confirme que corresponde reportarla este mes.",
                Ref::vista("novedades").tipo("pendiente").fin(),
            ));
        }
        for (campo, valor) in [("simat", c.simat), ("syscolegios", c.syscolegios)] {
            if let Some(v) = valor
                && c.c.is_some()
                && v != c.k
            {
                let fuente = if campo == "simat" { "SIMAT" } else { "Syscolegios" };
                out.push(item(
                    ADVERTENCIA,
                    "V23",
                    est,
                    format!("K{fila}"),
                    format!("TOTAL {curso} vs {fuente}"),
                    c.k.to_string(),
                    format!("El conteo de {fuente} ({v}) no coincide con el TOTAL del curso."),
                    "Si la diferencia es real, sopórtela con los correos enviados a la SED (Instructivo A108).",
                    rc(),
                ));
            }
        }
    }

    // Cambios de curso: el neto del colegio debe ser 0
    if q.total.j() != 0 {
        out.push(item(
            ERROR,
            "V08",
            est,
            "J47",
            "Cambio grado / curso (total)",
            q.total.j().to_string(),
            "Cada cambio resta 1 en el curso de origen y suma 1 en el de destino (Instructivo D17).",
            "Revise los cambios de curso registrados.",
            Ref::vista("novedades").tipo("cambio").fin(),
        ));
    }

    // Oferta contractual (Instructivo A108 y datos del colegio)
    let total = q.total.k();
    let leer = |k: &str| cfg.get(k).and_then(|v| int_texto(v));
    let (oferta, colchon, maximo) = match (leer("oferta"), leer("colchon"), leer("maximo")) {
        (Some(o), Some(c), Some(m)) => (o, c, m),
        _ => (0, 0, 0),
    };
    if oferta != 0 && cursos.values().all(|c| c.c.is_some()) {
        if !matches!(p.mes, 11 | 12) {
            if total < oferta {
                out.push(item(
                    ADVERTENCIA,
                    "V22",
                    est,
                    "K47",
                    "TOTAL general",
                    total.to_string(),
                    format!("El total está por debajo de la oferta contractual ({oferta})."),
                    "Adjunte los correos enviados a Cobertura informando la disponibilidad de cupos (Instructivo A108).",
                    Ref::vista("cuadro").fin(),
                ));
            } else if total < oferta + colchon {
                out.push(item(
                    ADVERTENCIA,
                    "V22",
                    est,
                    "K47",
                    "TOTAL general",
                    total.to_string(),
                    format!(
                        "El total no tiene el colchón de {colchon} estudiantes sobre la oferta ({}).",
                        oferta + colchon
                    ),
                    "Gestione los cupos disponibles con Cobertura.",
                    Ref::vista("cuadro").fin(),
                ));
            }
        }
        if maximo != 0 && total > maximo {
            out.push(item(
                ADVERTENCIA,
                "V22",
                est,
                "K47",
                "TOTAL general",
                total.to_string(),
                format!("El total supera el máximo definido ({maximo} = oferta {oferta} + colchón {colchon})."),
                "Verifique las cifras o informe a la oficina central.",
                Ref::vista("cuadro").fin(),
            ));
        }
    }

    // --- Novedades (detalle)
    let tablas = C::filas_detalle(db, pid)?;
    let dist = C::distribucion(&tablas);
    let mut posicion: HashMap<i64, i64> = HashMap::new();
    for (clave, filas) in &tablas {
        if clave.starts_with("cons_") {
            continue;
        }
        if let Some(base) = dist.primera_fila(clave) {
            for (i, f) in filas.iter().enumerate() {
                posicion.insert(f.id, base + i as i64);
            }
        }
    }

    let inicio_mes = NaiveDate::from_ymd_opt(p.anio as i32, p.mes as u32, 1).unwrap_or(ultimo);
    let mut vistos: HashSet<(String, String)> = HashSet::new();
    let novs = C::novedades(db, pid, None)?;
    for n in &novs {
        let tipo = n.tipo.as_str();
        let fila = posicion.get(&n.id).copied();
        let etiqueta_t = nombre_tipo(tipo);
        let celda = |col: &str| match fila {
            Some(f) => format!("{col}{f}"),
            None => format!("(registro de {})", etiqueta_t.to_lowercase()),
        };
        let hoja = if fila.is_some() { det } else { "Registro" };
        let nombre = match &n.nombres {
            Some(x) if !x.is_empty() => x.clone(),
            _ => "(sin nombre)".into(),
        };
        let rf = || Ref::vista("novedades").tipo(tipo).id(n.id).fin();

        for (col, campo, valor) in [
            ("B", "Fecha", &n.fecha),
            ("C", "Código", &n.codigo),
            ("D", "Curso", &n.curso),
            ("E", "Apellidos y nombres", &n.nombres),
            ("F", "No. DI", &n.di),
        ] {
            if vacio(valor) {
                out.push(item(
                    ERROR,
                    "V17",
                    hoja,
                    celda(col),
                    format!("{etiqueta_t}: {campo}"),
                    "(vacío)",
                    format!("El campo {campo} es obligatorio en el detalle (Instructivo filas 26-30)."),
                    format!("Complete el campo para {nombre}."),
                    rf(),
                ));
            }
        }
        if let Some(curso) = n.curso.as_deref().filter(|c| !c.is_empty())
            && F::orden_curso(curso).is_none()
        {
            out.push(item(
                ERROR,
                "V16",
                hoja,
                celda("D"),
                format!("{etiqueta_t}: Curso"),
                curso,
                "El curso debe existir en el cuadro estadístico (B6:B46).",
                "Seleccione un curso válido.",
                rf(),
            ));
        }
        let d = parse_fecha(n.fecha.as_deref());
        if hay(&n.fecha) && d.is_none() {
            out.push(item(
                ERROR,
                "V15",
                hoja,
                celda("B"),
                format!("{etiqueta_t}: Fecha"),
                n.fecha.clone().unwrap_or_default(),
                "Fecha inválida. Formato DD-MM-AAAA.",
                "Corrija la fecha.",
                rf(),
            ));
        } else if let Some(d) = d
            && TIPOS_MENSUALES.contains(&tipo)
        {
            if d > ultimo {
                out.push(item(
                    ERROR,
                    "V15",
                    hoja,
                    celda("B"),
                    format!("{etiqueta_t}: Fecha"),
                    F::fecha_texto(d),
                    "La novedad es posterior a la fecha de corte del período.",
                    "Regístrela en el período del mes correspondiente.",
                    rf(),
                ));
            } else if d < inicio_mes {
                out.push(item(
                    ADVERTENCIA,
                    "V15",
                    hoja,
                    celda("B"),
                    format!("{etiqueta_t}: Fecha"),
                    F::fecha_texto(d),
                    "La novedad tiene fecha de un mes anterior al período.",
                    "Confirme que no fue reportada en el mes anterior.",
                    rf(),
                ));
            }
        }
        if matches!(tipo, "ingreso" | "retiro") {
            let catalogo = if tipo == "ingreso" { &listas.motivos_ingreso } else { &listas.motivos_retiro };
            match n.obs_lista.as_deref().filter(|s| !s.is_empty()) {
                None => out.push(item(
                    ERROR,
                    "V17",
                    hoja,
                    celda("G"),
                    format!("{etiqueta_t}: Observación"),
                    "(vacío)",
                    "Se debe seleccionar una opción de la lista desplegable (Instructivo filas 31 y 38).",
                    "Seleccione el motivo.",
                    rf(),
                )),
                Some(obs) if !catalogo.is_empty() && !catalogo.iter().any(|c| c == obs) => out.push(item(
                    ERROR,
                    "V18",
                    hoja,
                    celda("G"),
                    format!("{etiqueta_t}: Observación"),
                    obs,
                    "El valor no pertenece a la lista desplegable oficial (Hoja1).",
                    "Seleccione una opción de la lista.",
                    rf(),
                )),
                _ => {}
            }
            let obs_norm = normalizar(n.obs_lista.as_deref());
            if tipo == "ingreso"
                && (obs_norm.starts_with("UNFICACION") || obs_norm.starts_with("UNIFICACION"))
                && vacio(&n.obs_detalle)
            {
                out.push(item(
                    ADVERTENCIA,
                    "V17",
                    hoja,
                    celda("H"),
                    format!("{etiqueta_t}: Detalle"),
                    "(vacío)",
                    "En unificación de hermanos se escribe el nombre del hermano matriculado en el colegio (Instructivo D31).",
                    format!("Escriba el nombre del hermano de {nombre}."),
                    rf(),
                ));
            }
            if tipo == "retiro" && n.obs_lista.as_deref() == Some("Otro") && vacio(&n.obs_detalle) {
                out.push(item(
                    ADVERTENCIA,
                    "V18",
                    hoja,
                    celda("H"),
                    format!("{etiqueta_t}: Detalle"),
                    "(vacío)",
                    "Si el motivo es 'Otro' debe coincidir con SIMPADE (Instructivo D32).",
                    "Escriba el detalle del motivo.",
                    rf(),
                ));
            }
        }
        if tipo == "desercion" && vacio(&n.obs_lista) {
            out.push(item(
                ERROR,
                "V17",
                hoja,
                celda("G"),
                format!("{etiqueta_t}: Observación"),
                "(vacío)",
                "Se debe aclarar el motivo de la deserción (comentario G24).",
                "Escriba el motivo.",
                rf(),
            ));
        }
        if tipo == "cambio" {
            let destino = n.curso_destino.as_deref().unwrap_or("");
            let valor = n.curso_destino.clone().unwrap_or_default();
            if F::orden_curso(destino).is_none() {
                out.push(item(
                    ERROR,
                    "V16",
                    hoja,
                    celda("G"),
                    "Cambio: curso de destino",
                    valor,
                    "Se debe indicar a qué curso ingresa (comentario G31).",
                    "Seleccione el curso de destino.",
                    rf(),
                ));
            } else if n.curso_destino == n.curso {
                out.push(item(
                    ERROR,
                    "V16",
                    hoja,
                    celda("G"),
                    "Cambio: curso de destino",
                    valor,
                    "El curso de destino debe ser distinto al de origen.",
                    "Corrija el curso.",
                    rf(),
                ));
            }
        }
        if tipo == "reprobado" && p.mes != 11 {
            out.push(item(
                ERROR,
                "V11",
                est,
                "I47",
                "Reprobados",
                nombre.clone(),
                "Los reprobados se reportan en noviembre (Instructivo D16, confirmado por el colegio).",
                "Registre los reprobados en el período de noviembre.",
                rf(),
            ));
        }
        if tipo == "extranjero" && vacio(&n.nacionalidad) {
            out.push(item(
                ERROR,
                "V17",
                "Registro",
                "-",
                "Extranjero: nacionalidad",
                "(vacío)",
                "Se debe digitar la nacionalidad (comentario G75).",
                "Escriba la nacionalidad.",
                rf(),
            ));
        }
        if let Some(di) = n.di.as_deref().filter(|s| !s.is_empty())
            && !vistos.insert((tipo.to_string(), normalizar(Some(di))))
        {
            out.push(item(
                ERROR,
                "V20",
                hoja,
                celda("F"),
                format!("{etiqueta_t}: No. DI"),
                di,
                "El mismo documento aparece dos veces en la misma tabla del mes.",
                "Elimine el registro duplicado.",
                rf(),
            ));
        }
    }

    let dis: HashSet<String> =
        novs.iter().filter(|n| n.tipo == "retiro").map(|n| normalizar(n.di.as_deref())).collect();
    for n in novs.iter().filter(|n| n.tipo == "desercion") {
        if dis.contains(&normalizar(n.di.as_deref())) {
            out.push(item(
                ADVERTENCIA,
                "V20",
                det,
                "-",
                "Desertor también retirado",
                n.di.clone().unwrap_or_default(),
                "El estudiante aparece como retirado y como desertor en el mismo mes; restaría dos veces.",
                "Déjelo solo en la tabla que corresponda.",
                Ref::vista("novedades").tipo("desercion").id(n.id).fin(),
            ));
        }
    }

    // Consolidados de diciembre: deben existir los meses anteriores del año
    if p.mes == 12 {
        let mut faltan = Vec::new();
        for m in 1..12 {
            if C::periodo_por_mes(db, p.anio, m)?.is_none() {
                faltan.push(capitalizar(F::mes_nombre(m)));
            }
        }
        if !faltan.is_empty() {
            out.push(item(
                ADVERTENCIA,
                "V21",
                det,
                "A44",
                "Consolidados del año",
                faltan.join(", "),
                "Los consolidados anuales se arman con las novedades de todos los meses registrados.",
                "Los meses faltantes no aparecerán en los consolidados. Regístrelos si corresponde.",
                Ref::ninguna(),
            ));
        }
    }

    // Conciliación con el listado de Syscolegios (ADR-001): siempre como advertencias
    out.extend(conciliacion::advertencias(db, pid)?);

    let orden = |s: &str| if s == ERROR { 0 } else { 1 };
    out.sort_by(|a, b| (orden(a.severidad), &a.hoja, a.codigo).cmp(&(orden(b.severidad), &b.hoja, b.codigo)));
    Ok(out)
}
