//! Núcleo: rutas de carpetas, base de datos, errores comunes y utilidades compatibles con la versión anterior.

pub mod db;
pub mod errores;
pub mod json_py;
pub mod rutas;
pub mod sistema;
pub mod texto;

pub use db::Db;
pub use errores::{Error, Resultado};
pub use rutas::Rutas;
