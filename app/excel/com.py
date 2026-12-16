"""Puente entre Python y el motor de Excel (motor.ps1)."""
from __future__ import annotations

import json
import subprocess
import tempfile
import threading
from pathlib import Path

from ..nucleo.rutas import MOTOR_EXCEL as MOTOR
_candado = threading.Lock()  # una sola instancia de Excel a la vez


class ErrorExcel(RuntimeError):
    pass


def ejecutar(trabajo: dict, tiempo_max: int = 300) -> dict:
    with _candado, tempfile.TemporaryDirectory(prefix="fcol31_") as tmp:
        ruta_job = Path(tmp) / "trabajo.json"
        ruta_res = Path(tmp) / "resultado.json"
        ruta_job.write_text(json.dumps(trabajo, ensure_ascii=False), encoding="utf-8")
        cmd = ["powershell.exe", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
               "-File", str(MOTOR), "-Trabajo", str(ruta_job), "-Resultado", str(ruta_res)]
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=tiempo_max,
                              creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        if not ruta_res.exists():
            raise ErrorExcel(f"Excel no respondió. {proc.stderr.strip() or proc.stdout.strip()}")
        res = json.loads(ruta_res.read_text(encoding="utf-8-sig"))
        if not res.get("ok"):
            raise ErrorExcel(f"Error de Excel: {res.get('error')}")
        return res
