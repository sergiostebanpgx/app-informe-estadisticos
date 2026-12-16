@echo off
rem Abre Informe Estadistico desde esta carpeta (copia portatil, con los datos en esta misma carpeta).
rem Para instalarlo en un equipo use el instalador de la ultima version:
rem https://github.com/sergiostebanpgx/app-informe-estadisticos/releases/latest
cd /d "%~dp0"
if exist "InformeEstadistico.exe" (
    start "" "InformeEstadistico.exe"
    exit /b
)
echo No se encontro InformeEstadistico.exe. Compilelo con scripts\compilar.bat
pause
