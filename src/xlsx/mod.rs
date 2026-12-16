//! Lectura de archivos .xlsx (reemplaza a openpyxl). Solo lee; nunca modifica un archivo.
//!
//! Un libro se abre una sola vez y de cada celda se conservan a la vez la fórmula y el último valor
//! calculado por Excel, de modo que la verificación posterior a la generación lee el archivo una vez
//! (la versión anterior lo cargaba tres veces y la plantilla otra más).

pub mod coord;
pub mod dom;
pub mod estilos;
pub mod formula;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::io::{Cursor, Read};
use std::path::Path;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use zip::ZipArchive;

use self::dom::{NS_A, NS_MAIN, NS_PKG_REL, NS_REL, NS_XDR, Nodo};
use self::estilos::{Estilos, Firma};
use crate::nucleo::texto::repr_float;
use crate::nucleo::{Error, Resultado};

/// Valor de una celda, con los mismos tipos que entrega openpyxl.
#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Vacio,
    Entero(i64),
    Real(f64),
    Texto(String),
    Bool(bool),
    /// Error de Excel (#N/A, #DIV/0!…).
    Error(String),
    Fecha(NaiveDateTime),
}

impl Valor {
    pub fn es_vacio(&self) -> bool {
        matches!(self, Valor::Vacio)
    }

    /// Texto de la celda (solo si es texto).
    pub fn texto(&self) -> Option<&str> {
        match self {
            Valor::Texto(s) => Some(s),
            _ => None,
        }
    }

    /// Valor numérico (enteros, reales y booleanos, como en Python).
    pub fn numero(&self) -> Option<f64> {
        match self {
            Valor::Entero(i) => Some(*i as f64),
            Valor::Real(f) => Some(*f),
            Valor::Bool(b) => Some(f64::from(u8::from(*b))),
            _ => None,
        }
    }

    /// `int(valor or 0)` de Python sobre un valor numérico (los textos no numéricos dan None).
    pub fn entero_o_cero(&self) -> Option<i64> {
        match self {
            Valor::Vacio => Some(0),
            Valor::Texto(s) if s.is_empty() => Some(0),
            Valor::Texto(s) => crate::nucleo::texto::int_texto(s),
            v => v.numero().map(|f| f.trunc() as i64),
        }
    }

    /// Igualdad de Python (`==`): 1 == 1.0 == True.
    pub fn igual(&self, otro: &Valor) -> bool {
        match (self.numero(), otro.numero()) {
            (Some(a), Some(b)) => a == b,
            _ => self == otro,
        }
    }
}

impl fmt::Display for Valor {
    /// `str(valor)` de Python.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Valor::Vacio => f.write_str("None"),
            Valor::Entero(i) => write!(f, "{i}"),
            Valor::Real(x) => f.write_str(&repr_float(*x)),
            Valor::Texto(s) | Valor::Error(s) => f.write_str(s),
            Valor::Bool(b) => f.write_str(if *b { "True" } else { "False" }),
            Valor::Fecha(d) => {
                let base = d.format("%Y-%m-%d %H:%M:%S").to_string();
                let micro = d.and_utc().timestamp_subsec_micros();
                if micro == 0 { f.write_str(&base) } else { write!(f, "{base}.{micro:06}") }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Celda {
    /// Valor como lo ve openpyxl sin `data_only`: la fórmula («=…») si la tiene.
    pub valor: Valor,
    /// Último valor calculado por Excel (`data_only=True`).
    pub calculado: Valor,
    /// Índice del estilo (xf).
    pub estilo: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct DimColumna {
    pub min: u32,
    pub max: u32,
    pub ancho: f64,
    pub oculta: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DimFila {
    pub alto: Option<f64>,
    pub oculta: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Hoja {
    pub nombre: String,
    pub estado: String,
    /// (fila, columna) → celda, solo las que están en el archivo.
    pub celdas: BTreeMap<(u32, u32), Celda>,
    /// Filas en el orden del archivo, con sus celdas (para la lectura «solo lectura»).
    filas_xml: Vec<(u32, Vec<u32>)>,
    /// Rangos combinados (col1, fila1, col2, fila2) en el orden del archivo.
    pub combinadas: Vec<(u32, u32, u32, u32)>,
    celdas_combinadas: HashSet<(u32, u32)>,
    pub columnas: Vec<DimColumna>,
    /// Filas con atributos (alto, oculta…).
    pub filas: HashMap<u32, DimFila>,
    /// Filas con alto fijo (customHeight=1).
    pub filas_alto_fijo: HashSet<u32>,
    pub panel: Option<String>,
    pub ajuste_a_pagina: bool,
    pub config_pagina: Vec<(String, String)>,
    /// Dimensión declarada (<dimension ref>): (columna máxima, fila máxima).
    dimension: Option<(u32, u32)>,
    pub comentarios: Vec<(u32, u32, String)>,
    /// Anclas (columna, fila) 0-based de las imágenes; None = ancla absoluta.
    pub imagenes: Vec<Option<(u32, u32)>>,
    pub formatos_condicionales: usize,
    pub area_impresion: Option<String>,
    /// XML original de la hoja (encabezado/pie, impresión y listas desplegables).
    pub xml: Vec<u8>,
}

/// Lo que se ve en una posición de la hoja al cargarla completa (no en modo solo lectura).
pub enum Vista<'a> {
    Combinada,
    Celda(&'a Celda),
    Vacia,
}

impl Hoja {
    pub fn vista(&self, fila: u32, col: u32) -> Vista<'_> {
        if self.celdas_combinadas.contains(&(fila, col)) {
            return Vista::Combinada;
        }
        match self.celdas.get(&(fila, col)) {
            Some(c) => Vista::Celda(c),
            None => Vista::Vacia,
        }
    }

    /// Valor (sin data_only) de una celda, considerando las combinadas (como `ws["A1"].value`).
    pub fn valor(&self, coord: &str) -> Valor {
        match coord::celda(coord) {
            Some((f, c)) => self.valor_en(f, c),
            None => Valor::Vacio,
        }
    }

    pub fn valor_en(&self, fila: u32, col: u32) -> Valor {
        match self.vista(fila, col) {
            Vista::Celda(c) => c.valor.clone(),
            _ => Valor::Vacio,
        }
    }

    /// Último valor calculado por Excel (data_only) de una celda.
    pub fn calculado(&self, coord: &str) -> Valor {
        coord::celda(coord).and_then(|(f, c)| self.celdas.get(&(f, c))).map_or(Valor::Vacio, |c| c.calculado.clone())
    }

    /// Fila y columna máximas al cargar la hoja completa (incluye celdas combinadas).
    pub fn maximos(&self) -> (u32, u32) {
        let mut mf = 1;
        let mut mc = 1;
        let mut hay = false;
        for &(f, c) in self.celdas.keys().chain(self.celdas_combinadas.iter()) {
            hay = true;
            mf = mf.max(f);
            mc = mc.max(c);
        }
        if hay { (mf, mc) } else { (1, 1) }
    }

    /// Firma del estilo en una posición (combinada, celda o vacía).
    pub fn firma<'a>(&self, libro: &'a Libro, fila: u32, col: u32, sin_color: bool) -> &'a Firma {
        static COMBINADA: Firma = Firma::Combinada;
        match self.vista(fila, col) {
            Vista::Combinada => &COMBINADA,
            Vista::Celda(c) => libro.firma_xf(Some(c.estilo), sin_color),
            Vista::Vacia => libro.firma_xf(None, sin_color),
        }
    }

    /// Filas de valores como `iter_rows(values_only=True)` en modo solo lectura: desde la fila 1,
    /// con las filas que faltan como filas vacías y hasta la dimensión declarada.
    pub fn filas_valores(&self, calculados: bool) -> Vec<Vec<Valor>> {
        let (max_col, max_fila) = match self.dimension {
            Some((c, f)) => (Some(c), Some(f)),
            None => (None, None),
        };
        let vacia = || vec![Valor::Vacio; max_col.unwrap_or(0) as usize];
        let mut out = Vec::new();
        let mut contador = 1u32;
        let mut ultima = 0u32;
        for (idx, cols) in &self.filas_xml {
            let idx = *idx;
            ultima = idx;
            if max_fila.is_some_and(|m| idx > m) {
                break;
            }
            while contador < idx {
                contador += 1;
                out.push(vacia());
            }
            if contador <= idx {
                let ancho = match max_col {
                    Some(m) => m,
                    None => match cols.last() {
                        Some(c) => *c,
                        None => {
                            out.push(Vec::new());
                            contador += 1;
                            continue;
                        }
                    },
                };
                let mut fila = vec![Valor::Vacio; ancho as usize];
                for c in cols {
                    if *c >= 1
                        && *c <= ancho
                        && let Some(cel) = self.celdas.get(&(idx, *c))
                    {
                        fila[(*c - 1) as usize] = if calculados { cel.calculado.clone() } else { cel.valor.clone() };
                    }
                }
                contador += 1;
                out.push(fila);
            }
        }
        if let Some(m) = max_fila
            && m > ultima
        {
            while contador <= m {
                contador += 1;
                out.push(vacia());
            }
        }
        out
    }

    /// Valor en modo solo lectura por posición (sin combinar).
    pub fn valor_crudo_en(&self, fila: u32, col: u32, calculado: bool) -> Valor {
        self.celdas
            .get(&(fila, col))
            .map_or(Valor::Vacio, |c| if calculado { c.calculado.clone() } else { c.valor.clone() })
    }

    /// Valor en modo solo lectura (sin combinar), como `ws["A1"].value` con read_only=True.
    pub fn valor_crudo(&self, coord: &str, calculado: bool) -> Valor {
        coord::celda(coord)
            .and_then(|(f, c)| self.celdas.get(&(f, c)))
            .map_or(Valor::Vacio, |c| if calculado { c.calculado.clone() } else { c.valor.clone() })
    }
}

#[derive(Debug, Clone)]
pub struct InfoHoja {
    pub nombre: String,
    pub estado: String,
    pub parte: String,
}

/// Un libro .xlsx abierto en memoria.
pub struct Libro {
    partes: HashMap<String, Vec<u8>>,
    pub hojas: Vec<InfoHoja>,
    pub estilos: Estilos,
    compartidos: Vec<String>,
    areas: HashMap<usize, String>,
    /// Firmas de estilo precalculadas: [con color, sin color]; la última posición es la celda vacía.
    firmas: [std::sync::OnceLock<Vec<Firma>>; 2],
}

/// Relaciones de una parte: id → (tipo, destino resuelto).
fn relaciones(partes: &HashMap<String, Vec<u8>>, parte: &str) -> Resultado<HashMap<String, (String, String)>> {
    let (dir, nombre) = parte.rsplit_once('/').unwrap_or(("", parte));
    let ruta = if dir.is_empty() { format!("_rels/{nombre}.rels") } else { format!("{dir}/_rels/{nombre}.rels") };
    let Some(xml) = partes.get(&ruta) else { return Ok(HashMap::new()) };
    let raiz = dom::leer(xml)?;
    let mut out = HashMap::new();
    for r in raiz.hijos_de(NS_PKG_REL, "Relationship") {
        if let (Some(id), Some(destino)) = (r.attr("Id"), r.attr("Target")) {
            let tipo = r.attr("Type").unwrap_or("").to_string();
            out.insert(id.to_string(), (tipo, resolver(dir, destino)));
        }
    }
    Ok(out)
}

/// Resuelve un destino relativo («../media/image1.png») desde la carpeta de la parte.
fn resolver(dir: &str, destino: &str) -> String {
    if let Some(abs) = destino.strip_prefix('/') {
        return abs.to_string();
    }
    let mut segs: Vec<&str> = if dir.is_empty() { Vec::new() } else { dir.split('/').collect() };
    for s in destino.split('/') {
        match s {
            ".." => {
                segs.pop();
            }
            "." | "" => {}
            otro => segs.push(otro),
        }
    }
    segs.join("/")
}

impl Libro {
    pub fn abrir(ruta: &Path) -> Resultado<Libro> {
        let bytes = std::fs::read(ruta)?;
        Libro::desde_bytes(bytes)
    }

    pub fn desde_bytes(bytes: Vec<u8>) -> Resultado<Libro> {
        let mut zip = ZipArchive::new(Cursor::new(bytes))?;
        let mut partes = HashMap::new();
        for i in 0..zip.len() {
            let mut f = zip.by_index(i)?;
            if f.is_dir() {
                continue;
            }
            let mut v = Vec::with_capacity(f.size() as usize);
            f.read_to_end(&mut v)?;
            partes.insert(f.name().trim_start_matches('/').to_string(), v);
        }
        // Parte principal del libro según _rels/.rels
        let principal = relaciones(&partes, "")?
            .into_values()
            .find(|(t, _)| t.ends_with("/officeDocument"))
            .map_or_else(|| "xl/workbook.xml".to_string(), |(_, d)| d);
        let wb = dom::leer(
            partes.get(&principal).ok_or_else(|| Error::interno("El archivo no es un libro de Excel (.xlsx)"))?,
        )?;
        let rels = relaciones(&partes, &principal)?;
        let mut hojas = Vec::new();
        if let Some(sheets) = wb.hijo(NS_MAIN, "sheets") {
            for s in sheets.hijos_de(NS_MAIN, "sheet") {
                let rid = s.attr_ns(NS_REL, "id").unwrap_or("");
                if let Some((_, destino)) = rels.get(rid) {
                    hojas.push(InfoHoja {
                        nombre: s.attr("name").unwrap_or("").to_string(),
                        estado: s.attr("state").unwrap_or("visible").to_string(),
                        parte: destino.clone(),
                    });
                }
            }
        }
        let mut areas = HashMap::new();
        if let Some(dn) = wb.hijo(NS_MAIN, "definedNames") {
            for d in dn.hijos_de(NS_MAIN, "definedName") {
                if d.attr("name") == Some("_xlnm.Print_Area")
                    && let Some(i) = d.attr("localSheetId").and_then(|v| v.parse::<usize>().ok())
                {
                    areas.insert(i, d.texto.clone());
                }
            }
        }
        let parte_de = |tipo: &str| rels.values().find(|(t, _)| t.ends_with(tipo)).map(|(_, d)| d.clone());
        let estilos = match parte_de("/styles").and_then(|p| partes.get(&p)) {
            Some(x) => Estilos::leer(&dom::leer(x)?),
            None => Estilos::default(),
        };
        let compartidos = match parte_de("/sharedStrings").and_then(|p| partes.get(&p)) {
            Some(x) => dom::leer(x)?
                .hijos_de(NS_MAIN, "si")
                .map(|si| dom::texto_enriquecido(si).replace("x005F_", ""))
                .collect(),
            None => Vec::new(),
        };
        Ok(Libro { partes, hojas, estilos, compartidos, areas, firmas: Default::default() })
    }

    /// Firma del estilo `xf` (None = celda que no existe en el archivo), calculada una vez por libro.
    pub fn firma_xf(&self, xf: Option<usize>, sin_color: bool) -> &Firma {
        let lista = self.firmas[usize::from(sin_color)].get_or_init(|| {
            let n = self.estilos.xfs.len();
            (0..n)
                .map(|i| self.estilos.firma(Some(i), sin_color))
                .chain([self.estilos.firma(None, sin_color)])
                .collect()
        });
        let ultimo = lista.len() - 1;
        let i = xf.filter(|i| *i < ultimo).unwrap_or(ultimo);
        &lista[i]
    }

    pub fn nombres(&self) -> Vec<String> {
        self.hojas.iter().map(|h| h.nombre.clone()).collect()
    }

    pub fn parte(&self, nombre: &str) -> Option<&[u8]> {
        self.partes.get(nombre).map(Vec::as_slice)
    }

    /// Carga una hoja por nombre.
    pub fn hoja(&self, nombre: &str) -> Resultado<Hoja> {
        let (i, info) = self
            .hojas
            .iter()
            .enumerate()
            .find(|(_, h)| h.nombre == nombre)
            .ok_or_else(|| Error::negocio(format!("Worksheet {nombre} does not exist.")))?;
        let xml = self.partes.get(&info.parte).cloned().unwrap_or_default();
        let raiz = dom::leer(&xml)?;
        let mut h = Hoja {
            nombre: info.nombre.clone(),
            estado: info.estado.clone(),
            area_impresion: self.areas.get(&i).cloned(),
            ..Hoja::default()
        };
        self.leer_celdas(&raiz, &mut h);
        self.leer_estructura(&raiz, &mut h);
        let rels = relaciones(&self.partes, &info.parte)?;
        self.leer_comentarios(&rels, &mut h)?;
        self.leer_imagenes(&rels, &mut h)?;
        h.xml = xml;
        Ok(h)
    }

    fn leer_celdas(&self, raiz: &Nodo, h: &mut Hoja) {
        let Some(datos) = raiz.hijo(NS_MAIN, "sheetData") else { return };
        let mut compartidas: HashMap<String, (String, (u32, u32))> = HashMap::new();
        let mut fila_actual = 0u32;
        for row in datos.hijos_de(NS_MAIN, "row") {
            fila_actual = match row.attr("r").and_then(|r| r.parse::<f64>().ok()) {
                Some(r) => r as u32,
                None => fila_actual + 1,
            };
            let relevantes = row.attrs.iter().any(|(ns, k, _)| ns.is_empty() && k != "r" && k != "spans");
            if relevantes {
                h.filas.insert(
                    fila_actual,
                    DimFila {
                        alto: row.attr("ht").and_then(|v| v.parse().ok()),
                        oculta: row.attr("hidden").is_some_and(|v| v == "1" || v == "true"),
                    },
                );
            }
            if row.attr("customHeight").is_some_and(|v| v == "1" || v == "true") {
                h.filas_alto_fijo.insert(fila_actual);
            }
            let mut col_actual = 0u32;
            let mut cols = Vec::new();
            for c in row.hijos_de(NS_MAIN, "c") {
                let (fila, col) = match c.attr("r").and_then(coord::celda) {
                    Some(fc) => fc,
                    None => (fila_actual, col_actual + 1),
                };
                col_actual = col;
                let estilo = c.attr("s").and_then(|s| s.parse().ok()).unwrap_or(0);
                let tipo = c.attr("t").unwrap_or("n");
                let v = c.hijo(NS_MAIN, "v").map(|v| v.texto.as_str()).filter(|s| !s.is_empty());
                let calculado = match tipo {
                    "inlineStr" => {
                        c.hijo(NS_MAIN, "is").map_or(Valor::Vacio, |is| Valor::Texto(dom::texto_enriquecido(is)))
                    }
                    _ => match v {
                        None => Valor::Vacio,
                        Some(v) => self.convertir(tipo, v, estilo),
                    },
                };
                let valor = match c.hijo(NS_MAIN, "f") {
                    Some(f) => {
                        let mut texto = format!("={}", f.texto);
                        if f.attr("t") == Some("shared")
                            && let Some(si) = f.attr("si")
                        {
                            if let Some((maestra, origen)) = compartidas.get(si) {
                                texto = formula::trasladar(maestra, *origen, (fila, col));
                            } else if texto != "=" {
                                compartidas.insert(si.to_string(), (texto.clone(), (fila, col)));
                            }
                        }
                        Valor::Texto(texto)
                    }
                    None => calculado.clone(),
                };
                cols.push(col);
                h.celdas.insert((fila, col), Celda { valor, calculado, estilo });
            }
            h.filas_xml.push((fila_actual, cols));
        }
    }

    fn convertir(&self, tipo: &str, v: &str, estilo: usize) -> Valor {
        match tipo {
            "s" => v
                .trim()
                .parse::<usize>()
                .ok()
                .and_then(|i| self.compartidos.get(i))
                .map_or(Valor::Vacio, |s| Valor::Texto(s.clone())),
            "b" => Valor::Bool(v.trim().parse::<i64>().is_ok_and(|n| n != 0)),
            "str" | "d" => Valor::Texto(v.to_string()),
            "e" => Valor::Error(v.to_string()),
            _ => {
                let num = if v.contains(['.', 'E', 'e']) {
                    v.trim().parse::<f64>().map(Valor::Real).unwrap_or(Valor::Texto(v.to_string()))
                } else {
                    v.trim().parse::<i64>().map(Valor::Entero).unwrap_or(Valor::Texto(v.to_string()))
                };
                if self.estilos.es_fecha(estilo)
                    && let Some(x) = num.numero()
                {
                    return desde_serial(x).map_or(Valor::Error("#VALUE!".into()), Valor::Fecha);
                }
                num
            }
        }
    }

    fn leer_estructura(&self, raiz: &Nodo, h: &mut Hoja) {
        if let Some(mc) = raiz.hijo(NS_MAIN, "mergeCells") {
            for m in mc.hijos_de(NS_MAIN, "mergeCell") {
                if let Some(r) = m.attr("ref").and_then(coord::rango) {
                    h.combinadas.push(r);
                    let (c1, f1, c2, f2) = r;
                    for f in f1..=f2 {
                        for c in c1..=c2 {
                            if (f, c) != (f1, c1) {
                                h.celdas_combinadas.insert((f, c));
                            }
                        }
                    }
                }
            }
        }
        if let Some(cols) = raiz.hijo(NS_MAIN, "cols") {
            for c in cols.hijos_de(NS_MAIN, "col") {
                let num = |k: &str| c.attr(k).and_then(|v| v.parse::<f64>().ok());
                if let Some(min) = num("min") {
                    h.columnas.push(DimColumna {
                        min: min as u32,
                        max: num("max").map_or(min as u32, |m| m as u32),
                        ancho: num("width").unwrap_or(13.0),
                        oculta: c.attr("hidden").is_some_and(|v| v == "1" || v == "true"),
                    });
                }
            }
        }
        h.panel = raiz
            .hijo(NS_MAIN, "sheetViews")
            .and_then(|v| v.hijo(NS_MAIN, "sheetView"))
            .and_then(|v| v.hijo(NS_MAIN, "pane"))
            .and_then(|p| p.attr("topLeftCell").map(str::to_string));
        h.ajuste_a_pagina = raiz
            .hijo(NS_MAIN, "sheetPr")
            .and_then(|p| p.hijo(NS_MAIN, "pageSetUpPr"))
            .and_then(|p| p.attr("fitToPage"))
            .is_some_and(|v| v == "1" || v == "true");
        if let Some(ps) = raiz.hijo(NS_MAIN, "pageSetup") {
            h.config_pagina =
                ps.attrs.iter().filter(|(ns, _, _)| ns.is_empty()).map(|(_, k, v)| (k.clone(), v.clone())).collect();
        }
        h.dimension = raiz
            .hijo(NS_MAIN, "dimension")
            .and_then(|d| d.attr("ref"))
            .and_then(coord::rango)
            .map(|(_, _, c2, f2)| (c2, f2));
        let sqrefs: HashSet<&str> =
            raiz.hijos_de(NS_MAIN, "conditionalFormatting").filter_map(|c| c.attr("sqref")).collect();
        h.formatos_condicionales = sqrefs.len();
    }

    fn leer_comentarios(&self, rels: &HashMap<String, (String, String)>, h: &mut Hoja) -> Resultado<()> {
        for (tipo, destino) in rels.values() {
            if !tipo.ends_with("/comments") {
                continue;
            }
            let Some(xml) = self.partes.get(destino) else { continue };
            let raiz = dom::leer(xml)?;
            if let Some(lista) = raiz.hijo(NS_MAIN, "commentList") {
                for c in lista.hijos_de(NS_MAIN, "comment") {
                    if let Some((f, col)) = c.attr("ref").and_then(coord::celda) {
                        let texto = c.hijo(NS_MAIN, "text").map(dom::texto_enriquecido).unwrap_or_default();
                        h.comentarios.push((col, f, texto));
                    }
                }
            }
        }
        Ok(())
    }

    fn leer_imagenes(&self, rels: &HashMap<String, (String, String)>, h: &mut Hoja) -> Resultado<()> {
        for (tipo, destino) in rels.values() {
            if !tipo.ends_with("/drawing") {
                continue;
            }
            let Some(xml) = self.partes.get(destino) else { continue };
            let raiz = dom::leer(xml)?;
            let rels_dibujo = relaciones(&self.partes, destino)?;
            for ancla in &raiz.hijos {
                let Some(pic) = ancla.hijo(NS_XDR, "pic") else { continue };
                let Some(blip) = pic.descendientes(NS_A, "blip").into_iter().next() else { continue };
                let Some((t, img)) = blip.attr_ns(NS_REL, "embed").and_then(|id| rels_dibujo.get(id)) else { continue };
                let ext = img.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
                if !t.ends_with("/image") || ext == "wmf" || ext == "emf" {
                    continue;
                }
                let desde = ancla.hijo(NS_XDR, "from").and_then(|f| {
                    let n = |k: &str| f.hijo(NS_XDR, k).and_then(|x| x.texto.trim().parse::<u32>().ok());
                    Some((n("col")?, n("row")?))
                });
                h.imagenes.push(desde);
            }
        }
        Ok(())
    }
}

/// Número de serie de Excel (sistema 1900) → fecha y hora.
fn desde_serial(x: f64) -> Option<NaiveDateTime> {
    if !(0.0..2_958_466.0).contains(&x) {
        return None;
    }
    let base = NaiveDate::from_ymd_opt(1899, 12, 30)?.and_hms_opt(0, 0, 0)?;
    // Excel considera 1900 bisiesto: los seriales menores que 60 se corren un día
    let ajuste = if x < 60.0 { 1.0 } else { 0.0 };
    let micros = ((x + ajuste) * 86_400_000_000.0).round() as i64;
    base.checked_add_signed(Duration::microseconds(micros))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn resuelve_destinos_relativos() {
        assert_eq!(resolver("xl/drawings", "../media/image1.png"), "xl/media/image1.png");
        assert_eq!(resolver("xl", "worksheets/sheet1.xml"), "xl/worksheets/sheet1.xml");
        assert_eq!(resolver("xl", "/xl/worksheets/sheet1.xml"), "xl/worksheets/sheet1.xml");
    }

    #[test]
    fn seriales_de_fecha() {
        let d = desde_serial(46053.0).map(|d| d.to_string());
        assert_eq!(d.as_deref(), Some("2026-01-31 00:00:00"));
        assert_eq!(Valor::Real(1.5).to_string(), "1.5");
        assert!(Valor::Entero(5).igual(&Valor::Real(5.0)));
    }
}
