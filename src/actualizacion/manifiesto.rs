//! Manifiesto firmado de cada publicación: `actualizacion.json` y su firma `actualizacion.json.sig`.
//!
//! El manifiesto describe la versión (notas, compatibilidad) y el instalador (nombre, tamaño y SHA-256).
//! Lo firma GitHub Actions con la clave privada Ed25519 del proyecto (secreto `FIRMA_ACTUALIZACIONES`).
//! El programa lleva la clave pública y **solo lee un manifiesto después de comprobar su firma**:
//! quien no tenga la clave privada no puede publicar una actualización que los equipos acepten, aunque
//! controle la Release o la conexión.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};

use super::version::Version;
use crate::nucleo::{Error, Resultado};

pub const PRODUCTO: &str = "InformeEstadistico";
/// Versión del formato del manifiesto (si cambia de forma incompatible, se sube).
pub const FORMATO: u32 = 1;
pub const ARCHIVO_MANIFIESTO: &str = "actualizacion.json";
pub const ARCHIVO_FIRMA: &str = "actualizacion.json.sig";
/// Clave pública Ed25519 de las publicaciones (base64). La privada no está en el repositorio.
pub const CLAVE_PUBLICA: &str = "0Vr2HuOO2T22ZmdXKu30Im/UuLJW6c+Ri9axNR6mHtc=";
/// Arquitectura de este ejecutable, como la escribe el manifiesto.
pub const ARQUITECTURA: &str = if cfg!(target_arch = "x86_64") { "x64" } else { "otra" };
const TAMANO_MAXIMO: u64 = 200 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifiesto {
    pub formato: u32,
    pub producto: String,
    pub version: String,
    /// Fecha de publicación (UTC, ISO 8601).
    pub fecha: String,
    /// Cambios de la versión (la sección del CHANGELOG), en Markdown sencillo.
    pub notas: String,
    pub compatibilidad: Compatibilidad,
    pub instalador: Archivo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Compatibilidad {
    /// Texto para la usuaria («Windows 10 (1809) u 11, 64 bits»).
    pub sistema: String,
    pub arquitectura: String,
    /// Versión instalada más antigua que puede actualizarse sola a esta.
    pub actualiza_desde: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Archivo {
    pub nombre: String,
    pub tamano: u64,
    pub sha256: String,
}

fn invalido(motivo: &str) -> Error {
    Error::interno(format!("El manifiesto de la actualización no es válido ({motivo}); se descartó"))
}

/// Clave pública incrustada en el programa.
pub fn clave_publica() -> Resultado<[u8; 32]> {
    STANDARD
        .decode(CLAVE_PUBLICA)
        .ok()
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .ok_or_else(|| Error::interno("La clave pública de actualizaciones del programa no es válida"))
}

/// Comprueba la firma de `datos` con `clave` y, solo si es válida, lee el manifiesto y revisa que tenga sentido.
pub fn verificar(datos: &[u8], firma: &[u8], clave: &[u8; 32]) -> Resultado<Manifiesto> {
    let no_firmado =
        || Error::interno("La firma de la actualización no es válida: no la publicó este proyecto y se descartó");
    let clave = VerifyingKey::from_bytes(clave).map_err(|_| no_firmado())?;
    let texto = std::str::from_utf8(firma).map_err(|_| no_firmado())?.trim();
    let bytes = STANDARD.decode(texto).map_err(|_| no_firmado())?;
    let firma = Signature::from_slice(&bytes).map_err(|_| no_firmado())?;
    clave.verify_strict(datos, &firma).map_err(|_| no_firmado())?;
    let m: Manifiesto = serde_json::from_slice(datos).map_err(|_| invalido("no se pudo leer"))?;
    m.validar()?;
    Ok(m)
}

/// Firma `datos` con la semilla privada (lo usan la publicación y las pruebas). Devuelve la firma en base64.
pub fn firmar(datos: &[u8], semilla: &[u8; 32]) -> String {
    STANDARD.encode(SigningKey::from_bytes(semilla).sign(datos).to_bytes())
}

/// Clave pública (base64) que corresponde a una semilla privada.
pub fn clave_publica_de(semilla: &[u8; 32]) -> String {
    STANDARD.encode(SigningKey::from_bytes(semilla).verifying_key().to_bytes())
}

/// Nombre de archivo simple (sin carpetas) y con extensión .exe.
fn nombre_seguro(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 100
        && n.to_ascii_lowercase().ends_with(".exe")
        && !n.starts_with('.')
        && n.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && !n.contains("..")
}

impl Manifiesto {
    fn validar(&self) -> Resultado<()> {
        if self.formato != FORMATO {
            return Err(invalido("formato desconocido"));
        }
        if self.producto != PRODUCTO {
            return Err(invalido("es de otro programa"));
        }
        if Version::leer(&self.version).is_none() {
            return Err(invalido("versión"));
        }
        if !self.compatibilidad.actualiza_desde.is_empty()
            && Version::leer(&self.compatibilidad.actualiza_desde).is_none()
        {
            return Err(invalido("compatibilidad"));
        }
        let a = &self.instalador;
        if !nombre_seguro(&a.nombre) {
            return Err(invalido("nombre del instalador"));
        }
        if a.tamano == 0 || a.tamano > TAMANO_MAXIMO {
            return Err(invalido("tamaño del instalador"));
        }
        if a.sha256.len() != 64 || !a.sha256.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
            return Err(invalido("SHA-256 del instalador"));
        }
        Ok(())
    }

    /// ¿Puede instalarse sola sobre la versión `actual`? Si no, el motivo para la usuaria.
    pub fn compatible_con(&self, actual: &str) -> Result<(), String> {
        if self.compatibilidad.arquitectura != ARQUITECTURA {
            return Err(format!(
                "La versión {} es para equipos {} y este programa es {ARQUITECTURA}.",
                self.version, self.compatibilidad.arquitectura
            ));
        }
        if let (Some(desde), Some(instalada)) =
            (Version::leer(&self.compatibilidad.actualiza_desde), Version::leer(actual))
            && instalada < desde
        {
            return Err(format!(
                "La versión {} no puede instalarse sola sobre la {actual}: descargue el instalador desde la página de versiones (sus datos se conservan).",
                self.version
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    pub fn ejemplo(version: &str) -> Manifiesto {
        Manifiesto {
            formato: FORMATO,
            producto: PRODUCTO.into(),
            version: version.into(),
            fecha: "2026-12-17T10:00:00Z".into(),
            notas: "- Cambio".into(),
            compatibilidad: Compatibilidad {
                sistema: "Windows 10 u 11, 64 bits".into(),
                arquitectura: ARQUITECTURA.into(),
                actualiza_desde: "1.0.0".into(),
            },
            instalador: Archivo {
                nombre: "InformeEstadistico-instalador.exe".into(),
                tamano: 10,
                sha256: "a".repeat(64),
            },
        }
    }

    #[test]
    fn firma_y_verifica() {
        let semilla = [7u8; 32];
        let clave: [u8; 32] = STANDARD.decode(clave_publica_de(&semilla)).unwrap().try_into().unwrap();
        let datos = serde_json::to_vec(&ejemplo("1.2.0")).unwrap();
        let firma = firmar(&datos, &semilla);
        assert_eq!(verificar(&datos, firma.as_bytes(), &clave).unwrap(), ejemplo("1.2.0"));
        // Un byte cambiado, otra clave o una firma basura: se rechaza
        let mut alterado = datos.clone();
        alterado[10] ^= 1;
        assert!(verificar(&alterado, firma.as_bytes(), &clave).is_err());
        let otra = firmar(&datos, &[8u8; 32]);
        assert!(verificar(&datos, otra.as_bytes(), &clave).is_err());
        assert!(verificar(&datos, b"no es una firma", &clave).is_err());
        // Bien firmado pero con datos sin sentido: se rechaza
        let mut m = ejemplo("1.2.0");
        m.instalador.nombre = "..\\otro.exe".into();
        let datos = serde_json::to_vec(&m).unwrap();
        assert!(verificar(&datos, firmar(&datos, &semilla).as_bytes(), &clave).is_err());
    }

    #[test]
    fn compatibilidad() {
        let m = ejemplo("1.2.0");
        assert!(m.compatible_con("1.0.2").is_ok());
        assert!(m.compatible_con("0.9.0").is_err());
        let mut otra = ejemplo("1.2.0");
        otra.compatibilidad.arquitectura = "arm64".into();
        assert!(otra.compatible_con("1.1.0").is_err());
    }

    #[test]
    fn la_clave_del_programa_es_valida() {
        assert!(clave_publica().is_ok());
    }
}
