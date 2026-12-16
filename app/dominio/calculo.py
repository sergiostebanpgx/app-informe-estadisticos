"""Cálculo del formato F-COL-31: consultas del período, cuadro estadístico y armado del detalle.

Cada regla cita su fuente en el formato oficial (comentario, instrucción o fórmula) o una
decisión confirmada por el colegio (docs/FASES_1-4_Diagnostico_y_Propuesta.md, sección 10).
"""
from __future__ import annotations

import datetime as dt
import re
import unicodedata

from ..nucleo import db
from . import formato as F

TIPOS = {
    "ingreso": "Ingresos",
    "retiro": "Retiros",
    "desercion": "Desertores",
    "cambio": "Cambio grado / curso",
    "repitente": "Repitentes",
    "pendiente": "Antiguos pendientes por formalizar matrícula",
    "reprobado": "Reprobados",
    "extranjero": "Estudiantes extranjeros",
}
# Tipo de novedad -> columna del cuadro
COLUMNA_TIPO = {"pendiente": "D", "repitente": "E", "ingreso": "F", "retiro": "G",
                "desercion": "H", "reprobado": "I"}
TIPOS_MENSUALES = {"ingreso", "retiro", "desercion", "cambio", "repitente", "reprobado", "pendiente"}


# ----------------------------------------------------------------- utilidades
def normalizar(txt: str | None) -> str:
    txt = unicodedata.normalize("NFKD", txt or "").encode("ascii", "ignore").decode()
    return re.sub(r"\s+", " ", txt).strip().upper()


def parse_fecha(txt: str | None) -> dt.date | None:
    if not txt:
        return None
    for fmt in ("%Y-%m-%d", "%d-%m-%Y", "%d/%m/%Y"):
        try:
            return dt.datetime.strptime(str(txt).strip(), fmt).date()
        except ValueError:
            pass
    return None


def periodo(pid: int) -> dict:
    p = db.fila("SELECT * FROM periodo WHERE id=?", (pid,))
    if not p:
        raise KeyError(f"Período {pid} no existe")
    return p


def periodo_por_mes(anio: int, mes: int) -> dict | None:
    return db.fila("SELECT * FROM periodo WHERE anio=? AND mes=?", (anio, mes))


def mes_anterior(anio: int, mes: int) -> tuple[int, int]:
    return (anio - 1, 12) if mes == 1 else (anio, mes - 1)


def etiqueta(p: dict) -> str:
    return f"{F.MESES[p['mes'] - 1].capitalize()} {p['anio']}"


def novedades(pid: int, tipo: str | None = None) -> list[dict]:
    if tipo:
        return db.filas("SELECT * FROM novedad WHERE periodo_id=? AND tipo=? ORDER BY id", (pid, tipo))
    return db.filas("SELECT * FROM novedad WHERE periodo_id=? ORDER BY id", (pid,))


def novedades_anio(anio: int, tipos: tuple[str, ...], hasta_mes: int = 12) -> list[dict]:
    marcas = ",".join("?" * len(tipos))
    return db.filas(
        f"SELECT n.*, p.mes AS mes FROM novedad n JOIN periodo p ON p.id=n.periodo_id "
        f"WHERE p.anio=? AND p.mes<=? AND n.tipo IN ({marcas}) ORDER BY p.mes, n.id",
        (anio, hasta_mes, *tipos))


# ----------------------------------------------------------------- cuadro
def cuadro(pid: int, _memo: dict | None = None) -> dict:
    """Calcula el cuadro estadístico del período.

    Devuelve {"cursos": {curso: {C..K, C_auto, C_fuente, ...}}, "total": {C..K}, "referencia": {...}}
    """
    _memo = {} if _memo is None else _memo
    if pid in _memo:
        return _memo[pid]
    p = periodo(pid)
    cursos = {c: {k: 0 for k in "CDEFGHIJ"} for c in F.CURSOS}

    if p["origen"] == "importado":
        for r in db.filas("SELECT * FROM conteo_importado WHERE periodo_id=?", (pid,)):
            for k in "CDEFGHIJ":
                cursos[r["curso"]][k] = r[k.lower()] or 0
        for c in cursos.values():
            c.update(C_auto=None, C_fuente="importado", C_manual=c["C"], justificacion=None)
    else:
        # Columna C: Matriculados ("Iniciales o corte mes anterior", comentario C5)
        ant = periodo_por_mes(*mes_anterior(p["anio"], p["mes"]))
        k_ant = cuadro(ant["id"], _memo)["cursos"] if ant else None
        mat = {r["curso"]: r for r in db.filas("SELECT * FROM matricula WHERE periodo_id=?", (pid,))}
        for curso, c in cursos.items():
            m = mat.get(curso, {})
            auto = None
            if p["mes"] != 1 and k_ant is not None:
                auto = k_ant[curso]["K"]
            manual = m.get("valor")
            c["C_auto"] = auto
            c["C_manual"] = manual
            c["justificacion"] = m.get("justificacion")
            c["simat"] = m.get("simat")
            c["syscolegios"] = m.get("syscolegios")
            c["K_mes_anterior"] = k_ant[curso]["K"] if k_ant else None
            if manual is not None:
                c["C"] = manual
                c["C_fuente"] = "congelado" if m.get("auto") else "manual"
            elif auto is not None:
                c["C"] = auto
                c["C_fuente"] = "mes anterior"
            else:
                c["C"] = None
                c["C_fuente"] = "pendiente"
        # Columnas D a J: se calculan desde el detalle de novedades
        for n in novedades(pid):
            col = COLUMNA_TIPO.get(n["tipo"])
            if col and n["curso"] in cursos:
                cursos[n["curso"]][col] += 1
            if n["tipo"] == "cambio":
                # Instructivo D17: salida del curso -1, ingreso al curso +1
                if n["curso"] in cursos:
                    cursos[n["curso"]]["J"] -= 1
                if n["curso_destino"] in cursos:
                    cursos[n["curso_destino"]]["J"] += 1

    for c in cursos.values():
        base = c["C"] or 0
        # Fórmula oficial K = C + D + F - G - H + J (E e I no suman)
        c["K"] = base + c["D"] + c["F"] - c["G"] - c["H"] + c["J"]
    total = {k: sum((c[k] or 0) for c in cursos.values()) for k in "CDEFGHIJK"}
    res = {"periodo": p, "cursos": cursos, "total": total}
    _memo[pid] = res
    return res


# ----------------------------------------------------------------- detalle
def _texto_cambio(n: dict) -> str:
    return f"Sale de {n['curso']} e ingresa a {n['curso_destino']}"


def _fila(n: dict, g: str | None, h: str | None) -> dict:
    return {"id": n["id"], "tipo": n["tipo"], "B": n.get("fecha"), "C": n.get("codigo"), "D": n.get("curso"),
            "E": (n.get("nombres") or "").strip(), "F": n.get("di"), "G": g, "H": h}


def _ordenar(filas: list[dict]) -> list[dict]:
    # Instructivo A108: por curso (Jd01 … 1103) y dentro de cada curso alfabético por apellidos
    return sorted(filas, key=lambda f: (F.ORDEN_CURSO.get(f["D"], 999), normalizar(f["E"])))


def filas_detalle(pid: int) -> dict[str, list[dict]]:
    """Filas que se escriben en cada tabla de 'Detalle novedades', ya ordenadas."""
    p = periodo(pid)
    tablas: dict[str, list[dict]] = {t.clave: [] for t in F.TABLAS}
    for n in novedades(pid):
        t = n["tipo"]
        if t in ("ingreso", "retiro", "desercion", "repitente", "pendiente"):
            tablas[t].append(_fila(n, n["obs_lista"], n["obs_detalle"]))
        elif t == "cambio":
            # Decisión del colegio: Curso = origen; el destino va en Observación
            tablas["cambio"].append(_fila(n, _texto_cambio(n), n["obs_detalle"]))

    if p["mes"] == 12:  # Decisión del colegio: los consolidados solo se diligencian en diciembre
        anio = p["anio"]
        retiros = novedades_anio(anio, ("retiro", "desercion"))
        fecha_retiro = {}
        for r in retiros:
            fecha_retiro.setdefault(normalizar(r["di"]), r["fecha"])
        for n in novedades_anio(anio, ("desercion",)):
            tablas["cons_desercion"].append(_fila(n, n["obs_lista"], n["obs_detalle"]))
        for n in novedades_anio(anio, ("retiro",)):
            tablas["cons_retiro"].append(_fila(n, n["obs_lista"], n["obs_detalle"]))
        for n in novedades_anio(anio, ("reprobado",)):
            # Instructivo D82: si se retiró entre noviembre y diciembre se relaciona la fecha de retiro
            h = n["obs_detalle"]
            fr = fecha_retiro.get(normalizar(n["di"]))
            fr_d = parse_fecha(fr)
            if fr_d and fr_d.month in (11, 12):
                h = (f"{h}. " if h else "") + f"Fecha de retiro: {F.fecha_texto(fr_d)}"
            tablas["cons_reprobado"].append(_fila(n, n["obs_lista"], h))
        for n in novedades_anio(anio, ("ingreso", "retiro")):
            if n["alianza_colegio"]:
                g = (f"Viene del colegio Alianza {n['alianza_colegio']}" if n["tipo"] == "ingreso"
                     else f"Se trasladó al colegio Alianza {n['alianza_colegio']}")
                tablas["cons_alianza"].append(_fila(n, g, n["obs_detalle"]))
        vistos = set()
        for n in novedades_anio(anio, ("extranjero", "ingreso")):
            if not n["nacionalidad"]:
                continue
            clave = normalizar(n["di"])
            if clave in vistos:
                continue
            vistos.add(clave)
            estado = "Retirado" if clave in fecha_retiro else "Activo"
            tablas["cons_extranjero"].append(_fila(n, n["nacionalidad"], estado))

    return {k: _ordenar(v) for k, v in tablas.items()}


def distribucion(tablas: dict[str, list[dict]]) -> F.Distribucion:
    return F.Distribucion({k: len(v) for k, v in tablas.items()})
