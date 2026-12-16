"""Consultas del histórico: comparación entre períodos y serie de totales."""
from __future__ import annotations

import json
import os
import stat
import warnings
from pathlib import Path

from openpyxl import load_workbook

from ..dominio import calculo as R
from ..dominio import formato as F
from ..dominio import validacion as V
from ..nucleo import db
from ..nucleo.errores import ErrorNegocio
from ..nucleo.rutas import REPORTES_DIR

# ----------------------------------------------------------------- consultas
def comparar(pid_a: int, pid_b: int) -> dict:
    a, b = R.cuadro(pid_a), R.cuadro(pid_b)
    filas = []
    for curso in F.CURSOS:
        ca, cb = a["cursos"][curso], b["cursos"][curso]
        filas.append({"curso": curso, "a": {k: ca[k] for k in "CDEFGHIJK"}, "b": {k: cb[k] for k in "CDEFGHIJK"},
                      "variacion": (cb["K"] or 0) - (ca["K"] or 0)})
    return {"a": R.etiqueta(a["periodo"]), "b": R.etiqueta(b["periodo"]), "filas": filas,
            "total_a": a["total"], "total_b": b["total"], "variacion_total": b["total"]["K"] - a["total"]["K"]}


def serie(anio: int | None = None) -> list[dict]:
    sql = "SELECT * FROM periodo" + (" WHERE anio=?" if anio else "") + " ORDER BY anio, mes"
    out = []
    for p in db.filas(sql, (anio,) if anio else ()):
        t = R.cuadro(p["id"])["total"]
        out.append({"id": p["id"], "etiqueta": R.etiqueta(p), "anio": p["anio"], "mes": p["mes"], "estado": p["estado"], **t})
    return out
