@echo off
rem Construye EstadisticoF-COL-31.exe (un solo archivo) en la carpeta principal del proyecto.
rem Requiere: Python 3.11+ con openpyxl y pyinstaller (pip install -r requirements.txt pyinstaller)
set "RAIZ=%~dp0.."
cd /d "%RAIZ%"
python -m PyInstaller --noconfirm --onefile --console --name EstadisticoF-COL-31 ^
  --paths "%RAIZ%" ^
  --add-data "%RAIZ%\app\web\static;app\web\static" ^
  --add-data "%RAIZ%\app\excel\motor.ps1;app\excel" ^
  --distpath "%RAIZ%" --workpath "%RAIZ%\build" --specpath "%RAIZ%\build" ^
  "%RAIZ%\scripts\lanzador.py"
