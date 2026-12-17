//! El actualizador: un proceso aparte que instala la versión descargada **con el programa cerrado**.
//!
//! El programa se copia a sí mismo en la caché (`actualizador.exe`) y se ejecuta con `--aplicar-actualizacion`.
//! Como corre fuera de la carpeta del programa, el instalador puede reemplazar todo sin archivos en uso. Pasos:
//!
//! 1. Espera a que el programa se cierre (60 s como máximo; si no se cierra, no toca nada).
//! 2. Vuelve a comprobar la firma del manifiesto y el SHA-256 del instalador: el archivo pudo cambiar desde la
//!    descarga. Si algo no coincide, no lo ejecuta.
//! 3. Respalda el ejecutable instalado.
//! 4. Ejecuta el instalador en modo silencioso, con su ventana de progreso. Si falla, Inno Setup deshace sus
//!    cambios y el actualizador abre la versión anterior.
//! 5. Abre la versión nueva y espera a que confirme que arrancó (`arranque.ok`). Si se cierra con error antes de
//!    confirmarlo, restaura el ejecutable respaldado y abre la versión anterior (*rollback*).
//!
//! El resultado queda en `estado.json` y la interfaz lo muestra una vez al abrir. Ningún paso espera sin límite y
//! un candado impide que corran dos actualizadores a la vez.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode};
use std::thread;
use std::time::{Duration, Instant};

use super::{Entorno, ResultadoInstalacion, ahora, guardar, manifiesto, version_actual};
use crate::nucleo::{Resultado, sistema};

/// Argumento que pone al ejecutable en modo actualizador.
pub const ARGUMENTO: &str = "--aplicar-actualizacion";
/// Archivo que escribe el programa cuando arrancó bien (contiene su versión).
pub const MARCA_ARRANQUE: &str = "arranque.ok";
const ESPERA_CIERRE: Duration = Duration::from_secs(60);
const ESPERA_INSTALADOR: Duration = Duration::from_secs(10 * 60);
const ESPERA_ARRANQUE: Duration = Duration::from_secs(90);
const CANDADO_VENCE: Duration = Duration::from_secs(15 * 60);

/// Copia este ejecutable a la caché y lo lanza en modo actualizador, independiente de este proceso.
/// Si el actualizador termina enseguida (no pudo arrancar), el programa no se cierra y avisa.
pub fn lanzar(e: &Entorno) -> Resultado<()> {
    fs::create_dir_all(&e.cache)?;
    let propio = std::env::current_exe()?;
    let copia = e.cache.join("actualizador.exe");
    fs::copy(&propio, &copia)?;
    // Compilado con el toolchain GNU, el ejecutable necesita WebView2Loader.dll a su lado para arrancar
    if let Some(dll) = propio.parent().map(|d| d.join("WebView2Loader.dll")).filter(|d| d.exists()) {
        let _ = fs::copy(dll, e.cache.join("WebView2Loader.dll"));
    }
    let mut cmd = Command::new(&copia);
    cmd.arg(ARGUMENTO)
        .arg("--pid")
        .arg(std::process::id().to_string())
        .arg("--app")
        .arg(&e.exe)
        .arg("--cache")
        .arg(&e.cache)
        .current_dir(&e.cache);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP: sigue vivo cuando el programa se cierra
        cmd.creation_flags(0x0000_0008 | 0x0000_0200);
    }
    let mut hijo = cmd.spawn()?;
    // El actualizador espera a que este programa se cierre: si ya terminó, es que no pudo arrancar
    for _ in 0..10 {
        thread::sleep(Duration::from_millis(150));
        if let Ok(Some(estado)) = hijo.try_wait() {
            return Err(crate::nucleo::Error::interno(format!(
                "No se pudo iniciar el actualizador ({estado}); no se instaló nada y el programa sigue abierto"
            )));
        }
    }
    Ok(())
}

/// Impide que corran dos actualizadores a la vez. Uno de más de 15 minutos se considera abandonado.
struct Candado(PathBuf);

impl Candado {
    fn tomar(cache: &Path) -> Option<Candado> {
        let ruta = cache.join("actualizando.candado");
        for _ in 0..2 {
            match OpenOptions::new().write(true).create_new(true).open(&ruta) {
                Ok(mut f) => {
                    let _ = write!(f, "{}", std::process::id());
                    return Some(Candado(ruta));
                }
                Err(_) => {
                    let edad = fs::metadata(&ruta).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
                    if edad.is_none_or(|d| d > CANDADO_VENCE) {
                        let _ = fs::remove_file(&ruta);
                    } else {
                        return None;
                    }
                }
            }
        }
        None
    }
}

impl Drop for Candado {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn bitacora(cache: &Path, texto: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(cache.join("actualizador.log")) {
        let _ = writeln!(f, "{} {texto}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}

fn informar(cache: &Path, exito: bool, mensaje: String) {
    bitacora(cache, &mensaje);
    guardar(cache, |g| g.resultado = Some(ResultadoInstalacion { exito, mensaje, fecha: ahora() }));
}

fn abrir(app: &Path) -> Option<Child> {
    let mut cmd = Command::new(app);
    if let Some(dir) = app.parent() {
        cmd.current_dir(dir);
    }
    cmd.spawn().ok()
}

/// Modo actualizador (`InformeEstadistico.exe --aplicar-actualizacion --pid N --app <exe> --cache <carpeta>`).
pub fn ejecutar(args: &[String]) -> ExitCode {
    let valor = |nombre: &str| args.iter().position(|a| a == nombre).and_then(|i| args.get(i + 1)).cloned();
    let (Some(pid), Some(app), Some(cache)) = (
        valor("--pid").and_then(|p| p.parse::<u32>().ok()),
        valor("--app").map(PathBuf::from),
        valor("--cache").map(PathBuf::from),
    ) else {
        return ExitCode::from(2);
    };
    let Some(_candado) = Candado::tomar(&cache) else {
        bitacora(&cache, "Ya hay otro actualizador en curso; este no hace nada.");
        return ExitCode::from(3);
    };
    let clave = match manifiesto::clave_publica() {
        Ok(c) => c,
        Err(e) => {
            informar(&cache, false, e.mensaje().to_string());
            let _ = abrir(&app);
            return ExitCode::FAILURE;
        }
    };
    let entorno = Entorno { exe: app, cache, canal: String::new(), clave };
    if aplicar(&entorno, pid) { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn correr_instalador(instalador: &Path, cache: &Path) -> Option<i32> {
    let mut cmd = Command::new(instalador);
    cmd.args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/NOCANCEL", "/CLOSEAPPLICATIONS"])
        .arg(format!("/LOG={}", cache.join("instalacion.log").display()))
        .current_dir(cache);
    let mut hijo = cmd.spawn().ok()?;
    let inicio = Instant::now();
    loop {
        match hijo.try_wait() {
            Ok(Some(estado)) => return estado.code(),
            Ok(None) if inicio.elapsed() < ESPERA_INSTALADOR => thread::sleep(Duration::from_millis(300)),
            _ => {
                let _ = hijo.kill();
                let _ = hijo.wait();
                return None;
            }
        }
    }
}

/// Espera a que la versión nueva confirme que arrancó. Falso solo si se cerró con error sin confirmarlo.
fn arranco(hijo: &mut Child, marca: &Path, version: &str) -> bool {
    let inicio = Instant::now();
    loop {
        if fs::read_to_string(marca).is_ok_and(|v| v.trim() == version) {
            return true;
        }
        match hijo.try_wait() {
            // Se cerró: si fue con error y sin confirmar el arranque, la versión nueva no funciona
            Ok(Some(estado)) => {
                return estado.success() || fs::read_to_string(marca).is_ok_and(|v| v.trim() == version);
            }
            Ok(None) if inicio.elapsed() < ESPERA_ARRANQUE => thread::sleep(Duration::from_millis(300)),
            // Sigue abierta después de la espera: está funcionando (equipo lento)
            _ => return true,
        }
    }
}

/// Instala la versión descargada. Verdadero si quedó funcionando la versión nueva.
pub fn aplicar(e: &Entorno, pid: u32) -> bool {
    let anterior = version_actual();
    let (app, cache) = (&e.exe, &e.cache);
    bitacora(cache, &format!("Actualizador {anterior}: esperando a que se cierre el programa (proceso {pid})"));
    if !sistema::esperar_proceso(pid, ESPERA_CIERRE) {
        informar(cache, false, "El programa no se cerró a tiempo; no se instaló nada.".into());
        return false;
    }
    // Todo se vuelve a comprobar justo antes de ejecutar: el archivo pudo cambiar desde que se descargó
    let Some(m) = super::descargada(e, anterior) else {
        informar(
            cache,
            false,
            format!(
                "La actualización descargada no pasó la verificación (firma o SHA-256) y no se instaló. Sigue la versión {anterior}."
            ),
        );
        let _ = abrir(app);
        return false;
    };
    let respaldo = cache.join("respaldo");
    let copia = respaldo.join("InformeEstadistico.exe");
    if let Err(err) = fs::create_dir_all(&respaldo).and_then(|()| fs::copy(app, &copia)) {
        informar(cache, false, format!("No se pudo respaldar la versión instalada ({err}); no se instaló nada."));
        let _ = abrir(app);
        return false;
    }
    bitacora(cache, &format!("Instalando la versión {} con {}", m.version, e.instalador(&m).display()));
    match correr_instalador(&e.instalador(&m), cache) {
        Some(0) => {}
        codigo => {
            let detalle = codigo.map_or_else(
                || "el instalador no terminó a tiempo y se detuvo".to_string(),
                |c| format!("el instalador terminó con el código {c}"),
            );
            informar(
                cache,
                false,
                format!("No se pudo instalar la versión {} ({detalle}). Se conserva la versión {anterior}.", m.version),
            );
            let _ = abrir(app);
            return false;
        }
    }
    // Se deja el resultado antes de abrir, para que la versión nueva lo muestre al arrancar
    let marca = cache.join(MARCA_ARRANQUE);
    let _ = fs::remove_file(&marca);
    informar(cache, true, format!("Informe Estadístico se actualizó a la versión {}.", m.version));
    if let Some(mut hijo) = abrir(app)
        && arranco(&mut hijo, &marca, &m.version)
    {
        super::limpiar_descargas(e, None);
        bitacora(cache, &format!("La versión {} arrancó correctamente", m.version));
        return true;
    }
    // La versión nueva no arranca: se restaura la anterior y se descarta lo descargado (no se ofrece de nuevo al abrir)
    super::limpiar_descargas(e, None);
    let restaurada = (0..20).any(|_| {
        let ok = fs::copy(&copia, app).is_ok();
        if !ok {
            thread::sleep(Duration::from_millis(500));
        }
        ok
    });
    if restaurada {
        informar(
            cache,
            false,
            format!("La versión {} se instaló pero no pudo abrirse; se restauró la versión {anterior}.", m.version),
        );
        let _ = abrir(app);
    } else {
        informar(
            cache,
            false,
            format!(
                "La versión {} no pudo abrirse y no se pudo restaurar la {anterior}. Instale de nuevo desde la página de versiones (sus datos se conservan).",
                m.version
            ),
        );
    }
    false
}
