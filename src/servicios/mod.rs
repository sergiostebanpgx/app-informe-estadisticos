//! Casos de uso de la herramienta (lo que la persona hace). La capa web solo usa este paquete.
//!
//! * periodos     crear, consultar, fecha de corte, matriculados
//! * novedades    registrar, editar, pegar desde Excel, buscar estudiante
//! * versiones    enviar a revisión, ajustes (V1, V2…), aprobar y cerrar (PDF)
//! * importacion  cuadro de un F-COL-31 ya reportado
//! * syscolegios  listado de Syscolegios, sugerencias, matriculados de enero
//! * consultas    comparación entre períodos y serie de totales

pub mod consultas;
pub mod importacion;
pub mod novedades;
pub mod periodos;
pub mod syscolegios;
pub mod versiones;

use crate::dominio::validacion::Listas;
use crate::excel::plantilla;
use crate::nucleo::{Db, Resultado, Rutas};

/// Contexto de una operación: rutas de la aplicación y conexión a la base.
pub struct Ctx<'a> {
    pub rutas: &'a Rutas,
    pub db: &'a Db,
}

impl Ctx<'_> {
    /// Catálogos de las listas desplegables (vacíos si la plantilla no se puede leer).
    pub fn listas(&self) -> Listas {
        plantilla::leer_listas(&self.rutas.plantilla_limpia).unwrap_or_default()
    }
}

/// Resultado de un caso de uso que devuelve JSON a la interfaz.
pub type Json = Resultado<serde_json::Value>;
