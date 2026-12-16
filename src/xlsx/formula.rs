//! Traslado de fórmulas compartidas: la fórmula maestra se reescribe para cada celda moviendo
//! las referencias relativas (como el Translator de openpyxl).

use super::coord::{columna, letra};

/// Mueve las referencias relativas de `formula` (escrita para `origen`) a `destino`.
/// Origen y destino son (fila, columna). Los textos entre comillas no se tocan.
pub fn trasladar(formula: &str, origen: (u32, u32), destino: (u32, u32)) -> String {
    let df = i64::from(destino.0) - i64::from(origen.0);
    let dc = i64::from(destino.1) - i64::from(origen.1);
    if df == 0 && dc == 0 {
        return formula.to_string();
    }
    let b = formula.as_bytes();
    let mut out = String::with_capacity(formula.len() + 8);
    let mut i = 0;
    while i < b.len() {
        let ch = b[i];
        // Textos "..." y nombres de hoja '...'
        if ch == b'"' || ch == b'\'' {
            let mut j = i + 1;
            while j < b.len() {
                if b[j] == ch {
                    if j + 1 < b.len() && b[j + 1] == ch {
                        j += 2;
                        continue;
                    }
                    break;
                }
                j += 1;
            }
            let fin = (j + 1).min(b.len());
            out.push_str(&formula[i..fin]);
            i = fin;
            continue;
        }
        let previo_ok = i == 0 || !matches!(b[i - 1], b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'$');
        if previo_ok && let Some((largo, nueva)) = referencia(&formula[i..], df, dc) {
            out.push_str(&nueva);
            i += largo;
            continue;
        }
        // Avanza un carácter completo (UTF-8)
        let n = formula[i..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&formula[i..i + n]);
        i += n;
    }
    out
}

/// Si el texto empieza con una referencia de celda ($A$1, B12…), devuelve su largo y la referencia movida.
fn referencia(s: &str, df: i64, dc: i64) -> Option<(usize, String)> {
    let b = s.as_bytes();
    let mut i = 0;
    let col_abs = b.first() == Some(&b'$');
    if col_abs {
        i += 1;
    }
    let ini_col = i;
    while i < b.len() && b[i].is_ascii_alphabetic() {
        i += 1;
    }
    let letras = &s[ini_col..i];
    if letras.is_empty() || letras.len() > 3 {
        return None;
    }
    let fila_abs = b.get(i) == Some(&b'$');
    if fila_abs {
        i += 1;
    }
    let ini_fila = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == ini_fila {
        return None;
    }
    // No es referencia si sigue una letra, «_» o «(» (nombre o función)
    if let Some(&sig) = b.get(i)
        && (sig.is_ascii_alphanumeric() || sig == b'_' || sig == b'(')
    {
        return None;
    }
    let col = columna(letras)?;
    let fila: i64 = s[ini_fila..i].parse().ok()?;
    let nueva_col = if col_abs { i64::from(col) } else { i64::from(col) + dc };
    let nueva_fila = if fila_abs { fila } else { fila + df };
    if nueva_col < 1 || nueva_fila < 1 {
        return None;
    }
    let texto = format!(
        "{}{}{}{}",
        if col_abs { "$" } else { "" },
        letra(nueva_col as u32),
        if fila_abs { "$" } else { "" },
        nueva_fila
    );
    Some((i, texto))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn traslada_referencias_relativas() {
        assert_eq!(trasladar("=IFERROR(C7+D7+F7-G7-H7+J7,0)", (7, 11), (8, 11)), "=IFERROR(C8+D8+F8-G8-H8+J8,0)");
        assert_eq!(trasladar("=SUM(C6:C46)", (47, 3), (47, 4)), "=SUM(D6:D46)");
        assert_eq!(trasladar("=$A$1+A1&\"B2\"", (1, 1), (2, 2)), "=$A$1+B2&\"B2\"");
        assert_eq!(trasladar("=LOG10(A1)", (1, 1), (2, 1)), "=LOG10(A2)");
        assert_eq!(trasladar("='Hoja 1'!A1", (1, 1), (3, 1)), "='Hoja 1'!A3");
    }
}
