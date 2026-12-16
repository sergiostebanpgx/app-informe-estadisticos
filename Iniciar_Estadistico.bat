@echo off
rem Inicia la herramienta del Estadistico F-COL-31 y abre el navegador.
rem Deje esta ventana abierta mientras trabaja; cierrela para salir.
cd /d "%~dp0"
if exist "EstadisticoF-COL-31.exe" (
    start "" "EstadisticoF-COL-31.exe"
    exit /b
)
python -m app
if errorlevel 1 pause
