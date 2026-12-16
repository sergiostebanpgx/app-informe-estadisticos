//! Ventana propia del programa: la interfaz de siempre en WebView2 (el motor de Edge que trae Windows),
//! sin barra de direcciones ni pestañas. Al cerrar la ventana se cierra el programa.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;

use fcol31::actualizacion;
use fcol31::nucleo::{Rutas, sistema};
use fcol31::web::servidor::{self, ErrorArranque};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::IconExtWindows;
use tao::window::{Icon, WindowBuilder};
use wry::{NewWindowResponse, WebContext, WebViewBuilder};

use crate::NOMBRE;

enum Evento {
    /// Mostrar la interfaz.
    Abrir(String),
    /// Cambiar el texto de la pantalla de espera.
    Mensaje(String),
    /// Mostrar un error en la ventana.
    Error(String),
    /// Volver a la pantalla de espera con otro texto.
    Espera(String),
    /// Preguntar si se instala una versión nueva (versión, cambios).
    Preguntar(String, String),
    Salir,
}

fn escapar(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// «Hay una versión nueva»: los botones responden al programa por IPC (Actualizar ahora / Ahora no).
fn pagina_pregunta(version: &str, actual: &str, notas: &str) -> String {
    let notas = if notas.trim().is_empty() { "Mejoras y correcciones.".to_string() } else { escapar(notas) };
    format!(
        r#"<!doctype html><html lang="es"><meta charset="utf-8"><style>
html,body{{margin:0;height:100%;background:#101012;color:#fff;font:15px 'DM Sans',system-ui,'Segoe UI',sans-serif}}
main{{height:100%;display:grid;place-content:center;padding:24px;box-sizing:border-box}}
.tarjeta{{max-width:560px;background:rgba(255,255,255,.055);border:1px solid rgba(255,255,255,.09);border-radius:28px;padding:28px 30px;box-shadow:inset 0 1px 0 rgba(255,255,255,.14),0 24px 60px -20px rgba(0,0,0,.55)}}
h1{{margin:0 0 6px;font:800 26px 'Bricolage Grotesque','DM Sans',system-ui,'Segoe UI',sans-serif;letter-spacing:-.02em}}
p{{margin:0 0 14px;color:rgba(255,255,255,.66);line-height:1.5}}
pre{{margin:0 0 22px;max-height:220px;overflow:auto;white-space:pre-wrap;font:14px/1.5 'DM Sans',system-ui,'Segoe UI',sans-serif;color:#fff;background:rgba(255,255,255,.04);border-radius:16px;padding:14px 16px}}
.botones{{display:flex;gap:10px;flex-wrap:wrap}}
button{{font:600 15px 'DM Sans',system-ui,'Segoe UI',sans-serif;border-radius:999px;padding:11px 22px;cursor:pointer;border:1px solid rgba(255,255,255,.12)}}
.pri{{background:#fff;color:#101012;border-color:#fff}}.sec{{background:rgba(255,255,255,.08);color:#fff}}
button:hover{{filter:brightness(.92)}}
</style><main><div class="tarjeta">
<h1>Hay una versión nueva</h1>
<p>Informe Estadístico <b style="color:#7be3ae">{version}</b> está disponible. Usted tiene la {actual}. Sus datos no cambian.</p>
<pre>{notas}</pre>
<div class="botones"><button class="pri" onclick="window.ipc.postMessage('actualizar')">Actualizar ahora</button>
<button class="sec" onclick="window.ipc.postMessage('ahora_no')">Ahora no</button></div>
</div></main></html>"#
    )
}

/// Pantalla de espera mientras arranca (o descarga una versión nueva): mismos colores de la interfaz.
fn pagina(texto: &str, error: bool) -> String {
    let color = if error { "#ff8f8f" } else { "rgba(255,255,255,.66)" };
    let texto = texto.replace('&', "&amp;").replace('<', "&lt;");
    format!(
        r#"<!doctype html><html lang="es"><meta charset="utf-8"><style>
html,body{{margin:0;height:100%;background:#101012;color:#fff;font:15px 'DM Sans',system-ui,'Segoe UI',sans-serif}}
main{{height:100%;display:grid;place-content:center;text-align:center;gap:10px}}
h1{{margin:0;font:800 28px 'Bricolage Grotesque','DM Sans',system-ui,'Segoe UI',sans-serif;letter-spacing:-.02em}}
p{{margin:0;color:{color};max-width:560px;line-height:1.5;white-space:pre-wrap}}
</style><main><h1>Informe Estadístico</h1><p id="m">{texto}</p></main></html>"#
    )
}

fn datos_webview() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("InformeEstadistico").join("WebView2"))
}

pub fn ejecutar(rutas: Rutas, puerto: u16, actualizar: bool) -> ExitCode {
    let event_loop = EventLoopBuilder::<Evento>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let ventana = WindowBuilder::new()
        .with_title(NOMBRE)
        .with_inner_size(LogicalSize::new(1360.0, 860.0))
        .with_min_inner_size(LogicalSize::new(900.0, 600.0))
        .with_maximized(true)
        .with_window_icon(Icon::from_resource(1, None).ok())
        .build(&event_loop);
    let ventana = match ventana {
        Ok(v) => v,
        Err(_) => return crate::en_navegador(rutas, puerto),
    };
    let mut contexto = WebContext::new(datos_webview());
    // Respuestas de la pantalla «Hay una versión nueva»
    let (respuesta_tx, respuesta_rx) = mpsc::channel::<String>();
    let webview = WebViewBuilder::new_with_web_context(&mut contexto)
        .with_ipc_handler(move |mensaje| {
            let _ = respuesta_tx.send(mensaje.body().clone());
        })
        .with_html(pagina("Abriendo…", false))
        .with_background_color((16, 16, 18, 255))
        // Los enlaces que abrirían otra ventana se abren con el programa predeterminado de Windows
        .with_new_window_req_handler(|url, _| {
            let _ = sistema::abrir(OsStr::new(&url));
            NewWindowResponse::Deny
        })
        .build(&ventana);
    let webview = match webview {
        Ok(w) => w,
        Err(_) => {
            // Sin WebView2 (Windows muy antiguo): se usa el navegador, como antes
            drop(ventana);
            return crate::en_navegador(rutas, puerto);
        }
    };
    std::thread::spawn(move || arrancar(rutas, puerto, actualizar, &proxy, &respuesta_rx));
    event_loop.run(move |evento, _, flujo| {
        *flujo = ControlFlow::Wait;
        let _ = &contexto; // el contexto de WebView2 vive mientras viva la ventana
        match evento {
            Event::UserEvent(Evento::Abrir(url)) => {
                let _ = webview.load_url(&url);
            }
            Event::UserEvent(Evento::Mensaje(m)) => {
                let m = serde_json::to_string(&m).unwrap_or_default();
                let _ = webview.evaluate_script(&format!("document.getElementById('m').textContent={m}"));
            }
            Event::UserEvent(Evento::Error(m)) => {
                let _ = webview.load_html(&pagina(&m, true));
            }
            Event::UserEvent(Evento::Espera(texto)) => {
                let _ = webview.load_html(&pagina(&texto, false));
            }
            Event::UserEvent(Evento::Preguntar(version, notas)) => {
                let _ = webview.load_html(&pagina_pregunta(&version, actualizacion::version_actual(), &notas));
            }
            Event::UserEvent(Evento::Salir) | Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                *flujo = ControlFlow::Exit
            }
            _ => {}
        }
    })
}

/// Pregunta por la actualización si hay una versión nueva, levanta el servidor y avisa a la ventana qué mostrar.
fn arrancar(
    rutas: Rutas,
    puerto: u16,
    actualizar: bool,
    proxy: &EventLoopProxy<Evento>,
    respuestas: &mpsc::Receiver<String>,
) {
    if rutas.instalado {
        crear_acceso_escritorio();
    }
    if actualizar && let Some(exe) = std::env::current_exe().ok() {
        actualizacion::limpiar_anterior(&exe);
        let _ = proxy.send_event(Evento::Mensaje("Buscando actualizaciones…".into()));
        if let Ok(Some(p)) = actualizacion::buscar() {
            let _ = proxy.send_event(Evento::Preguntar(p.version.clone(), p.notas.clone()));
            if respuestas.recv().as_deref() == Ok("actualizar") {
                let _ = proxy.send_event(Evento::Espera(format!("Descargando la versión {}…", p.version)));
                match actualizacion::aplicar(&exe, &p) {
                    Ok(()) => {
                        let args: Vec<String> = std::env::args().skip(1).collect();
                        if std::process::Command::new(&exe).args(&args).arg("--sin-actualizar").spawn().is_ok() {
                            let _ = proxy.send_event(Evento::Salir);
                            return;
                        }
                    }
                    Err(e) => {
                        let _ = proxy.send_event(Evento::Espera(format!(
                            "No se pudo instalar la versión {} ({e}).\nSe abre la versión instalada…",
                            p.version
                        )));
                        actualizacion::marcar_pendiente(&p.version);
                        std::thread::sleep(std::time::Duration::from_secs(3));
                    }
                }
            } else {
                actualizacion::marcar_pendiente(&p.version);
                let _ = proxy.send_event(Evento::Espera("Abriendo…".into()));
            }
        }
    }
    let url = format!("http://127.0.0.1:{puerto}/");
    match servidor::servir(rutas, puerto) {
        Ok(srv) => {
            let _ = proxy.send_event(Evento::Abrir(url));
            srv.atender();
        }
        Err(ErrorArranque::Puerto(_)) => {
            sistema::aviso(NOMBRE, "Informe Estadístico ya está abierto en otra ventana.");
            let _ = proxy.send_event(Evento::Salir);
        }
        Err(e) => {
            let _ = proxy.send_event(Evento::Error(format!("No se pudo iniciar la herramienta:\n{e}")));
        }
    }
}

/// Acceso directo en el escritorio, una sola vez por instalación (las instalaciones anteriores a la
/// 1.0.1 no lo creaban). Si la usuaria lo borra después, no se vuelve a crear.
fn crear_acceso_escritorio() {
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(dir) = exe.parent() else { return };
    let marca = dir.join("escritorio.txt");
    if marca.exists() {
        return;
    }
    let Some(escritorio) = sistema::escritorio() else { return };
    let acceso = escritorio.join(format!("{NOMBRE}.lnk"));
    if !acceso.exists() {
        let comillas = |p: &std::path::Path| p.to_string_lossy().replace('\'', "''");
        let script = format!(
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.IconLocation='{},0';$s.Save()",
            comillas(&acceso),
            comillas(&exe),
            comillas(dir),
            comillas(&exe)
        );
        let mut cmd = std::process::Command::new("powershell.exe");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // sin ventana
        }
        let _ = cmd.status();
    }
    let _ = std::fs::write(marca, "Acceso directo del escritorio ya creado (o la usuaria lo quitó).\r\n");
}
