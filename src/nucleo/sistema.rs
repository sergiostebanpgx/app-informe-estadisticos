//! Integración con Windows: abrir archivos, carpetas y direcciones con el programa predeterminado
//! (equivale a `os.startfile` y a `webbrowser.open` de la versión anterior) y ubicar la carpeta
//! Documentos del usuario.

use std::ffi::OsStr;
use std::io;
use std::path::PathBuf;

#[cfg(windows)]
#[expect(unsafe_code, reason = "única llamada a la API de Windows (ShellExecuteW), aislada aquí")]
pub fn abrir(objetivo: &OsStr) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let ancho: Vec<u16> = objetivo.encode_wide().chain(Some(0)).collect();
    // SAFETY: `ancho` termina en 0 y vive durante toda la llamada; la ventana, el verbo, los
    // parámetros y la carpeta son nulos, valores que la API admite (verbo predeterminado).
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            ancho.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecuteW devuelve un valor mayor que 32 si tuvo éxito
    if (r as isize) > 32 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

#[cfg(not(windows))]
pub fn abrir(objetivo: &OsStr) -> io::Result<()> {
    std::process::Command::new("xdg-open").arg(objetivo).spawn().map(|_| ())
}

/// Carpeta «Documentos» del usuario (la misma que usa el instalador, también si OneDrive la redirige).
#[cfg(windows)]
pub fn documentos() -> Option<PathBuf> {
    carpeta_conocida(&windows_sys::Win32::UI::Shell::FOLDERID_Documents)
        .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Documents")))
}

/// Carpeta «Escritorio» del usuario (también si OneDrive la redirige).
#[cfg(windows)]
pub fn escritorio() -> Option<PathBuf> {
    carpeta_conocida(&windows_sys::Win32::UI::Shell::FOLDERID_Desktop)
        .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Desktop")))
}

#[cfg(not(windows))]
pub fn escritorio() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|p| PathBuf::from(p).join("Desktop"))
}

#[cfg(windows)]
#[expect(unsafe_code, reason = "SHGetKnownFolderPath de la API de Windows, aislada aquí")]
fn carpeta_conocida(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::SHGetKnownFolderPath;

    let mut ruta: *mut u16 = std::ptr::null_mut();
    // SAFETY: se pasa un GUID válido y un puntero de salida; si la llamada tiene éxito, `ruta` apunta a
    // una cadena terminada en 0 que se copia y se libera una sola vez con CoTaskMemFree.
    let ok = unsafe { SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut ruta) } == 0;
    let resultado = if ok && !ruta.is_null() {
        // SAFETY: `ruta` es una cadena UTF-16 terminada en 0 devuelta por la API.
        let largo = (0..).take_while(|&i| unsafe { *ruta.add(i) } != 0).count();
        // SAFETY: los `largo` elementos anteriores al 0 son válidos.
        let ancho = unsafe { std::slice::from_raw_parts(ruta, largo) };
        Some(PathBuf::from(OsString::from_wide(ancho)))
    } else {
        None
    };
    // SAFETY: libera la memoria que asignó SHGetKnownFolderPath (admite nulo).
    unsafe { CoTaskMemFree(ruta.cast()) };
    resultado
}

#[cfg(not(windows))]
pub fn documentos() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|p| PathBuf::from(p).join("Documents"))
}

/// Muestra un aviso de Windows (el programa no tiene consola).
#[cfg(windows)]
#[expect(unsafe_code, reason = "MessageBoxW de la API de Windows, aislada aquí")]
pub fn aviso(titulo: &str, texto: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MessageBoxW};
    let ancho = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (t, m) = (ancho(titulo), ancho(texto));
    // SAFETY: ambas cadenas terminan en 0 y viven durante la llamada; ventana padre nula permitida.
    unsafe { MessageBoxW(std::ptr::null_mut(), m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONINFORMATION) };
}

#[cfg(not(windows))]
pub fn aviso(titulo: &str, texto: &str) {
    eprintln!("{titulo}: {texto}");
}

/// Espera a que termine el proceso `pid` (como máximo `limite`). Verdadero si terminó o ya no existe.
#[cfg(windows)]
#[expect(unsafe_code, reason = "OpenProcess y WaitForSingleObject de la API de Windows, aisladas aquí")]
pub fn esperar_proceso(pid: u32, limite: std::time::Duration) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    // SAFETY: solo pide permiso de espera sobre un identificador de proceso; devuelve nulo si no existe.
    let h = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if h.is_null() {
        return true;
    }
    let ms = u32::try_from(limite.as_millis()).unwrap_or(u32::MAX - 1);
    // SAFETY: `h` es un identificador válido abierto arriba y se cierra una sola vez.
    let r = unsafe { WaitForSingleObject(h, ms) };
    // SAFETY: ver arriba.
    unsafe { CloseHandle(h) };
    r == WAIT_OBJECT_0
}

#[cfg(not(windows))]
pub fn esperar_proceso(pid: u32, limite: std::time::Duration) -> bool {
    let inicio = std::time::Instant::now();
    while std::path::Path::new(&format!("/proc/{pid}")).exists() {
        if inicio.elapsed() > limite {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    true
}

/// Texto de un valor del registro de Windows del usuario (HKEY_CURRENT_USER). None si no existe.
#[cfg(windows)]
#[expect(unsafe_code, reason = "RegGetValueW de la API de Windows, aislada aquí")]
pub fn leer_registro_usuario(subclave: &str, valor: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    let ancho = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (k, v) = (ancho(subclave), ancho(valor));
    let mut buf = vec![0u16; 1024];
    let mut bytes = u32::try_from(buf.len() * 2).unwrap_or(0);
    // SAFETY: cadenas terminadas en 0 y un búfer de `bytes` bytes que vive durante la llamada; la API
    // escribe como máximo ese tamaño y devuelve en `bytes` lo escrito (con el 0 final).
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            k.as_ptr(),
            v.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if r != 0 {
        return None;
    }
    let largo = (bytes as usize / 2).min(buf.len());
    let texto = buf.get(..largo)?;
    let fin = texto.iter().position(|&c| c == 0).unwrap_or(texto.len());
    Some(String::from_utf16_lossy(&texto[..fin]))
}

#[cfg(not(windows))]
pub fn leer_registro_usuario(_subclave: &str, _valor: &str) -> Option<String> {
    None
}

/// Escribe un texto en un valor del registro del usuario. Solo debe usarse sobre una clave que ya existe.
#[cfg(windows)]
#[expect(unsafe_code, reason = "RegSetKeyValueW de la API de Windows, aislada aquí")]
pub fn escribir_registro_usuario(subclave: &str, valor: &str, dato: &str) -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
    let ancho = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (k, v, d) = (ancho(subclave), ancho(valor), ancho(dato));
    let bytes = u32::try_from(d.len() * 2).unwrap_or(0);
    // SAFETY: cadenas terminadas en 0 que viven durante la llamada; `bytes` es el tamaño de `d` con su 0.
    let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), v.as_ptr(), REG_SZ, d.as_ptr().cast(), bytes) };
    r == 0
}

#[cfg(not(windows))]
pub fn escribir_registro_usuario(_subclave: &str, _valor: &str, _dato: &str) -> bool {
    false
}
