//! Informe Estadístico: abre el programa en su propia ventana (WebView2) con la interfaz de siempre,
//! servida por el servidor local. Con `--sin-navegador` solo levanta el servidor (pruebas).
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod ventana;

use std::ffi::OsStr;
use std::process::ExitCode;

use fcol31::actualizacion;
use fcol31::nucleo::Rutas;
use fcol31::nucleo::sistema;
use fcol31::web::servidor::{self, ErrorArranque};

pub const NOMBRE: &str = "Informe Estadístico";

const AYUDA: &str = "usage: InformeEstadistico [-h] [--puerto PUERTO] [--sin-navegador] [--sin-actualizar]

Informe Estadístico – matrículas F-COL-31 – Colegio Las Margaritas IED

options:
  -h, --help         show this help message and exit
  --puerto PUERTO
  --sin-navegador    solo el servidor local, sin ventana (pruebas)
  --sin-actualizar   no buscar versiones nuevas en GitHub al abrir (se puede buscar desde Configuración)";

pub struct Opciones {
    pub puerto: u16,
    pub sin_navegador: bool,
    pub sin_actualizar: bool,
}

fn leer_opciones() -> Result<Opciones, String> {
    let mut op = Opciones { puerto: 8765, sin_navegador: false, sin_actualizar: false };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let (nombre, valor) = match a.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n.to_string(), Some(v.to_string())),
            _ => (a.clone(), None),
        };
        match nombre.as_str() {
            "-h" | "--help" => {
                println!("{AYUDA}");
                sistema::aviso(NOMBRE, AYUDA);
                std::process::exit(0);
            }
            "--sin-navegador" => op.sin_navegador = true,
            "--sin-actualizar" => op.sin_actualizar = true,
            "--puerto" => {
                let v = valor.or_else(|| args.next()).ok_or("argument --puerto: expected one argument")?;
                op.puerto = v.trim().parse().map_err(|_| format!("argument --puerto: invalid int value: '{v}'"))?;
            }
            otro => return Err(format!("unrecognized arguments: {otro}")),
        }
    }
    Ok(op)
}

fn main() -> ExitCode {
    // Modo actualizador: lo lanza el propio programa desde una copia fuera de su carpeta (ver actualizacion::aplicar)
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some(actualizacion::aplicar::ARGUMENTO) {
        return actualizacion::aplicar::ejecutar(args.get(2..).unwrap_or_default());
    }
    // Solo para las pruebas de recuperación: una versión que «no arranca» (nunca se define en un equipo real)
    if std::env::var("FCOL31_SIMULAR_FALLO_ARRANQUE").is_ok_and(|v| v == actualizacion::version_actual()) {
        return ExitCode::from(3);
    }
    let op = match leer_opciones() {
        Ok(o) => o,
        Err(e) => {
            let texto = format!("{}\nInformeEstadistico: error: {e}", AYUDA.lines().next().unwrap_or(""));
            eprintln!("{texto}");
            sistema::aviso(NOMBRE, &texto);
            return ExitCode::from(2);
        }
    };
    let rutas = match Rutas::desde_entorno() {
        Ok(r) => r,
        Err(e) => {
            sistema::aviso(NOMBRE, &format!("No se pudieron preparar las carpetas de trabajo: {e}"));
            return ExitCode::FAILURE;
        }
    };
    if op.sin_navegador {
        return solo_servidor(rutas, op.puerto);
    }
    preparar_actualizaciones(&rutas);
    let automatico = !op.sin_actualizar && std::env::var_os("FCOL31_SIN_ACTUALIZAR").is_none();
    #[cfg(windows)]
    {
        ventana::ejecutar(rutas, op.puerto, automatico)
    }
    #[cfg(not(windows))]
    {
        en_navegador(rutas, op.puerto, automatico)
    }
}

/// Solo la copia instalada con el instalador y publicada en GitHub se actualiza sola.
fn preparar_actualizaciones(rutas: &Rutas) {
    let version = actualizacion::version_actual();
    let motivo = if actualizacion::version::es_desarrollo(version) {
        Some(
            "Esta es una compilación de desarrollo: las actualizaciones automáticas solo funcionan en la copia instalada con el instalador.",
        )
    } else if !rutas.instalado {
        Some(
            "Esta copia no está instalada: instale Informe Estadístico con el instalador de la página de versiones para recibir las versiones nuevas automáticamente (sus datos se conservan).",
        )
    } else {
        None
    };
    let exe = std::env::current_exe()
        .and_then(|p| p.canonicalize())
        .map(fcol31::nucleo::rutas::quitar_prefijo_unc)
        .unwrap_or_default();
    if rutas.instalado {
        actualizacion::corregir_version_registrada();
    }
    actualizacion::iniciar(exe, motivo.map(str::to_string));
}

/// Tras levantar el servidor: confirma el arranque (lo espera el actualizador) y empieza a buscar versiones.
pub fn arranco(automatico: bool) {
    actualizacion::marcar_arranque();
    if automatico {
        actualizacion::iniciar_automatico();
    }
}

/// Solo el servidor, sin ventana ni navegador (lo usan las pruebas de paridad y rendimiento).
fn solo_servidor(rutas: Rutas, puerto: u16) -> ExitCode {
    let url = format!("http://127.0.0.1:{puerto}/");
    match servidor::servir(rutas, puerto) {
        Ok(srv) => {
            println!("{NOMBRE} v{} en {url}", actualizacion::version_actual());
            srv.atender();
            ExitCode::SUCCESS
        }
        Err(ErrorArranque::Puerto(_)) => {
            println!("La herramienta ya está abierta en {url}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("No se pudo iniciar la herramienta: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Sin WebView2: el servidor y el navegador predeterminado, como la versión anterior.
pub fn en_navegador(rutas: Rutas, puerto: u16, automatico: bool) -> ExitCode {
    let url = format!("http://127.0.0.1:{puerto}/");
    match servidor::servir(rutas, puerto) {
        Ok(srv) => {
            let _ = sistema::abrir(OsStr::new(&url));
            arranco(automatico);
            srv.atender();
            ExitCode::SUCCESS
        }
        Err(ErrorArranque::Puerto(_)) => {
            let _ = sistema::abrir(OsStr::new(&url));
            ExitCode::SUCCESS
        }
        Err(e) => {
            sistema::aviso(NOMBRE, &format!("No se pudo iniciar la herramienta: {e}"));
            ExitCode::FAILURE
        }
    }
}
