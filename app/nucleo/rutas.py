"""Rutas de la aplicación. Todo vive dentro de la carpeta del proyecto (fácil de respaldar)."""
from __future__ import annotations

import os
import sys
from pathlib import Path

if getattr(sys, "frozen", False):  # ejecutable empaquetado con PyInstaller
    APP_DIR = Path(sys._MEIPASS) / "app"  # type: ignore[attr-defined]
    BASE_DIR = Path(sys.executable).resolve().parent
else:
    APP_DIR = Path(__file__).resolve().parent.parent      # carpeta app/
    BASE_DIR = APP_DIR.parent

BASE_DIR = Path(os.environ.get("FCOL31_BASE", BASE_DIR))

PLANTILLA_DIR = BASE_DIR / "plantilla"
DATOS_DIR = BASE_DIR / "datos"
REPORTES_DIR = BASE_DIR / "reportes"
PLANTILLA_ORIGINAL_NOMBRE = "F-COL-31_FORMATO_ESTADISTICO_MATRICULAS_COLEGIOS_V3_REVISADO.xlsx"
PLANTILLA_LIMPIA = PLANTILLA_DIR / "F-COL-31_V3_plantilla_limpia.xlsx"
DB_PATH = DATOS_DIR / "estadisticos.db"
STATIC_DIR = APP_DIR / "web" / "static"
MOTOR_EXCEL = APP_DIR / "excel" / "motor.ps1"


def plantilla_original() -> Path:
    for p in (PLANTILLA_DIR / PLANTILLA_ORIGINAL_NOMBRE, BASE_DIR / PLANTILLA_ORIGINAL_NOMBRE):
        if p.exists():
            return p
    raise FileNotFoundError(f"No se encontró el formato oficial {PLANTILLA_ORIGINAL_NOMBRE}")


for d in (PLANTILLA_DIR, DATOS_DIR, REPORTES_DIR):
    d.mkdir(parents=True, exist_ok=True)
