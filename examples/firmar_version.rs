//! Herramienta de publicación: firma el manifiesto de actualización de una versión.
//!
//! ```text
//! cargo run --release --example firmar_version -- generar-clave
//!     Crea una clave nueva. Imprime la privada (para el secreto FIRMA_ACTUALIZACIONES de GitHub) y la pública
//!     (para manifiesto::CLAVE_PUBLICA). Solo se usa una vez, o para cambiar de clave.
//!
//! cargo run --release --example firmar_version -- manifiesto --version 1.1.0 \
//!     --instalador dist/InformeEstadistico-instalador.exe --notas dist/cambios.md --salida dist
//!     Escribe actualizacion.json y actualizacion.json.sig. La clave privada se lee de la variable
//!     FIRMA_ACTUALIZACIONES. Falla si no corresponde a la clave pública incluida en el programa.
//!
//! cargo run --release --example firmar_version -- verificar --carpeta dist
//!     Comprueba actualizacion.json, su firma y el instalador como lo hará el programa.
//! ```

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use fcol31::actualizacion::descarga::{sha256_archivo, verificar_archivo};
use fcol31::actualizacion::manifiesto::{
    self, ARCHIVO_FIRMA, ARCHIVO_MANIFIESTO, ARQUITECTURA, Archivo, Compatibilidad, FORMATO, Manifiesto, PRODUCTO,
};
use fcol31::actualizacion::version::Version;

/// Versión instalada más antigua que puede actualizarse sola con este sistema (las 1.0.x usan su mecanismo propio).
const ACTUALIZA_DESDE: &str = "1.1.0";
const SISTEMA: &str = "Windows 10 (1809) u 11, 64 bits, con Microsoft Excel";

fn valor(args: &[String], nombre: &str) -> Result<String, String> {
    args.iter()
        .position(|a| a == nombre)
        .and_then(|i| args.get(i + 1))
        .cloned()
        .ok_or_else(|| format!("Falta {nombre}"))
}

fn semilla_de(texto: &str) -> Result<[u8; 32], String> {
    STANDARD
        .decode(texto.trim())
        .ok()
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .ok_or_else(|| "La clave privada debe ser 32 bytes en base64".to_string())
}

fn generar_clave() -> Result<(), String> {
    let mut semilla = [0u8; 32];
    getrandom::fill(&mut semilla).map_err(|e| e.to_string())?;
    println!("Clave privada (secreto FIRMA_ACTUALIZACIONES; guárdela fuera del repositorio):");
    println!("{}", STANDARD.encode(semilla));
    println!("Clave pública (manifiesto::CLAVE_PUBLICA):");
    println!("{}", manifiesto::clave_publica_de(&semilla));
    Ok(())
}

fn crear_manifiesto(args: &[String]) -> Result<(), String> {
    let version = valor(args, "--version")?;
    if Version::leer(&version).is_none() {
        return Err(format!("«{version}» no es una versión SemVer"));
    }
    let instalador = PathBuf::from(valor(args, "--instalador")?);
    let notas = fs::read_to_string(valor(args, "--notas")?).map_err(|e| format!("Notas: {e}"))?;
    let salida = PathBuf::from(valor(args, "--salida")?);
    let semilla = semilla_de(
        &std::env::var("FIRMA_ACTUALIZACIONES").map_err(|_| "Falta la variable FIRMA_ACTUALIZACIONES".to_string())?,
    )?;
    if manifiesto::clave_publica_de(&semilla) != manifiesto::CLAVE_PUBLICA {
        return Err("FIRMA_ACTUALIZACIONES no corresponde a la clave pública del programa (manifiesto::CLAVE_PUBLICA): los equipos rechazarían esta versión".into());
    }
    let nombre = instalador.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or("Instalador sin nombre")?;
    let tamano = fs::metadata(&instalador).map_err(|e| format!("Instalador: {e}"))?.len();
    let m = Manifiesto {
        formato: FORMATO,
        producto: PRODUCTO.into(),
        version,
        fecha: chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        notas: notas.trim().to_string(),
        compatibilidad: Compatibilidad {
            sistema: SISTEMA.into(),
            arquitectura: ARQUITECTURA.into(),
            actualiza_desde: ACTUALIZA_DESDE.into(),
        },
        instalador: Archivo { nombre, tamano, sha256: sha256_archivo(&instalador).map_err(|e| e.to_string())? },
    };
    let datos = serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?;
    fs::create_dir_all(&salida).map_err(|e| e.to_string())?;
    fs::write(salida.join(ARCHIVO_MANIFIESTO), &datos).map_err(|e| e.to_string())?;
    fs::write(salida.join(ARCHIVO_FIRMA), manifiesto::firmar(&datos, &semilla)).map_err(|e| e.to_string())?;
    println!("Manifiesto firmado: {} {} ({tamano} bytes)", m.version, m.instalador.sha256);
    verificar(&salida, instalador.parent().unwrap_or(Path::new(".")))
}

fn verificar(carpeta: &Path, instaladores: &Path) -> Result<(), String> {
    let datos = fs::read(carpeta.join(ARCHIVO_MANIFIESTO)).map_err(|e| e.to_string())?;
    let firma = fs::read(carpeta.join(ARCHIVO_FIRMA)).map_err(|e| e.to_string())?;
    let clave = manifiesto::clave_publica().map_err(|e| e.to_string())?;
    let m = manifiesto::verificar(&datos, &firma, &clave).map_err(|e| e.to_string())?;
    let i = instaladores.join(&m.instalador.nombre);
    verificar_archivo(&i, m.instalador.tamano, &m.instalador.sha256).map_err(|e| e.to_string())?;
    println!("Verificado con la clave del programa: versión {} · {}", m.version, i.display());
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("generar-clave") => generar_clave(),
        Some("manifiesto") => crear_manifiesto(&args),
        Some("verificar") => valor(&args, "--carpeta").and_then(|c| verificar(Path::new(&c), Path::new(&c))),
        _ => Err("Uso: firmar_version generar-clave | manifiesto … | verificar --carpeta <dir>".into()),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}
