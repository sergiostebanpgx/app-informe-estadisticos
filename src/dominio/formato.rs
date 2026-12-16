//! Conocimiento del formato oficial F-COL-31 V3.
//!
//! Todo lo que aquí aparece proviene del análisis del archivo (docs/FASES_1-4_Diagnostico_y_Propuesta.md):
//! posiciones de celdas, tablas del detalle, fórmulas oficiales y textos guía.
//! Las posiciones de filas están en coordenadas de la PLANTILLA (antes de insertar filas).

use std::collections::BTreeSet;

use chrono::{Datelike, NaiveDate};
use unicode_normalization::UnicodeNormalization;

pub const HOJA_EST: &str = "Estadístico";
pub const HOJA_DET: &str = "Detalle novedades";
pub const HOJA_LISTAS: &str = "Hoja1";
pub const HOJA_INS: &str = "Instructivo";
pub const HOJA_CTRL: &str = "Control de cambios";
pub const HOJAS: [&str; 5] = [HOJA_EST, HOJA_DET, HOJA_LISTAS, HOJA_INS, HOJA_CTRL];

/// 41 cursos en el orden exacto de Estadístico!B6:B46.
pub const CURSOS: [&str; 41] = [
    "Jd01", "Jd02", "Jd03", "Jd04", "Tr01", "Tr02", "Tr03", "Tr04", //
    "101", "102", "103", "201", "202", "203", "301", "302", "303", "401", "402", "403", //
    "501", "502", "503", "601", "602", "603", "701", "702", "703", "801", "802", "803", //
    "901", "902", "903", "1001", "1002", "1003", "1101", "1102", "1103",
];
pub const FILA_PRIMER_CURSO: i64 = 6;
pub const FILA_TOTAL: i64 = 47;

/// Posición del curso en el cuadro (ORDEN_CURSO).
pub fn orden_curso(curso: &str) -> Option<usize> {
    CURSOS.iter().position(|c| *c == curso)
}

/// El curso tal como aparece en CURSOS (referencia estática).
pub fn curso_canonico(curso: &str) -> Option<&'static str> {
    CURSOS.iter().copied().find(|c| *c == curso)
}

pub fn fila_curso(curso: &str) -> i64 {
    FILA_PRIMER_CURSO + orden_curso(curso).map_or(0, |i| i as i64)
}

/// Columnas del cuadro estadístico.
pub const COLUMNAS: [(&str, &str); 9] = [
    ("C", "Matriculados"),
    ("D", "Antiguos pendientes por formalizar matrícula"),
    ("E", "Repitentes"),
    ("F", "Ingresos"),
    ("G", "Retiros"),
    ("H", "Desertores"),
    ("I", "Reprobados"),
    ("J", "Cambio grado / curso"),
    ("K", "TOTAL"),
];

pub fn nombre_columna(col: &str) -> &'static str {
    COLUMNAS.iter().find(|(c, _)| *c == col).map_or("", |(_, n)| n)
}

pub fn formula_total_curso(fila: i64) -> String {
    format!("=IFERROR(C{fila}+D{fila}+F{fila}-G{fila}-H{fila}+J{fila},0)")
}

/// Fórmulas oficiales (texto exacto que debe permanecer en el archivo): (hoja, celda, fórmula).
pub fn formulas_oficiales() -> Vec<(&'static str, String, String)> {
    let mut v = Vec::new();
    for f in 6..47 {
        v.push((HOJA_EST, format!("K{f}"), formula_total_curso(f)));
    }
    for c in ["C", "D", "E", "F", "G", "H", "I", "J"] {
        v.push((HOJA_EST, format!("{c}47"), format!("=SUM({c}6:{c}46)")));
    }
    v.push((HOJA_EST, "K47".into(), "=IFERROR(C47+D47+F47-G47-H47+J47,0)".into()));
    v.push((HOJA_DET, "H2".into(), "=Estadístico!J1".into()));
    v.push((HOJA_CTRL, "B2".into(), "=Estadístico!J2".into()));
    v.push((HOJA_CTRL, "E2".into(), "=Estadístico!D1".into()));
    v
}

// Celdas de encabezado y firmas
pub const ENCABEZADO_EST: &str = "D1";
pub const ENCABEZADO_DET: &str = "E2";
pub const PAGINA_DET: &str = "H4";
pub const FIRMAS_EST: [(&str, &str); 4] =
    [("nombre_rector", "B54"), ("nombre_secretaria", "H54"), ("cargo_rector", "B55"), ("cargo_secretaria", "H55")];
pub const FIRMAS_DET: [(&str, &str); 4] =
    [("nombre_rector", "B88"), ("nombre_secretaria", "F88"), ("cargo_rector", "B89"), ("cargo_secretaria", "F89")];
pub const TEXTO_GUIA_NOMBRE: &str = "Escribir nombre en esta fila";

pub fn firma_est(clave: &str) -> &'static str {
    FIRMAS_EST.iter().find(|(k, _)| *k == clave).map_or("", |(_, c)| c)
}

/// Estadístico!J1 (se repite en el encabezado de las hojas de soporte).
pub const VERSION_FORMATO: &str = "V.3 -  30/06/2025";
/// Estadístico!J2.
pub const CODIGO_FORMATO: &str = "Código: F-COL-31";

/// Área impresa del formato (para el PDF y el conteo de páginas; el .xlsx no se modifica):
/// Estadístico hasta las firmas (fila 55); Detalle columnas A:H hasta las firmas (fila 89 de la plantilla).
pub const AREA_IMPRESION_EST: &str = "$A$1:$K$55";
pub const FILA_ULTIMA_DET: i64 = 89;

/// Nota «*Este reporte se genera directamente desde Syscolegios…» (resaltada en amarillo): instrucción
/// interna que no va en el reporte entregado.
pub const NOTAS_SYSCOLEGIOS: [(&str, &str); 2] = [(HOJA_EST, "B4:K4"), (HOJA_DET, "B5:G5")];

/// Datos de ejemplo que trae la plantilla y que se limpian (confirmado por el colegio).
pub const CELDAS_EJEMPLO: [(&str, &str); 4] =
    [(HOJA_EST, "C39"), (HOJA_EST, "G39"), (HOJA_DET, "G11"), (HOJA_DET, "G18:G20")];

/// Títulos con año «XXX»: (celda, texto con {anio}).
pub const TITULOS_ANIO: [(&str, &str); 5] = [
    ("A44", "Consolidado desertores año {anio}:"),
    ("A51", "Consolidado reprobados año {anio}:"),
    ("A59", "Consolidado retiros año {anio}:"),
    ("A66", "Consolidado traslados colegios Alianza año {anio}:"),
    ("A73", "Consolidado estudiantes extranjeros durante el año {anio} "),
];

pub const MESES: [&str; 12] = [
    "ENERO",
    "FEBRERO",
    "MARZO",
    "ABRIL",
    "MAYO",
    "JUNIO",
    "JULIO",
    "AGOSTO",
    "SEPTIEMBRE",
    "OCTUBRE",
    "NOVIEMBRE",
    "DICIEMBRE",
];

/// Nombre del mes en mayúsculas (mes 1–12).
pub fn mes_nombre(mes: i64) -> &'static str {
    MESES[((mes - 1).clamp(0, 11)) as usize]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tabla {
    /// Identificador interno.
    pub clave: &'static str,
    /// Título en la hoja (columna A).
    pub titulo: &'static str,
    pub fila_titulo: i64,
    /// Primera fila de datos en la plantilla.
    pub primera: i64,
    /// Filas de datos que trae la plantilla.
    pub cupos: i64,
    /// Solo se diligencia en diciembre.
    pub consolidado: bool,
    /// Columna del cuadro con la que debe cuadrar.
    pub columna_estadistico: Option<&'static str>,
}

impl Tabla {
    /// Fila donde se insertan filas adicionales (siempre dentro de la tabla o justo debajo).
    pub fn fila_insercion(&self) -> i64 {
        if self.cupos > 1 { self.primera + self.cupos - 1 } else { self.primera + 1 }
    }
}

const fn t(
    clave: &'static str,
    titulo: &'static str,
    fila_titulo: i64,
    primera: i64,
    cupos: i64,
    consolidado: bool,
    columna_estadistico: Option<&'static str>,
) -> Tabla {
    Tabla { clave, titulo, fila_titulo, primera, cupos, consolidado, columna_estadistico }
}

pub const TABLAS: [Tabla; 11] = [
    t("ingreso", "Novedades ingresos", 8, 11, 3, false, Some("F")),
    t("retiro", "Novedades retiros", 15, 18, 3, false, Some("G")),
    t("desercion", "Novedades desertores", 22, 25, 3, false, Some("H")),
    t("cambio", "Novedades cambio grado / curso", 29, 32, 3, false, Some("J")),
    t("repitente", "Novedades estudiantes repitentes", 37, 40, 3, false, Some("E")),
    t("cons_desercion", "Consolidado desertores año", 44, 47, 3, true, None),
    t("cons_reprobado", "Consolidado reprobados año", 51, 54, 3, true, None),
    t("cons_retiro", "Consolidado retiros año", 59, 62, 3, true, None),
    t("cons_alianza", "Consolidado traslados colegios Alianza año", 66, 69, 3, true, None),
    t("cons_extranjero", "Consolidado estudiantes extranjeros", 73, 76, 3, true, None),
    t("pendiente", "Novedades estudiantes antiguos pendientes por formalizar matrícula", 80, 83, 1, false, Some("D")),
];

pub fn tabla(clave: &str) -> Option<&'static Tabla> {
    TABLAS.iter().find(|t| t.clave == clave)
}

/// Filas de la hoja Detalle en la plantilla (A1:Y999) con margen.
pub const MAX_FILA_DET: i64 = 1010;

/// Última fila del bloque de una tabla (título, encabezado, datos y espacio hasta la siguiente).
/// Para la última tabla (antiguos pendientes) el bloque termina en su fila de datos.
pub fn fin_bloque(i: usize) -> i64 {
    match TABLAS.get(i + 1) {
        Some(sig) => sig.fila_titulo - 1,
        None => TABLAS[i].primera + TABLAS[i].cupos - 1,
    }
}

/// Distribución final de la hoja «Detalle novedades» para un período.
///
/// Comentario A6 del formato: «De acuerdo a las novedades se utiliza solamente el cuadro correspondiente».
/// * una tabla sin registros se elimina completa (título, encabezado, filas y espacio);
/// * una tabla con menos registros que filas en la plantilla elimina las filas sobrantes;
/// * una tabla con más registros inserta las filas que falten (copiando el formato).
///
/// Calcula a qué fila del archivo generado corresponde cada fila de la plantilla y las operaciones
/// que debe hacer Excel (primero eliminar y luego insertar, de abajo hacia arriba).
#[derive(Debug, Clone)]
pub struct Distribucion {
    filas_por_tabla: [i64; TABLAS.len()],
    pub borradas: BTreeSet<i64>,
    /// plantilla → salida (índice = fila de plantilla; None = eliminada).
    mapa: Vec<Option<i64>>,
    /// salida → plantilla (las insertadas apuntan a su fila modelo).
    inverso: Vec<Option<i64>>,
    /// Filas de salida nuevas → fila de plantilla de la que copian el formato, en orden.
    pub insertadas: Vec<(i64, i64)>,
    pub max_salida: i64,
    /// Rangos (desde, hasta) a eliminar, en coordenadas de plantilla, de abajo hacia arriba.
    pub eliminaciones: Vec<(i64, i64)>,
    /// (fila, cantidad) a insertar después de las eliminaciones, de abajo hacia arriba.
    pub inserciones: Vec<(i64, i64)>,
}

impl Distribucion {
    /// `filas`: cantidad de registros por clave de tabla (las que no aparecen tienen 0).
    pub fn nueva(filas: &[(&str, i64)]) -> Distribucion {
        let mut filas_por_tabla = [0i64; TABLAS.len()];
        for (i, t) in TABLAS.iter().enumerate() {
            filas_por_tabla[i] = filas.iter().find(|(k, _)| *k == t.clave).map_or(0, |(_, n)| *n);
        }
        let mut borrar = BTreeSet::new();
        let mut insertar: Vec<(i64, i64)> = Vec::new();
        for (i, t) in TABLAS.iter().enumerate() {
            let n = filas_por_tabla[i];
            if n == 0 {
                borrar.extend(t.fila_titulo..=fin_bloque(i));
            } else if n < t.cupos {
                borrar.extend(t.primera + n..t.primera + t.cupos);
            } else if n > t.cupos {
                insertar.push((t.fila_insercion(), n - t.cupos));
            }
        }
        let cantidad_antes = |r: i64| insertar.iter().filter(|(p, _)| *p == r).map(|(_, k)| *k).sum::<i64>();

        let tam = (MAX_FILA_DET + 1) as usize;
        let mut mapa = vec![None; tam];
        let mut inverso = vec![None; tam * 2];
        let mut insertadas = Vec::new();
        let mut salida = 0i64;
        for r in 1..=MAX_FILA_DET {
            if borrar.contains(&r) {
                continue;
            }
            for _ in 0..cantidad_antes(r) {
                salida += 1;
                insertadas.push((salida, r - 1));
                poner(&mut inverso, salida, r - 1);
            }
            salida += 1;
            mapa[r as usize] = Some(salida);
            poner(&mut inverso, salida, r);
        }

        let mut rangos: Vec<(i64, i64)> = Vec::new();
        for &r in &borrar {
            match rangos.last_mut() {
                Some(ult) if r == ult.1 + 1 => ult.1 = r,
                _ => rangos.push((r, r)),
            }
        }
        rangos.sort_by(|a, b| b.cmp(a));
        let mut inserciones: Vec<(i64, i64)> =
            insertar.iter().map(|&(p, k)| (p - borrar.iter().filter(|&&b| b < p).count() as i64, k)).collect();
        inserciones.sort_by(|a, b| b.cmp(a));

        Distribucion {
            filas_por_tabla,
            borradas: borrar,
            mapa,
            inverso,
            insertadas,
            max_salida: salida,
            eliminaciones: rangos,
            inserciones,
        }
    }

    /// Fila del archivo generado que corresponde a una fila de la plantilla (None = eliminada).
    pub fn fila(&self, fila_plantilla: i64) -> Option<i64> {
        if (1..=MAX_FILA_DET).contains(&fila_plantilla) {
            self.mapa[fila_plantilla as usize]
        } else {
            Some(fila_plantilla + self.max_salida - MAX_FILA_DET)
        }
    }

    pub fn existe(&self, clave: &str) -> bool {
        self.filas_usadas(clave) > 0
    }

    pub fn primera_fila(&self, clave: &str) -> Option<i64> {
        tabla(clave).and_then(|t| self.fila(t.primera))
    }

    pub fn filas_usadas(&self, clave: &str) -> i64 {
        TABLAS.iter().position(|t| t.clave == clave).map_or(0, |i| self.filas_por_tabla[i])
    }

    /// Filas (en el archivo generado) que son nuevas.
    pub fn es_insertada(&self, fila_salida: i64) -> bool {
        self.insertadas.iter().any(|(s, _)| *s == fila_salida)
    }

    /// Fila de plantilla equivalente; para filas insertadas, la fila de la que copió el formato.
    pub fn mapa_inverso(&self, fila_salida: i64) -> Option<i64> {
        if fila_salida >= 1
            && let Some(Some(r)) = self.inverso.get(fila_salida as usize)
        {
            return Some(*r);
        }
        (fila_salida > self.max_salida).then(|| fila_salida - self.max_salida + MAX_FILA_DET)
    }
}

fn poner(v: &mut Vec<Option<i64>>, i: i64, valor: i64) {
    let i = i as usize;
    if i >= v.len() {
        v.resize(i + 1, None);
    }
    v[i] = Some(valor);
}

pub fn ultimo_dia_mes(anio: i32, mes: u32) -> NaiveDate {
    let (a, m) = if mes == 12 { (anio + 1, 1) } else { (anio, mes + 1) };
    NaiveDate::from_ymd_opt(a, m, 1).and_then(|d| d.pred_opt()).unwrap_or(NaiveDate::MIN)
}

/// DD-MM-AAAA.
pub fn fecha_texto(d: NaiveDate) -> String {
    format!("{:02}-{:02}-{:04}", d.day(), d.month(), d.year())
}

/// Reemplaza los XXXXX y el DD-MM-AAAA del encabezado oficial de tres líneas.
/// Se conservan los paréntesis de «FECHA (DD-MM-AAAA)», como en el reporte de diciembre 2025 del colegio.
pub fn texto_encabezado(colegio: &str, mes: i64, fecha_corte: NaiveDate) -> String {
    format!(
        "COLEGIO {} IED\nINFORME ESTADÍSTICO MES DE {}\nFECHA ({})",
        colegio.to_uppercase(),
        mes_nombre(mes),
        fecha_texto(fecha_corte)
    )
}

/// Convención del Instructivo: AAAAMMDD_ESTADISTICO_MES_COLEGIO_Vn (mayúsculas, sin tildes).
pub fn nombre_archivo(fecha_corte: NaiveDate, mes: i64, colegio_corto: &str, version: i64) -> String {
    let corto: String = colegio_corto
        .nfkd()
        .filter(char::is_ascii)
        .collect::<String>()
        .to_ascii_uppercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    format!(
        "{:04}{:02}{:02}_ESTADISTICO_{}_{}_V{}",
        fecha_corte.year(),
        fecha_corte.month(),
        fecha_corte.day(),
        mes_nombre(mes),
        corto,
        version
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn elimina_tablas_vacias_e_inserta_filas() {
        let d = Distribucion::nueva(&[("ingreso", 14), ("cambio", 1), ("repitente", 1), ("pendiente", 2)]);
        assert_eq!(d.eliminaciones, vec![(44, 79), (41, 42), (33, 34), (15, 28)]);
        assert_eq!(d.inserciones, vec![(30, 1), (13, 11)]);
        assert_eq!(d.mapa_inverso(37), Some(80)); // título de antiguos pendientes
        assert_eq!(d.fila(20), None); // tabla de retiros eliminada
        assert_eq!(d.fila(FILA_ULTIMA_DET), Some(47));
    }

    #[test]
    fn sin_novedades_solo_quedan_encabezado_y_firmas() {
        let d = Distribucion::nueva(&[]);
        assert!(!TABLAS.iter().any(|t| d.existe(t.clave)));
        assert_eq!(d.fila(6), Some(6)); // «DETALLE NOVEDADES»
    }

    #[test]
    fn nombre_y_encabezado() {
        let f = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap_or_default();
        assert_eq!(nombre_archivo(f, 1, "Márgaritas 2", 0), "20260131_ESTADISTICO_ENERO_MARGARITAS2_V0");
        assert_eq!(
            texto_encabezado("las margaritas", 1, f),
            "COLEGIO LAS MARGARITAS IED\nINFORME ESTADÍSTICO MES DE ENERO\nFECHA (31-01-2026)"
        );
        assert_eq!(ultimo_dia_mes(2028, 2), NaiveDate::from_ymd_opt(2028, 2, 29).unwrap_or_default());
    }
}
