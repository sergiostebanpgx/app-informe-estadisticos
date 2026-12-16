//! Puente con el motor de Excel (`excel/motor.ps1`, incrustado en el ejecutable).
//! Una sola instancia de Excel a la vez en todo el proceso.

use std::fs::{self, File};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::nucleo::{Error, Resultado};
use crate::recursos::MOTOR_PS1;

static CANDADO: Mutex<()> = Mutex::new(());

/// Tiempo máximo de un trabajo de Excel (igual que la versión anterior).
pub const TIEMPO_MAX: Duration = Duration::from_secs(300);

#[cfg(windows)]
fn sin_ventana(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn sin_ventana(_cmd: &mut Command) {}

/// Ejecuta un trabajo (JSON) en Excel y devuelve el resultado del motor.
pub fn ejecutar(trabajo: &Value) -> Resultado<Value> {
    ejecutar_con_tiempo(trabajo, TIEMPO_MAX)
}

pub fn ejecutar_con_tiempo(trabajo: &Value, tiempo_max: Duration) -> Resultado<Value> {
    let _turno = CANDADO.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let tmp = tempfile::Builder::new().prefix("fcol31_").tempdir()?;
    let dir = tmp.path();
    let motor = dir.join("motor.ps1");
    let ruta_job = dir.join("trabajo.json");
    let ruta_res = dir.join("resultado.json");
    fs::write(&motor, MOTOR_PS1)?;
    fs::write(&ruta_job, serde_json::to_string(trabajo)?)?;
    let salida = dir.join("salida.txt");
    let errores = dir.join("errores.txt");

    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&motor)
        .arg("-Trabajo")
        .arg(&ruta_job)
        .arg("-Resultado")
        .arg(&ruta_res)
        .stdin(Stdio::null())
        .stdout(File::create(&salida)?)
        .stderr(File::create(&errores)?);
    sin_ventana(&mut cmd);
    let mut hijo = cmd.spawn()?;
    let inicio = Instant::now();
    loop {
        if hijo.try_wait()?.is_some() {
            break;
        }
        if inicio.elapsed() > tiempo_max {
            let _ = hijo.kill();
            let _ = hijo.wait();
            return Err(Error::interno(format!(
                "Command 'powershell.exe -File {}' timed out after {} seconds",
                motor.display(),
                tiempo_max.as_secs()
            )));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    leer_resultado(&ruta_res, &salida, &errores)
}

fn leer_resultado(ruta_res: &Path, salida: &Path, errores: &Path) -> Resultado<Value> {
    if !ruta_res.exists() {
        let err = fs::read_to_string(errores).unwrap_or_default();
        let out = fs::read_to_string(salida).unwrap_or_default();
        let detalle = if err.trim().is_empty() { out.trim().to_string() } else { err.trim().to_string() };
        return Err(Error::Excel(format!("Excel no respondió. {detalle}")));
    }
    let texto = fs::read_to_string(ruta_res)?;
    let res: Value = serde_json::from_str(texto.trim_start_matches('\u{feff}'))?;
    if res.get("ok").and_then(Value::as_bool) != Some(true) {
        let e = match res.get("error") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null) | None => "None".into(),
            Some(otro) => otro.to_string(),
        };
        return Err(Error::Excel(format!("Error de Excel: {e}")));
    }
    Ok(res)
}
