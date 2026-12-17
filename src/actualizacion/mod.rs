//! Actualizaciones automáticas desde GitHub Releases (ver docs/ADR-005).
//!
//! * **Consulta** (`consultar`): baja `actualizacion.json` y su firma de la última publicación estable, comprueba la
//!   firma Ed25519 con la clave del programa y compara versiones (SemVer). No envía datos del colegio.
//! * **Descarga** (`descargar`): el instalador va a `%LOCALAPPDATA%\InformeEstadistico\actualizaciones`. Se reanuda
//!   si se corta y se verifica (tamaño y SHA-256 del manifiesto firmado) antes de darlo por bueno.
//! * **Instalación** (`aplicar`): solo cuando la usuaria lo pide. Un actualizador aparte (copia de este ejecutable
//!   fuera de la carpeta del programa) espera a que el programa se cierre, vuelve a verificar todo, ejecuta el
//!   instalador, abre la versión nueva y, si no arranca, restaura la anterior.
//!
//! Todo ocurre en segundo plano: sin internet o con GitHub caído, el programa funciona igual. Solo una copia
//! **instalada** y **publicada** (no «-dev») se actualiza. Los datos de la usuaria viven en Documentos y nada de esto
//! los toca.

pub mod aplicar;
pub mod descarga;
pub mod manifiesto;
pub mod version;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::nucleo::{Error, Resultado, sistema};
use manifiesto::{ARCHIVO_FIRMA, ARCHIVO_MANIFIESTO, Manifiesto};

/// Repositorio público donde se publican las versiones.
pub const REPOSITORIO: &str = "sergiostebanpgx/app-informe-estadisticos";
/// Canal oficial: las Releases del repositorio (también es la página de versiones para la usuaria).
pub const CANAL_OFICIAL: &str = "https://github.com/sergiostebanpgx/app-informe-estadisticos/releases";
/// Clave de «Aplicaciones instaladas» que crea el instalador (su AppId).
pub const CLAVE_DESINSTALACION: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{8B1F0C2E-5A3D-4C7E-9F21-6D4B2A9E1C53}_is1";
const LIMITE_MANIFIESTO: u64 = 64 * 1024;
const INTERVALO: Duration = Duration::from_secs(6 * 60 * 60);
const ESPERA_INICIAL: Duration = Duration::from_secs(4);

/// Versión de este ejecutable (la fija la publicación; «-dev» en compilaciones locales).
pub fn version_actual() -> &'static str {
    crate::recursos::VERSION
}

/// Dónde vive cada cosa del actualizador.
#[derive(Debug, Clone)]
pub struct Entorno {
    /// Ejecutable instalado (el que se actualiza).
    pub exe: PathBuf,
    /// Estado, descargas, respaldo y actualizador. Nunca datos de la usuaria.
    pub cache: PathBuf,
    /// Base de las publicaciones: `<canal>/latest/download/<archivo>` y `<canal>/download/v<versión>/<archivo>`.
    pub canal: String,
    /// Clave pública Ed25519 con la que se comprueban los manifiestos.
    pub clave: [u8; 32],
}

impl Entorno {
    /// El del equipo: caché en `%LOCALAPPDATA%\InformeEstadistico\actualizaciones` y canal oficial
    /// (`FCOL31_CANAL_ACTUALIZACIONES` lo cambia para las pruebas; lo descargado igual debe venir firmado).
    pub fn del_sistema(exe: PathBuf) -> Resultado<Entorno> {
        let local = std::env::var_os("LOCALAPPDATA")
            .ok_or_else(|| Error::interno("No se encontró la carpeta LOCALAPPDATA del usuario"))?;
        let canal = std::env::var("FCOL31_CANAL_ACTUALIZACIONES")
            .ok()
            .map(|c| c.trim().trim_end_matches('/').to_string())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| CANAL_OFICIAL.to_string());
        if !descarga::url_permitida(&canal) {
            return Err(Error::interno("El canal de actualizaciones debe ser HTTPS"));
        }
        Ok(Entorno {
            exe,
            cache: PathBuf::from(local).join("InformeEstadistico").join("actualizaciones"),
            canal,
            clave: manifiesto::clave_publica()?,
        })
    }

    /// Instalador descargado de una versión.
    pub fn instalador(&self, m: &Manifiesto) -> PathBuf {
        self.cache.join(format!("instalador-{}.exe", m.version))
    }

    fn url_ultima(&self, archivo: &str) -> String {
        format!("{}/latest/download/{archivo}", self.canal)
    }

    fn url_instalador(&self, m: &Manifiesto) -> String {
        format!("{}/download/v{}/{}", self.canal, m.version, m.instalador.nombre)
    }
}

// ------------------------------------------------------------------ estado guardado entre sesiones

/// Lo que se recuerda entre aperturas (`estado.json` en la caché).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Guardado {
    pub ultima_comprobacion: Option<String>,
    /// Resultado de la última instalación, hasta que la interfaz lo muestre.
    pub resultado: Option<ResultadoInstalacion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultadoInstalacion {
    pub exito: bool,
    pub mensaje: String,
    pub fecha: String,
}

pub fn leer_guardado(cache: &Path) -> Guardado {
    fs::read(cache.join("estado.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Cambia el estado guardado (escritura atómica: archivo temporal y renombrar).
pub fn guardar(cache: &Path, cambio: impl FnOnce(&mut Guardado)) {
    let mut g = leer_guardado(cache);
    cambio(&mut g);
    let _ = fs::create_dir_all(cache);
    let temporal = cache.join("estado.json.tmp");
    if serde_json::to_vec_pretty(&g).ok().is_some_and(|b| fs::write(&temporal, b).is_ok()) {
        let _ = fs::rename(&temporal, cache.join("estado.json"));
    }
}

pub fn ahora() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M").to_string()
}

// ------------------------------------------------------------------ consulta y descarga

/// Publicación más nueva encontrada, con el manifiesto tal como se firmó.
#[derive(Debug, Clone)]
pub struct Encontrada {
    pub manifiesto: Manifiesto,
    pub datos: Vec<u8>,
    pub firma: Vec<u8>,
}

/// Consulta la última publicación estable. None si no hay ninguna o si no es más nueva que `actual`.
pub fn consultar(agente: &ureq::Agent, e: &Entorno, actual: &str) -> Resultado<Option<Encontrada>> {
    let Some(datos) = descarga::bajar_pequeno(agente, &e.url_ultima(ARCHIVO_MANIFIESTO), LIMITE_MANIFIESTO)? else {
        return Ok(None); // aún no hay publicaciones con este sistema
    };
    let firma = descarga::bajar_pequeno(agente, &e.url_ultima(ARCHIVO_FIRMA), LIMITE_MANIFIESTO)?
        .ok_or_else(|| Error::interno("La publicación no trae la firma de la actualización; se descartó"))?;
    let m = manifiesto::verificar(&datos, &firma, &e.clave)?;
    let estable = version::Version::leer(&m.version).is_some_and(|v| v.es_estable());
    if !estable || !version::es_mas_nueva(&m.version, actual) {
        return Ok(None);
    }
    Ok(Some(Encontrada { manifiesto: m, datos, firma }))
}

/// Descarga y verifica el instalador, y guarda junto a él el manifiesto firmado (el actualizador lo vuelve a
/// comprobar antes de ejecutar nada).
pub fn descargar(
    agente: &ureq::Agent,
    e: &Entorno,
    p: &Encontrada,
    progreso: impl FnMut(u64, u64),
) -> Resultado<PathBuf> {
    fs::create_dir_all(&e.cache)?;
    let destino = e.instalador(&p.manifiesto);
    let i = &p.manifiesto.instalador;
    descarga::bajar_verificado(agente, &e.url_instalador(&p.manifiesto), &destino, i.tamano, &i.sha256, progreso)?;
    fs::write(e.cache.join(ARCHIVO_MANIFIESTO), &p.datos)?;
    fs::write(e.cache.join(ARCHIVO_FIRMA), &p.firma)?;
    limpiar_descargas(e, Some(&destino));
    Ok(destino)
}

/// Versión ya descargada y verificada (de esta sesión o de una anterior), más nueva que `actual`.
pub fn descargada(e: &Entorno, actual: &str) -> Option<Manifiesto> {
    let datos = fs::read(e.cache.join(ARCHIVO_MANIFIESTO)).ok()?;
    let firma = fs::read(e.cache.join(ARCHIVO_FIRMA)).ok()?;
    let m = manifiesto::verificar(&datos, &firma, &e.clave).ok()?;
    if !version::es_mas_nueva(&m.version, actual) || m.compatible_con(actual).is_err() {
        return None;
    }
    descarga::verificar_archivo(&e.instalador(&m), m.instalador.tamano, &m.instalador.sha256).ok()?;
    Some(m)
}

/// Borra instaladores descargados (y sus partes) salvo `conservar`. Sin `conservar`, también el manifiesto.
pub fn limpiar_descargas(e: &Entorno, conservar: Option<&Path>) {
    let Ok(entradas) = fs::read_dir(&e.cache) else { return };
    for entrada in entradas.flatten() {
        let ruta = entrada.path();
        let nombre = entrada.file_name().to_string_lossy().into_owned();
        if nombre.starts_with("instalador-") && Some(ruta.as_path()) != conservar {
            let _ = fs::remove_file(&ruta);
        }
    }
    if conservar.is_none() {
        let _ = fs::remove_file(e.cache.join(ARCHIVO_MANIFIESTO));
        let _ = fs::remove_file(e.cache.join(ARCHIVO_FIRMA));
    }
}

/// Al abrir: borra lo descargado de versiones que ya no son más nuevas que `actual`. Conserva las descargas a
/// medias de una versión nueva, para reanudarlas.
pub fn limpiar_viejas(e: &Entorno, actual: &str) {
    let Ok(entradas) = fs::read_dir(&e.cache) else { return };
    for entrada in entradas.flatten() {
        let nombre = entrada.file_name().to_string_lossy().into_owned();
        let Some(resto) = nombre.strip_prefix("instalador-") else { continue };
        let v = resto.trim_end_matches(".parcial").trim_end_matches(".exe");
        if !version::es_mas_nueva(v, actual) {
            let _ = fs::remove_file(entrada.path());
        }
    }
    let manifiesto = fs::read(e.cache.join(ARCHIVO_MANIFIESTO)).ok();
    let vigente = manifiesto
        .and_then(|d| serde_json::from_slice::<Manifiesto>(&d).ok())
        .is_some_and(|m| version::es_mas_nueva(&m.version, actual));
    if !vigente {
        let _ = fs::remove_file(e.cache.join(ARCHIVO_MANIFIESTO));
        let _ = fs::remove_file(e.cache.join(ARCHIVO_FIRMA));
    }
}

// ------------------------------------------------------------------ estado en memoria (lo que ve la interfaz)

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fase {
    /// Aún no se ha comprobado en esta sesión.
    Inactivo,
    Buscando,
    AlDia,
    Descargando,
    /// Descargada y verificada: falta que la usuaria la instale.
    Lista,
    /// Hay una versión nueva que no puede instalarse sola (ver `mensaje`).
    Manual,
    Instalando,
    Error,
}

#[derive(Debug, Clone, Serialize)]
pub struct Disponible {
    pub version: String,
    pub notas: String,
    pub fecha: String,
    pub tamano: u64,
    pub sistema: String,
}

impl Disponible {
    fn de(m: &Manifiesto) -> Disponible {
        Disponible {
            version: m.version.clone(),
            notas: m.notas.clone(),
            fecha: m.fecha.chars().take(10).collect(),
            tamano: m.instalador.tamano,
            sistema: m.compatibilidad.sistema.clone(),
        }
    }
}

/// Estado completo para la sección «Actualizaciones» de Configuración.
#[derive(Debug, Clone, Serialize)]
pub struct Vista {
    pub habilitado: bool,
    /// Por qué no se actualiza sola esta copia (desarrollo, portátil…).
    pub motivo: Option<String>,
    pub instalada: String,
    pub fase: Fase,
    pub disponible: Option<Disponible>,
    pub descargado: u64,
    pub total: u64,
    pub ultima_comprobacion: Option<String>,
    pub mensaje: Option<String>,
    pub resultado: Option<ResultadoInstalacion>,
    pub pagina_versiones: &'static str,
}

struct Interno {
    entorno: Option<Entorno>,
    motivo: Option<String>,
    fase: Fase,
    disponible: Option<Disponible>,
    descargado: u64,
    total: u64,
    mensaje: Option<String>,
    ocupado: bool,
}

static ESTADO: Mutex<Option<Interno>> = Mutex::new(None);
type Salida = Box<dyn Fn() + Send>;
static SALIDA: Mutex<Option<Salida>> = Mutex::new(None);

fn con<R>(f: impl FnOnce(&mut Interno) -> R) -> Option<R> {
    ESTADO.lock().unwrap_or_else(PoisonError::into_inner).as_mut().map(f)
}

/// Prepara el actualizador al abrir. `motivo`: por qué esta copia no se actualiza sola (None = sí se actualiza).
pub fn iniciar(exe: PathBuf, motivo: Option<String>) {
    let (entorno, motivo) = match motivo {
        Some(m) => (None, Some(m)),
        None => match Entorno::del_sistema(exe) {
            Ok(e) => (Some(e), None),
            Err(err) => (None, Some(err.mensaje().to_string())),
        },
    };
    configurar(entorno, motivo);
}

/// Como `iniciar`, con el entorno ya armado (pruebas).
pub fn configurar(entorno: Option<Entorno>, motivo: Option<String>) {
    let mut fase = Fase::Inactivo;
    let mut disponible = None;
    if let Some(e) = &entorno {
        limpiar_anterior(&e.exe);
        match descargada(e, version_actual()) {
            Some(m) => {
                fase = Fase::Lista;
                disponible = Some(Disponible::de(&m));
            }
            None => limpiar_viejas(e, version_actual()),
        }
    }
    let interno = Interno { entorno, motivo, fase, disponible, descargado: 0, total: 0, mensaje: None, ocupado: false };
    *ESTADO.lock().unwrap_or_else(PoisonError::into_inner) = Some(interno);
}

pub fn vista() -> Vista {
    let g = ESTADO.lock().unwrap_or_else(PoisonError::into_inner);
    let instalada = version_actual().to_string();
    let Some(i) = g.as_ref() else {
        return Vista {
            habilitado: false,
            motivo: Some("Las actualizaciones no están activas en este modo.".into()),
            instalada,
            fase: Fase::Inactivo,
            disponible: None,
            descargado: 0,
            total: 0,
            ultima_comprobacion: None,
            mensaje: None,
            resultado: None,
            pagina_versiones: CANAL_OFICIAL,
        };
    };
    let guardado = i.entorno.as_ref().map(|e| leer_guardado(&e.cache)).unwrap_or_default();
    Vista {
        habilitado: i.entorno.is_some(),
        motivo: i.motivo.clone(),
        instalada,
        fase: i.fase,
        disponible: i.disponible.clone(),
        descargado: i.descargado,
        total: i.total,
        ultima_comprobacion: guardado.ultima_comprobacion,
        mensaje: i.mensaje.clone(),
        resultado: guardado.resultado,
        pagina_versiones: CANAL_OFICIAL,
    }
}

/// Versión descargada y lista para instalar (aviso al abrir y en la barra lateral).
pub fn lista() -> Option<Disponible> {
    con(|i| if i.fase == Fase::Lista { i.disponible.clone() } else { None }).flatten()
}

/// Busca una versión nueva y, si la hay, la descarga, todo en segundo plano. Devuelve el estado al instante.
pub fn buscar_en_segundo_plano() -> Vista {
    let entorno = con(|i| {
        if i.ocupado || i.fase == Fase::Instalando {
            return None;
        }
        let e = i.entorno.clone()?;
        i.ocupado = true;
        i.fase = Fase::Buscando;
        i.mensaje = None;
        Some(e)
    })
    .flatten();
    if let Some(e) = entorno {
        thread::spawn(move || {
            comprobar(&e);
            con(|i| i.ocupado = false);
        });
    }
    vista()
}

fn comprobar(e: &Entorno) {
    let actual = version_actual();
    let fallo = |err: &Error| {
        // Si ya había una versión descargada y verificada, sigue lista aunque ahora no haya internet
        let lista = descargada(e, actual);
        con(|i| match lista {
            Some(m) => {
                i.fase = Fase::Lista;
                i.disponible = Some(Disponible::de(&m));
                i.mensaje = None;
            }
            None => {
                i.fase = Fase::Error;
                i.mensaje = Some(err.mensaje().to_string());
            }
        });
    };
    let agente = match descarga::agente(Duration::from_secs(30)) {
        Ok(a) => a,
        Err(err) => return fallo(&err),
    };
    let encontrada = match consultar(&agente, e, actual) {
        Ok(r) => r,
        Err(err) => return fallo(&err),
    };
    guardar(&e.cache, |g| g.ultima_comprobacion = Some(ahora()));
    let Some(p) = encontrada else {
        limpiar_descargas(e, None);
        con(|i| {
            i.fase = Fase::AlDia;
            i.disponible = None;
        });
        return;
    };
    let disponible = Disponible::de(&p.manifiesto);
    if let Err(motivo) = p.manifiesto.compatible_con(actual) {
        con(|i| {
            i.fase = Fase::Manual;
            i.disponible = Some(disponible);
            i.mensaje = Some(motivo);
        });
        return;
    }
    con(|i| {
        i.fase = Fase::Descargando;
        i.disponible = Some(disponible);
        i.descargado = 0;
        i.total = p.manifiesto.instalador.tamano;
    });
    let r = descargar(&agente, e, &p, |bajado, total| {
        con(|i| {
            i.descargado = bajado;
            i.total = total;
        });
    });
    con(|i| match r {
        Ok(_) => {
            i.fase = Fase::Lista;
            i.mensaje = None;
        }
        Err(err) => {
            i.fase = Fase::Error;
            i.mensaje = Some(err.mensaje().to_string());
        }
    });
}

/// Comprobación automática: a los pocos segundos de abrir y luego cada 6 horas, sin bloquear nada.
pub fn iniciar_automatico() {
    if con(|i| i.entorno.is_some()) != Some(true) {
        return;
    }
    thread::spawn(|| {
        thread::sleep(ESPERA_INICIAL);
        loop {
            buscar_en_segundo_plano();
            thread::sleep(INTERVALO);
        }
    });
}

/// Lanza el actualizador con la versión descargada. El programa debe cerrarse enseguida (lo hace quien llama).
pub fn lanzar_instalacion() -> Resultado<String> {
    let e = con(|i| i.entorno.clone())
        .flatten()
        .ok_or_else(|| Error::negocio("Las actualizaciones automáticas no están activas en esta copia"))?;
    let m = descargada(&e, version_actual())
        .ok_or_else(|| Error::negocio("No hay una versión nueva descargada y verificada para instalar"))?;
    aplicar::lanzar(&e)?;
    con(|i| {
        i.fase = Fase::Instalando;
        i.mensaje = Some(format!("Instalando la versión {}…", m.version));
    });
    Ok(m.version)
}

/// Desde la interfaz: lanza el actualizador y cierra el programa un momento después (para que la respuesta llegue).
pub fn instalar_y_reiniciar() -> Resultado<Vista> {
    lanzar_instalacion()?;
    thread::spawn(|| {
        thread::sleep(Duration::from_millis(1200));
        salir();
    });
    Ok(vista())
}

/// Cómo cerrar el programa (la ventana lo registra para cerrarse de forma ordenada).
pub fn al_salir(f: Salida) {
    *SALIDA.lock().unwrap_or_else(PoisonError::into_inner) = Some(f);
}

fn salir() {
    let hay = SALIDA.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map(|f| f()).is_some();
    if hay {
        // Si la ventana no se cerró sola, se cierra el proceso igual: el actualizador lo está esperando
        thread::sleep(Duration::from_secs(15));
    }
    std::process::exit(0);
}

/// El programa ya arrancó bien: el actualizador lo usa para confirmar que la versión nueva funciona.
pub fn marcar_arranque() {
    if let Some(e) = con(|i| i.entorno.clone()).flatten() {
        let _ = fs::create_dir_all(&e.cache);
        let _ = fs::write(e.cache.join(aplicar::MARCA_ARRANQUE), version_actual());
    }
}

/// La interfaz ya mostró el resultado de la última instalación.
pub fn olvidar_resultado() {
    if let Some(e) = con(|i| i.entorno.clone()).flatten() {
        guardar(&e.cache, |g| g.resultado = None);
    }
}

/// «Aplicaciones instaladas» muestra la versión que escribió el instalador. Si el programa llegó por otro camino
/// (el actualizador de las 1.0.x o una restauración), se corrige para que Windows muestre la que está instalada.
pub fn corregir_version_registrada() {
    let v = version_actual();
    if version::es_desarrollo(v) {
        return;
    }
    if let Some(registrada) = sistema::leer_registro_usuario(CLAVE_DESINSTALACION, "DisplayVersion")
        && registrada != v
    {
        sistema::escribir_registro_usuario(CLAVE_DESINSTALACION, "DisplayVersion", v);
    }
}

/// Borra lo que dejó el actualizador de las 1.0.x (`.exe.anterior` y `.exe.nuevo` junto al programa).
pub fn limpiar_anterior(exe: &Path) {
    let _ = fs::remove_file(exe.with_extension("exe.anterior"));
    let _ = fs::remove_file(exe.with_extension("exe.nuevo"));
}
