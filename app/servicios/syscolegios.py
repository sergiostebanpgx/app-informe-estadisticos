"""Casos de uso del listado de Syscolegios: cargarlo, registrar las novedades sugeridas y calcular
los matriculados de enero (ADR-001)."""
from __future__ import annotations

import datetime as dt
import json
import shutil
from collections import Counter
from pathlib import Path

from ..dominio import calculo as R
from ..dominio import formato as F
from ..dominio.conciliacion import _nombre_completo, conciliar, listado_de
from ..excel.listado import leer_listado
from ..excel.plantilla import sha256
from ..nucleo import db
from ..nucleo.errores import ErrorListado
from ..nucleo.rutas import REPORTES_DIR
from .novedades import guardar_novedad
from .periodos import guardar_matriculas

def guardar_listado(pid: int, ruta: Path, nombre_original: str) -> dict:
    p = R.periodo(pid)
    if p["estado"] not in ("borrador", "importado"):
        raise ErrorListado("La versión está enviada o cerrada: el listado ya no se puede cambiar. "
                           "Si hay ajustes, ábralos primero.")
    datos = leer_listado(ruta)
    columnas = set(datos.get("columnas") or [])

    # Syscolegios tiene dos exportaciones que se complementan: el «Reporte mensual de matrículas» (hoja BD)
    # trae el Estado pero no edad ni género, y el «Listado general de estudiantes» trae edad y género pero
    # no el estado. Si ya hay un listado del mismo mes, se completa lo que falte por documento.
    anterior = listado_de(pid)
    complementados = 0
    if anterior:
        previos = {R.normalizar(e["doc"]): e for e in anterior["estudiantes"]}
        cols_ant = set(json.loads(anterior.get("columnas") or "[]")) or {"edad", "genero"}
        for e in datos["estudiantes"]:
            a = previos.get(R.normalizar(e["doc"]))
            if not a:
                continue
            cambio = False
            for campo in ("edad", "genero"):
                if campo not in columnas and campo in cols_ant and a.get(campo) not in (None, ""):
                    e[campo] = a[campo]; cambio = True
            if "estado" not in columnas and "estado" in cols_ant and a.get("estado"):
                e["estado"] = a["estado"]; cambio = True
            complementados += cambio
        if complementados:
            columnas |= {c for c in ("edad", "genero", "estado") if c in cols_ant}

    estados = Counter(e["estado"] for e in datos["estudiantes"])
    vigentes = estados.get("activo", 0) + estados.get("pendiente", 0)
    carpeta = REPORTES_DIR / str(p["anio"]) / f"{p['mes']:02d}_{F.MESES[p['mes'] - 1]}" / "soportes"
    carpeta.mkdir(parents=True, exist_ok=True)
    marca = (datos["fecha_generacion"] or dt.datetime.now().strftime("%Y-%m-%d %H%M%S")).replace(":", "").replace(" ", "_")
    copia = carpeta / f"LISTADO_SYSCOLEGIOS_{marca}{Path(nombre_original).suffix.lower() or '.xlsx'}"
    if Path(ruta).resolve() != copia.resolve():
        shutil.copy2(ruta, copia)
    with db.conexion() as con:
        con.execute("DELETE FROM listado WHERE periodo_id=?", (pid,))
        cur = con.execute("INSERT INTO listado (periodo_id, archivo, nombre_original, hoja, fecha_generacion, sha256, total, "
                          "cargado, errores, columnas) VALUES (?,?,?,?,?,?,?,?,?,?)",
                          (pid, str(copia.relative_to(REPORTES_DIR)), nombre_original, datos["hoja"],
                           datos["fecha_generacion"], sha256(copia), vigentes, db.ahora(),
                           json.dumps(datos["errores"], ensure_ascii=False), json.dumps(sorted(columnas))))
        lid = cur.lastrowid
        con.executemany("INSERT INTO listado_estudiante (listado_id, curso, doc, apellidos, nombres, codigo, edad, genero, estado) "
                        "VALUES (?,?,?,?,?,?,?,?,?)",
                        [(lid, e["curso"], e["doc"], e["apellidos"], e["nombres"], e["codigo"], e["edad"], e["genero"],
                          e["estado"]) for e in datos["estudiantes"]])
    db.auditar("listado", pid, {"archivo": nombre_original, "filas": len(datos["estudiantes"]), "vigentes": vigentes,
                                "estados": dict(estados), "errores": len(datos["errores"]), "complementados": complementados})
    return {"total": vigentes, "filas": len(datos["estudiantes"]), "estados": dict(estados),
            "fecha_generacion": datos["fecha_generacion"], "hoja": datos["hoja"], "errores": datos["errores"],
            "columnas": sorted(columnas), "complementados": complementados}


# ----------------------------------------------------------------- acciones
def registrar_sugerencias(pid: int, tipo: str, docs: list[str]) -> dict:
    """Crea las novedades sugeridas con los datos de Syscolegios (fecha y motivo se completan después)."""
    c = conciliar(pid)
    por_doc = {R.normalizar(e["doc"]): e for e in c["sugerencias"].get(tipo, [])}
    creados = 0
    for d in docs:
        e = por_doc.get(R.normalizar(d))
        if not e:
            continue
        base = {"codigo": e["codigo"], "nombres": _nombre_completo(e), "di": e["doc"]}
        if tipo == "ingreso":
            datos = {"tipo": "ingreso", "curso": e["curso"], **base}
        elif tipo == "retiro":
            datos = {"tipo": "retiro", "curso": e["curso"], **base}
        elif tipo == "cambio":
            datos = {"tipo": "cambio", "curso": e["curso_anterior"], "curso_destino": e["curso"], **base}
        elif tipo == "repitente":
            datos = {"tipo": "repitente", "curso": e["curso"], "obs_lista": "Estudiante antiguo",
                     "obs_detalle": f"En {e['curso_anterior']} el año anterior", **base}
        elif tipo == "pendiente":
            datos = {"tipo": "pendiente", "curso": e["curso"], "obs_lista": "No legalizado en Syscolegios", **base}
        else:
            raise ErrorListado(f"Tipo de sugerencia inválido: {tipo}")
        guardar_novedad(pid, datos)
        creados += 1
    return {"creados": creados}


def matriculados_desde_listado(pid: int) -> dict:
    """Enero: matriculados iniciales tales que el TOTAL de cada curso coincida con Syscolegios.

    C = estudiantes en Syscolegios − D − F + G + H − J (según las novedades ya registradas).
    """
    p = R.periodo(pid)
    lst = listado_de(pid)
    if not lst:
        raise ErrorListado("Primero cargue el listado de Syscolegios del mes.")
    conteo = Counter(e["curso"] for e in lst["estudiantes"])
    q = R.cuadro(pid)["cursos"]
    datos, negativos = [], []
    for curso in F.CURSOS:
        c = q[curso]
        valor = conteo.get(curso, 0) - c["D"] - c["F"] + c["G"] + c["H"] - c["J"]
        if valor < 0:
            negativos.append(curso)
            valor = 0
        datos.append({"curso": curso, "valor": valor,
                      "justificacion": None if p["mes"] == 1 else "Calculado desde el listado de Syscolegios",
                      "simat": c.get("simat"), "syscolegios": conteo.get(curso, 0)})
    guardar_matriculas(pid, datos)
    return {"cursos": len(datos), "negativos": negativos}
