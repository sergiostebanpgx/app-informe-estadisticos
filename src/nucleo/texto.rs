//! Utilidades de texto, fechas y números con la misma semántica que la versión anterior
//! (Python): normalización sin tildes, `strip`, `split`, `splitlines`, `int()`, `str()` y fechas.

use chrono::{Datelike, NaiveDate};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

use super::errores::{Error, Resultado};

/// `str.isspace()` de Python.
pub fn es_espacio(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// `str.strip()` de Python.
pub fn recortar(s: &str) -> &str {
    s.trim_matches(es_espacio)
}

/// `str.split()` sin argumentos de Python.
pub fn palabras(s: &str) -> impl Iterator<Item = &str> {
    s.split(es_espacio).filter(|p| !p.is_empty())
}

/// `str.splitlines()` de Python (sin conservar los saltos).
pub fn lineas(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut inicio = 0;
    let mut iter = s.char_indices().peekable();
    while let Some((i, c)) = iter.next() {
        let corte = matches!(
            c,
            '\n' | '\r' | '\u{0b}' | '\u{0c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        );
        if corte {
            out.push(&s[inicio..i]);
            let mut fin = i + c.len_utf8();
            if c == '\r'
                && let Some(&(j, '\n')) = iter.peek()
            {
                iter.next();
                fin = j + 1;
            }
            inicio = fin;
        }
    }
    if inicio < s.len() {
        out.push(&s[inicio..]);
    }
    out
}

/// Mayúsculas, sin tildes ni caracteres no ASCII, con los espacios colapsados (normalizar()).
pub fn normalizar(txt: Option<&str>) -> String {
    let ascii: String = txt.unwrap_or("").nfkd().filter(char::is_ascii).collect();
    let mut out = String::with_capacity(ascii.len());
    for p in palabras(&ascii) {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(p);
    }
    out.to_ascii_uppercase()
}

/// `str.capitalize()` de Python.
pub fn capitalizar(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(p) => p.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect(),
        None => String::new(),
    }
}

// ----------------------------------------------------------------- fechas
fn digitos(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `%Y`: exactamente 4 dígitos.
fn anio(s: &str) -> Option<i32> {
    (s.len() == 4 && digitos(s)).then(|| s.parse().ok()).flatten()
}

/// `%m`: 01–12 o 1–9.
fn mes(s: &str) -> Option<u32> {
    if !(1..=2).contains(&s.len()) || !digitos(s) {
        return None;
    }
    let n: u32 = s.parse().ok()?;
    (1..=12).contains(&n).then_some(n)
}

/// `%d`: 01–31, 1–9 o « 1»–« 9».
fn dia(s: &str) -> Option<u32> {
    let t = match s.as_bytes() {
        [b' ', d] if (b'1'..=b'9').contains(d) => &s[1..],
        _ => s,
    };
    if !(1..=2).contains(&t.len()) || !digitos(t) {
        return None;
    }
    let n: u32 = t.parse().ok()?;
    (1..=31).contains(&n).then_some(n)
}

/// Acepta AAAA-MM-DD, DD-MM-AAAA y DD/MM/AAAA (parse_fecha).
pub fn parse_fecha(txt: Option<&str>) -> Option<NaiveDate> {
    let t = recortar(txt?);
    if t.is_empty() {
        return None;
    }
    let p: Vec<&str> = t.split('-').collect();
    if p.len() == 3
        && let (Some(a), Some(m), Some(d)) = (anio(p[0]), mes(p[1]), dia(p[2]))
        && let Some(f) = NaiveDate::from_ymd_opt(a, m, d)
    {
        return Some(f);
    }
    for sep in ['-', '/'] {
        let p: Vec<&str> = t.split(sep).collect();
        if p.len() == 3
            && let (Some(d), Some(m), Some(a)) = (dia(p[0]), mes(p[1]), anio(p[2]))
            && let Some(f) = NaiveDate::from_ymd_opt(a, m, d)
        {
            return Some(f);
        }
    }
    None
}

/// AAAA-MM-DD (date.isoformat()).
pub fn iso(f: NaiveDate) -> String {
    format!("{:04}-{:02}-{:02}", f.year(), f.month(), f.day())
}

// ----------------------------------------------------------------- números
/// `repr(float)` de Python: dígitos mínimos; notación científica fuera de 1e-4 ≤ |x| < 1e16.
pub fn repr_float(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if x == 0.0 {
        return if x.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    let cient = format!("{x:e}");
    let (mantisa, exp) = cient.split_once('e').unwrap_or((&cient, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let negativo = mantisa.starts_with('-');
    let digs: String = mantisa.chars().filter(char::is_ascii_digit).collect();
    let signo = if negativo { "-" } else { "" };
    if (-4..16).contains(&exp) {
        let punto = exp + 1; // posición del punto decimal dentro de los dígitos
        let cuerpo = if punto <= 0 {
            format!("0.{}{}", "0".repeat((-punto) as usize), digs)
        } else if punto as usize >= digs.len() {
            format!("{}{}.0", digs, "0".repeat(punto as usize - digs.len()))
        } else {
            format!("{}.{}", &digs[..punto as usize], &digs[punto as usize..])
        };
        format!("{signo}{cuerpo}")
    } else {
        let resto = &digs[1..];
        let m = if resto.is_empty() { digs[..1].to_string() } else { format!("{}.{}", &digs[..1], resto) };
        let s = if exp < 0 { '-' } else { '+' };
        format!("{signo}{m}e{s}{:02}", exp.abs())
    }
}

/// `str()` de Python aplicado a un valor JSON.
pub fn str_py(v: &Value) -> String {
    match v {
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Number(n) => match (n.as_i64(), n.as_f64()) {
            (Some(i), _) => i.to_string(),
            (None, Some(f)) if n.is_f64() => repr_float(f),
            _ => n.to_string(),
        },
        Value::String(s) => s.clone(),
        otro => otro.to_string(),
    }
}

/// `int(texto)` de Python: espacios alrededor, signo y guiones bajos entre dígitos.
pub fn int_texto(s: &str) -> Option<i64> {
    let t = recortar(s);
    let (signo, cuerpo) = match t.as_bytes().first() {
        Some(b'-') => (-1, &t[1..]),
        Some(b'+') => (1, &t[1..]),
        _ => (1, t),
    };
    if cuerpo.is_empty() || cuerpo.starts_with('_') || cuerpo.ends_with('_') || cuerpo.contains("__") {
        return None;
    }
    let limpio: String = cuerpo.chars().filter(|&c| c != '_').collect();
    if !digitos(&limpio) {
        return None;
    }
    limpio.parse::<i64>().ok().map(|n| signo * n)
}

/// `int(valor)` de Python sobre un valor JSON, con sus mensajes de error.
pub fn int_py(v: &Value) -> Resultado<i64> {
    match v {
        Value::Number(n) => n
            .as_i64()
            .or_else(|| n.as_f64().filter(|f| f.is_finite()).map(|f| f.trunc() as i64))
            .ok_or_else(|| Error::negocio("cannot convert float to integer")),
        Value::Bool(b) => Ok(i64::from(*b)),
        Value::String(s) => {
            int_texto(s).ok_or_else(|| Error::negocio(format!("invalid literal for int() with base 10: '{s}'")))
        }
        Value::Null => {
            Err(Error::interno("int() argument must be a string, a bytes-like object or a real number, not 'NoneType'"))
        }
        Value::Array(_) => {
            Err(Error::interno("int() argument must be a string, a bytes-like object or a real number, not 'list'"))
        }
        Value::Object(_) => {
            Err(Error::interno("int() argument must be a string, a bytes-like object or a real number, not 'dict'"))
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn normaliza_como_la_version_anterior() {
        assert_eq!(normalizar(Some("  Unificación   de\thermanos ")), "UNIFICACION DE HERMANOS");
        assert_eq!(normalizar(Some("MONTAÑA")), "MONTANA");
        assert_eq!(normalizar(None), "");
    }

    #[test]
    fn fechas_en_los_tres_formatos() {
        let f = NaiveDate::from_ymd_opt(2026, 1, 31);
        assert_eq!(parse_fecha(Some("2026-01-31")), f);
        assert_eq!(parse_fecha(Some("31-01-2026")), f);
        assert_eq!(parse_fecha(Some(" 31/1/2026 ")), f);
        assert_eq!(parse_fecha(Some("30-02-2026")), None);
        assert_eq!(parse_fecha(Some("31-01-26")), None);
        assert_eq!(parse_fecha(Some("")), None);
    }

    #[test]
    fn repr_de_flotantes() {
        assert_eq!(repr_float(113.385_826_771_653_54), "113.38582677165354");
        assert_eq!(repr_float(5.0), "5.0");
        assert_eq!(repr_float(1e-5), "1e-05");
        assert_eq!(repr_float(1.5e16), "1.5e+16");
        assert_eq!(repr_float(0.0001), "0.0001");
        assert_eq!(repr_float(-2.5), "-2.5");
    }

    #[test]
    fn splitlines_y_int() {
        assert_eq!(lineas("a\r\nb\rc\n\nd"), vec!["a", "b", "c", "", "d"]);
        assert_eq!(lineas("a\n"), vec!["a"]);
        assert_eq!(int_texto(" 520 "), Some(520));
        assert_eq!(int_texto("1_000"), Some(1000));
        assert_eq!(int_texto("5.0"), None);
        assert_eq!(capitalizar("rETIRADO"), "Retirado");
    }
}
