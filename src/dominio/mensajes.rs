//! Formato común de los hallazgos de validación: hoja, celda, valor, regla incumplida y corrección.

use serde::Serialize;
use serde_json::{Map, Value};

pub const ERROR: &str = "error";
pub const ADVERTENCIA: &str = "advertencia";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Item {
    pub severidad: &'static str,
    pub codigo: &'static str,
    pub hoja: String,
    pub celda: String,
    pub campo: String,
    pub valor: String,
    pub regla: String,
    pub correccion: String,
    #[serde(rename = "ref")]
    pub referencia: Map<String, Value>,
}

/// Construye un hallazgo. `valor` ya viene como texto («» si no hay valor).
#[expect(clippy::too_many_arguments, reason = "mismos campos que el hallazgo de la versión anterior")]
pub fn item(
    severidad: &'static str,
    codigo: &'static str,
    hoja: impl Into<String>,
    celda: impl Into<String>,
    campo: impl Into<String>,
    valor: impl Into<String>,
    regla: impl Into<String>,
    correccion: impl Into<String>,
    referencia: Map<String, Value>,
) -> Item {
    Item {
        severidad,
        codigo,
        hoja: hoja.into(),
        celda: celda.into(),
        campo: campo.into(),
        valor: valor.into(),
        regla: regla.into(),
        correccion: correccion.into(),
        referencia,
    }
}

/// Referencia a la pantalla donde se corrige: `{"vista": …, "tipo": …, "id": …, "curso": …}`.
#[derive(Default)]
pub struct Ref(Map<String, Value>);

impl Ref {
    pub fn vista(v: &str) -> Ref {
        let mut m = Map::new();
        m.insert("vista".into(), v.into());
        Ref(m)
    }
    pub fn ninguna() -> Map<String, Value> {
        Map::new()
    }
    pub fn tipo(mut self, t: &str) -> Ref {
        self.0.insert("tipo".into(), t.into());
        self
    }
    pub fn id(mut self, id: i64) -> Ref {
        self.0.insert("id".into(), id.into());
        self
    }
    pub fn curso(mut self, c: &str) -> Ref {
        self.0.insert("curso".into(), c.into());
        self
    }
    pub fn fin(self) -> Map<String, Value> {
        self.0
    }
}

/// `str(valor)` de un texto opcional para el campo «valor» («» si es None).
pub fn v_opt(v: &Option<String>) -> String {
    v.clone().unwrap_or_default()
}
