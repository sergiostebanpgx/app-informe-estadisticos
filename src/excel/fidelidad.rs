//! Verificador de fidelidad: el archivo generado debe ser visualmente idéntico al formato oficial.
//!
//! Compara la plantilla contra el archivo generado y reporta cualquier diferencia que NO sea un dato
//! permitido: estilos (fuente, relleno, bordes, alineación, formato numérico), celdas combinadas, anchos
//! de columna, altos de fila, fórmulas, textos fijos, comentarios, listas desplegables, imágenes,
//! paneles inmovilizados y configuración de impresión. Solo lee archivos; nunca los modifica.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use regex::bytes::Regex;
use serde::Serialize;

use crate::dominio::formato::{self as F, Distribucion};
use crate::nucleo::Resultado;
use crate::nucleo::texto::recortar;
use crate::xlsx::coord::{self, letra};
use crate::xlsx::dom::{self, NS_MAIN, NS_X14, NS_XM};
use crate::xlsx::{Hoja, Libro, Valor};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Diferencia {
    pub hoja: String,
    pub celda: String,
    pub aspecto: String,
    pub esperado: String,
    pub encontrado: String,
}

/// Opciones de la comparación (todas vacías = el archivo debe ser idéntico).
#[derive(Default)]
pub struct Opciones<'a> {
    /// Hojas con filas insertadas o eliminadas.
    pub distribuciones: HashMap<String, &'a Distribucion>,
    /// Celdas (del archivo generado) cuyo VALOR puede cambiar.
    pub permitidas: HashMap<String, HashSet<String>>,
    /// Hojas que se entregan en blanco y negro (no se comparan rellenos ni color de letra).
    pub sin_color: HashSet<String>,
    /// Celdas cuya alineación puede cambiar (ajuste de texto en filas de datos).
    pub formato_libre: HashMap<String, HashSet<String>>,
    /// Filas del archivo generado cuyo alto se ajusta al contenido.
    pub altos_libres: HashMap<String, HashSet<i64>>,
    /// Hojas cuya configuración de impresión se ajusta (se verifica aparte).
    pub impresion_libre: HashSet<String>,
}

/// Correspondencia de filas plantilla ↔ generado de una hoja.
#[derive(Clone, Copy)]
enum Mapa<'a> {
    Identidad,
    Dist(&'a Distribucion),
}

impl Mapa<'_> {
    fn fila(&self, r: i64) -> Option<i64> {
        match self {
            Mapa::Identidad => Some(r),
            Mapa::Dist(d) => d.fila(r),
        }
    }
    fn inverso(&self, r: i64) -> Option<i64> {
        match self {
            Mapa::Identidad => Some(r),
            Mapa::Dist(d) => d.mapa_inverso(r),
        }
    }
    fn insertadas(&self) -> &[(i64, i64)] {
        match self {
            Mapa::Identidad => &[],
            Mapa::Dist(d) => &d.insertadas,
        }
    }
}

fn corto(s: String) -> String {
    s.chars().take(200).collect()
}

fn texto_valor(v: &Valor) -> String {
    match v {
        Valor::Vacio => "None".into(),
        otro => otro.to_string(),
    }
}

struct Hallazgos(Vec<Diferencia>);

impl Hallazgos {
    fn h(
        &mut self,
        hoja: &str,
        celda: impl Into<String>,
        aspecto: &str,
        esperado: impl Into<String>,
        encontrado: impl Into<String>,
    ) {
        self.0.push(Diferencia {
            hoja: hoja.to_string(),
            celda: celda.into(),
            aspecto: aspecto.to_string(),
            esperado: corto(esperado.into()),
            encontrado: corto(encontrado.into()),
        });
    }
}

/// Anchos por columna: (ancho redondeado a 2 decimales, oculta).
fn anchos(ws: &Hoja) -> BTreeMap<u32, (f64, bool)> {
    let mut out = BTreeMap::new();
    for d in &ws.columnas {
        for c in d.min..=d.max.max(d.min) {
            out.insert(c, (redondear2(d.ancho), d.oculta));
        }
    }
    out
}

/// `round(x, 2)` de Python (redondeo correcto del valor binario).
fn redondear2(x: f64) -> f64 {
    format!("{x:.2}").parse().unwrap_or(x)
}

static ENCABEZADO_PIE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?s)<headerFooter.*?</headerFooter>|<headerFooter[^>]*/>").ok());

fn encabezado_pie(xml: &[u8]) -> String {
    ENCABEZADO_PIE
        .as_ref()
        .and_then(|re| re.find(xml))
        .map(|m| String::from_utf8_lossy(m.as_bytes()).into_owned())
        .unwrap_or_default()
}

type Impresion = BTreeMap<String, BTreeMap<String, String>>;

fn config_impresion(raiz: &dom::Nodo) -> Impresion {
    let mut out = BTreeMap::new();
    for etiqueta in ["pageSetup", "pageMargins", "printOptions"] {
        if let Some(e) = raiz.hijo(NS_MAIN, etiqueta) {
            let attrs = e
                .attrs
                .iter()
                .filter(|(ns, l, _)| !(l == "id" && !ns.is_empty()))
                .map(|(ns, l, v)| (if ns.is_empty() { l.clone() } else { format!("{{{ns}}}{l}") }, v.clone()))
                .collect();
            out.insert(etiqueta.to_string(), attrs);
        }
    }
    out
}

/// Listas desplegables: (fórmula sin «=», celdas (columna, fila)).
fn validaciones(raiz: &dom::Nodo) -> Vec<(String, HashSet<(u32, u32)>)> {
    let mut out = Vec::new();
    if let Some(dvs) = raiz.hijo(NS_MAIN, "dataValidations") {
        for dv in &dvs.hijos {
            let f =
                dv.hijo(NS_MAIN, "formula1").map(|f| f.texto.trim_start_matches('=').to_string()).unwrap_or_default();
            out.push((f, coord::celdas_sqref(dv.attr("sqref").unwrap_or("")).into_iter().collect()));
        }
    }
    for dv in raiz.descendientes(NS_X14, "dataValidation") {
        let f = dv
            .hijo(NS_X14, "formula1")
            .and_then(|f| f.hijo(NS_XM, "f"))
            .map(|f| f.texto.trim_start_matches('=').to_string())
            .unwrap_or_default();
        let sq = dv.hijo(NS_XM, "sqref").map(|s| s.texto.as_str()).unwrap_or("");
        out.push((f, coord::celdas_sqref(sq).into_iter().collect()));
    }
    out
}

fn opt_f(v: Option<f64>) -> String {
    v.map_or_else(|| "None".into(), crate::nucleo::texto::repr_float)
}

/// Devuelve la lista de diferencias no permitidas (vacía = formato intacto).
pub fn comparar(plantilla: &Libro, generado: &Libro, op: &Opciones<'_>) -> Resultado<Vec<Diferencia>> {
    let mut hall = Hallazgos(Vec::new());
    // Las hojas oficiales deben estar todas y en el mismo orden; se admiten hojas de soporte adicionales
    // (Conteo, Genero, Edad), que no forman parte del formato y no se comparan.
    let na = plantilla.nombres();
    let nb = generado.nombres();
    let comunes: Vec<&String> = nb.iter().filter(|s| na.contains(s)).collect();
    if comunes.len() != na.len() || comunes.iter().zip(&na).any(|(a, b)| *a != b) {
        hall.h("(libro)", "-", "hojas y orden", format!("{na:?}"), format!("{nb:?}"));
        return Ok(hall.0);
    }
    let vacias_s: HashSet<String> = HashSet::new();
    let vacias_i: HashSet<i64> = HashSet::new();
    let mut hojas_b: HashMap<String, Hoja> = HashMap::new();

    for nombre in &na {
        let a = plantilla.hoja(nombre)?;
        let b = generado.hoja(nombre)?;
        let mapa = op.distribuciones.get(nombre.as_str()).map_or(Mapa::Identidad, |d| Mapa::Dist(d));
        let perm = op.permitidas.get(nombre.as_str()).unwrap_or(&vacias_s);
        let libres = op.formato_libre.get(nombre.as_str()).unwrap_or(&vacias_s);
        let altos_libres = op.altos_libres.get(nombre.as_str()).unwrap_or(&vacias_i);
        let sc = op.sin_color.contains(nombre.as_str());
        let insertadas: HashSet<i64> = mapa.insertadas().iter().map(|(s, _)| *s).collect();

        if a.estado != b.estado {
            hall.h(nombre, "-", "visibilidad de la hoja", a.estado.clone(), b.estado.clone());
        }
        if a.panel != b.panel {
            hall.h(nombre, "-", "paneles inmovilizados", format!("{:?}", a.panel), format!("{:?}", b.panel));
        }

        // Celdas: estilo y valor
        let (a_max_r, a_max_c) = a.maximos();
        let (max_r, b_max_c) = b.maximos();
        let max_c = a_max_c.max(b_max_c);
        for r in 1..=max_r {
            let ra = mapa.inverso(i64::from(r));
            for c in 1..=max_c {
                let coordenada = coord::nombre(r, c);
                let vb = b.valor_en(r, c);
                let Some(ra) = ra.filter(|x| *x >= 1 && *x <= i64::from(a_max_r)) else {
                    let vacio = matches!(&vb, Valor::Vacio) || vb.texto() == Some("");
                    if !vacio && !perm.contains(&coordenada) {
                        hall.h(nombre, coordenada, "valor fuera del formato", "None", texto_valor(&vb));
                    }
                    continue;
                };
                let ra = ra as u32;
                let (fa, fb) = (a.firma(plantilla, ra, c, sc), b.firma(generado, r, c, sc));
                let distinto = if fa == fb {
                    false
                } else if libres.contains(&coordenada) {
                    // se permite cambiar solo la alineación
                    fa.sin_alineacion() != fb.sin_alineacion()
                } else {
                    true
                };
                if distinto {
                    let (ea, eb) = if libres.contains(&coordenada) {
                        (fa.sin_alineacion(), fb.sin_alineacion())
                    } else {
                        (fa.clone(), fb.clone())
                    };
                    hall.h(nombre, coordenada.clone(), "formato de celda", format!("{ea:?}"), format!("{eb:?}"));
                }
                if perm.contains(&coordenada) {
                    continue;
                }
                let va = if insertadas.contains(&i64::from(r)) { Valor::Vacio } else { a.valor_en(ra, c) };
                if !va.igual(&vb) {
                    hall.h(nombre, coordenada, "valor/fórmula", texto_valor(&va), texto_valor(&vb));
                }
            }
        }

        // Celdas combinadas (las de filas eliminadas desaparecen con ellas)
        let esperadas: BTreeSet<String> = a
            .combinadas
            .iter()
            .filter_map(|&(c1, f1, c2, f2)| {
                let (n1, n2) = (mapa.fila(i64::from(f1))?, mapa.fila(i64::from(f2))?);
                Some(format!("{}{n1}:{}{n2}", letra(c1), letra(c2)))
            })
            .collect();
        let actuales: BTreeSet<String> = b
            .combinadas
            .iter()
            .map(|&(c1, f1, c2, f2)| {
                if (c1, f1) == (c2, f2) {
                    coord::nombre(f1, c1)
                } else {
                    format!("{}:{}", coord::nombre(f1, c1), coord::nombre(f2, c2))
                }
            })
            .collect();
        if esperadas != actuales {
            let faltan: Vec<&String> = esperadas.difference(&actuales).collect();
            let sobran: Vec<&String> = actuales.difference(&esperadas).collect();
            hall.h(nombre, "-", "celdas combinadas", format!("{faltan:?}"), format!("{sobran:?}"));
        }

        // Anchos de columna
        let (aa, ab) = (anchos(&a), anchos(&b));
        let cols: BTreeSet<u32> = aa.keys().chain(ab.keys()).copied().collect();
        for col in cols {
            let wa = aa.get(&col).map(|(w, h)| (Some(*w), *h)).unwrap_or((None, false));
            let wb = ab.get(&col).map(|(w, h)| (Some(*w), *h)).unwrap_or((None, false));
            // Excel ajusta el ancho guardado a su cuadrícula de píxeles (≤ 1 px ≈ 0,15 caracteres)
            if let (Some(x), Some(y)) = (wa.0, wb.0)
                && wa.1 == wb.1
                && (x - y).abs() <= 0.15
            {
                continue;
            }
            if wa != wb {
                hall.h(
                    nombre,
                    letra(col),
                    "ancho de columna",
                    format!("({}, {})", opt_f(wa.0), py_bool(wa.1)),
                    format!("({}, {})", opt_f(wb.0), py_bool(wb.1)),
                );
            }
        }

        // Altos de fila (solo los fijos u ocultos en la plantilla)
        for r in 1..=max_r {
            let r64 = i64::from(r);
            let Some(ra) = mapa.inverso(r64) else { continue };
            if altos_libres.contains(&r64) || ra < 1 {
                continue;
            }
            let ra = ra as u32;
            let da = a.filas.get(&ra);
            let db = b.filas.get(&r);
            if !a.filas_alto_fijo.contains(&ra) && !da.is_some_and(|d| d.oculta) {
                continue; // alto automático: Excel lo recalcula al abrir el archivo
            }
            let alto = |d: Option<&crate::xlsx::DimFila>| {
                (d.and_then(|d| d.alto).filter(|h| *h != 0.0).map(redondear2), d.is_some_and(|d| d.oculta))
            };
            let (ha, hb) = (alto(da), alto(db));
            // Excel ajusta el alto guardado a su cuadrícula de píxeles (1 px = 0,75 pt)
            if let (Some(x), Some(y)) = (ha.0, hb.0)
                && ha.1 == hb.1
                && (x - y).abs() <= 0.75
            {
                continue;
            }
            if ha != hb {
                hall.h(
                    nombre,
                    format!("fila {r}"),
                    "alto de fila",
                    format!("({}, {})", opt_f(ha.0), py_bool(ha.1)),
                    format!("({}, {})", opt_f(hb.0), py_bool(hb.1)),
                );
            }
        }

        // Comentarios
        let ka: BTreeMap<String, String> = a
            .comentarios
            .iter()
            .filter_map(|(c, f, t)| {
                mapa.fila(i64::from(*f)).map(|nf| (format!("{}{nf}", letra(*c)), recortar(t).to_string()))
            })
            .collect();
        let kb: BTreeMap<String, String> =
            b.comentarios.iter().map(|(c, f, t)| (coord::nombre(*f, *c), recortar(t).to_string())).collect();
        if ka != kb {
            let claves: BTreeSet<&String> = ka.keys().chain(kb.keys()).collect();
            for k in claves {
                if ka.get(k) != kb.get(k) {
                    hall.h(nombre, k.clone(), "comentario", format!("{:?}", ka.get(k)), format!("{:?}", kb.get(k)));
                }
            }
        }

        // Imágenes (logos)
        let imagenes = |ws: &Hoja, m: Mapa<'_>| -> Vec<String> {
            let mut v: Vec<String> = ws
                .imagenes
                .iter()
                .map(|a| match a {
                    Some((c, f)) => match m.fila(i64::from(*f) + 1) {
                        Some(nf) => format!("({c}, {nf})"),
                        None => format!("({c}, None)"),
                    },
                    None => "('?', '?')".into(),
                })
                .collect();
            v.sort();
            v
        };
        let (ia, ib) = (imagenes(&a, mapa), imagenes(&b, Mapa::Identidad));
        if ia != ib {
            hall.h(nombre, "-", "imágenes", format!("{ia:?}"), format!("{ib:?}"));
        }

        if a.formatos_condicionales != b.formatos_condicionales {
            hall.h(
                nombre,
                "-",
                "formato condicional",
                a.formatos_condicionales.to_string(),
                b.formatos_condicionales.to_string(),
            );
        }

        // XML: encabezado/pie, impresión y listas desplegables
        let (ea, eb) = (encabezado_pie(&a.xml), encabezado_pie(&b.xml));
        if ea != eb {
            hall.h(nombre, "-", "encabezado / pie de impresión", ea, eb);
        }
        let (xa, xb) = (dom::leer(&a.xml)?, dom::leer(&b.xml)?);
        if !op.impresion_libre.contains(nombre.as_str()) {
            let (ia, ib) = (config_impresion(&xa), config_impresion(&xb));
            if ia != ib {
                hall.h(nombre, "-", "configuración de impresión", format!("{ia:?}"), format!("{ib:?}"));
            }
        }
        let (dva, dvb) = (validaciones(&xa), validaciones(&xb));
        for (formula, celdas) in &dva {
            let mut esperado: HashSet<(u32, i64)> =
                celdas.iter().filter_map(|&(c, r)| mapa.fila(i64::from(r)).map(|nf| (c, nf))).collect();
            let filas_dv: HashSet<u32> = celdas.iter().map(|(_, r)| *r).collect();
            // las filas insertadas heredan la lista de su fila modelo
            for &(salida, fuente) in mapa.insertadas() {
                if fuente >= 1 && filas_dv.contains(&(fuente as u32)) {
                    esperado.extend(celdas.iter().filter(|(_, r)| i64::from(*r) == fuente).map(|(c, _)| (*c, salida)));
                }
            }
            let cubierto: HashSet<(u32, i64)> = dvb
                .iter()
                .filter(|(f, _)| f == formula)
                .flat_map(|(_, s)| s.iter().map(|&(c, r)| (c, i64::from(r))))
                .collect();
            let mut faltan: Vec<String> =
                esperado.difference(&cubierto).map(|(c, r)| format!("{}{r}", letra(*c))).collect();
            if !faltan.is_empty() {
                faltan.sort();
                faltan.truncate(6);
                hall.h(nombre, faltan.join(", "), "lista desplegable", formula.clone(), "no aplicada");
            }
        }
        hojas_b.insert(nombre.clone(), b);
    }

    // Fórmulas oficiales presentes (se comprueban después de recorrer las hojas, como antes)
    let mut oficiales = Hallazgos(Vec::new());
    for (hoja, celda, formula) in F::formulas_oficiales() {
        let mapa = op.distribuciones.get(hoja).map_or(Mapa::Identidad, |d| Mapa::Dist(d));
        let Some((fila, col)) = coord::celda(&celda) else { continue };
        let nf = mapa.fila(i64::from(fila));
        let real = match (nf, hojas_b.get(hoja)) {
            (Some(nf), Some(ws)) if nf >= 1 => ws.valor_en(nf as u32, col),
            _ => Valor::Vacio,
        };
        if real.texto() != Some(formula.as_str()) {
            let ref_celda = format!("{}{}", letra(col), nf.map_or_else(|| "None".into(), |n| n.to_string()));
            oficiales.h(hoja, ref_celda, "fórmula oficial", formula, texto_valor(&real));
        }
    }
    // Orden de la versión anterior: hojas (celdas…imágenes, formato condicional), fórmulas oficiales y luego XML.
    Ok(reordenar(hall.0, oficiales.0))
}

/// La versión anterior reportaba primero lo de cada hoja, luego las fórmulas oficiales y al final lo
/// leído del XML (encabezado/pie, impresión y listas). Se conserva ese orden.
fn reordenar(por_hoja: Vec<Diferencia>, oficiales: Vec<Diferencia>) -> Vec<Diferencia> {
    let es_xml = |d: &Diferencia| {
        matches!(
            d.aspecto.as_str(),
            "encabezado / pie de impresión" | "configuración de impresión" | "lista desplegable"
        )
    };
    let (xml, resto): (Vec<Diferencia>, Vec<Diferencia>) = por_hoja.into_iter().partition(es_xml);
    resto.into_iter().chain(oficiales).chain(xml).collect()
}

fn py_bool(b: bool) -> &'static str {
    if b { "True" } else { "False" }
}
