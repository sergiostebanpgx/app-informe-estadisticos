//! Versiones semánticas (SemVer 2.0): `mayor.menor.parche[-preliminar][+compilación]`.
//!
//! Una versión preliminar (`1.2.0-beta.1`) es menor que la final (`1.2.0`). Las compilaciones locales
//! (`x.y.z-dev`) nunca se actualizan solas.

use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub mayor: u64,
    pub menor: u64,
    pub parche: u64,
    /// Identificadores de la versión preliminar (`beta`, `1`); vacía en una versión estable.
    pub preliminar: Vec<String>,
}

fn numero(p: &str) -> Option<u64> {
    let valido = !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) && !(p.len() > 1 && p.starts_with('0'));
    if valido { p.parse().ok() } else { None }
}

impl Version {
    /// Lee `1.2.3`, `v1.2.3`, `1.2.3-beta.1` o `1.2.3+abc`. None si no es SemVer.
    pub fn leer(texto: &str) -> Option<Version> {
        let t = texto.trim().trim_start_matches(['v', 'V']);
        let t = t.split('+').next()?;
        let (base, pre) = match t.split_once('-') {
            Some((b, p)) => (b, Some(p)),
            None => (t, None),
        };
        let mut partes = base.split('.');
        let mayor = numero(partes.next()?)?;
        let menor = numero(partes.next()?)?;
        let parche = numero(partes.next()?)?;
        if partes.next().is_some() {
            return None;
        }
        let preliminar = match pre {
            None => Vec::new(),
            Some(p) => {
                let ids: Vec<String> = p.split('.').map(str::to_string).collect();
                let valido = |i: &String| !i.is_empty() && i.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
                if !ids.iter().all(valido) {
                    return None;
                }
                ids
            }
        };
        Some(Version { mayor, menor, parche, preliminar })
    }

    pub fn es_estable(&self) -> bool {
        self.preliminar.is_empty()
    }
}

fn comparar_identificador(a: &str, b: &str) -> Ordering {
    match (numero(a), numero(b)) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => a.cmp(b),
    }
}

impl Ord for Version {
    fn cmp(&self, otra: &Self) -> Ordering {
        (self.mayor, self.menor, self.parche).cmp(&(otra.mayor, otra.menor, otra.parche)).then_with(|| {
            match (self.preliminar.is_empty(), otra.preliminar.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self
                    .preliminar
                    .iter()
                    .zip(&otra.preliminar)
                    .map(|(a, b)| comparar_identificador(a, b))
                    .find(|o| o.is_ne())
                    .unwrap_or_else(|| self.preliminar.len().cmp(&otra.preliminar.len())),
            }
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, otra: &Self) -> Option<Ordering> {
        Some(self.cmp(otra))
    }
}

/// Compilación local (`cargo build` sin `FCOL31_VERSION`): no se actualiza sola.
pub fn es_desarrollo(version: &str) -> bool {
    version.split('+').next().is_some_and(|v| v.ends_with("-dev"))
}

/// ¿`nueva` es mayor que `actual`? (2.0.10 > 2.0.9). Falso si alguna no es SemVer o si `actual` es «-dev».
pub fn es_mas_nueva(nueva: &str, actual: &str) -> bool {
    if es_desarrollo(actual) {
        return false;
    }
    match (Version::leer(nueva), Version::leer(actual)) {
        (Some(n), Some(a)) => n > a,
        _ => false,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn compara_versiones() {
        assert!(es_mas_nueva("2.0.10", "2.0.9"));
        assert!(es_mas_nueva("v1.1.0", "1.0.2"));
        assert!(!es_mas_nueva("2.0.9", "2.0.10"));
        assert!(!es_mas_nueva("2.0.9", "2.0.9"));
        assert!(!es_mas_nueva("9.9.9", "2.0.0-dev"));
        assert!(!es_mas_nueva("x", "2.0.1"));
        assert!(!es_mas_nueva("1.0", "0.9.0"));
        assert!(es_mas_nueva("1.2.0", "1.2.0-beta.2"));
        assert!(es_mas_nueva("1.2.0-beta.10", "1.2.0-beta.2"));
        assert!(es_mas_nueva("1.2.0-rc.1", "1.2.0-beta.9"));
        assert!(es_mas_nueva("1.2.0-beta.1", "1.2.0-beta"));
        assert!(!es_mas_nueva("1.2.0-beta.1", "1.2.0"));
    }

    #[test]
    fn lee_y_rechaza() {
        assert_eq!(Version::leer("v1.2.3+abc"), Some(Version { mayor: 1, menor: 2, parche: 3, preliminar: vec![] }));
        assert!(Version::leer("1.02.3").is_none());
        assert!(Version::leer("1.2.3.4").is_none());
        assert!(Version::leer("1.2.3-").is_none());
        assert!(Version::leer("1.2.3-be$ta").is_none());
        assert!(Version::leer("1.2.3-beta").is_some_and(|v| !v.es_estable()));
        assert!(es_desarrollo("1.1.0-dev"));
        assert!(!es_desarrollo("1.1.0"));
    }
}
