@echo off
rem Compila InformeEstadistico.exe (con la interfaz, el motor de Excel, el formato oficial y el icono incluidos)
rem y lo deja en la carpeta principal del proyecto. Requiere Rust (rustup) y un compilador de C para SQLite:
rem ver docs\MIGRACION_RUST.md, seccion 9.
set "RAIZ=%~dp0.."
cd /d "%RAIZ%"
cargo build --release || exit /b 1
copy /Y "target\release\InformeEstadistico.exe" "%RAIZ%\InformeEstadistico.exe" >nul || exit /b 1
rem Con el toolchain GNU la ventana (WebView2) necesita WebView2Loader.dll junto al .exe; con MSVC
rem (el que usa la publicacion en GitHub) va dentro del ejecutable y esta copia no hace falta.
powershell -NoProfile -Command "$d = Get-ChildItem \"$env:USERPROFILE\.cargo\registry\src\" -Recurse -Filter WebView2Loader.dll -ErrorAction SilentlyContinue | Where-Object { $_.FullName -like '*\x64\*' } | Select-Object -First 1; if ($d) { Copy-Item $d.FullName '%RAIZ%\WebView2Loader.dll' -Force }"
echo Listo: %RAIZ%\InformeEstadistico.exe
