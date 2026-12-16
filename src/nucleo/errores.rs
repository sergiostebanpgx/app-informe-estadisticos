//! Errores comunes. La capa web los traduce a HTTP igual que la versión anterior:
//! regla de uso o dato inválido → 400; Excel → 500 con el detalle; otro fallo → 500 «Error inesperado».

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Una regla de uso impide la operación, un dato no es válido o el registro no existe
    /// (ErrorNegocio, ErrorListado, KeyError y ValueError de la versión anterior) → HTTP 400.
    Negocio(String),
    /// Excel no respondió o devolvió un error (ErrorExcel) → HTTP 500 con el detalle.
    Excel(String),
    /// Cualquier otro fallo (archivo, base de datos…) → HTTP 500 «Error inesperado: …».
    Interno(String),
}

pub type Resultado<T> = Result<T, Error>;

impl Error {
    pub fn negocio(msg: impl Into<String>) -> Self {
        Error::Negocio(msg.into())
    }

    pub fn interno(msg: impl Into<String>) -> Self {
        Error::Interno(msg.into())
    }

    /// Texto del error sin prefijos (equivale a `str(e)`).
    pub fn mensaje(&self) -> &str {
        match self {
            Error::Negocio(m) | Error::Excel(m) | Error::Interno(m) => m,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.mensaje())
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Interno(e.to_string())
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Interno(e.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Interno(e.to_string())
    }
}

impl From<zip::result::ZipError> for Error {
    fn from(e: zip::result::ZipError) -> Self {
        match e {
            // Mismo mensaje que zipfile.BadZipFile de la versión anterior
            zip::result::ZipError::InvalidArchive(_) => Error::Interno("File is not a zip file".into()),
            otro => Error::Interno(otro.to_string()),
        }
    }
}

impl From<quick_xml::Error> for Error {
    fn from(e: quick_xml::Error) -> Self {
        Error::Interno(e.to_string())
    }
}
