//! Servidor web local (solo 127.0.0.1) con la API JSON y la interfaz.

use std::fmt;
use std::sync::Arc;
use std::thread;

use serde_json::{Value, json};
use tiny_http::{Header, Request, Response, Server};

use super::{api, estaticos};
use crate::nucleo::{Db, Error, Rutas};

/// Por qué no se pudo levantar el servidor.
#[derive(Debug)]
pub enum ErrorArranque {
    /// La base de datos no se pudo abrir o preparar.
    Base(Error),
    /// El puerto está ocupado (normalmente, la herramienta ya está abierta).
    Puerto(String),
}

impl fmt::Display for ErrorArranque {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorArranque::Base(e) => write!(f, "{e}"),
            ErrorArranque::Puerto(e) => write!(f, "{e}"),
        }
    }
}

pub struct Servidor {
    http: Server,
    rutas: Arc<Rutas>,
}

/// Prepara la base de datos y escucha en 127.0.0.1:puerto (0 = un puerto libre).
pub fn servir(rutas: Rutas, puerto: u16) -> Result<Servidor, ErrorArranque> {
    Db::abrir(&rutas.db).and_then(|db| db.iniciar()).map_err(ErrorArranque::Base)?;
    // Formato oficial, plantilla y logos incluidos en el programa, si faltan en la carpeta de datos
    if let Err(e) = crate::excel::plantilla::asegurar_archivos(&rutas) {
        eprintln!("No se pudieron preparar los archivos del formato: {e}");
    }
    let http = Server::http(("127.0.0.1", puerto)).map_err(|e| ErrorArranque::Puerto(e.to_string()))?;
    Ok(Servidor { http, rutas: Arc::new(rutas) })
}

impl Servidor {
    pub fn puerto(&self) -> u16 {
        self.http.server_addr().to_ip().map_or(0, |a| a.port())
    }

    /// Atiende peticiones hasta que se cierre el proceso (un hilo por petición).
    pub fn atender(self) {
        for req in self.http.incoming_requests() {
            let rutas = Arc::clone(&self.rutas);
            thread::spawn(move || manejar(&rutas, req));
        }
    }
}

fn encabezado(nombre: &str, valor: &str) -> Option<Header> {
    Header::from_bytes(nombre.as_bytes(), valor.as_bytes()).ok()
}

fn respuesta(codigo: u16, cuerpo: Vec<u8>, tipo: &str, extra: Option<Header>) -> Response<std::io::Cursor<Vec<u8>>> {
    let mut r = Response::from_data(cuerpo).with_status_code(codigo);
    for h in [encabezado("Content-Type", tipo), encabezado("Cache-Control", "no-store"), extra].into_iter().flatten() {
        r.add_header(h);
    }
    r
}

fn json_resp(codigo: u16, datos: &Value) -> Response<std::io::Cursor<Vec<u8>>> {
    let cuerpo = serde_json::to_vec(datos).unwrap_or_else(|_| b"{}".to_vec());
    respuesta(codigo, cuerpo, "application/json; charset=utf-8", None)
}

fn decodificar(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                let hex = |c: u8| (c as char).to_digit(16);
                match (hex(b[i + 1]), hex(b[i + 2])) {
                    (Some(h), Some(l)) => {
                        out.push((h * 16 + l) as u8);
                        i += 2;
                    }
                    _ => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// parse_qs: primer valor de cada clave, sin valores vacíos.
fn consulta(q: &str) -> api::Consulta {
    let mut out = api::Consulta::new();
    for par in q.split('&') {
        let Some((k, v)) = par.split_once('=') else { continue };
        if v.is_empty() {
            continue;
        }
        out.entry(decodificar(k)).or_insert_with(|| decodificar(v));
    }
    out
}

fn manejar(rutas: &Rutas, mut req: Request) {
    let resp = atender(rutas, &mut req);
    let _ = req.respond(resp);
}

fn atender(rutas: &Rutas, req: &mut Request) -> Response<std::io::Cursor<Vec<u8>>> {
    // Protección básica: solo peticiones del propio equipo
    let local = req.remote_addr().is_some_and(|a| a.ip().is_loopback());
    if !local {
        return json_resp(403, &json!({"error": "Acceso solo local"}));
    }
    let metodo = req.method().as_str().to_string();
    let url = req.url().to_string();
    let (ruta, q) = url.split_once('?').unwrap_or((&url, ""));
    let ruta = ruta.split('#').next().unwrap_or(ruta);

    if !ruta.starts_with("/api/") {
        if metodo != "GET" {
            return json_resp(405, &json!({"error": "Método no permitido"}));
        }
        if ruta == "/descargar" {
            let rel = consulta(q).remove("archivo").unwrap_or_default();
            return match api::ruta_reporte(rutas, &rel).and_then(|p| Ok((std::fs::read(&p)?, p))) {
                Ok((datos, p)) => {
                    let nombre = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let disp = encabezado("Content-Disposition", &format!("attachment; filename=\"{nombre}\""));
                    respuesta(200, datos, &estaticos::content_type(&nombre), disp)
                }
                Err(e) => json_resp(404, &json!({"error": e.mensaje()})),
            };
        }
        return match estaticos::buscar(ruta) {
            Some((nombre, datos)) => respuesta(200, datos.to_vec(), &estaticos::content_type(nombre), None),
            None => json_resp(404, &json!({"error": "No encontrado"})),
        };
    }

    let mut cuerpo = Value::Object(serde_json::Map::new());
    if metodo == "POST" || metodo == "PUT" {
        let mut bytes = Vec::new();
        if req.as_reader().read_to_end(&mut bytes).is_ok() && !bytes.is_empty() {
            match serde_json::from_slice::<Value>(&bytes) {
                Ok(v) => cuerpo = v,
                Err(e) => return json_resp(400, &json!({"error": e.to_string()})),
            }
        }
    }
    match api::despachar(rutas, &metodo, ruta, &consulta(q), &cuerpo) {
        None => json_resp(404, &json!({"error": "Ruta no encontrada"})),
        Some(Ok(v)) => json_resp(200, &v),
        Some(Err(Error::Negocio(m))) => json_resp(400, &json!({"error": m.trim_matches(['\'', '"'])})),
        Some(Err(Error::Excel(m))) => json_resp(500, &json!({"error": m})),
        Some(Err(Error::Interno(m))) => {
            eprintln!("Error inesperado en {metodo} {ruta}: {m}");
            json_resp(500, &json!({"error": format!("Error inesperado: {m}")}))
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn consulta_como_parse_qs() {
        let q = consulta("a=1&b=&c=%C3%B1+x&a=2&d");
        assert_eq!(q.get("a").map(String::as_str), Some("1"));
        assert!(!q.contains_key("b"));
        assert!(!q.contains_key("d"));
        assert_eq!(q.get("c").map(String::as_str), Some("ñ x"));
    }
}
