//! Inicio de la herramienta: levanta el servidor local y abre el navegador.

use std::ffi::OsStr;
use std::process::ExitCode;
use std::time::Duration;

use fcol31::nucleo::Rutas;
use fcol31::web::servidor::{self, ErrorArranque};
use fcol31::web::sistema;

const AYUDA: &str = "usage: EstadisticoF-COL-31 [-h] [--puerto PUERTO] [--sin-navegador]

Estadístico de matrículas F-COL-31 – Colegio Las Margaritas IED

options:
  -h, --help         show this help message and exit
  --puerto PUERTO
  --sin-navegador";

struct Opciones {
    puerto: u16,
    sin_navegador: bool,
}

fn leer_opciones() -> Result<Opciones, String> {
    let mut op = Opciones { puerto: 8765, sin_navegador: false };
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
    println!("Estadístico F-COL-31 en {url}  (cierre esta ventana para salir)");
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
