//! Rutas de la aplicación. Todo vive dentro de la carpeta del proyecto (fácil de respaldar):
//! la carpeta del ejecutable, o la indicada en la variable de entorno `FCOL31_BASE`.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

use super::errores::{Error, Resultado};

pub const PLANTILLA_ORIGINAL_NOMBRE: &str = "F-COL-31_FORMATO_ESTADISTICO_MATRICULAS_COLEGIOS_V3_REVISADO.xlsx";

#[derive(Debug, Clone)]
pub struct Rutas {
    pub base: PathBuf,
    pub plantilla_dir: PathBuf,
    pub datos_dir: PathBuf,
    pub reportes_dir: PathBuf,
    pub plantilla_limpia: PathBuf,
    pub db: PathBuf,
}

impl Rutas {
    /// Carpeta base: `FCOL31_BASE`, o la del ejecutable. Si el ejecutable está en `target/<perfil>`
    /// de un proyecto de Cargo (desarrollo), se usa la carpeta del proyecto.
    pub fn desde_entorno() -> io::Result<Rutas> {
        if let Some(base) = env::var_os("FCOL31_BASE") {
            return Rutas::en(PathBuf::from(base));
        }
        let exe = env::current_exe()?.canonicalize()?;
        let mut dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
        if let Some(raiz) = dir.parent().and_then(Path::parent)
            && dir.parent().and_then(Path::file_name).is_some_and(|n| n == "target")
            && raiz.join("Cargo.toml").exists()
        {
            dir = raiz.to_path_buf();
        }
        Rutas::en(quitar_prefijo_unc(dir))
    }

    /// Rutas sobre una carpeta base; crea `plantilla/`, `datos/` y `reportes/` si no existen.
    pub fn en(base: PathBuf) -> io::Result<Rutas> {
        let plantilla_dir = base.join("plantilla");
        let datos_dir = base.join("datos");
        let reportes_dir = base.join("reportes");
        for d in [&plantilla_dir, &datos_dir, &reportes_dir] {
            fs::create_dir_all(d)?;
        }
        Ok(Rutas {
            plantilla_limpia: plantilla_dir.join("F-COL-31_V3_plantilla_limpia.xlsx"),
            db: datos_dir.join("estadisticos.db"),
            plantilla_dir,
            datos_dir,
            reportes_dir,
            base,
        })
    }

    /// El formato oficial (nunca se modifica): en `plantilla/` o en la carpeta base.
    pub fn plantilla_original(&self) -> Resultado<PathBuf> {
        [self.plantilla_dir.join(PLANTILLA_ORIGINAL_NOMBRE), self.base.join(PLANTILLA_ORIGINAL_NOMBRE)]
            .into_iter()
            .find(|p| p.exists())
            .ok_or_else(|| Error::interno(format!("No se encontró el formato oficial {PLANTILLA_ORIGINAL_NOMBRE}")))
    }

    /// Ruta relativa a `reportes/` con el separador de Windows (como se guarda en la base de datos).
    pub fn relativa_a_reportes(&self, ruta: &Path) -> Resultado<String> {
        ruta.strip_prefix(&self.reportes_dir).map(|r| r.to_string_lossy().into_owned()).map_err(|_| {
            Error::interno(format!("{} no está dentro de {}", ruta.display(), self.reportes_dir.display()))
        })
    }
}

/// `canonicalize` en Windows devuelve rutas `\\?\C:\…`; Excel y PowerShell no las aceptan bien.
pub fn quitar_prefijo_unc(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(resto) if !resto.starts_with("UNC\\") => PathBuf::from(resto),
        _ => p,
    }
}
