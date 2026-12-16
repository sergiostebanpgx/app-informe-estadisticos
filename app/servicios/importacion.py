"""Importación del cuadro de un F-COL-31 ya reportado (punto de partida del histórico)."""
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

# ----------------------------------------------------------------- importación
def importar_cuadro(ruta: Path, anio: int, mes: int, nombre: str | None = None) -> dict:
    """Carga el cuadro Estadístico de un F-COL-31 ya reportado como punto de partida del histórico."""
    if R.periodo_por_mes(anio, mes):
        raise ErrorNegocio(f"El período {F.MESES[mes - 1].capitalize()} {anio} ya existe.")
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        try:
            wb = load_workbook(ruta, data_only=True, read_only=True)
        except Exception as e:
            raise ErrorNegocio(f"No se pudo leer el archivo: {e}")
    hoja = next((n for n in wb.sheetnames if R.normalizar(n) == "ESTADISTICO"), None)
    if not hoja:
        raise ErrorNegocio("El archivo no tiene la hoja 'Estadístico'.")
    ws = wb[hoja]
    filas = list(ws.iter_rows(min_row=1, max_row=60, min_col=1, max_col=11, values_only=True))
    encabezado = next((str(v) for f in filas[:4] for v in f if isinstance(v, str) and "INFORME" in v.upper()), "")
    # Localiza cada curso en la columna B (tolera filas desplazadas)
    posiciones = {}
    for idx, f in enumerate(filas):
        b = str(f[1]).strip() if f[1] is not None else ""
        if b in F.ORDEN_CURSO:
            posiciones[b] = idx
    faltan = [c for c in F.CURSOS if c not in posiciones]
    if faltan:
        raise ErrorNegocio("El cuadro no tiene los cursos del formato V3: " + ", ".join(faltan[:8]))
    datos, avisos = {}, []
    for curso, idx in posiciones.items():
        f = filas[idx]
        valores = {}
        for j, col in enumerate("CDEFGHIJ", start=2):
            v = f[j]
            if v in (None, ""):
                v = 0
            try:
                v = int(float(v))
            except (TypeError, ValueError):
                raise ErrorNegocio(f"Curso {curso}, columna {col}: '{v}' no es numérico.")
            valores[col] = v
        k_calc = valores["C"] + valores["D"] + valores["F"] - valores["G"] - valores["H"] + valores["J"]
        k_arch = f[10]
        if isinstance(k_arch, (int, float)) and int(k_arch) != k_calc:
            avisos.append(f"{curso}: TOTAL del archivo {int(k_arch)} ≠ calculado {k_calc}")
        datos[curso] = valores
    wb.close()
    fc = F.ultimo_dia_mes(anio, mes).isoformat()
    with db.conexion() as con:
        cur = con.execute("INSERT INTO periodo (anio, mes, fecha_corte, estado, version, origen, creado, actualizado) "
                          "VALUES (?,?,?,?,?,?,?,?)", (anio, mes, fc, "importado", 0, "importado", db.ahora(), db.ahora()))
        pid = cur.lastrowid
        for curso, v in datos.items():
            con.execute("INSERT INTO conteo_importado (periodo_id, curso, c, d, e, f, g, h, i, j) VALUES (?,?,?,?,?,?,?,?,?,?)",
                        (pid, curso, *[v[k] for k in "CDEFGHIJ"]))
    db.auditar("importar", pid, {"archivo": Path(ruta).name, "encabezado": encabezado, "avisos": avisos})
    # Si el archivo trae el listado de Syscolegios (hoja «Reporte Syscolegios»), se guarda como listado
    # del período: sirve de base para comparar el mes siguiente (ADR-001).
    listado = None
    try:
        from . import syscolegios as SY
        listado = SY.guardar_listado(pid, Path(ruta), nombre or Path(ruta).name)
    except Exception:
        listado = None
    q = R.cuadro(pid)
    return {"periodo_id": pid, "total": q["total"], "encabezado": encabezado, "avisos": avisos, "listado": listado}
