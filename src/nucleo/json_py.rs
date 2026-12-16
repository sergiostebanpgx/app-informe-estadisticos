//! Serialización JSON con el mismo texto que `json.dumps(..., ensure_ascii=False)` de Python
//! (separadores «, » y «: »). Se usa donde el texto queda guardado o se compara:
//! la huella de datos de cada generación (SHA-256), la auditoría y los resultados guardados.

use serde_json::Value;

use super::texto::repr_float;

/// `json.dumps(v, ensure_ascii=False, sort_keys=ordenar)`.
pub fn dumps(v: &Value, ordenar: bool) -> String {
    let mut out = String::new();
    escribir(v, ordenar, &mut out);
    out
}

fn escribir(v: &Value, ordenar: bool, out: &mut String) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                out.push_str(&i.to_string());
            } else if let Some(u) = n.as_u64() {
                out.push_str(&u.to_string());
            } else if let Some(f) = n.as_f64() {
                if f.is_nan() {
                    out.push_str("NaN");
                } else if f.is_infinite() {
                    out.push_str(if f > 0.0 { "Infinity" } else { "-Infinity" });
                } else {
                    out.push_str(&repr_float(f));
                }
            }
        }
        Value::String(s) => cadena(s, out),
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                escribir(x, ordenar, out);
            }
            out.push(']');
        }
        Value::Object(m) => {
            out.push('{');
            let mut claves: Vec<&String> = m.keys().collect();
            if ordenar {
                claves.sort();
            }
            for (i, k) in claves.into_iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                cadena(k, out);
                out.push_str(": ");
                if let Some(x) = m.get(k) {
                    escribir(x, ordenar, out);
                }
            }
            out.push('}');
        }
    }
}

fn cadena(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn igual_que_python() {
        let v = json!({"b": [1, null, true], "a": "Ñandú \"x\"\n", "c": 2.5});
        assert_eq!(dumps(&v, true), r#"{"a": "Ñandú \"x\"\n", "b": [1, null, true], "c": 2.5}"#);
        assert_eq!(dumps(&v, false), r#"{"b": [1, null, true], "a": "Ñandú \"x\"\n", "c": 2.5}"#);
        assert_eq!(dumps(&json!({"B": 1, "id": 2, "C": 3}), true), r#"{"B": 1, "C": 3, "id": 2}"#);
    }
}
