//! Preparación de la plantilla de trabajo a partir del formato oficial (que nunca se modifica)
//! y lectura de los catálogos de las listas desplegables.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{com, fidelidad};
use crate::dominio::formato as F;
use crate::dominio::validacion::Listas;
use crate::nucleo::{Error, Resultado, Rutas};
use crate::xlsx::{Libro, Valor, coord};

pub fn sha256(ruta: &Path) -> Resultado<String> {
    let mut f = File::open(ruta)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Escribe en la carpeta de datos lo que falte del formato oficial en blanco, su plantilla de trabajo y
/// los logos (van dentro del ejecutable). Nunca reemplaza archivos que ya existen, y la plantilla y los
/// logos solo se escriben si el formato oficial es el mismo que trae el programa.
pub fn asegurar_archivos(rutas: &Rutas) -> Resultado<()> {
    use crate::recursos::{FORMATO_OFICIAL, LOGOS, PLANTILLA_LIMPIA};
    let original = match rutas.plantilla_original() {
        Ok(p) => p,
        Err(_) => {
            let p = rutas.base.join(crate::nucleo::rutas::PLANTILLA_ORIGINAL_NOMBRE);
            fs::write(&p, FORMATO_OFICIAL)?;
            p
        }
    };
    if fs::read(&original)? != FORMATO_OFICIAL {
        return Ok(()); // otro formato oficial: la plantilla se prepara con Excel como siempre
    }
    if !rutas.plantilla_limpia.exists() {
        fs::write(&rutas.plantilla_limpia, PLANTILLA_LIMPIA)?;
    }
    let logos = rutas.plantilla_dir.join("logos");
    if !logos.join("logos.txt").exists() {
        fs::create_dir_all(&logos)?;
        for (nombre, datos) in LOGOS {
            let destino = logos.join(nombre);
            if !destino.exists() {
                fs::write(destino, datos)?;
            }
        }
    }
    Ok(())
}

static PREPARANDO: Mutex<()> = Mutex::new(());

/// Crea la plantilla limpia (sin los datos de ejemplo) y verifica que el formato quedó intacto.
pub fn preparar(rutas: &Rutas, forzar: bool) -> Resultado<Value> {
    let original = rutas.plantilla_original()?;
    let limpia = &rutas.plantilla_limpia;
    if limpia.exists() && !forzar {
        return Ok(json!({"plantilla": limpia.to_string_lossy(), "creada": false}));
    }
    let _turno = PREPARANDO.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if limpia.exists() && !forzar {
        return Ok(json!({"plantilla": limpia.to_string_lossy(), "creada": false}));
    }
    let tmp = limpia.with_extension("tmp.xlsx");
    fs::copy(&original, &tmp)?;
    let limpiar: Vec<Value> = F::CELDAS_EJEMPLO.iter().map(|(h, r)| json!({"hoja": h, "rango": r})).collect();
    let r = com::ejecutar(&json!({"archivo": tmp.to_string_lossy(), "limpiar": limpiar, "guardar": true}));
    if let Err(e) = r {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    let mut permitidas: HashMap<String, HashSet<String>> = HashMap::new();
    for (hoja, rango) in F::CELDAS_EJEMPLO {
        permitidas.entry(hoja.to_string()).or_default().extend(coord::celdas_de(rango));
    }
    let opciones = fidelidad::Opciones { permitidas, ..Default::default() };
    let difs = fidelidad::comparar(&Libro::abrir(&original)?, &Libro::abrir(&tmp)?, &opciones)?;
    if !difs.is_empty() {
        let _ = fs::remove_file(&tmp);
        let muestra: Vec<String> = difs.iter().take(40).map(|d| format!("{d:?}")).collect();
        return Err(Error::interno(format!(
            "La limpieza alteró el formato ({} diferencias): [{}]",
            difs.len(),
            muestra.join(", ")
        )));
    }
    fs::rename(&tmp, limpia)?;
    Ok(json!({
        "plantilla": limpia.to_string_lossy(), "creada": true,
        "sha256_original": sha256(&original)?, "sha256_plantilla": sha256(limpia)?,
    }))
}

type ClaveCache = (PathBuf, Option<SystemTime>, u64);
static LISTAS: Mutex<Option<(ClaveCache, Listas)>> = Mutex::new(None);

fn texto_lista(v: &Valor) -> Option<String> {
    match v {
        Valor::Vacio => None,
        Valor::Texto(s) if s.is_empty() => None,
        Valor::Entero(0) | Valor::Bool(false) => None,
        Valor::Real(x) if *x == 0.0 => None,
        otro => Some(otro.to_string()),
    }
}

/// Lee los catálogos de las listas desplegables desde la hoja oculta Hoja1 del formato.
/// El resultado se guarda en memoria mientras el archivo no cambie (fecha y tamaño).
pub fn leer_listas(ruta: &Path) -> Resultado<Listas> {
    let meta = fs::metadata(ruta)?;
    let clave: ClaveCache = (ruta.to_path_buf(), meta.modified().ok(), meta.len());
    {
        let cache = LISTAS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((k, l)) = cache.as_ref()
            && *k == clave
        {
            return Ok(l.clone());
        }
    }
    let libro = Libro::abrir(ruta)?;
    let ws = libro
        .hoja(F::HOJA_LISTAS)
        .map_err(|_| Error::negocio(format!("'Worksheet {} does not exist.'", F::HOJA_LISTAS)))?;
    let leer = |filas: std::ops::Range<u32>| -> Vec<String> {
        filas.filter_map(|r| texto_lista(&ws.valor_crudo(&format!("A{r}"), false))).collect()
    };
    let listas = Listas { motivos_retiro: leer(1..14), motivos_ingreso: leer(15..21) };
    *LISTAS.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((clave, listas.clone()));
    Ok(listas)
}
