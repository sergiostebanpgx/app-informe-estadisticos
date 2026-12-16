//! Lectura de la hoja «Detalle novedades» de un F-COL-31 ya enviado (hecho a mano o con la herramienta).
//!
//! Reconoce cada tabla por su título en la columna A («Novedades ingresos:», «Novedades retiros:»…),
//! tolerando filas insertadas, tablas eliminadas y títulos con pequeñas variaciones. Las tablas
//! consolidadas de diciembre se ignoran: en la herramienta se arman solas desde las novedades del año.

use std::sync::LazyLock;

use regex::Regex;

use crate::dominio::formato as F;
use crate::nucleo::texto::{iso, normalizar, parse_fecha, recortar};
use crate::nucleo::{Error, Resultado};
use crate::xlsx::{Libro, Valor};

/// Una novedad leída del detalle del archivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NovedadLeida {
    pub tipo: &'static str,
    pub fecha: Option<String>,
    pub codigo: Option<String>,
    pub curso: Option<String>,
    pub curso_destino: Option<String>,
    pub nombres: Option<String>,
    pub di: Option<String>,
    pub obs_lista: Option<String>,
    pub obs_detalle: Option<String>,
    /// Fila del archivo (para los avisos).
    pub fila: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Detalle {
    pub novedades: Vec<NovedadLeida>,
    /// Filas o tablas que no se pudieron interpretar.
    pub avisos: Vec<String>,
}

/// Tipo de novedad según el título de la tabla (None = tabla consolidada u otro texto).
fn tipo_de_titulo(titulo: &str) -> Option<Option<&'static str>> {
    let t = normalizar(Some(titulo));
    if t.starts_with("CONSOLIDADO") {
        return Some(None);
    }
    let tipo = if t.starts_with("NOVEDADES INGRESOS") {
        "ingreso"
    } else if t.starts_with("NOVEDADES RETIROS") {
        "retiro"
    } else if t.starts_with("NOVEDADES DESERTORES") || t.starts_with("NOVEDADES DESERCION") {
        "desercion"
    } else if t.starts_with("NOVEDADES CAMBIO") {
        "cambio"
    } else if t.starts_with("NOVEDADES ESTUDIANTES REPITENTES") || t.starts_with("NOVEDADES REPITENTES") {
        "repitente"
    } else if t.starts_with("NOVEDADES ESTUDIANTES ANTIGUOS") || t.starts_with("NOVEDADES ANTIGUOS") {
        "pendiente"
    } else {
        return None;
    };
    Some(Some(tipo))
}

/// Texto de una celda (números enteros sin decimales, como se escriben en el formato).
fn texto(v: &Valor) -> Option<String> {
    let s = match v {
        Valor::Vacio => return None,
        Valor::Real(x) if x.fract() == 0.0 && x.is_finite() => format!("{}", *x as i64),
        Valor::Fecha(d) => iso(d.date()),
        otro => otro.to_string(),
    };
    let s = recortar(&s).to_string();
    (!s.is_empty()).then_some(s)
}

fn fecha(v: &Valor) -> Option<String> {
    match v {
        Valor::Fecha(d) => Some(iso(d.date())),
        otro => texto(otro).map(|t| parse_fecha(Some(&t)).map_or(t, iso)),
    }
}

/// El curso como aparece en el cuadro (Jd01 … 1103), sin distinguir mayúsculas.
fn curso(t: Option<String>) -> Option<String> {
    t.map(|c| F::CURSOS.iter().find(|x| x.eq_ignore_ascii_case(&c)).map_or(c, |x| (*x).to_string()))
}

static INGRESA: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i)ingresa\s+a[l]?\s+(\S+)").ok());

/// Curso de destino de un cambio: «Sale de 301 e ingresa a 302» o el primer curso del texto distinto del origen.
fn destino(observacion: Option<&str>, origen: Option<&str>) -> Option<String> {
    let obs = observacion?;
    if let Some(m) = INGRESA.as_ref().and_then(|re| re.captures(obs)).and_then(|c| c.get(1)) {
        let c = m.as_str().trim_end_matches(['.', ',', ';']);
        return curso(Some(c.to_string()));
    }
    obs.split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter_map(|p| F::CURSOS.iter().find(|x| x.eq_ignore_ascii_case(p)))
        .find(|c| Some(**c) != origen)
        .map(|c| (*c).to_string())
}

/// Lee las novedades del detalle. Si el libro no tiene la hoja, devuelve un aviso y ninguna novedad.
pub fn leer_detalle(libro: &Libro) -> Resultado<Detalle> {
    let mut d = Detalle::default();
    let Some(nombre) = libro.nombres().into_iter().find(|n| normalizar(Some(n)) == "DETALLE NOVEDADES") else {
        d.avisos.push("El archivo no tiene la hoja «Detalle novedades»: no se importaron novedades.".into());
        return Ok(d);
    };
    let ws = libro.hoja(&nombre)?;
    let (max_fila, _) = ws.maximos();
    let celda = |f: u32, c: u32| ws.valor_crudo_en(f, c, true);
    let mut actual: Option<&'static str> = None;
    for f in 1..=max_fila {
        let a = texto(&celda(f, 1));
        // Un texto en la columna A que no es el consecutivo es un título (o el fin de una tabla)
        if let Some(t) = a.as_deref().filter(|t| t.parse::<f64>().is_err()) {
            actual = tipo_de_titulo(t).flatten();
            continue;
        }
        let Some(tipo) = actual else { continue };
        let (b, c, dcol, e, fcol, g, h) =
            (celda(f, 2), celda(f, 3), celda(f, 4), celda(f, 5), celda(f, 6), celda(f, 7), celda(f, 8));
        // Encabezado de la tabla
        if texto(&b).is_some_and(|t| normalizar(Some(&t)) == "FECHA") {
            continue;
        }
        let (nombres, di) = (texto(&e), texto(&fcol));
        // Un registro tiene nombre, o documento y curso. Las filas de firmas (textos en B y F, sin curso
        // ni nombre) terminan la tabla.
        if nombres.is_none() && !(di.is_some() && texto(&dcol).is_some()) {
            if texto(&b).is_some() || di.is_some() {
                actual = None;
            }
            continue;
        }
        let cur = curso(texto(&dcol));
        let obs = texto(&g);
        let n = NovedadLeida {
            tipo,
            fecha: fecha(&b),
            codigo: texto(&c),
            curso_destino: if tipo == "cambio" { destino(obs.as_deref(), cur.as_deref()) } else { None },
            curso: cur.clone(),
            nombres,
            di: di.map(|x| x.replace(['.', ' '], "")),
            obs_lista: if tipo == "cambio" { None } else { obs },
            obs_detalle: texto(&h),
            fila: f,
        };
        if let Some(c) = &n.curso
            && F::orden_curso(c).is_none()
        {
            d.avisos.push(format!("Fila {f}: el curso «{c}» no existe en el formato (Jd01 … 1103)."));
        }
        if tipo == "cambio" && n.curso_destino.is_none() {
            d.avisos.push(format!("Fila {f}: cambio de curso sin curso de destino reconocible en la observación."));
        }
        d.novedades.push(n);
    }
    Ok(d)
}

/// Conteo por curso de las columnas D, E, F, G, H y J que resultan del detalle (como el cuadro).
pub fn conteo_por_curso(novedades: &[NovedadLeida]) -> std::collections::HashMap<String, [i64; 6]> {
    let mut m: std::collections::HashMap<String, [i64; 6]> = std::collections::HashMap::new();
    let mut sumar = |c: &Option<String>, i: usize, v: i64| {
        if let Some(c) = c {
            m.entry(c.clone()).or_insert([0; 6])[i] += v;
        }
    };
    for n in novedades {
        match n.tipo {
            "pendiente" => sumar(&n.curso, 0, 1),
            "repitente" => sumar(&n.curso, 1, 1),
            "ingreso" => sumar(&n.curso, 2, 1),
            "retiro" => sumar(&n.curso, 3, 1),
            "desercion" => sumar(&n.curso, 4, 1),
            "cambio" => {
                sumar(&n.curso, 5, -1);
                sumar(&n.curso_destino, 5, 1);
            }
            _ => {}
        }
    }
    m
}

/// Error si el archivo no es un F-COL-31 legible.
pub fn abrir(ruta: &std::path::Path) -> Resultado<Libro> {
    Libro::abrir(ruta).map_err(|e| Error::negocio(format!("No se pudo leer el archivo: {e}")))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn titulos_y_destinos() {
        assert_eq!(tipo_de_titulo("Novedades retiros:"), Some(Some("retiro")));
        assert_eq!(
            tipo_de_titulo("Novedades estudiantes antiguos pendientes por formalizar matrícula:"),
            Some(Some("pendiente"))
        );
        assert_eq!(tipo_de_titulo("Consolidado reprobados"), Some(None));
        assert_eq!(tipo_de_titulo("Esta línea es para la firma"), None);
        assert_eq!(destino(Some("Sale de 301 e ingresa a 302"), Some("301")).as_deref(), Some("302"));
        assert_eq!(destino(Some("Pasa al 1102"), Some("1101")).as_deref(), Some("1102"));
        assert_eq!(curso(Some("jd01".into())).as_deref(), Some("Jd01"));
    }
}
