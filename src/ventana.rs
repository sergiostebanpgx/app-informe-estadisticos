//! Ventana propia del programa: la interfaz de siempre en WebView2 (el motor de Edge que trae Windows),
//! sin barra de direcciones ni pestañas. Al cerrar la ventana se cierra el programa.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::ExitCode;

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
    Salir,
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
    let webview = WebViewBuilder::new_with_web_context(&mut contexto)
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
    std::thread::spawn(move || arrancar(rutas, puerto, actualizar, &proxy));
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
            Event::UserEvent(Evento::Salir) | Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                *flujo = ControlFlow::Exit
            }
            _ => {}
        }
    })
}

/// Actualiza si hace falta y levanta el servidor; avisa a la ventana qué mostrar.
fn arrancar(rutas: Rutas, puerto: u16, actualizar: bool, proxy: &EventLoopProxy<Evento>) {
    if actualizar && let Some(exe) = std::env::current_exe().ok() {
        actualizacion::limpiar_anterior(&exe);
        let _ = proxy.send_event(Evento::Mensaje("Buscando actualizaciones…".into()));
        let aviso = |v: &str| {
            let _ = proxy.send_event(Evento::Mensaje(format!("Descargando la versión {v}…")));
        };
        if let Ok(Some(version)) = actualizacion::buscar_y_aplicar_con(&exe, aviso) {
            let _ = proxy.send_event(Evento::Mensaje(format!("Se instaló la versión {version}. Abriendo…")));
            let args: Vec<String> = std::env::args().skip(1).collect();
            if std::process::Command::new(&exe).args(&args).arg("--sin-actualizar").spawn().is_ok() {
                let _ = proxy.send_event(Evento::Salir);
                return;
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
