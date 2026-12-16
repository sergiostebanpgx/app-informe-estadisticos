//! Árbol XML mínimo con espacios de nombres resueltos (las partes de un .xlsx son pequeñas).

use quick_xml::NsReader;
use quick_xml::escape::unescape;
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::ResolveResult;

use crate::nucleo::{Error, Resultado};

pub const NS_MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
pub const NS_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub const NS_X14: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";
pub const NS_XM: &str = "http://schemas.microsoft.com/office/excel/2006/main";
pub const NS_XDR: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";
pub const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
pub const NS_PKG_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

#[derive(Debug, Clone, Default)]
pub struct Nodo {
    pub ns: String,
    pub local: String,
    /// (espacio de nombres del atributo o «», nombre local, valor).
    pub attrs: Vec<(String, String, String)>,
    pub hijos: Vec<Nodo>,
    pub texto: String,
}

impl Nodo {
    /// Atributo sin espacio de nombres.
    pub fn attr(&self, local: &str) -> Option<&str> {
        self.attrs.iter().find(|(ns, l, _)| ns.is_empty() && l == local).map(|(_, _, v)| v.as_str())
    }

    pub fn attr_ns(&self, ns: &str, local: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, l, _)| n == ns && l == local).map(|(_, _, v)| v.as_str())
    }

    pub fn es(&self, ns: &str, local: &str) -> bool {
        self.ns == ns && self.local == local
    }

    pub fn hijo(&self, ns: &str, local: &str) -> Option<&Nodo> {
        self.hijos.iter().find(|h| h.es(ns, local))
    }

    pub fn hijos_de<'a>(&'a self, ns: &'a str, local: &'a str) -> impl Iterator<Item = &'a Nodo> + 'a {
        self.hijos.iter().filter(move |h| h.es(ns, local))
    }

    /// Todos los descendientes (en profundidad, en orden del documento).
    pub fn descendientes<'a>(&'a self, ns: &'a str, local: &'a str) -> Vec<&'a Nodo> {
        let mut out = Vec::new();
        fn rec<'a>(n: &'a Nodo, ns: &str, local: &str, out: &mut Vec<&'a Nodo>) {
            for h in &n.hijos {
                if h.es(ns, local) {
                    out.push(h);
                }
                rec(h, ns, local, out);
            }
        }
        rec(self, ns, local, &mut out);
        out
    }
}

fn ns_de(r: ResolveResult<'_>) -> String {
    match r {
        ResolveResult::Bound(n) => String::from_utf8_lossy(n.as_ref()).into_owned(),
        _ => String::new(),
    }
}

fn nodo(r: &NsReader<&[u8]>, ns: String, e: &BytesStart<'_>) -> Resultado<Nodo> {
    let mut n = Nodo { ns, local: String::from_utf8_lossy(e.local_name().as_ref()).into_owned(), ..Nodo::default() };
    for a in e.attributes().with_checks(false) {
        let a = a.map_err(|e| Error::interno(format!("XML inválido: {e}")))?;
        if a.key.as_ref().starts_with(b"xmlns") {
            continue;
        }
        let (ans, local) = r.resolve_attribute(a.key);
        // Normalización de atributos de XML: los saltos de línea y tabuladores literales son espacios
        let crudo = String::from_utf8_lossy(&a.value).replace("\r\n", " ").replace(['\r', '\n', '\t'], " ");
        let valor = unescape(&crudo).map_err(|e| Error::interno(format!("XML inválido: {e}")))?;
        n.attrs.push((ns_de(ans), String::from_utf8_lossy(local.as_ref()).into_owned(), valor.into_owned()));
    }
    Ok(n)
}

/// Fin de línea de XML: «\r\n» y «\r» literales se leen como «\n» (un «&#13;» sí se conserva).
fn fin_de_linea(s: &str) -> String {
    if s.contains('\r') { s.replace("\r\n", "\n").replace('\r', "\n") } else { s.to_string() }
}

/// Lee un documento XML completo y devuelve su elemento raíz.
pub fn leer(xml: &[u8]) -> Resultado<Nodo> {
    let mut r = NsReader::from_reader(xml);
    r.config_mut().trim_text(false);
    let mut pila: Vec<Nodo> = Vec::new();
    let mut raiz: Option<Nodo> = None;
    loop {
        let (ns, ev) = r.read_resolved_event().map_err(|e| Error::interno(format!("XML inválido: {e}")))?;
        let ns = ns_de(ns);
        match ev {
            Event::Start(e) => {
                let n = nodo(&r, ns, &e)?;
                pila.push(n);
            }
            Event::Empty(e) => {
                let n = nodo(&r, ns, &e)?;
                match pila.last_mut() {
                    Some(p) => p.hijos.push(n),
                    None => raiz = Some(n),
                }
            }
            Event::End(_) => {
                if let Some(n) = pila.pop() {
                    match pila.last_mut() {
                        Some(p) => p.hijos.push(n),
                        None => raiz = Some(n),
                    }
                }
            }
            Event::Text(t) => {
                if let Some(p) = pila.last_mut() {
                    let crudo = fin_de_linea(&String::from_utf8_lossy(&t));
                    let s = unescape(&crudo).map_err(|e| Error::interno(format!("XML inválido: {e}")))?;
                    p.texto.push_str(&s);
                }
            }
            Event::CData(t) => {
                if let Some(p) = pila.last_mut() {
                    p.texto.push_str(&fin_de_linea(&String::from_utf8_lossy(&t)));
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    raiz.ok_or_else(|| Error::interno("XML vacío"))
}

/// Texto de un elemento de texto enriquecido (<si>, <is>, <text>): `<t>` directos y `<r><t>`,
/// sin las guías fonéticas (Text.content de openpyxl).
pub fn texto_enriquecido(n: &Nodo) -> String {
    let mut s = String::new();
    if let Some(t) = n.hijo(NS_MAIN, "t") {
        s.push_str(&t.texto);
    }
    for r in n.hijos_de(NS_MAIN, "r") {
        if let Some(t) = r.hijo(NS_MAIN, "t") {
            s.push_str(&t.texto);
        }
    }
    s
}
