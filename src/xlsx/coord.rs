//! Coordenadas de celdas: «B12» ↔ (fila, columna), letras de columna y rangos.

/// Letras de una columna (1 = A).
pub fn letra(mut col: u32) -> String {
    let mut s = Vec::new();
    while col > 0 {
        let r = (col - 1) % 26;
        s.push(b'A' + r as u8);
        col = (col - 1) / 26;
    }
    s.reverse();
    String::from_utf8_lossy(&s).into_owned()
}

/// Número de columna de unas letras (A = 1).
pub fn columna(letras: &str) -> Option<u32> {
    if letras.is_empty() || letras.len() > 3 {
        return None;
    }
    letras.bytes().try_fold(0u32, |acc, b| {
        let b = b.to_ascii_uppercase();
        b.is_ascii_uppercase().then(|| acc * 26 + u32::from(b - b'A' + 1))
    })
}

/// «$B$12» o «B12» → (fila, columna).
pub fn celda(coord: &str) -> Option<(u32, u32)> {
    let c = coord.replace('$', "");
    let i = c.find(|ch: char| ch.is_ascii_digit())?;
    let col = columna(&c[..i])?;
    let fila: u32 = c[i..].parse().ok()?;
    (fila > 0).then_some((fila, col))
}

pub fn nombre(fila: u32, col: u32) -> String {
    format!("{}{fila}", letra(col))
}

/// Rango «A1:C3» (o una celda) → (col1, fila1, col2, fila2).
pub fn rango(r: &str) -> Option<(u32, u32, u32, u32)> {
    let r = r.rsplit('!').next().unwrap_or(r);
    match r.split_once(':') {
        Some((a, b)) => {
            let (f1, c1) = celda(a)?;
            let (f2, c2) = celda(b)?;
            Some((c1.min(c2), f1.min(f2), c1.max(c2), f1.max(f2)))
        }
        None => celda(r).map(|(f, c)| (c, f, c, f)),
    }
}

/// Todas las celdas «A1» de un rango.
pub fn celdas_de(r: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Some((c1, f1, c2, f2)) = rango(r) {
        for f in f1..=f2 {
            for c in c1..=c2 {
                out.push(nombre(f, c));
            }
        }
    }
    out
}

/// Celdas (columna, fila) de un sqref con varios rangos separados por espacios.
pub fn celdas_sqref(sqref: &str) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for parte in sqref.split_whitespace() {
        if let Some((c1, f1, c2, f2)) = rango(parte) {
            for f in f1..=f2 {
                for c in c1..=c2 {
                    out.push((c, f));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn letras_y_celdas() {
        assert_eq!(letra(1), "A");
        assert_eq!(letra(27), "AA");
        assert_eq!(columna("AA"), Some(27));
        assert_eq!(celda("$K$47"), Some((47, 11)));
        assert_eq!(rango("G18:G20"), Some((7, 18, 7, 20)));
        assert_eq!(celdas_de("G18:G20"), vec!["G18", "G19", "G20"]);
    }
}
