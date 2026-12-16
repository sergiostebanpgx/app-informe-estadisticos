"""Preparación de la plantilla de trabajo a partir del formato oficial (que nunca se modifica)."""
from __future__ import annotations

import hashlib
import shutil
import warnings
from pathlib import Path

from openpyxl import load_workbook

from . import com as excel_com
from . import fidelidad

from ..dominio import formato as F
from ..nucleo.rutas import PLANTILLA_LIMPIA, plantilla_original


def sha256(ruta: Path) -> str:
    h = hashlib.sha256()
    with open(ruta, "rb") as f:
        for bloque in iter(lambda: f.read(1 << 16), b""):
            h.update(bloque)
    return h.hexdigest()


def celdas_de(rango: str) -> set[str]:
    from openpyxl.utils import range_boundaries, get_column_letter
    c1, r1, c2, r2 = range_boundaries(rango)
    return {f"{get_column_letter(c)}{r}" for r in range(r1, r2 + 1) for c in range(c1, c2 + 1)}


def preparar(forzar: bool = False) -> dict:
    """Crea la plantilla limpia (sin los datos de ejemplo) y verifica que el formato quedó intacto."""
    original = plantilla_original()
    if PLANTILLA_LIMPIA.exists() and not forzar:
        return {"plantilla": str(PLANTILLA_LIMPIA), "creada": False}
    tmp = PLANTILLA_LIMPIA.with_suffix(".tmp.xlsx")
    shutil.copy2(original, tmp)
    excel_com.ejecutar({
        "archivo": str(tmp),
        "limpiar": [{"hoja": h, "rango": r} for h, r in F.CELDAS_EJEMPLO],
        "guardar": True,
    })
    permitidas: dict[str, set[str]] = {}
    for hoja, rango in F.CELDAS_EJEMPLO:
        permitidas.setdefault(hoja, set()).update(celdas_de(rango))
    difs = fidelidad.comparar(original, tmp, permitidas=permitidas)
    if difs:
        tmp.unlink(missing_ok=True)
        raise RuntimeError(f"La limpieza alteró el formato ({len(difs)} diferencias): {difs[:40]}")
    tmp.replace(PLANTILLA_LIMPIA)
    return {"plantilla": str(PLANTILLA_LIMPIA), "creada": True,
            "sha256_original": sha256(original), "sha256_plantilla": sha256(PLANTILLA_LIMPIA)}


def leer_listas(ruta: Path | None = None) -> dict[str, list[str]]:
    """Lee los catálogos de las listas desplegables desde la hoja oculta Hoja1 del formato."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        wb = load_workbook(ruta or PLANTILLA_LIMPIA, read_only=True)
    ws = wb[F.HOJA_LISTAS]
    retiro = [ws[f"A{r}"].value for r in range(1, 14) if ws[f"A{r}"].value]
    ingreso = [ws[f"A{r}"].value for r in range(15, 21) if ws[f"A{r}"].value]
    wb.close()
    return {"motivos_retiro": retiro, "motivos_ingreso": ingreso}
