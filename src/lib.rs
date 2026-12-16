//! Estadístico de matrículas F-COL-31 – Colegio Las Margaritas IED.
//!
//! Capas (cada una usa solo las de abajo):
//! `web → servicios → (dominio, excel) → xlsx, nucleo`. El dominio no conoce Excel ni HTTP.

pub mod actualizacion;
pub mod dominio;
pub mod excel;
pub mod nucleo;
pub mod servicios;
pub mod web;
pub mod xlsx;

/// Interfaz y motor de Excel incrustados en el ejecutable (ver build.rs).
pub mod recursos {
    include!(concat!(env!("OUT_DIR"), "/recursos.rs"));
}
