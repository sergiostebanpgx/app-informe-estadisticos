"""Lectura del «LISTADO GENERAL DE ESTUDIANTES» de Syscolegios (.xlsx, .xls, .csv o la hoja dentro de un F-COL-31).

Reconoce las columnas por su nombre: Curso, Doc, Apellidos, Nombres, Código, Edad y Género.
"""
from __future__ import annotations

import csv
import re
import tempfile
import warnings
from pathlib import Path

from openpyxl import load_workbook

from ..dominio import formato as F
from ..dominio.calculo import normalizar
from ..nucleo.errores import ErrorListado

# ----------------------------------------------------------------- lectura
_CURSO_CANON = {c.upper(): c for c in F.CURSOS}


def _txt(v) -> str:
    if v is None:
        return ""
    if isinstance(v, float) and v.is_integer():
        v = int(v)
    return str(v).strip()


def _doc(v) -> str:
    return re.sub(r"[\s.]", "", _txt(v))


def _genero(v) -> str:
    t = normalizar(_txt(v))
    if t.startswith(("F", "MUJER")):
        return "F"
    if t.startswith(("MASC", "HOMBRE")) or t == "M":
        return "M"
    return ""


# Estado del estudiante en Syscolegios (columna «Estado» del Reporte mensual de matrículas, hoja BD).
# Si el archivo no trae la columna (Listado general), todos los estudiantes son activos.
ESTADO_ACTIVO = "activo"
ESTADO_PENDIENTE = "pendiente"      # «No legalizado»: antiguo pendiente por formalizar matrícula (columna D)
ESTADO_RETIRADO = "retirado"


def _estado(v) -> str:
    t = normalizar(_txt(v))
    if not t or t in ("ACTIVO", "ACTIVA", "MATRICULADO", "MATRICULADA"):
        return ESTADO_ACTIVO
    if "LEGALIZ" in t or "PENDIENTE" in t or "PREMATRICUL" in t or "FORMALIZ" in t:
        return ESTADO_PENDIENTE
    if "RETIR" in t or "CANCEL" in t or "DESERT" in t or "INACTIV" in t:
        return ESTADO_RETIRADO
    return t.lower()                    # otro estado: se conserva y no se cuenta como vigente


def _encabezados(fila) -> dict[str, int] | None:
    nombres = [normalizar(_txt(c)) for c in fila]
    cols = {}
    for i, n in enumerate(nombres):
        if n == "CURSO":
            cols["curso"] = i
        elif n in ("DOC", "DOCUMENTO", "NO DOCUMENTO", "NO. DOCUMENTO", "NUMERO DOCUMENTO", "DI", "NO. DI"):
            cols.setdefault("doc", i)
        elif n == "APELLIDOS":
            cols["apellidos"] = i
        elif n == "NOMBRES":
            cols["nombres"] = i
        elif n in ("CODIGO", "COD", "CODIGO ESTUDIANTE"):
            cols["codigo"] = i
        elif n.startswith("EDAD") and "CUENTA" not in n:
            cols.setdefault("edad", i)
        elif (n.startswith("GENERO") or n.startswith("SEXO")) and "CUENTA" not in n:
            cols.setdefault("genero", i)
        elif n in ("ESTADO", "ESTADO ESTUDIANTE", "ESTADO MATRICULA"):
            cols.setdefault("estado", i)
    return cols if {"curso", "doc", "apellidos"} <= set(cols) else None


def _de_filas(filas: list[list], hoja: str) -> dict | None:
    fecha, cols, inicio = None, None, None
    for i, fila in enumerate(filas[:40]):
        for c in fila:
            m = re.search(r"GENERADO EL\s+(\d{4}-\d{2}-\d{2})(?:\s+(\d{2}:\d{2}(?::\d{2})?))?", _txt(c).upper())
            if m:
                fecha = f"{m.group(1)} {m.group(2) or ''}".strip()
        cols = _encabezados(fila)
        if cols:
            inicio = i + 1
            break
    if not cols:
        return None
    estudiantes, errores, vacias = [], [], 0
    vistos: dict[str, int] = {}
    for j, fila in enumerate(filas[inicio:], start=inicio + 1):
        val = lambda k: fila[cols[k]] if k in cols and cols[k] < len(fila) else None
        curso_txt = _txt(val("curso"))
        if not curso_txt:
            vacias += 1
            if vacias >= 3:
                break
            continue
        vacias = 0
        curso = _CURSO_CANON.get(curso_txt.upper())
        doc = _doc(val("doc"))
        apellidos, nombres = _txt(val("apellidos")), _txt(val("nombres"))
        if not curso:
            errores.append(f"Fila {j}: curso «{curso_txt}» no existe en el formato (Jd01 … 1103).")
            continue
        if not doc:
            errores.append(f"Fila {j}: estudiante sin documento ({apellidos} {nombres}).")
            continue
        if doc in vistos:
            errores.append(f"Fila {j}: documento {doc} repetido (también en la fila {vistos[doc]}).")
            continue
        vistos[doc] = j
        edad = val("edad")
        try:
            edad = int(float(edad)) if edad not in (None, "") else None
        except (TypeError, ValueError):
            edad = None
        estudiantes.append({"curso": curso, "doc": doc, "apellidos": apellidos, "nombres": nombres,
                            "codigo": _txt(val("codigo")), "edad": edad, "genero": _genero(val("genero")),
                            "estado": _estado(val("estado"))})
    columnas = sorted(k for k in cols if k in ("edad", "genero", "estado", "codigo", "nombres"))
    return {"hoja": hoja, "fecha_generacion": fecha, "estudiantes": estudiantes, "errores": errores,
            "columnas": columnas}


def leer_listado(ruta: Path) -> dict:
    """Lee el listado desde .xlsx/.xlsm, .xls (convertido con Excel) o .csv."""
    ruta = Path(ruta)
    ext = ruta.suffix.lower()
    if ext == ".csv":
        texto = ruta.read_text(encoding="utf-8-sig", errors="replace")
        # El título («LISTADO GENERAL…») no lleva separadores: se elige el más frecuente en las primeras líneas
        muestra = "\n".join(texto.splitlines()[:15])
        separador = max(";,\t", key=muestra.count)
        filas = [list(f) for f in csv.reader(texto.splitlines(), delimiter=separador)]
        r = _de_filas(filas, "csv")
        if not r:
            raise ErrorListado("El archivo no tiene las columnas Curso, Doc y Apellidos del listado de Syscolegios.")
        return r
    if ext in (".xls", ".xlsb", ".ods"):
        from . import com as excel_com
        with tempfile.TemporaryDirectory() as tmp:
            destino = Path(tmp) / "listado.xlsx"
            excel_com.ejecutar({"archivo": str(ruta), "guardar": False, "guardar_como": str(destino)})
            return leer_listado(destino)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        try:
            wb = load_workbook(ruta, read_only=True, data_only=True)
        except Exception as e:
            raise ErrorListado(f"No se pudo leer el archivo: {e}")
    mejor = None
    for hoja in wb.sheetnames:
        filas = [list(f) for f in wb[hoja].iter_rows(values_only=True)]
        r = _de_filas(filas, hoja)
        if r and (not mejor or len(r["estudiantes"]) > len(mejor["estudiantes"])):
            mejor = r
    wb.close()
    if not mejor:
        raise ErrorListado("No se encontró el listado de estudiantes (columnas Curso, Doc, Apellidos, Nombres, "
                           "Código, Edad y Género) en ninguna hoja del archivo.")
    if not mejor["estudiantes"]:
        raise ErrorListado("El listado no tiene estudiantes.")
    return mejor
