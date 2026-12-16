//! Actualización automática desde las publicaciones (Releases) del repositorio en GitHub.
//!
//! Solo en una instalación (no en copias portátiles ni en desarrollo) y al abrir el programa, antes de
//! levantar el servidor: así nunca interrumpe una generación ni un formulario a medio llenar (ADR-003).
//! 1. consulta la última publicación; si su versión es mayor que la de este ejecutable, **pregunta**
//!    (Actualizar ahora / Ahora no) mostrando las notas de la publicación;
//! 2. si se acepta, descarga el ejecutable nuevo y su SHA-256 publicado y verifica que coincidan,
//! 3. reemplaza el ejecutable (el anterior queda como `.anterior` hasta el siguiente inicio),
//! 4. y el programa se vuelve a abrir con la versión nueva.
//!
//! Si no hay internet o GitHub no responde, el programa abre normalmente con la versión instalada.
//! La consulta no envía datos del colegio: solo pide la información pública de la publicación.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::nucleo::{Error, Resultado};

/// Repositorio público donde se publican las versiones.
pub const REPOSITORIO: &str = "sergiostebanpgx/app-informe-estadisticos";
/// Nombre del ejecutable en cada publicación (y su suma SHA-256).
pub const ARCHIVO_EXE: &str = "InformeEstadistico.exe";
const LIMITE_DESCARGA: u64 = 64 * 1024 * 1024;

/// Versión de este ejecutable (la fija la publicación; «-dev» en compilaciones locales).
pub fn version_actual() -> &'static str {
    crate::recursos::VERSION
}

/// Una publicación con el ejecutable descargable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Publicacion {
    pub version: String,
    pub url_exe: String,
    pub url_sha256: String,
    /// Cambios de la versión (sección «Cambios» de las notas de la publicación).
    pub notas: String,
}

/// Versión nueva que la usuaria decidió instalar más tarde («Ahora no»); la interfaz la avisa.
static PENDIENTE: Mutex<Option<String>> = Mutex::new(None);

pub fn marcar_pendiente(version: &str) {
    *PENDIENTE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(version.to_string());
}

pub fn version_pendiente() -> Option<String> {
    PENDIENTE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

/// Los cambios de las notas: la sección «## Cambios» si existe; si no, todo el texto.
pub fn cambios(cuerpo: &str) -> String {
    let mut dentro = false;
    let mut lineas = Vec::new();
    for l in cuerpo.lines() {
        let t = l.trim();
        if t.starts_with("## ") || t.starts_with("# ") {
            dentro = t.trim_start_matches('#').trim().eq_ignore_ascii_case("cambios");
            continue;
        }
        if dentro {
            lineas.push(t.to_string());
        }
    }
    let texto = if lineas.is_empty() { cuerpo.trim().to_string() } else { lineas.join("\n").trim().to_string() };
    texto.chars().take(1500).collect()
}

/// Lee la respuesta de `releases/latest` de la API de GitHub.
pub fn interpretar(json: &Value) -> Option<Publicacion> {
    let version = json.get("tag_name")?.as_str()?.trim_start_matches(['v', 'V']).to_string();
    let activos = json.get("assets")?.as_array()?;
    let url = |nombre: &str| {
        activos
            .iter()
            .find(|a| a.get("name").and_then(Value::as_str) == Some(nombre))
            .and_then(|a| a.get("browser_download_url")?.as_str())
            .map(str::to_string)
    };
    let notas = cambios(json.get("body").and_then(Value::as_str).unwrap_or(""));
    Some(Publicacion { url_exe: url(ARCHIVO_EXE)?, url_sha256: url(&format!("{ARCHIVO_EXE}.sha256"))?, version, notas })
}

fn numeros(v: &str) -> Option<Vec<u64>> {
    let base = v.split(['-', '+']).next()?;
    base.split('.').map(|p| p.parse().ok()).collect()
}

/// ¿`nueva` es una versión mayor que `actual`? (2.0.10 > 2.0.9). Las versiones «-dev» nunca se actualizan.
pub fn es_mas_nueva(nueva: &str, actual: &str) -> bool {
    if actual.contains("-dev") {
        return false;
    }
    match (numeros(nueva), numeros(actual)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

fn anterior(exe: &Path) -> PathBuf {
    exe.with_extension("exe.anterior")
}

/// Borra el ejecutable que quedó de la actualización anterior (ya no está en uso).
pub fn limpiar_anterior(exe: &Path) {
    let _ = fs::remove_file(anterior(exe));
    let _ = fs::remove_file(exe.with_extension("exe.nuevo"));
}

/// Reemplaza el ejecutable en uso: Windows permite renombrar un .exe que está corriendo, no borrarlo.
pub fn reemplazar(exe: &Path, nuevo: &[u8]) -> io::Result<()> {
    let temporal = exe.with_extension("exe.nuevo");
    fs::write(&temporal, nuevo)?;
    let viejo = anterior(exe);
    let _ = fs::remove_file(&viejo);
    fs::rename(exe, &viejo)?;
    if let Err(e) = fs::rename(&temporal, exe) {
        // Deja todo como estaba
        let _ = fs::rename(&viejo, exe);
        return Err(e);
    }
    Ok(())
}

/// SHA-256 publicado (primer bloque de 64 caracteres hexadecimales del archivo .sha256).
pub fn leer_sha256(texto: &str) -> Option<String> {
    let h: String = texto.split_whitespace().next()?.to_ascii_lowercase();
    (h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())).then_some(h)
}

fn error(e: impl std::fmt::Display) -> Error {
    Error::interno(e.to_string())
}

fn agente(lectura: Duration) -> Resultado<ureq::Agent> {
    let tls = native_tls::TlsConnector::new().map_err(error)?;
    Ok(ureq::AgentBuilder::new()
        .tls_connector(Arc::new(tls))
        .timeout_connect(Duration::from_secs(4))
        .timeout_read(lectura)
        .user_agent("InformeEstadistico-actualizador")
        .build())
}

fn bajar(agente: &ureq::Agent, url: &str) -> Resultado<Vec<u8>> {
    let r = agente.get(url).call().map_err(error)?;
    let mut datos = Vec::new();
    r.into_reader().take(LIMITE_DESCARGA).read_to_end(&mut datos)?;
    Ok(datos)
}

/// Consulta la última publicación. None si no hay ninguna o si no trae el ejecutable.
pub fn ultima_publicacion() -> Resultado<Option<Publicacion>> {
    let url = format!("https://api.github.com/repos/{REPOSITORIO}/releases/latest");
    let r = agente(Duration::from_secs(6))?.get(&url).set("Accept", "application/vnd.github+json").call();
    match r {
        Ok(r) => {
            let json: Value = serde_json::from_str(&r.into_string()?)?;
            Ok(interpretar(&json))
        }
        Err(ureq::Error::Status(404, _)) => Ok(None), // aún no hay publicaciones
        Err(e) => Err(error(e)),
    }
}

/// Busca una versión más nueva y, si la hay, la descarga, la verifica y reemplaza el ejecutable.
/// Devuelve la versión instalada, o None si ya estaba al día.
pub fn buscar_y_aplicar(exe: &Path) -> Resultado<Option<String>> {
    buscar_y_aplicar_con(exe, |_| {})
}

/// Igual que `buscar_y_aplicar`, avisando la versión antes de empezar la descarga.
pub fn buscar_y_aplicar_con(exe: &Path, al_descargar: impl Fn(&str)) -> Resultado<Option<String>> {
    let Some(p) = buscar()? else { return Ok(None) };
    al_descargar(&p.version);
    aplicar(exe, &p)?;
    Ok(Some(p.version))
}

/// La última publicación si es más nueva que este ejecutable.
pub fn buscar() -> Resultado<Option<Publicacion>> {
    Ok(ultima_publicacion()?.filter(|p| es_mas_nueva(&p.version, version_actual())))
}

/// Descarga la publicación, verifica su SHA-256 y reemplaza el ejecutable.
pub fn aplicar(exe: &Path, p: &Publicacion) -> Resultado<()> {
    let agente = agente(Duration::from_secs(120))?;
    let esperado = leer_sha256(&String::from_utf8_lossy(&bajar(&agente, &p.url_sha256)?))
        .ok_or_else(|| Error::interno("La suma SHA-256 publicada no es válida"))?;
    let nuevo = bajar(&agente, &p.url_exe)?;
    let real: String = Sha256::digest(&nuevo).iter().map(|b| format!("{b:02x}")).collect();
    if real != esperado {
        return Err(Error::interno("El archivo descargado no coincide con la suma SHA-256 publicada; no se instaló"));
    }
    reemplazar(exe, &nuevo)?;
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn compara_versiones() {
        assert!(es_mas_nueva("2.0.10", "2.0.9"));
        assert!(!es_mas_nueva("2.0.9", "2.0.10"));
        assert!(!es_mas_nueva("2.0.9", "2.0.9"));
        assert!(!es_mas_nueva("9.9.9", "2.0.0-dev"));
        assert!(!es_mas_nueva("x", "2.0.1"));
    }

    #[test]
    fn lee_la_publicacion() {
        let j = json!({"tag_name": "v1.0.15", "assets": [
            {"name": "InformeEstadistico-instalador.exe", "browser_download_url": "https://x/i.exe"},
            {"name": "InformeEstadistico.exe", "browser_download_url": "https://x/e.exe"},
            {"name": "InformeEstadistico.exe.sha256", "browser_download_url": "https://x/e.sha256"}]});
        let p = interpretar(&j).unwrap();
        assert_eq!((p.version.as_str(), p.url_exe.as_str()), ("1.0.15", "https://x/e.exe"));
        assert!(interpretar(&json!({"tag_name": "v2.0.1", "assets": []})).is_none());
        assert_eq!(cambios("## Cambios\n- Uno\n- Dos\n\n## Instalar\nDescargue…"), "- Uno\n- Dos");
        assert_eq!(cambios("Solo texto"), "Solo texto");
        let h = "A".repeat(64);
        assert_eq!(leer_sha256(&format!("{h}  InformeEstadistico.exe\n")), Some(h.to_lowercase()));
        assert_eq!(leer_sha256("abc"), None);
    }

    #[test]
    #[ignore = "consulta GitHub por internet: cargo test --lib consulta_github -- --ignored"]
    fn consulta_github() {
        let r = ultima_publicacion();
        assert!(r.is_ok(), "{r:?}");
        println!("Última publicación: {r:?}");
    }

    #[test]
    fn reemplaza_el_ejecutable() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("InformeEstadistico.exe");
        fs::write(&exe, b"viejo").unwrap();
        reemplazar(&exe, b"nuevo").unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"nuevo");
        assert_eq!(fs::read(anterior(&exe)).unwrap(), b"viejo");
        limpiar_anterior(&exe);
        assert!(!anterior(&exe).exists());
    }
}
