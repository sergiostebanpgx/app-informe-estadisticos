//! Interfaz (HTML, CSS, JS e imágenes) servida desde el ejecutable, sin cambios respecto al original.

use crate::recursos::WEB;

/// Busca un archivo de la interfaz por la ruta de la URL ("/" = index.html).
/// Acepta «/» y «\» y resuelve «.» y «..» sin salir de la carpeta; sin distinguir mayúsculas (Windows).
pub fn buscar(ruta_url: &str) -> Option<(&'static str, &'static [u8])> {
    let nombre = if ruta_url.is_empty() || ruta_url == "/" { "index.html" } else { ruta_url.trim_start_matches('/') };
    let mut segs: Vec<&str> = Vec::new();
    for s in nombre.split(['/', '\\']) {
        match s {
            "" | "." => {}
            ".." => {
                segs.pop()?;
            }
            otro => segs.push(otro),
        }
    }
    let rel = segs.join("/");
    WEB.iter().find(|(r, _)| r.eq_ignore_ascii_case(&rel)).map(|(r, d)| (*r, *d))
}

/// Tipo MIME por extensión (como mimetypes.guess_type de la versión anterior).
pub fn tipo_mime(nombre: &str) -> &'static str {
    let ext = nombre.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html",
        "css" => "text/css",
        // La versión anterior tomaba el tipo del registro de Windows (mimetypes): application/javascript
        "js" | "mjs" => "application/javascript",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "ico" => "image/vnd.microsoft.icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "pdf" => "application/pdf",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "xls" => "application/vnd.ms-excel",
        _ => "application/octet-stream",
    }
}

/// Encabezado Content-Type completo (con charset para texto y JavaScript).
pub fn content_type(nombre: &str) -> String {
    let t = tipo_mime(nombre);
    if t.starts_with("text/") || t.ends_with("javascript") { format!("{t}; charset=utf-8") } else { t.to_string() }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn encuentra_la_interfaz() {
        assert_eq!(buscar("/").map(|(r, _)| r), Some("index.html"));
        assert_eq!(buscar("/css/tokens.css").map(|(r, _)| r), Some("css/tokens.css"));
        assert_eq!(buscar("/js/../js/app.js").map(|(r, _)| r), Some("js/app.js"));
        assert!(buscar("/../Cargo.toml").is_none());
        assert!(buscar("/js/").is_none());
        assert_eq!(content_type("app.js"), "application/javascript; charset=utf-8");
        assert_eq!(content_type("logo.svg"), "image/svg+xml");
    }
}
