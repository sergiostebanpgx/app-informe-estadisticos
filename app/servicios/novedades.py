"""Casos de uso de las novedades por estudiante (registrar, editar, pegar desde Excel, buscar)."""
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
from .periodos import CAMPOS_NOVEDAD, _editable

# ----------------------------------------------------------------- novedades
def _limpiar_novedad(d: dict) -> dict:
    n = {k: (str(d.get(k)).strip() if d.get(k) not in (None, "") else None) for k in CAMPOS_NOVEDAD}
    if n["tipo"] not in R.TIPOS:
        raise ErrorNegocio(f"Tipo de novedad inválido: {n['tipo']}")
    if n["nombres"]:
        n["nombres"] = " ".join(n["nombres"].split())
    if n["fecha"]:
        f = R.parse_fecha(n["fecha"])
        if not f:
            raise ErrorNegocio(f"Fecha inválida: {n['fecha']} (use DD-MM-AAAA)")
        n["fecha"] = f.isoformat()
    if n["di"]:
        n["di"] = n["di"].replace(".", "").replace(" ", "")
    if n["tipo"] != "cambio":
        n["curso_destino"] = None
    return n


def guardar_novedad(pid: int, d: dict, nid: int | None = None) -> int:
    _editable(pid)
    n = _limpiar_novedad(d)
    if nid:
        actual = db.fila("SELECT * FROM novedad WHERE id=? AND periodo_id=?", (nid, pid))
        if not actual:
            raise ErrorNegocio("La novedad no existe en este período.")
        sets = ", ".join(f"{k}=?" for k in CAMPOS_NOVEDAD)
        db.ejecutar(f"UPDATE novedad SET {sets} WHERE id=?", (*[n[k] for k in CAMPOS_NOVEDAD], nid))
        db.auditar("editar_novedad", pid, {"id": nid, **n})
    else:
        cols = ", ".join(CAMPOS_NOVEDAD)
        nid = db.ejecutar(f"INSERT INTO novedad (periodo_id, {cols}, creado) VALUES (?, {', '.join('?' * len(CAMPOS_NOVEDAD))}, ?)",
                          (pid, *[n[k] for k in CAMPOS_NOVEDAD], db.ahora()))
        db.auditar("crear_novedad", pid, {"id": nid, **n})
    db.ejecutar("UPDATE periodo SET actualizado=? WHERE id=?", (db.ahora(), pid))
    return nid


def eliminar_novedad(pid: int, nid: int):
    _editable(pid)
    n = db.fila("SELECT * FROM novedad WHERE id=? AND periodo_id=?", (nid, pid))
    if not n:
        raise ErrorNegocio("La novedad no existe en este período.")
    db.ejecutar("DELETE FROM novedad WHERE id=?", (nid,))
    db.auditar("eliminar_novedad", pid, n)


def pegar_novedades(pid: int, tipo: str, texto: str) -> dict:
    """Carga masiva desde filas copiadas de Excel (columnas separadas por tabulador).

    Orden de columnas: Fecha, Código, Curso, Apellidos y nombres, No. DI, Observación, Detalle
    (para cambios: Fecha, Código, Curso origen, Apellidos y nombres, No. DI, Curso destino, Detalle).
    """
    _editable(pid)
    creados, errores = 0, []
    for i, linea in enumerate(texto.splitlines(), start=1):
        if not linea.strip():
            continue
        cols = [c.strip() for c in linea.split("\t")] + [""] * 7
        if i == 1 and R.normalizar(cols[0]) in ("FECHA", "NO", "#"):
            continue  # fila de encabezados
        d = {"tipo": tipo, "fecha": cols[0], "codigo": cols[1], "curso": cols[2], "nombres": cols[3], "di": cols[4]}
        if tipo == "cambio":
            d.update(curso_destino=cols[5], obs_detalle=cols[6])
        elif tipo == "extranjero":
            d.update(nacionalidad=cols[5], obs_detalle=cols[6])
        else:
            d.update(obs_lista=cols[5], obs_detalle=cols[6])
        try:
            guardar_novedad(pid, d)
            creados += 1
        except ErrorNegocio as e:
            errores.append(f"Línea {i}: {e}")
    return {"creados": creados, "errores": errores}


def buscar_estudiante(di: str) -> dict | None:
    di = (di or "").replace(".", "").replace(" ", "")
    if not di:
        return None
    return db.fila("SELECT codigo, nombres, curso, curso_destino, tipo, nacionalidad FROM novedad WHERE di=? "
                   "ORDER BY id DESC LIMIT 1", (di,))
