//! Actualizador contra un servidor local que imita las Releases de GitHub: consulta, firma, descarga
//! reanudable, archivos dañados, servidor caído y solo HTTPS. Sin internet.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use fcol31::actualizacion::manifiesto::{self, ARQUITECTURA, Archivo, Compatibilidad, FORMATO, Manifiesto, PRODUCTO};
use fcol31::actualizacion::{Entorno, consultar, descarga, descargada, descargar};
use sha2::{Digest, Sha256};
use tiny_http::{Header, Response, Server, StatusCode};

const SEMILLA: [u8; 32] = [42; 32];

#[derive(Clone, Copy, PartialEq)]
enum Modo {
    Normal,
    /// La primera descarga del instalador se corta después de N bytes.
    Corte(usize),
    /// El servidor no admite `Range`: siempre manda el archivo completo.
    SinRango,
}

struct Canal {
    puerto: u16,
    archivos: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    rangos: Arc<Mutex<Vec<String>>>,
}

fn encabezado(n: &str, v: &str) -> Header {
    Header::from_bytes(n.as_bytes(), v.as_bytes()).unwrap()
}

impl Canal {
    fn nuevo(modo: Modo) -> Canal {
        let server = Server::http("127.0.0.1:0").unwrap();
        let puerto = server.server_addr().to_ip().unwrap().port();
        let archivos: Arc<Mutex<HashMap<String, Vec<u8>>>> = Arc::default();
        let rangos: Arc<Mutex<Vec<String>>> = Arc::default();
        let (a, r) = (Arc::clone(&archivos), Arc::clone(&rangos));
        std::thread::spawn(move || {
            let mut cortado = false;
            for req in server.incoming_requests() {
                let ruta = req.url().to_string();
                let rango = req.headers().iter().find(|h| h.field.equiv("Range")).map(|h| h.value.to_string());
                let Some(datos) = a.lock().unwrap().get(&ruta).cloned() else {
                    let _ = req.respond(Response::from_string("no").with_status_code(404));
                    continue;
                };
                if ruta.ends_with(".exe") {
                    r.lock().unwrap().push(rango.clone().unwrap_or_default());
                }
                let desde = rango
                    .as_deref()
                    .and_then(|v| v.strip_prefix("bytes="))
                    .and_then(|v| v.trim_end_matches('-').parse::<usize>().ok())
                    .filter(|_| modo != Modo::SinRango);
                if let (Modo::Corte(n), false, true) = (modo, cortado, ruta.ends_with(".exe")) {
                    cortado = true;
                    // Anuncia el archivo completo, manda solo una parte y cierra la conexión
                    let parte = datos[..n].to_vec();
                    let resp = Response::new(
                        StatusCode(200),
                        vec![encabezado("Connection", "close")],
                        Cursor::new(parte),
                        Some(datos.len()),
                        None,
                    );
                    let _ = req.respond(resp);
                    continue;
                }
                let resp = match desde {
                    Some(d) if d < datos.len() => {
                        Response::from_data(datos[d..].to_vec()).with_status_code(206).with_header(encabezado(
                            "Content-Range",
                            &format!("bytes {d}-{}/{}", datos.len() - 1, datos.len()),
                        ))
                    }
                    Some(_) => Response::from_data(Vec::new()).with_status_code(416),
                    None => Response::from_data(datos),
                };
                let _ = req.respond(resp);
            }
        });
        Canal { puerto, archivos, rangos }
    }

    fn base(&self) -> String {
        format!("http://127.0.0.1:{}/releases", self.puerto)
    }

    fn poner(&self, ruta: &str, datos: Vec<u8>) {
        self.archivos.lock().unwrap().insert(ruta.to_string(), datos);
    }

    /// Publica una versión como lo hace GitHub Actions: instalador, manifiesto firmado y firma.
    fn publicar(&self, version: &str, instalador: &[u8], semilla: &[u8; 32]) -> Manifiesto {
        let sha: String = Sha256::digest(instalador).iter().map(|b| format!("{b:02x}")).collect();
        let m = Manifiesto {
            formato: FORMATO,
            producto: PRODUCTO.into(),
            version: version.into(),
            fecha: "2026-12-17T10:00:00Z".into(),
            notas: "### Corregido\n- Algo".into(),
            compatibilidad: Compatibilidad {
                sistema: "Windows 10 u 11".into(),
                arquitectura: ARQUITECTURA.into(),
                actualiza_desde: "1.1.0".into(),
            },
            instalador: Archivo {
                nombre: "InformeEstadistico-instalador.exe".into(),
                tamano: instalador.len() as u64,
                sha256: sha,
            },
        };
        let datos = serde_json::to_vec_pretty(&m).unwrap();
        let firma = manifiesto::firmar(&datos, semilla);
        self.poner("/releases/latest/download/actualizacion.json", datos);
        self.poner("/releases/latest/download/actualizacion.json.sig", firma.into_bytes());
        self.poner(&format!("/releases/download/v{version}/InformeEstadistico-instalador.exe"), instalador.to_vec());
        m
    }
}

fn instalador_falso(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i * 31 % 251) as u8).collect()
}

fn entorno(canal: String, dir: &tempfile::TempDir) -> Entorno {
    let clave: [u8; 32] = STANDARD.decode(manifiesto::clave_publica_de(&SEMILLA)).unwrap().try_into().unwrap();
    Entorno { exe: dir.path().join("InformeEstadistico.exe"), cache: dir.path().join("cache"), canal, clave }
}

fn agente() -> ureq::Agent {
    descarga::agente(Duration::from_secs(5)).unwrap()
}

fn parcial(e: &Entorno, version: &str) -> PathBuf {
    descarga::ruta_parcial(&e.cache.join(format!("instalador-{version}.exe")))
}

#[test]
fn detecta_descarga_y_verifica_una_version_nueva() {
    let canal = Canal::nuevo(Modo::Normal);
    let datos = instalador_falso(300_000);
    canal.publicar("1.2.0", &datos, &SEMILLA);
    let dir = tempfile::tempdir().unwrap();
    let e = entorno(canal.base(), &dir);
    let p = consultar(&agente(), &e, "1.1.0").unwrap().expect("debe encontrar la 1.2.0");
    assert_eq!(p.manifiesto.version, "1.2.0");
    let mut avances = Vec::new();
    let ruta = descargar(&agente(), &e, &p, |b, t| avances.push((b, t))).unwrap();
    assert_eq!(std::fs::read(&ruta).unwrap(), datos);
    assert_eq!(avances.last(), Some(&(300_000, 300_000)));
    // Queda lista para instalar (y se reconoce en la próxima apertura sin internet)
    assert_eq!(descargada(&e, "1.1.0").map(|m| m.version), Some("1.2.0".into()));
    // Ya instalada (o más nueva), no se ofrece
    assert!(descargada(&e, "1.2.0").is_none());
    // Lo ya verificado no se vuelve a descargar
    canal.rangos.lock().unwrap().clear();
    descargar(&agente(), &e, &p, |_, _| {}).unwrap();
    assert!(canal.rangos.lock().unwrap().is_empty());
}

#[test]
fn al_dia_sin_publicaciones_o_con_preliminares() {
    let dir = tempfile::tempdir().unwrap();
    // Sin ninguna publicación (404): está al día
    let canal = Canal::nuevo(Modo::Normal);
    let e = entorno(canal.base(), &dir);
    assert!(consultar(&agente(), &e, "1.1.0").unwrap().is_none());
    // La misma versión o una anterior: al día
    canal.publicar("1.1.0", &instalador_falso(10), &SEMILLA);
    assert!(consultar(&agente(), &e, "1.1.0").unwrap().is_none());
    assert!(consultar(&agente(), &e, "1.1.5").unwrap().is_none());
    // Una preliminar nunca se instala sola
    canal.publicar("1.3.0-beta.1", &instalador_falso(10), &SEMILLA);
    assert!(consultar(&agente(), &e, "1.1.0").unwrap().is_none());
    // Las compilaciones de desarrollo no se actualizan
    canal.publicar("9.0.0", &instalador_falso(10), &SEMILLA);
    assert!(consultar(&agente(), &e, "1.1.0-dev").unwrap().is_none());
}

#[test]
fn rechaza_un_manifiesto_sin_firma_valida() {
    let canal = Canal::nuevo(Modo::Normal);
    canal.publicar("1.2.0", &instalador_falso(1000), &[9; 32]); // firmado con otra clave
    let dir = tempfile::tempdir().unwrap();
    let e = entorno(canal.base(), &dir);
    let err = consultar(&agente(), &e, "1.1.0").unwrap_err();
    assert!(err.mensaje().contains("firma"), "{err}");
    // Sin el archivo de firma
    canal.publicar("1.2.0", &instalador_falso(1000), &SEMILLA);
    canal.archivos.lock().unwrap().remove("/releases/latest/download/actualizacion.json.sig");
    assert!(consultar(&agente(), &e, "1.1.0").unwrap_err().mensaje().contains("firma"));
}

#[test]
fn descarga_interrumpida_se_reanuda_donde_quedo() {
    let canal = Canal::nuevo(Modo::Corte(120_000));
    let datos = instalador_falso(400_000);
    canal.publicar("1.2.0", &datos, &SEMILLA);
    let dir = tempfile::tempdir().unwrap();
    let e = entorno(canal.base(), &dir);
    let p = consultar(&agente(), &e, "1.1.0").unwrap().unwrap();
    let err = descargar(&agente(), &e, &p, |_, _| {}).unwrap_err();
    assert!(err.mensaje().contains("interrump"), "{err}");
    assert_eq!(std::fs::metadata(parcial(&e, "1.2.0")).unwrap().len(), 120_000, "lo descargado se conserva");
    assert!(descargada(&e, "1.1.0").is_none(), "nada a medias queda listo para instalar");
    // Segundo intento: pide solo lo que falta
    let ruta = descargar(&agente(), &e, &p, |_, _| {}).unwrap();
    assert_eq!(std::fs::read(ruta).unwrap(), datos);
    assert_eq!(canal.rangos.lock().unwrap().last().map(String::as_str), Some("bytes=120000-"));
    assert!(!parcial(&e, "1.2.0").exists());
}

#[test]
fn si_el_servidor_no_reanuda_empieza_de_cero() {
    let canal = Canal::nuevo(Modo::SinRango);
    let datos = instalador_falso(50_000);
    canal.publicar("1.2.0", &datos, &SEMILLA);
    let dir = tempfile::tempdir().unwrap();
    let e = entorno(canal.base(), &dir);
    let p = consultar(&agente(), &e, "1.1.0").unwrap().unwrap();
    std::fs::create_dir_all(&e.cache).unwrap();
    std::fs::write(parcial(&e, "1.2.0"), &datos[..20_000]).unwrap();
    let ruta = descargar(&agente(), &e, &p, |_, _| {}).unwrap();
    assert_eq!(std::fs::read(ruta).unwrap(), datos);
}

#[test]
fn un_instalador_danado_se_descarta_y_no_queda_listo() {
    let canal = Canal::nuevo(Modo::Normal);
    let datos = instalador_falso(80_000);
    canal.publicar("1.2.0", &datos, &SEMILLA);
    // El archivo publicado cambia después de firmar (dañado o reemplazado)
    let mut otro = datos.clone();
    otro[40_000] ^= 0xff;
    canal.poner("/releases/download/v1.2.0/InformeEstadistico-instalador.exe", otro);
    let dir = tempfile::tempdir().unwrap();
    let e = entorno(canal.base(), &dir);
    let p = consultar(&agente(), &e, "1.1.0").unwrap().unwrap();
    let err = descargar(&agente(), &e, &p, |_, _| {}).unwrap_err();
    assert!(err.mensaje().contains("SHA-256"), "{err}");
    assert!(!parcial(&e, "1.2.0").exists());
    assert!(!e.cache.join("instalador-1.2.0.exe").exists());
    assert!(descargada(&e, "1.1.0").is_none());
    // Más grande de lo publicado: también se descarta
    canal.poner("/releases/download/v1.2.0/InformeEstadistico-instalador.exe", instalador_falso(90_000));
    assert!(descargar(&agente(), &e, &p, |_, _| {}).is_err());
    assert!(descargada(&e, "1.1.0").is_none());
}

#[test]
fn un_instalador_cambiado_despues_de_descargar_no_se_instala() {
    let canal = Canal::nuevo(Modo::Normal);
    canal.publicar("1.2.0", &instalador_falso(30_000), &SEMILLA);
    let dir = tempfile::tempdir().unwrap();
    let e = entorno(canal.base(), &dir);
    let p = consultar(&agente(), &e, "1.1.0").unwrap().unwrap();
    let ruta = descargar(&agente(), &e, &p, |_, _| {}).unwrap();
    assert!(descargada(&e, "1.1.0").is_some());
    let mut d = std::fs::read(&ruta).unwrap();
    d[0] ^= 1;
    std::fs::write(&ruta, d).unwrap();
    assert!(descargada(&e, "1.1.0").is_none(), "el actualizador vuelve a verificar antes de ejecutar");
}

#[test]
fn sin_conexion_informa_y_no_falla() {
    // Un puerto en el que no escucha nadie (como sin internet o con GitHub caído)
    let puerto = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let dir = tempfile::tempdir().unwrap();
    let e = entorno(format!("http://127.0.0.1:{puerto}/releases"), &dir);
    let err = consultar(&agente(), &e, "1.1.0").unwrap_err();
    assert!(err.mensaje().contains("Sin conexión"), "{err}");
    assert!(descargada(&e, "1.1.0").is_none());
}

#[test]
fn solo_https() {
    assert!(descarga::url_permitida("https://github.com/x/releases"));
    assert!(descarga::url_permitida("http://127.0.0.1:9000/releases"));
    assert!(!descarga::url_permitida("http://github.com/x/releases"));
    assert!(!descarga::url_permitida("http://127.0.0.1.ejemplo.com/releases"));
    assert!(!descarga::url_permitida("ftp://github.com"));
    let dir = tempfile::tempdir().unwrap();
    let e = entorno("http://ejemplo.com/releases".into(), &dir);
    assert!(consultar(&agente(), &e, "1.1.0").unwrap_err().mensaje().contains("HTTPS"));
}
