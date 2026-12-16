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
