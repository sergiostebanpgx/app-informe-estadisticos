//! Descargas del actualizador: solo HTTPS, con límite de tamaño, reanudables y verificadas.
//!
//! El instalador se baja a `<destino>.parcial`. Si la conexión se corta, lo ya descargado se conserva y el
//! siguiente intento pide solo lo que falta (`Range`). Al terminar se comprueban tamaño y SHA-256. Si no
//! coinciden, el archivo se borra y nunca se ejecuta. Lo ya verificado no se vuelve a descargar.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::nucleo::{Error, Resultado};

/// Solo HTTPS. `http://127.0.0.1` se admite para las pruebas: lo descargado igual debe estar firmado.
pub fn url_permitida(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://127.0.0.1:") || url.starts_with("http://127.0.0.1/")
}

/// Cliente HTTP con los certificados de Windows. `lectura` es la espera máxima entre dos bloques recibidos.
pub fn agente(lectura: Duration) -> Resultado<ureq::Agent> {
    let tls = native_tls::TlsConnector::new().map_err(|e| Error::interno(e.to_string()))?;
    Ok(ureq::AgentBuilder::new()
        .tls_connector(Arc::new(tls))
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(lectura)
        .redirects(5)
        .user_agent(&format!("InformeEstadistico/{} (actualizador)", super::version_actual()))
        .build())
}

fn error_red(e: &ureq::Error) -> Error {
    match e {
        ureq::Error::Status(c, _) => {
            Error::interno(format!("El servidor de actualizaciones respondió con el código {c}"))
        }
        ureq::Error::Transport(t) => Error::interno(format!(
            "Sin conexión con el servidor de actualizaciones (GitHub). Revise el internet; se intentará de nuevo más tarde. Detalle: {}",
            t.kind()
        )),
    }
}

enum Respuesta {
    Datos(Box<ureq::Response>),
    NoExiste,
    RangoInvalido,
}

fn pedir(agente: &ureq::Agent, url: &str, desde: Option<u64>) -> Resultado<Respuesta> {
    if !url_permitida(url) {
        return Err(Error::interno("Las actualizaciones solo se descargan por HTTPS"));
    }
    let mut req = agente.get(url);
    if let Some(d) = desde {
        req = req.set("Range", &format!("bytes={d}-"));
    }
    match req.call() {
        Ok(r) if !url_permitida(r.get_url()) => {
            Err(Error::interno("La descarga fue redirigida a una dirección sin HTTPS; se canceló"))
        }
        Ok(r) => Ok(Respuesta::Datos(Box::new(r))),
        Err(ureq::Error::Status(404, _)) => Ok(Respuesta::NoExiste),
        Err(ureq::Error::Status(416, _)) => Ok(Respuesta::RangoInvalido),
        Err(e) => Err(error_red(&e)),
    }
}

/// Archivo pequeño (manifiesto, firma) completo en memoria. None si no existe (404).
pub fn bajar_pequeno(agente: &ureq::Agent, url: &str, limite: u64) -> Resultado<Option<Vec<u8>>> {
    let Respuesta::Datos(r) = pedir(agente, url, None)? else { return Ok(None) };
    let mut datos = Vec::new();
    r.into_reader()
        .take(limite + 1)
        .read_to_end(&mut datos)
        .map_err(|e| Error::interno(format!("Se cortó la conexión con el servidor de actualizaciones ({e})")))?;
    if datos.len() as u64 > limite {
        return Err(Error::interno("La respuesta del servidor de actualizaciones es demasiado grande"));
    }
    Ok(Some(datos))
}

/// SHA-256 de un archivo, en hexadecimal minúscula.
pub fn sha256_archivo(ruta: &Path) -> Resultado<String> {
    let mut f = File::open(ruta)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// ¿El archivo tiene exactamente el tamaño y el SHA-256 publicados?
pub fn verificar_archivo(ruta: &Path, tamano: u64, sha256: &str) -> Resultado<()> {
    if fs::metadata(ruta)?.len() != tamano {
        return Err(Error::interno(
            "El archivo descargado no tiene el tamaño publicado: está incompleto o dañado y se descartó",
        ));
    }
    if sha256_archivo(ruta)? != sha256 {
        return Err(Error::interno(
            "El archivo descargado no coincide con su suma SHA-256 publicada: está dañado y se descartó",
        ));
    }
    Ok(())
}

pub fn ruta_parcial(destino: &Path) -> PathBuf {
    let mut s = destino.as_os_str().to_owned();
    s.push(".parcial");
    PathBuf::from(s)
}

/// Descarga `url` a `destino` reanudando lo que haya en `.parcial`, y verifica tamaño y SHA-256.
/// `progreso(bajado, total)` se llama a medida que llegan los datos.
pub fn bajar_verificado(
    agente: &ureq::Agent,
    url: &str,
    destino: &Path,
    tamano: u64,
    sha256: &str,
    mut progreso: impl FnMut(u64, u64),
) -> Resultado<()> {
    if destino.exists() {
        if verificar_archivo(destino, tamano, sha256).is_ok() {
            progreso(tamano, tamano);
            return Ok(());
        }
        fs::remove_file(destino)?;
    }
    let parcial = ruta_parcial(destino);
    let mut ya = fs::metadata(&parcial).map(|m| m.len()).unwrap_or(0);
    if ya >= tamano {
        fs::remove_file(&parcial)?;
        ya = 0;
    }
    let mut respuesta = pedir(agente, url, (ya > 0).then_some(ya))?;
    if matches!(respuesta, Respuesta::RangoInvalido) {
        // Lo guardado no sirve para reanudar: se empieza de cero
        let _ = fs::remove_file(&parcial);
        ya = 0;
        respuesta = pedir(agente, url, None)?;
    }
    let r = match respuesta {
        Respuesta::Datos(r) => r,
        Respuesta::NoExiste | Respuesta::RangoInvalido => {
            return Err(Error::interno("El instalador de la versión nueva no está en la publicación"));
        }
    };
    let mut archivo = if ya > 0 && r.status() == 206 {
        OpenOptions::new().append(true).open(&parcial)?
    } else {
        ya = 0; // el servidor no reanudó: empieza de cero
        File::create(&parcial)?
    };
    // Un byte de más delata un archivo distinto al publicado
    let mut lector = r.into_reader().take(tamano - ya + 1);
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = ya;
    progreso(total, tamano);
    loop {
        let n = lector.read(&mut buf).map_err(|e| {
            Error::interno(format!(
                "La descarga se interrumpió ({e}). Lo descargado se conserva y se continuará en el próximo intento"
            ))
        })?;
        if n == 0 {
            break;
        }
        archivo.write_all(&buf[..n])?;
        total += n as u64;
        progreso(total.min(tamano), tamano);
    }
    archivo.sync_all()?;
    drop(archivo);
    if total < tamano {
        return Err(Error::interno(
            "La descarga se interrumpió antes de terminar. Lo descargado se conserva y se continuará en el próximo intento",
        ));
    }
    if let Err(e) = verificar_archivo(&parcial, tamano, sha256) {
        let _ = fs::remove_file(&parcial);
        return Err(e);
    }
    fs::rename(&parcial, destino)?;
    Ok(())
}
