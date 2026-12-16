//! Estilos de celda (xl/styles.xml) resueltos: fuente, relleno, bordes, alineación, formato numérico
//! y protección. Dos celdas tienen el mismo formato si sus estilos resueltos son iguales, sin importar
//! el índice con que cada archivo los guarde.

use std::collections::HashMap;

use super::dom::{NS_MAIN, Nodo};

#[derive(Debug, Clone, PartialEq)]
pub enum ValorColor {
    Rgb(String),
    Indexado(i64),
    Tema(i64),
    Automatico(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Color {
    pub valor: ValorColor,
    pub tinte: f64,
}

impl Default for Color {
    /// Color() de openpyxl: negro transparente.
    fn default() -> Self {
        Color { valor: ValorColor::Rgb("00000000".into()), tinte: 0.0 }
    }
}

fn color(n: &Nodo) -> Color {
    let num = |k: &str| n.attr(k).and_then(|v| v.parse::<f64>().ok());
    let valor = if let Some(i) = num("indexed") {
        ValorColor::Indexado(i as i64)
    } else if let Some(t) = num("theme") {
        ValorColor::Tema(t as i64)
    } else if let Some(a) = n.attr("auto") {
        ValorColor::Automatico(booleano(a))
    } else {
        ValorColor::Rgb(n.attr("rgb").unwrap_or("00000000").to_string())
    };
    Color { valor, tinte: num("tint").unwrap_or(0.0) }
}

/// Color de relleno o de letra que no es blanco ni negro (para exigir el reporte en blanco y negro).
pub fn color_visible(c: Option<&Color>) -> Option<String> {
    match &c?.valor {
        ValorColor::Rgb(rgb) => (!matches!(rgb.as_str(), "FF000000" | "FFFFFFFF" | "00000000")).then(|| rgb.clone()),
        ValorColor::Tema(t) => (!matches!(t, 0 | 1)).then(|| format!("tema {t}")),
        ValorColor::Indexado(i) => (!matches!(i, 8 | 9 | 64 | 65)).then(|| format!("índice {i}")),
        ValorColor::Automatico(_) => None,
    }
}

fn booleano(v: &str) -> bool {
    !matches!(v, "0" | "false" | "False")
}

/// Booleano anidado `<b/>`, `<b val="0"/>` (None si no está).
fn anidado_bool(n: &Nodo, local: &str) -> Option<bool> {
    n.hijo(NS_MAIN, local).map(|h| h.attr("val").is_none_or(booleano))
}

fn anidado_txt(n: &Nodo, local: &str) -> Option<String> {
    n.hijo(NS_MAIN, local).and_then(|h| h.attr("val")).map(str::to_string)
}

/// Valor de un conjunto con «none» (NoneSet de openpyxl): «none» equivale a no tenerlo.
fn sin_none(v: Option<&str>) -> Option<String> {
    v.filter(|s| *s != "none").map(str::to_string)
}

fn anidado_num(n: &Nodo, local: &str) -> Option<f64> {
    n.hijo(NS_MAIN, local).and_then(|h| h.attr("val")).and_then(|v| v.parse().ok())
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fuente {
    pub nombre: Option<String>,
    pub tam: Option<f64>,
    pub negrita: Option<bool>,
    pub cursiva: Option<bool>,
    pub subrayado: Option<String>,
    pub tachado: Option<bool>,
    pub vert_align: Option<String>,
    pub color: Option<Color>,
    pub familia: Option<f64>,
    pub charset: Option<f64>,
    pub esquema: Option<String>,
    pub contorno: Option<bool>,
    pub sombra: Option<bool>,
    pub condensada: Option<bool>,
    pub extendida: Option<bool>,
}

fn fuente(n: &Nodo) -> Fuente {
    Fuente {
        nombre: anidado_txt(n, "name"),
        tam: anidado_num(n, "sz"),
        negrita: anidado_bool(n, "b"),
        cursiva: anidado_bool(n, "i"),
        // <u/> sin valor es subrayado sencillo
        subrayado: n.hijo(NS_MAIN, "u").and_then(|u| sin_none(Some(u.attr("val").unwrap_or("single")))),
        tachado: anidado_bool(n, "strike"),
        vert_align: sin_none(n.hijo(NS_MAIN, "vertAlign").and_then(|h| h.attr("val"))),
        color: n.hijo(NS_MAIN, "color").map(color),
        familia: anidado_num(n, "family"),
        charset: anidado_num(n, "charset"),
        esquema: anidado_txt(n, "scheme"),
        contorno: anidado_bool(n, "outline"),
        sombra: anidado_bool(n, "shadow"),
        condensada: anidado_bool(n, "condense"),
        extendida: anidado_bool(n, "extend"),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Relleno {
    Patron {
        tipo: Option<String>,
        frente: Color,
        fondo: Color,
    },
    /// Degradado: se compara por sus atributos y paradas tal como vienen.
    Degradado(String),
}

impl Default for Relleno {
    fn default() -> Self {
        Relleno::Patron { tipo: None, frente: Color::default(), fondo: Color::default() }
    }
}

impl Relleno {
    /// Color del relleno si tiene patrón (fill_type) y no es blanco ni negro.
    pub fn color_visible(&self) -> Option<String> {
        match self {
            Relleno::Patron { tipo: Some(t), frente, .. } if !t.is_empty() => color_visible(Some(frente)),
            _ => None,
        }
    }
}

fn relleno(n: &Nodo) -> Relleno {
    if let Some(p) = n.hijo(NS_MAIN, "patternFill") {
        return Relleno::Patron {
            tipo: sin_none(p.attr("patternType")),
            frente: p.hijo(NS_MAIN, "fgColor").map(color).unwrap_or_default(),
            fondo: p.hijo(NS_MAIN, "bgColor").map(color).unwrap_or_default(),
        };
    }
    if let Some(g) = n.hijo(NS_MAIN, "gradientFill") {
        let mut s = format!("{:?}", g.attrs);
        for stop in g.hijos_de(NS_MAIN, "stop") {
            s.push_str(&format!("|{:?}:{:?}", stop.attr("position"), stop.hijo(NS_MAIN, "color").map(color)));
        }
        return Relleno::Degradado(s);
    }
    Relleno::default()
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lado {
    pub estilo: Option<String>,
    pub color: Option<Color>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Borde {
    pub izq: Lado,
    pub der: Lado,
    pub arriba: Lado,
    pub abajo: Lado,
    pub diagonal: Lado,
    pub vertical: Lado,
    pub horizontal: Lado,
    pub diag_arriba: bool,
    pub diag_abajo: bool,
    pub contorno: bool,
}

impl Default for Borde {
    fn default() -> Self {
        Borde {
            izq: Lado::default(),
            der: Lado::default(),
            arriba: Lado::default(),
            abajo: Lado::default(),
            diagonal: Lado::default(),
            vertical: Lado::default(),
            horizontal: Lado::default(),
            diag_arriba: false,
            diag_abajo: false,
            contorno: true,
        }
    }
}

fn borde(n: &Nodo) -> Borde {
    let lado = |nombres: &[&str]| {
        nombres
            .iter()
            .find_map(|l| n.hijo(NS_MAIN, l))
            .map(|h| Lado { estilo: sin_none(h.attr("style")), color: h.hijo(NS_MAIN, "color").map(color) })
            .unwrap_or_default()
    };
    Borde {
        izq: lado(&["left", "start"]),
        der: lado(&["right", "end"]),
        arriba: lado(&["top"]),
        abajo: lado(&["bottom"]),
        diagonal: lado(&["diagonal"]),
        vertical: lado(&["vertical"]),
        horizontal: lado(&["horizontal"]),
        diag_arriba: n.attr("diagonalUp").is_some_and(booleano),
        diag_abajo: n.attr("diagonalDown").is_some_and(booleano),
        contorno: n.attr("outline").is_none_or(booleano),
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Alineacion {
    pub horizontal: Option<String>,
    pub vertical: Option<String>,
    pub rotacion: f64,
    pub ajustar: Option<bool>,
    pub reducir: Option<bool>,
    pub sangria: f64,
    pub sangria_relativa: f64,
    pub justificar_ultima: Option<bool>,
    pub orden_lectura: f64,
}

fn alineacion(n: Option<&Nodo>) -> Alineacion {
    let Some(n) = n else { return Alineacion::default() };
    let num = |k: &str| n.attr(k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    let b = |k: &str| n.attr(k).map(booleano);
    Alineacion {
        horizontal: n.attr("horizontal").map(str::to_string),
        vertical: n.attr("vertical").map(str::to_string),
        rotacion: num("textRotation"),
        ajustar: b("wrapText"),
        reducir: b("shrinkToFit"),
        sangria: num("indent"),
        sangria_relativa: num("relativeIndent"),
        justificar_ultima: b("justifyLastLine"),
        orden_lectura: num("readingOrder"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Proteccion {
    pub bloqueada: bool,
    pub oculta: bool,
}

impl Default for Proteccion {
    fn default() -> Self {
        Proteccion { bloqueada: true, oculta: false }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Xf {
    pub fuente: usize,
    pub relleno: usize,
    pub borde: usize,
    pub num_fmt: u32,
    pub alineacion: Alineacion,
    pub proteccion: Proteccion,
}

/// Formatos numéricos incorporados de Excel (BUILTIN_FORMATS).
fn formato_incorporado(id: u32) -> Option<&'static str> {
    Some(match id {
        0 => "General",
        1 => "0",
        2 => "0.00",
        3 => "#,##0",
        4 => "#,##0.00",
        5 => "\"$\"#,##0_);(\"$\"#,##0)",
        6 => "\"$\"#,##0_);[Red](\"$\"#,##0)",
        7 => "\"$\"#,##0.00_);(\"$\"#,##0.00)",
        8 => "\"$\"#,##0.00_);[Red](\"$\"#,##0.00)",
        9 => "0%",
        10 => "0.00%",
        11 => "0.00E+00",
        12 => "# ?/?",
        13 => "# ??/??",
        14 => "mm-dd-yy",
        15 => "d-mmm-yy",
        16 => "d-mmm",
        17 => "mmm-yy",
        18 => "h:mm AM/PM",
        19 => "h:mm:ss AM/PM",
        20 => "h:mm",
        21 => "h:mm:ss",
        22 => "m/d/yy h:mm",
        37 => "#,##0_);(#,##0)",
        38 => "#,##0_);[Red](#,##0)",
        39 => "#,##0.00_);(#,##0.00)",
        40 => "#,##0.00_);[Red](#,##0.00)",
        41 => "_(* #,##0_);_(* \\(#,##0\\);_(* \"-\"_);_(@_)",
        42 => "_(\"$\"* #,##0_);_(\"$\"* \\(#,##0\\);_(\"$\"* \"-\"_);_(@_)",
        43 => "_(* #,##0.00_);_(* \\(#,##0.00\\);_(* \"-\"??_);_(@_)",
        44 => "_(\"$\"* #,##0.00_)_(\"$\"* \\(#,##0.00\\)_(\"$\"* \"-\"??_)_(@_)",
        45 => "mm:ss",
        46 => "[h]:mm:ss",
        47 => "mmss.0",
        48 => "##0.0E+0",
        49 => "@",
        _ => return None,
    })
}

/// ¿El formato numérico muestra una fecha u hora? (is_date_format de openpyxl).
pub fn es_formato_fecha(fmt: &str) -> bool {
    let primero = fmt.split(';').next().unwrap_or("");
    // Quita textos entre comillas y secciones entre corchetes que no sean de tiempo transcurrido
    let mut limpio = String::new();
    let mut chars = primero.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                for d in chars.by_ref() {
                    if d == '"' {
                        break;
                    }
                }
            }
            '[' => {
                let mut dentro = String::new();
                for d in chars.by_ref() {
                    if d == ']' {
                        break;
                    }
                    dentro.push(d);
                }
                let tiempo = matches!(dentro.to_ascii_lowercase().as_str(), "h" | "hh" | "m" | "mm" | "s" | "ss");
                if tiempo {
                    limpio.push_str(&dentro);
                }
            }
            _ => limpio.push(c),
        }
    }
    let b: Vec<char> = limpio.chars().collect();
    b.iter().enumerate().any(|(i, c)| "dmhysDMHYS".contains(*c) && (i == 0 || !matches!(b[i - 1], '_' | '\\')))
}

/// Firma comparable del formato de una celda.
#[derive(Debug, Clone, PartialEq)]
#[expect(clippy::large_enum_variant, reason = "las firmas se calculan una vez por estilo, no por celda")]
pub enum Firma {
    /// Celda interna de un rango combinado.
    Combinada,
    Normal {
        fuente: FirmaFuente,
        relleno: Option<Relleno>,
        borde: Borde,
        alineacion: Alineacion,
        formato: String,
        proteccion: Proteccion,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum FirmaFuente {
    Completa(Fuente),
    /// Sin color: nombre, tamaño, negrita, cursiva, subrayado, tachado y posición.
    SinColor(Option<String>, Option<f64>, Option<bool>, Option<bool>, Option<String>, Option<bool>, Option<String>),
}

impl Firma {
    /// La misma firma sin la alineación (celdas donde se permite ajustar el texto).
    pub fn sin_alineacion(&self) -> Firma {
        match self {
            Firma::Normal { fuente, relleno, borde, formato, proteccion, .. } => Firma::Normal {
                fuente: fuente.clone(),
                relleno: relleno.clone(),
                borde: borde.clone(),
                alineacion: Alineacion::default(),
                formato: formato.clone(),
                proteccion: *proteccion,
            },
            Firma::Combinada => Firma::Combinada,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Estilos {
    pub fuentes: Vec<Fuente>,
    pub rellenos: Vec<Relleno>,
    pub bordes: Vec<Borde>,
    pub xfs: Vec<Xf>,
    formatos: HashMap<u32, String>,
}

impl Estilos {
    pub fn leer(raiz: &Nodo) -> Estilos {
        fn lista<'a>(raiz: &'a Nodo, cont: &str, item: &'a str) -> Vec<&'a Nodo> {
            raiz.hijo(NS_MAIN, cont).map(|c| c.hijos_de(NS_MAIN, item).collect()).unwrap_or_default()
        }
        let formatos = lista(raiz, "numFmts", "numFmt")
            .iter()
            .filter_map(|n| Some((n.attr("numFmtId")?.parse().ok()?, n.attr("formatCode")?.to_string())))
            .collect();
        let idx = |n: &Nodo, k: &str| n.attr(k).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
        Estilos {
            fuentes: lista(raiz, "fonts", "font").into_iter().map(fuente).collect(),
            rellenos: lista(raiz, "fills", "fill").into_iter().map(relleno).collect(),
            bordes: lista(raiz, "borders", "border").into_iter().map(borde).collect(),
            xfs: lista(raiz, "cellXfs", "xf")
                .into_iter()
                .map(|x| Xf {
                    fuente: idx(x, "fontId"),
                    relleno: idx(x, "fillId"),
                    borde: idx(x, "borderId"),
                    num_fmt: idx(x, "numFmtId") as u32,
                    alineacion: alineacion(x.hijo(NS_MAIN, "alignment")),
                    proteccion: x
                        .hijo(NS_MAIN, "protection")
                        .map(|p| Proteccion {
                            bloqueada: p.attr("locked").is_none_or(booleano),
                            oculta: p.attr("hidden").is_some_and(booleano),
                        })
                        .unwrap_or_default(),
                })
                .collect(),
            formatos,
        }
    }

    pub fn formato_numerico(&self, id: u32) -> String {
        self.formatos
            .get(&id)
            .cloned()
            .or_else(|| formato_incorporado(id).map(str::to_string))
            .unwrap_or_else(|| "General".into())
    }

    /// ¿El estilo (índice de xf) muestra fechas?
    pub fn es_fecha(&self, xf: usize) -> bool {
        self.xfs.get(xf).is_some_and(|x| x.num_fmt != 0 && es_formato_fecha(&self.formato_numerico(x.num_fmt)))
    }

    pub fn xf(&self, i: usize) -> Xf {
        self.xfs.get(i).cloned().unwrap_or_default()
    }

    pub fn fuente(&self, i: usize) -> Fuente {
        self.fuentes.get(i).cloned().unwrap_or_default()
    }

    pub fn relleno(&self, i: usize) -> Relleno {
        self.rellenos.get(i).cloned().unwrap_or_default()
    }

    pub fn borde(&self, i: usize) -> Borde {
        self.bordes.get(i).cloned().unwrap_or_default()
    }

    /// Firma del estilo de una celda. `xf` None = celda que no existe en el archivo (estilo por defecto).
    pub fn firma(&self, xf: Option<usize>, sin_color: bool) -> Firma {
        let x = match xf {
            Some(i) => self.xf(i),
            None => Xf::default(),
        };
        let f = self.fuente(x.fuente);
        let fuente = if sin_color {
            FirmaFuente::SinColor(f.nombre, f.tam, f.negrita, f.cursiva, f.subrayado, f.tachado, f.vert_align)
        } else {
            FirmaFuente::Completa(f)
        };
        let (alineacion, proteccion) = match xf {
            Some(_) => (x.alineacion.clone(), x.proteccion),
            None => (Alineacion::default(), Proteccion::default()),
        };
        Firma::Normal {
            fuente,
            relleno: (!sin_color).then(|| self.relleno(x.relleno)),
            borde: self.borde(x.borde),
            alineacion,
            formato: self.formato_numerico(x.num_fmt),
            proteccion,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn formatos_de_fecha() {
        assert!(es_formato_fecha("mm-dd-yy"));
        assert!(es_formato_fecha("dd/mm/yyyy"));
        assert!(!es_formato_fecha("General"));
        assert!(!es_formato_fecha("0.00"));
        assert!(!es_formato_fecha("\"Total: \"0"));
        assert!(!es_formato_fecha("[Red]0"));
        assert!(es_formato_fecha("[h]:mm:ss"));
    }
}
