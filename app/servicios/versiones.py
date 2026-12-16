"""Versiones del reporte: enviar a revisión, registrar ajustes (V1, V2…), aprobar y cerrar (PDF)."""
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
from .periodos import _editable

# ----------------------------------------------------------------- cierre y versiones
def _solo_lectura(ruta: Path):
    if ruta.exists():
        os.chmod(ruta, stat.S_IREAD | stat.S_IRGRP | stat.S_IROTH)


def enviar_version(pid: int) -> dict:
    """Marca la versión actual como ENVIADA a revisión: congela sus datos y su Excel.

    Si los datos cambiaron desde la última generación (o no se ha generado), genera el Excel primero
    (un solo clic). No genera PDF: el PDF se genera al aprobar y cerrar.
    """
    from ..excel.generador import generar
    p = _editable(pid)
    errores = [v for v in V.validar(pid) if v["severidad"] == "error"]
    if errores:
        raise ErrorNegocio(f"No se puede enviar: hay {len(errores)} error(es) de validación.")
    gen = db.fila("SELECT * FROM generacion WHERE periodo_id=? AND version=? ORDER BY id DESC LIMIT 1",
                  (pid, p["version"]))
    if not gen or gen["huella_datos"] != huella_datos(pid):
        r = generar(pid)
        if not r.get("ok"):
            raise ErrorNegocio(r.get("mensaje") or "No fue posible generar el Excel.")
        gen = db.fila("SELECT * FROM generacion WHERE periodo_id=? AND version=? ORDER BY id DESC LIMIT 1",
                      (pid, p["version"]))
    q = R.cuadro(pid)
    snapshot = {
        "periodo": p, "cuadro": q["cursos"], "total": q["total"], "novedades": R.novedades(pid),
        "detalle": R.filas_detalle(pid), "config": db.config(),
        "generacion": json.loads(gen["resultado"]),
    }
    with db.conexion() as con:
        # Se congelan los matriculados tomados del mes anterior: una corrección posterior de otro
        # mes no altera una versión enviada.
        for curso, c in q["cursos"].items():
            if c.get("C_fuente") == "mes anterior":
                con.execute("INSERT INTO matricula (periodo_id, curso, valor, auto) VALUES (?,?,?,1) "
                            "ON CONFLICT(periodo_id, curso) DO UPDATE SET valor=excluded.valor, auto=1",
                            (pid, curso, c["C"]))
        con.execute("INSERT INTO version_cerrada (periodo_id, version, fecha_cierre, archivo, pdf, sha256, snapshot) "
                    "VALUES (?,?,?,?,?,?,?)",
                    (pid, p["version"], db.ahora(), gen["archivo"], None, gen["sha256"],
                     json.dumps(snapshot, ensure_ascii=False, default=str)))
        con.execute("UPDATE periodo SET estado='enviado', actualizado=? WHERE id=?", (db.ahora(), pid))
    _solo_lectura(REPORTES_DIR / gen["archivo"])
    db.auditar("enviar", pid, {"version": p["version"], "archivo": gen["archivo"]})
    return {"version": p["version"], "archivo": gen["archivo"]}


def solicitar_ajustes(pid: int, motivo: str) -> dict:
    """La revisión pidió ajustes: se abre la versión siguiente (V1, V2…). La versión enviada no cambia."""
    p = R.periodo(pid)
    if p["estado"] not in ("enviado", "cerrado"):
        raise ErrorNegocio("Solo se pueden registrar ajustes sobre una versión enviada o cerrada.")
    if not (motivo or "").strip():
        raise ErrorNegocio("Escriba qué ajustes solicitaron.")
    with db.conexion() as con:
        con.execute("UPDATE matricula SET valor=NULL, auto=0 WHERE periodo_id=? AND auto=1", (pid,))
        con.execute("UPDATE periodo SET estado='borrador', version=version+1, actualizado=? WHERE id=?",
                    (db.ahora(), pid))
    posteriores = db.filas("SELECT * FROM periodo WHERE (anio > ? OR (anio = ? AND mes > ?)) AND estado != 'importado'",
                           (p["anio"], p["anio"], p["mes"]))
    db.auditar("ajustes", pid, {"nueva_version": p["version"] + 1, "motivo": motivo})
    aviso = None
    if posteriores:
        aviso = ("Existen períodos posteriores (" + ", ".join(R.etiqueta(x) for x in posteriores) + "). "
                 "Si el ajuste cambia los totales, revise también esos meses: los enviados conservan sus cifras.")
    return {"version": p["version"] + 1, "aviso": aviso}


crear_correccion = solicitar_ajustes  # nombre anterior


def aprobar_y_cerrar(pid: int) -> dict:
    """La versión enviada fue aprobada: se genera el PDF definitivo y el período queda cerrado."""
    from ..excel.generador import exportar_pdf
    p = R.periodo(pid)
    if p["estado"] != "enviado":
        raise ErrorNegocio("Primero envíe la versión a revisión; al aprobarla se cierra y se genera el PDF.")
    v = db.fila("SELECT * FROM version_cerrada WHERE periodo_id=? AND version=?", (pid, p["version"]))
    if not v or not v["archivo"]:
        raise ErrorNegocio("No se encontró el Excel de la versión enviada.")
    info_gen = json.loads(v["snapshot"]).get("generacion", {})
    pdf_rel = exportar_pdf(v["archivo"], info_gen.get("detalle_vacio", False), info_gen.get("hojas_soporte") or [])
    _solo_lectura(REPORTES_DIR / pdf_rel)
    with db.conexion() as con:
        con.execute("UPDATE version_cerrada SET pdf=? WHERE id=?", (pdf_rel, v["id"]))
        con.execute("UPDATE generacion SET pdf=? WHERE periodo_id=? AND version=? AND archivo=?",
                    (pdf_rel, pid, p["version"], v["archivo"]))
        con.execute("UPDATE periodo SET estado='cerrado', actualizado=? WHERE id=?", (db.ahora(), pid))
    db.auditar("cerrar", pid, {"version": p["version"], "pdf": pdf_rel})
    return {"version": p["version"], "archivo": v["archivo"], "pdf": pdf_rel}


def cerrar_periodo(pid: int) -> dict:
    """Atajo: envía la versión en curso (si está en borrador) y la aprueba y cierra."""
    if R.periodo(pid)["estado"] == "borrador":
        enviar_version(pid)
    return aprobar_y_cerrar(pid)


def ver_version_cerrada(vid: int) -> dict:
    v = db.fila("SELECT * FROM version_cerrada WHERE id=?", (vid,))
    if not v:
        raise ErrorNegocio("Versión no encontrada.")
    v["snapshot"] = json.loads(v["snapshot"])
    return v
