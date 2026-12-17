//! Incrusta en el ejecutable la interfaz (`web/`), el motor de Excel (`excel/motor.ps1`), el formato
//! oficial en blanco con su plantilla de trabajo y logos (sin datos) y el icono: un solo archivo que
//! funciona desde cualquier carpeta.
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

fn recorrer(dir: &Path, base: &Path, out: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    let mut entradas: Vec<_> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entradas.sort_by_key(|e| e.path());
    for e in entradas {
        let p = e.path();
        if p.is_dir() {
            recorrer(&p, base, out)?;
        } else if let Ok(rel) = p.strip_prefix(base) {
            let rel = rel.to_string_lossy().replace('\\', "/");
            out.push((rel, p));
        }
    }
    Ok(())
}

/// Recurso de Windows: icono y VERSIONINFO, en UTF-8 (`code_page(65001)`, que aceptan rc.exe de MSVC y windres).
fn recurso_windows(icono: &Path, version: &str) -> String {
    let base = version.split(['-', '+']).next().unwrap_or("0.0.0");
    let mut n: Vec<u16> = base.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    n.resize(4, 0);
    let numeros = format!("{},{},{},{}", n[0], n[1], n[2], n[3]);
    let icono = icono.to_string_lossy().replace('\\', "/");
    format!(
        r#"#pragma code_page(65001)
1 ICON "{icono}"
1 VERSIONINFO
FILEVERSION {numeros}
PRODUCTVERSION {numeros}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "0c0a04b0"
    BEGIN
      VALUE "CompanyName", "Sergio Steban Parra Guarnizo"
      VALUE "FileDescription", "Informe Estadístico"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "InformeEstadistico"
      VALUE "LegalCopyright", "© 2026 Sergio Steban Parra Guarnizo"
      VALUE "OriginalFilename", "InformeEstadistico.exe"
      VALUE "ProductName", "Informe Estadístico"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0c0a, 1200
  END
END
"#
    )
}

fn main() -> io::Result<()> {
    let raiz = PathBuf::from(env::var("CARGO_MANIFEST_DIR").map_err(io::Error::other)?);
    let web = raiz.join("web");
    let motor = raiz.join("excel").join("motor.ps1");
    let mut archivos = Vec::new();
    recorrer(&web, &web, &mut archivos)?;

    let mut codigo = String::from("/// Archivos de la interfaz: (ruta relativa a web/, contenido).\n");
    codigo.push_str("pub static WEB: &[(&str, &[u8])] = &[\n");
    for (rel, ruta) in &archivos {
        let _ = writeln!(codigo, "    ({rel:?}, include_bytes!({:?})),", ruta.to_string_lossy());
    }
    codigo.push_str("];\n");
    let _ = writeln!(
        codigo,
        "/// Motor de escritura de Excel (COM) en PowerShell.\npub static MOTOR_PS1: &str = include_str!({:?});",
        motor.to_string_lossy()
    );
    // Versión: la fija la publicación en GitHub (FCOL31_VERSION); una compilación local queda como «-dev»
    // y nunca se actualiza sola.
    let version = env::var("FCOL31_VERSION")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| format!("{}-dev", env::var("CARGO_PKG_VERSION").unwrap_or_default()));
    let _ = writeln!(codigo, "/// Versión de esta compilación.\npub static VERSION: &str = {version:?};");
    // Formato oficial, plantilla limpia y logos: se escriben en la carpeta de datos si faltan
    let incluir = |nombre: &str, ruta: PathBuf, codigo: &mut String| {
        let _ = writeln!(codigo, "pub static {nombre}: &[u8] = include_bytes!({:?});", ruta.to_string_lossy());
    };
    incluir(
        "FORMATO_OFICIAL",
        raiz.join("F-COL-31_FORMATO_ESTADISTICO_MATRICULAS_COLEGIOS_V3_REVISADO.xlsx"),
        &mut codigo,
    );
    incluir("PLANTILLA_LIMPIA", raiz.join("plantilla").join("F-COL-31_V3_plantilla_limpia.xlsx"), &mut codigo);
    let mut logos = Vec::new();
    recorrer(&raiz.join("plantilla").join("logos"), &raiz.join("plantilla").join("logos"), &mut logos)?;
    codigo.push_str(
        "/// Logos del encabezado del formato: (archivo, contenido).\npub static LOGOS: &[(&str, &[u8])] = &[\n",
    );
    for (rel, ruta) in &logos {
        let _ = writeln!(codigo, "    ({rel:?}, include_bytes!({:?})),", ruta.to_string_lossy());
    }
    codigo.push_str("];\n");
    let destino = PathBuf::from(env::var("OUT_DIR").map_err(io::Error::other)?).join("recursos.rs");
    fs::write(destino, codigo)?;
    println!("cargo:rerun-if-changed=web");
    println!("cargo:rerun-if-changed=excel/motor.ps1");
    println!("cargo:rerun-if-env-changed=FCOL31_VERSION");
    println!("cargo:rerun-if-changed=plantilla");
    println!("cargo:rerun-if-changed=recursos");
    // Icono y datos del archivo (Propiedades → Detalles: nombre, versión, autor) incrustados en el .exe (Windows)
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let rc = PathBuf::from(env::var("OUT_DIR").map_err(io::Error::other)?).join("recursos.rc");
        fs::write(&rc, recurso_windows(&raiz.join("recursos").join("icono.ico"), &version))?;
        embed_resource::compile(&rc, embed_resource::NONE)
            .manifest_optional()
            .map_err(|e| io::Error::other(e.to_string()))?;
    }
    Ok(())
}
