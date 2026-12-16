"""Casos de uso de los períodos: crear, consultar, fecha de corte y matriculados."""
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
from ..excel.generador import huella_datos

CAMPOS_NOVEDAD = ("tipo", "fecha", "codigo", "curso", "curso_destino", "nombres", "di",
                  "obs_lista", "obs_detalle", "alianza_colegio", "nacionalidad")


def _editable(pid: int) -> dict:
    p = R.periodo(pid)
    if p["estado"] != "borrador":
        raise ErrorNegocio("Esta versión ya fue enviada y no se puede modificar. Si piden ajustes, use «Registrar ajustes solicitados» para abrir la versión siguiente.")
    return p


# ----------------------------------------------------------------- períodos
def listar_periodos() -> list[dict]:
    out = []
    for p in db.filas("SELECT * FROM periodo ORDER BY anio DESC, mes DESC"):
        q = R.cuadro(p["id"])
        gen = db.fila("SELECT * FROM generacion WHERE periodo_id=? ORDER BY id DESC LIMIT 1", (p["id"],))
        cerradas = db.filas("SELECT version, archivo, pdf, fecha_cierre FROM version_cerrada WHERE periodo_id=? "
                            "ORDER BY version", (p["id"],))
        out.append({**p, "etiqueta": R.etiqueta(p), "total": q["total"]["K"],
                    "novedades": db.fila("SELECT COUNT(*) n FROM novedad WHERE periodo_id=?", (p["id"],))["n"],
                    "ultima_generacion": gen, "versiones_cerradas": cerradas})
    return out


def crear_periodo(anio: int, mes: int) -> dict:
    if not (2000 <= anio <= 2100 and 1 <= mes <= 12):
        raise ErrorNegocio("Año o mes inválido.")
    if R.periodo_por_mes(anio, mes):
        raise ErrorNegocio(f"El período {F.MESES[mes - 1].capitalize()} {anio} ya existe: ábralo desde la lista.")
    ant = R.periodo_por_mes(*R.mes_anterior(anio, mes))
    if mes != 1:
        if not ant:
            raise ErrorNegocio("Primero debe existir el período del mes anterior (sus totales son los matriculados de este mes).")
        if ant["estado"] == "borrador":
            raise ErrorNegocio(f"Envíe primero el período {R.etiqueta(ant)}: sus totales son los matriculados de este mes.")
    fc = F.ultimo_dia_mes(anio, mes).isoformat()
    pid = db.ejecutar("INSERT INTO periodo (anio, mes, fecha_corte, estado, version, origen, creado, actualizado) "
                      "VALUES (?,?,?,?,?,?,?,?)", (anio, mes, fc, "borrador", 0, "app", db.ahora(), db.ahora()))
    db.auditar("crear_periodo", pid, {"anio": anio, "mes": mes})
    return R.periodo(pid)


def actualizar_fecha_corte(pid: int, fecha: str):
    _editable(pid)
    d = R.parse_fecha(fecha)
    if not d:
        raise ErrorNegocio("Fecha inválida.")
    db.ejecutar("UPDATE periodo SET fecha_corte=?, actualizado=? WHERE id=?", (d.isoformat(), db.ahora(), pid))
    db.auditar("fecha_corte", pid, {"fecha": d.isoformat()})


def eliminar_periodo(pid: int):
    p = R.periodo(pid)
    if p["estado"] != "borrador" or p["version"] > 0:
        raise ErrorNegocio("Solo se puede eliminar un período en borrador que nunca se haya cerrado.")
    sig = R.periodo_por_mes(*(lambda a, m: (a + 1, 1) if m == 12 else (a, m + 1))(p["anio"], p["mes"]))
    if sig:
        raise ErrorNegocio("No se puede eliminar: existe el período siguiente.")
    db.ejecutar("DELETE FROM periodo WHERE id=?", (pid,))
    db.auditar("eliminar_periodo", pid, {"anio": p["anio"], "mes": p["mes"]})


def detalle_periodo(pid: int) -> dict:
    p = R.periodo(pid)
    q = R.cuadro(pid)
    ant = R.periodo_por_mes(*R.mes_anterior(p["anio"], p["mes"]))
    gen = db.fila("SELECT * FROM generacion WHERE periodo_id=? AND version=? ORDER BY id DESC LIMIT 1",
                  (pid, p["version"]))
    if gen:
        gen["resultado"] = json.loads(gen["resultado"])
        gen["vigente"] = gen["huella_datos"] == huella_datos(pid) if p["estado"] == "borrador" else True
    return {
        "periodo": {**p, "etiqueta": R.etiqueta(p)},
        "anterior": {**ant, "etiqueta": R.etiqueta(ant)} if ant else None,
        "cuadro": q["cursos"], "total": q["total"],
        "novedades": R.novedades(pid),
        "generacion": gen,
        "versiones_cerradas": db.filas("SELECT id, version, fecha_cierre, archivo, pdf, sha256 FROM version_cerrada "
                                       "WHERE periodo_id=? ORDER BY version", (pid,)),
        "editable": p["estado"] == "borrador",
    }


# ----------------------------------------------------------------- matriculados
def guardar_matriculas(pid: int, datos: list[dict]):
    """datos: [{curso, valor (None = automático), justificacion, simat, syscolegios}]"""
    _editable(pid)

    def entero(v, campo, curso):
        if v in (None, ""):
            return None
        try:
            n = int(str(v).strip())
        except ValueError:
            raise ErrorNegocio(f"{campo} de {curso}: '{v}' no es un número entero.")
        if n < 0:
            raise ErrorNegocio(f"{campo} de {curso}: no se permiten valores negativos.")
        return n

    with db.conexion() as con:
        for d in datos:
            curso = d.get("curso")
            if curso not in F.ORDEN_CURSO:
                raise ErrorNegocio(f"Curso inválido: {curso}")
            con.execute(
                "INSERT INTO matricula (periodo_id, curso, valor, justificacion, auto, simat, syscolegios) "
                "VALUES (?,?,?,?,0,?,?) ON CONFLICT(periodo_id, curso) DO UPDATE SET valor=excluded.valor, "
                "justificacion=excluded.justificacion, auto=0, simat=excluded.simat, syscolegios=excluded.syscolegios",
                (pid, curso, entero(d.get("valor"), "Matriculados", curso), (d.get("justificacion") or "").strip() or None,
                 entero(d.get("simat"), "SIMAT", curso), entero(d.get("syscolegios"), "Syscolegios", curso)))
        con.execute("UPDATE periodo SET actualizado=? WHERE id=?", (db.ahora(), pid))
    db.auditar("matriculados", pid, {"cursos": len(datos)})
