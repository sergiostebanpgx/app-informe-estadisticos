@echo off
rem Compila EstadisticoF-COL-31.exe (un solo archivo, con la interfaz y el motor de Excel incluidos)
rem y lo deja en la carpeta principal del proyecto, junto al formato oficial.
rem Requiere Rust (rustup) y un compilador de C para SQLite: ver docs\MIGRACION_RUST.md, seccion 9.
set "RAIZ=%~dp0.."
cd /d "%RAIZ%"
cargo build --release || exit /b 1
copy /Y "target\release\EstadisticoF-COL-31.exe" "%RAIZ%\EstadisticoF-COL-31.exe" >nul || exit /b 1
echo Listo: %RAIZ%\EstadisticoF-COL-31.exe
