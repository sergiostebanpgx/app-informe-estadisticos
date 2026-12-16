//! Inicio de la herramienta: levanta el servidor local y abre el navegador.

use std::ffi::OsStr;
use std::process::ExitCode;
use std::time::Duration;

use fcol31::actualizacion;
use fcol31::nucleo::Rutas;
use fcol31::nucleo::sistema;
use fcol31::web::servidor::{self, ErrorArranque};

const AYUDA: &str = "usage: EstadisticoF-COL-31 [-h] [--puerto PUERTO] [--sin-navegador] [--sin-actualizar]

Estadístico de matrículas F-COL-31 – Colegio Las Margaritas IED

options:
  -h, --help         show this help message and exit
  --puerto PUERTO
  --sin-navegador
  --sin-actualizar   no buscar versiones nuevas en GitHub al abrir";

struct Opciones {
    puerto: u16,
    sin_navegador: bool,
    sin_actualizar: bool,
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
    let op = match leer_opciones() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{}\nEstadisticoF-COL-31: error: {e}", AYUDA.lines().next().unwrap_or(""));
            return ExitCode::from(2);
        }
    };
    let rutas = match Rutas::desde_entorno() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("No se pudieron preparar las carpetas de trabajo: {e}");
            return ExitCode::FAILURE;
        }
    };
    // Instalación: buscar una versión nueva antes de abrir (nunca interrumpe trabajo en curso)
    if rutas.instalado
        && !op.sin_actualizar
        && std::env::var_os("FCOL31_SIN_ACTUALIZAR").is_none()
        && let Some(code) = actualizar()
    {
        return code;
    }
    let url = format!("http://127.0.0.1:{}/", op.puerto);
    let srv = match servidor::servir(rutas, op.puerto) {
        Ok(s) => s,
        Err(ErrorArranque::Puerto(_)) => {
            // Ya hay una instancia abierta: se usa esa en lugar de levantar otra.
            println!("La herramienta ya está abierta en {url}");
            if !op.sin_navegador {
                let _ = sistema::abrir(OsStr::new(&url));
            }
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("No se pudo iniciar la herramienta: {e}");
            return ExitCode::FAILURE;
        }
    };
    println!("Estadístico F-COL-31 v{} en {url}  (cierre esta ventana para salir)", actualizacion::version_actual());
    if !op.sin_navegador {
        let u = url.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(1));
            let _ = sistema::abrir(OsStr::new(&u));
        });
    }
    srv.atender();
    ExitCode::SUCCESS
}

/// Busca y aplica una actualización; si se instaló una versión nueva, la abre y devuelve el código de salida.
fn actualizar() -> Option<ExitCode> {
    let exe = std::env::current_exe().ok()?;
    actualizacion::limpiar_anterior(&exe);
    match actualizacion::buscar_y_aplicar(&exe) {
        Ok(Some(version)) => {
            println!("Se instaló la versión {version}. Abriendo…");
            // La versión nueva arranca en esta misma ventana con los mismos argumentos
            let args: Vec<String> = std::env::args().skip(1).collect();
            match std::process::Command::new(&exe).args(&args).arg("--sin-actualizar").status() {
                Ok(s) => Some(if s.success() { ExitCode::SUCCESS } else { ExitCode::FAILURE }),
                Err(e) => {
                    eprintln!("No se pudo abrir la versión nueva: {e}");
                    None
                }
            }
        }
        Ok(None) => None,
        Err(e) => {
            println!("No se pudieron buscar actualizaciones ({e}); se abre la versión instalada.");
            None
        }
    }
}
