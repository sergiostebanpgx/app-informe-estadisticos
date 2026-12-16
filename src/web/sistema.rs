//! Abrir archivos, carpetas y direcciones con el programa predeterminado de Windows
//! (equivale a `os.startfile` y a `webbrowser.open` de la versión anterior).

use std::ffi::OsStr;
use std::io;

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
