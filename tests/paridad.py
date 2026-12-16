"""Arnés de paridad: versión Python (referencia) frente a la versión Rust.

Levanta los dos servidores sobre copias IDÉNTICAS de los datos (base de datos real, plantilla y reportes),
ejecuta la misma secuencia de peticiones contra ambos (consultas, altas, errores, listados de Syscolegios,
importación y, con --con-excel, generación, envío y cierre con PDF) y compara las respuestas JSON, la
interfaz servida y, al final, el contenido de las dos bases de datos.

Uso:
    git worktree add <carpeta> respaldo-python-v1          (versión Python de referencia)
    cargo build --release
    python tests/paridad.py --python-ref <carpeta> --rust-exe target/release/InformeEstadistico.exe [--con-excel]

Solo usa la biblioteca estándar de Python (y openpyxl, que ya requiere la versión de referencia, para
comparar los Excel generados con --con-excel).
"""
from __future__ import annotations

import argparse
import base64
import json
import os
import re
import shutil
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[1]
VOLATILES = {"creado", "actualizado", "cargado", "fecha_cierre"}

# Cambios hechos a propósito después de la migración (no son diferencias de comportamiento por error):
# * Informe Estadístico 1.0.1: créditos y versión en la interfaz, importación de versiones enviadas (ADR-002)
#   y aviso de versión nueva (ADR-003).
INTERFAZ_CAMBIADA = {"index.html", "css/estructura.css", "css/avisos.css", "js/nucleo.js", "js/vistas/config.js",
                     "js/vistas/periodos.js", "js/vistas/periodo.js", "js/vistas/generar.js", "js/vistas/novedades.js",
                     "js/vistas/syscolegios.js"}
CAMPOS_NUEVOS = {"version", "version_disponible"}          # en /api/estado
ESPERADAS = {"eliminar período real",                     # un cuadro importado ahora se puede quitar (ADR-002)
             "febrero con enero en borrador",             # el mes siguiente exige el anterior aprobado (ADR-004)
             "crear {'anio': 2026, 'mes': 2}"}

comparaciones = 0
diferencias: list[str] = []


# ----------------------------------------------------------------- servidores
def puerto_libre() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def preparar_base(destino: Path):
    destino.mkdir(parents=True)
    shutil.copy2(RAIZ / "F-COL-31_FORMATO_ESTADISTICO_MATRICULAS_COLEGIOS_V3_REVISADO.xlsx", destino)
    shutil.copytree(RAIZ / "plantilla", destino / "plantilla")
    shutil.copytree(RAIZ / "datos", destino / "datos")
    shutil.copytree(RAIZ / "reportes", destino / "reportes")


class Servidor:
    def __init__(self, nombre, cmd, cwd, base):
        self.nombre, self.base = nombre, base
        self.puerto = puerto_libre()
        env = dict(os.environ, FCOL31_BASE=str(base), PYTHONIOENCODING="utf-8")
        self.proc = subprocess.Popen(cmd + ["--puerto", str(self.puerto), "--sin-navegador"], cwd=cwd, env=env,
                                     stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        for _ in range(200):
            try:
                self.pedir("GET", "/api/estado")
                return
            except OSError:
                time.sleep(0.1)
        raise RuntimeError(f"{nombre} no arrancó: {self.proc.stderr.read().decode(errors='replace')}")

    def pedir(self, metodo, ruta, cuerpo=None, crudo=False):
        datos = None if cuerpo is None else json.dumps(cuerpo).encode()
        req = urllib.request.Request(f"http://127.0.0.1:{self.puerto}{ruta}", data=datos, method=metodo,
                                     headers={"Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=900) as r:
                status, tipo, b = r.status, r.headers.get("Content-Type"), r.read()
        except urllib.error.HTTPError as e:
            status, tipo, b = e.code, e.headers.get("Content-Type"), e.read()
        if crudo:
            return status, tipo, b
        return status, json.loads(b.decode("utf-8")) if b else None

    def cerrar(self):
        self.proc.kill()
        self.proc.wait()


# ----------------------------------------------------------------- comparación
def es_hallazgo(x):
    return isinstance(x, dict) and "severidad" in x and "codigo" in x


def es_estudiante(x):
    return isinstance(x, dict) and "doc" in x and "curso" in x


MARCA_LISTADO = re.compile(r"LISTADO_SYSCOLEGIOS_\d{4}-\d{2}-\d{2}_\d{6}")


def normalizar(v):
    if isinstance(v, str):
        # Sin fecha de generación en el listado, la copia se nombra con la hora de carga (volátil)
        return MARCA_LISTADO.sub("LISTADO_SYSCOLEGIOS_<hora de carga>", v)
    if isinstance(v, dict):
        generacion = "huella_datos" in v
        # SHA-256 de un Excel guardado por Excel: cambia en cada guardado (fecha dcterms:modified interna)
        version = "fecha_cierre" in v
        out = {}
        for k, x in v.items():
            if k in VOLATILES or (generacion and k in ("fecha", "sha256")) or (version and k == "sha256"):
                out[k] = "<volátil>"
            elif k == "snapshot" and isinstance(x, dict):
                out[k] = normalizar(x)
            else:
                out[k] = normalizar(x)
        return out
    if isinstance(v, list):
        n = [normalizar(x) for x in v]
        # El orden entre hallazgos o estudiantes con la misma clave de orden dependía del hash de cadenas
        # de Python (aleatorio por proceso): se comparan como conjuntos con repetición.
        if n and all(es_hallazgo(x) or es_estudiante(x) for x in n):
            n = sorted(n, key=lambda x: json.dumps(x, sort_keys=True, ensure_ascii=False))
        return n
    return v


def primera_diferencia(a, b, ruta="$"):
    if type(a) is not type(b) and not (isinstance(a, (int, float)) and isinstance(b, (int, float))):
        return f"{ruta}: tipo {type(a).__name__} ≠ {type(b).__name__} ({str(a)[:120]!r} vs {str(b)[:120]!r})"
    if isinstance(a, dict):
        for k in sorted(set(a) | set(b), key=str):
            if k not in a or k not in b:
                return f"{ruta}.{k}: falta en {'Python' if k not in a else 'Rust'}"
            d = primera_diferencia(a[k], b[k], f"{ruta}.{k}")
            if d:
                return d
        return None
    if isinstance(a, list):
        if len(a) != len(b):
            return f"{ruta}: {len(a)} elementos ≠ {len(b)}"
        for i, (x, y) in enumerate(zip(a, b)):
            d = primera_diferencia(x, y, f"{ruta}[{i}]")
            if d:
                return d
        return None
    return None if a == b else f"{ruta}: {str(a)[:200]!r} ≠ {str(b)[:200]!r}"


def comparar(nombre, py, rs, metodo, ruta, cuerpo=None):
    global comparaciones
    comparaciones += 1
    if nombre in ESPERADAS:
        py.pedir(metodo, ruta, cuerpo)
        rs.pedir(metodo, ruta, cuerpo)
        print(f"  ESP {nombre} (cambio intencional)")
        return None, None
    sp, rp = py.pedir(metodo, ruta, cuerpo)
    sr, rr = rs.pedir(metodo, ruta, cuerpo)
    if isinstance(rr, dict) and ruta == "/api/estado":
        rr = {k: v for k, v in rr.items() if k not in CAMPOS_NUEVOS}
    if sp != sr:
        diferencias.append(f"[{nombre}] {metodo} {ruta}: estado HTTP {sp} ≠ {sr} | py={str(rp)[:300]} | rs={str(rr)[:300]}")
    else:
        d = primera_diferencia(normalizar(rp), normalizar(rr))
        if d:
            diferencias.append(f"[{nombre}] {metodo} {ruta}: {d}")
    print(f"  {'OK ' if not diferencias or not diferencias[-1].startswith(f'[{nombre}]') else 'DIF'} {nombre}")
    return sp, rp


def b64(ruta: Path) -> str:
    return base64.b64encode(ruta.read_bytes()).decode()


def b64_texto(t: str) -> str:
    return base64.b64encode(t.encode("utf-8")).decode()


def tablas_db(base: Path) -> dict:
    con = sqlite3.connect(base / "datos" / "estadisticos.db")
    con.row_factory = sqlite3.Row
    out = {}
    for t in ("config", "periodo", "matricula", "conteo_importado", "novedad", "generacion", "version_cerrada",
              "listado", "listado_estudiante", "auditoria"):
        filas = []
        for r in con.execute(f"SELECT * FROM {t} ORDER BY rowid"):
            d = dict(r)
            for k in list(d):
                if k in VOLATILES or k in ("fecha", "fecha_cierre", "cargado") and t != "novedad":
                    d[k] = "<volátil>"
            if t == "generacion":
                d["sha256"] = "<volátil>"
            if t in ("version_cerrada",):
                d["sha256"] = "<volátil>"
                d["snapshot"] = normalizar(json.loads(d["snapshot"]))
            if t == "auditoria" and d.get("detalle"):
                d["detalle"] = normalizar(json.loads(d["detalle"]))
            if t == "generacion":
                d["resultado"] = json.loads(d["resultado"])
            filas.append(normalizar(d))
        out[t] = filas
    con.close()
    return out


# ----------------------------------------------------------------- secuencia
def ejecutar(py: Servidor, rs: Servidor, con_excel: bool):
    print("Interfaz (archivos estáticos): bytes idénticos al original guardado en git y mismo tipo MIME")
    global comparaciones
    for f in sorted((RAIZ / "web").rglob("*")):
        if f.is_file():
            rel = f.relative_to(RAIZ / "web").as_posix()
            # Rust sirve los bytes exactos de web/ (los archivos originales movidos con git mv, sin cambios).
            # La referencia Python, extraída por git con autocrlf, puede tener otros fines de línea.
            original = f.read_bytes()
            a, b = py.pedir("GET", "/" + rel, crudo=True), rs.pedir("GET", "/" + rel, crudo=True)
            comparaciones += 1
            mismo_texto = a[2].replace(b"\r\n", b"\n") == b[2].replace(b"\r\n", b"\n")
            if rel in INTERFAZ_CAMBIADA:
                continue
            if a[:2] != b[:2] or b[2] != original or not mismo_texto:
                diferencias.append(f"[estático] /{rel}: {a[:2]} ≠ {b[:2]} o contenido distinto del original")
    for rel in ("/no-existe.css", "/../datos/estadisticos.db", "/js/"):
        a, b = py.pedir("GET", rel, crudo=True), rs.pedir("GET", rel, crudo=True)
        comparaciones += 1
        if a[:2] != b[:2] or (a[0] == 200 and a[2].replace(b"\r\n", b"\n") != b[2].replace(b"\r\n", b"\n")):
            diferencias.append(f"[estático] {rel}: {a[0]} ≠ {b[0]}")

    print("Consultas sobre los datos reales")
    for ruta in ("/api/estado", "/api/periodos", "/api/periodos/1", "/api/periodos/2", "/api/periodos/1/validar",
                 "/api/periodos/2/validar", "/api/periodos/1/detalle", "/api/periodos/2/detalle",
                 "/api/periodos/1/syscolegios", "/api/periodos/2/syscolegios", "/api/serie", "/api/serie?anio=2026",
                 "/api/serie?anio=", "/api/comparar?a=1&b=2", "/api/estudiante?di=", "/api/versiones/1",
                 "/api/periodos/999", "/api/comparar", "/api/comparar?a=x&b=1", "/api/nada"):
        comparar(f"GET {ruta}", py, rs, "GET", ruta)
    _, det = py.pedir("GET", "/api/periodos/2")
    for n in det["novedades"][:3]:
        comparar("estudiante", py, rs, "GET", f"/api/estudiante?di={n['di']}")
    comparar("POST estático", py, rs, "POST", "/index.html", {})
    _, listado = py.pedir("GET", "/api/periodos/2/syscolegios")
    if listado.get("listado"):
        rel = listado["listado"]["archivo"]
        a = py.pedir("GET", "/descargar?archivo=" + urllib.request.quote(rel), crudo=True)
        b = rs.pedir("GET", "/descargar?archivo=" + urllib.request.quote(rel), crudo=True)
        comparaciones += 1
        if a != b:
            diferencias.append(f"[descargar] {rel}: {a[:2]} ≠ {b[:2]}")
    comparar("descargar fuera de reportes", py, rs, "GET", "/descargar?archivo=..%5Cdatos%5Cestadisticos.db")

    print("Configuración y períodos")
    _, est = py.pedir("GET", "/api/estado")
    cfg = dict(est["config"], ignorada="x", oferta=" 520 ")
    comparar("config", py, rs, "POST", "/api/config", cfg)
    for cuerpo in ({"anio": 2026, "mes": 2}, {"anio": 1999, "mes": 1}, {"anio": "x", "mes": 1}, {},
                   {"anio": 2030, "mes": 13}, {"anio": "2030", "mes": "1"}, {"anio": 2030, "mes": 1}):
        comparar(f"crear {cuerpo}", py, rs, "POST", "/api/periodos", cuerpo)
    _, ps = py.pedir("GET", "/api/periodos")
    pid = next(p["id"] for p in ps if (p["anio"], p["mes"]) == (2030, 1))
    base = f"/api/periodos/{pid}"
    comparar("validar vacío", py, rs, "GET", base + "/validar")
    cursos = est["cursos"]
    comparar("matrículas inválidas", py, rs, "POST", base + "/matriculas",
             {"datos": [{"curso": "101", "valor": "abc"}]})
    comparar("matrículas negativas", py, rs, "POST", base + "/matriculas", {"datos": [{"curso": "101", "simat": -1}]})
    comparar("matrículas curso", py, rs, "POST", base + "/matriculas", {"datos": [{"curso": "Noveno A", "valor": 1}]})
    comparar("matrículas", py, rs, "POST", base + "/matriculas",
             {"datos": [{"curso": c, "valor": 10, "justificacion": "  ", "simat": 10 if c == "101" else None,
                         "syscolegios": "11" if c == "201" else ""} for c in cursos]})
    comparar("fecha corte inválida", py, rs, "POST", base + "/fecha", {"fecha": "31-02-2030"})
    comparar("fecha corte", py, rs, "POST", base + "/fecha", {"fecha": "30/01/2030"})
    comparar("fecha corte fin de mes", py, rs, "POST", base + "/fecha", {"fecha": "2030-01-31"})

    print("Novedades (válidas e inválidas, como en las pruebas del dominio y P04)")
    novs = [
        {"tipo": "ingreso", "fecha": "10-01-2030", "codigo": "1", "curso": "101", "nombres": "  prueba   ana ", "di": "1.0 01", "obs_lista": "Tutela"},
        {"tipo": "retiro", "fecha": "2030-01-11", "codigo": "2", "curso": "201", "nombres": "PRUEBA 2", "di": "2", "obs_lista": "Cambio de ciudad"},
        {"tipo": "cambio", "fecha": "12/01/2030", "codigo": "3", "curso": "301", "nombres": "PRUEBA 3", "di": "3", "curso_destino": "302"},
        {"tipo": "repitente", "fecha": "10-01-2030", "codigo": "4", "curso": "101", "nombres": "PRUEBA 4", "di": "4", "obs_lista": "Estudiante antiguo"},
        {"tipo": "pendiente", "fecha": "10-01-2030", "codigo": "5", "curso": "401", "nombres": "PRUEBA 5", "di": "5"},
        {"tipo": "retiro", "fecha": "05-01-2030", "codigo": "6", "curso": "Noveno A", "nombres": "PRUEBA CURSO MALO", "di": "6"},
        {"tipo": "retiro", "fecha": "06-01-2030", "codigo": "7", "curso": "101", "nombres": "PRUEBA LISTA", "di": "7", "obs_lista": "Se fue"},
        {"tipo": "retiro", "fecha": "07-01-2030", "codigo": "8", "curso": "101", "nombres": "PRUEBA DOBLE", "di": "7", "obs_lista": "Otro"},
        {"tipo": "ingreso", "fecha": "15-02-2030", "codigo": "9", "curso": "201", "nombres": "PRUEBA FECHA", "di": "9", "obs_lista": "Tutela"},
        {"tipo": "ingreso", "fecha": "15-12-2029", "codigo": "9", "curso": "201", "nombres": "PRUEBA FECHA ANT", "di": "19", "obs_lista": "Unificación de hermanos"},
        {"tipo": "repitente", "fecha": "10-01-2030", "codigo": "10", "curso": "301", "nombres": "PRUEBA REP A", "di": "10"},
        {"tipo": "repitente", "fecha": "10-01-2030", "codigo": "11", "curso": "301", "nombres": "PRUEBA REP B", "di": "11"},
        {"tipo": "reprobado", "fecha": "10-01-2030", "codigo": "12", "curso": "401", "nombres": "PRUEBA REPROB", "di": "12"},
        {"tipo": "cambio", "fecha": "10-01-2030", "codigo": "13", "curso": "501", "nombres": "PRUEBA CAMBIO", "di": "13", "curso_destino": "501"},
        {"tipo": "desercion", "fecha": "10-01-2030", "curso": "601", "nombres": "", "di": "8"},
        {"tipo": "desercion", "fecha": "10-01-2030", "curso": "601", "nombres": "DOBLE", "di": "2", "obs_lista": "Inasistencia"},
        {"tipo": "extranjero", "fecha": "10-01-2030", "curso": "701", "nombres": "PRUEBA EXT", "di": "14"},
        {"tipo": "ingreso", "curso": "101", "alianza_colegio": "Jaime Garzón", "nacionalidad": "Venezolana", "di": "15"},
    ]
    for i, n in enumerate(novs):
        comparar(f"novedad {i}", py, rs, "POST", base + "/novedades", n)
    for n in ({"tipo": "otro"}, {"tipo": "ingreso", "fecha": "32-01-2030"}, {"curso": "101"}, {"tipo": None}):
        comparar(f"novedad inválida {n}", py, rs, "POST", base + "/novedades", n)
    comparar("validar con errores", py, rs, "GET", base + "/validar")
    comparar("detalle", py, rs, "GET", base + "/detalle")
    _, d = py.pedir("GET", base)
    nid = d["novedades"][0]["id"]
    comparar("editar novedad", py, rs, "PUT", f"{base}/novedades/{nid}",
             dict(novs[0], nombres="ZAPATA PRUEBA ANA", obs_detalle="Soporte"))
    comparar("editar inexistente", py, rs, "PUT", f"{base}/novedades/99999", novs[0])
    comparar("eliminar novedad", py, rs, "DELETE", f"{base}/novedades/{d['novedades'][-1]['id']}")
    comparar("eliminar inexistente", py, rs, "DELETE", f"{base}/novedades/99999")
    pegado = ("Fecha\tCódigo\tCurso\tNombres\tDI\tObs\tDetalle\n"
              "20-01-2030\t30\t102\tPEGADO UNO\t3001\tTutela\t\n\n"
              "21-01-2030\t31\t103\tPEGADO DOS\t3002\tReintegro\tDetalle\r\n"
              "fecha mala\t32\t103\tPEGADO TRES\t3003\tTutela\t\n")
    comparar("pegar", py, rs, "POST", base + "/pegar", {"tipo": "ingreso", "texto": pegado})
    comparar("pegar cambios", py, rs, "POST", base + "/pegar",
             {"tipo": "cambio", "texto": "22-01-2030\t40\t102\tCAMBIO PEGADO\t4001\t103\t"})
    comparar("pegar sin texto", py, rs, "POST", base + "/pegar", {"tipo": "ingreso"})
    comparar("período 2030-01", py, rs, "GET", base)
    comparar("validar", py, rs, "GET", base + "/validar")
    comparar("febrero con enero en borrador", py, rs, "POST", "/api/periodos", {"anio": 2030, "mes": 2})
    comparar("ajustes en borrador", py, rs, "POST", base + "/ajustes", {"motivo": "x"})
    comparar("aprobar en borrador", py, rs, "POST", base + "/aprobar", {})
    comparar("generar con errores", py, rs, "POST", base + "/generar", {})
    comparar("enviar con errores", py, rs, "POST", base + "/enviar", {})

    print("Listado de Syscolegios (CSV y Excel real)")
    csv = ("LISTADO GENERAL DE ESTUDIANTES GENERADO EL 2030-01-30 10:00:00\n"
           "Curso;Doc;Apellidos;Nombres;Codigo;Edad del Estudiante;Género del Estudiante\n"
           "101;1001;PEREZ;ANA;00010;6;Femenino\n101;1001;REPETIDO;X;1;6;F\njd01;1002;GOMEZ;LUIS;00011;4;Masculino\n"
           "Noveno A;1003;RUIZ;EVA;00012;14;Femenino\n201;;SIN;DOC;1;7;M\n301;3;PRUEBA;3;0003;;\n")
    comparar("listado csv", py, rs, "POST", base + "/listado", {"nombre": "carpeta\\listado.CSV", "contenido": b64_texto(csv)})
    comparar("syscolegios csv", py, rs, "GET", base + "/syscolegios")
    reporte = ("Código;Grado;Curso;Documento;Nombres;Apellidos;Estado\n01012;JARDIN;Jd01;1001;ANA;PEREZ;Activo\n"
               "00929;TRANSICIÓN;Tr01;1002;EVELYN;ROJAS;No legalizado\n00918;TRANSICIÓN;Tr02;1003;VALERY;MONTAÑA;Retirado\n")
    comparar("listado reporte mensual (complementa)", py, rs, "POST", base + "/listado",
             {"nombre": "reporte.csv", "contenido": b64_texto(reporte)})
    comparar("syscolegios complementado", py, rs, "GET", base + "/syscolegios")
    comparar("listado ilegible", py, rs, "POST", base + "/listado", {"nombre": "x.xlsx", "contenido": b64_texto("no es excel")})
    comparar("listado sin columnas", py, rs, "POST", base + "/listado", {"nombre": "x.csv", "contenido": b64_texto("a;b\n1;2\n")})
    reales = sorted((RAIZ / "reportes").rglob("LISTADO_SYSCOLEGIOS_*.xlsx"))
    for r in reales:
        comparar(f"listado real {r.name}", py, rs, "POST", base + "/listado", {"nombre": r.name, "contenido": b64(r)})
        comparar(f"syscolegios {r.name}", py, rs, "GET", base + "/syscolegios")
    comparar("sugerencias pendiente", py, rs, "POST", base + "/sugerencias", {"tipo": "pendiente", "docs": []})
    _, c = py.pedir("GET", base + "/syscolegios")
    for tipo, lista in c["sugerencias"].items():
        if lista:
            comparar(f"registrar sugerencias {tipo}", py, rs, "POST", base + "/sugerencias",
                     {"tipo": tipo, "docs": [e["doc"] for e in lista[:5]]})
    comparar("sugerencia tipo inválido", py, rs, "POST", base + "/sugerencias", {"tipo": "otro", "docs": ["1"]})
    comparar("matrículas desde listado", py, rs, "POST", base + "/matriculas-desde-listado", {})
    comparar("validar tras listado", py, rs, "GET", base + "/validar")
    comparar("detalle tras listado", py, rs, "GET", base)
    comparar("eliminar período", py, rs, "DELETE", base)
    comparar("eliminar período real", py, rs, "DELETE", "/api/periodos/1")

    print("Importación del F-COL-31 real de diciembre y enero simulado (como P11)")
    dic = next((RAIZ / "docs").glob("*DICIEMBRE_MARGARITAS*.xlsx"))
    comparar("importar diciembre 2040", py, rs, "POST", "/api/importar",
             {"contenido": b64(dic), "anio": 2040, "mes": 12, "nombre": dic.name})
    comparar("importar repetido", py, rs, "POST", "/api/importar", {"contenido": b64(dic), "anio": 2040, "mes": 12})
    comparar("importar inválido", py, rs, "POST", "/api/importar", {"contenido": b64_texto("x"), "anio": 2041, "mes": 3})
    _, ps = py.pedir("GET", "/api/periodos")
    dic_pid = next(p["id"] for p in ps if (p["anio"], p["mes"]) == (2040, 12))
    comparar("syscolegios diciembre importado", py, rs, "GET", f"/api/periodos/{dic_pid}/syscolegios")
    comparar("validar importado", py, rs, "GET", f"/api/periodos/{dic_pid}/validar")
    con = sqlite3.connect(py.base / "datos" / "estadisticos.db")
    est_dic = con.execute("SELECT e.curso, e.doc, e.apellidos, e.nombres, e.codigo, e.edad, e.genero FROM listado_estudiante e "
                          "JOIN listado l ON l.id=e.listado_id WHERE l.periodo_id=? ORDER BY e.rowid", (dic_pid,)).fetchall()
    con.close()

    def promover(cu):
        if cu.startswith("Jd"):
            return "Tr" + cu[2:]
        if cu.startswith("Tr"):
            return "101"
        g = int(cu[:-2])
        return None if g == 11 else f"{g + 1}01"

    filas = ["LISTADO GENERAL DE ESTUDIANTES GENERADO EL 2041-01-30 10:15:00",
             "Curso;Doc;Apellidos;Nombres;Codigo;Edad del Estudiante;Género del Estudiante"]
    repro = {e[1] for e in est_dic[:7]}
    for cu, doc, ap, no, cod, edad, gen in est_dic[7:] + est_dic[:7]:
        if doc in {est_dic[10][1], est_dic[20][1]}:
            continue
        nuevo = cu if doc in repro else promover(cu)
        if nuevo:
            filas.append(f"{nuevo};{doc};{ap};{no};{cod};{(edad or 0) + 1};{'Femenino' if gen == 'F' else 'Masculino'}")
    for i in range(39):
        filas.append(f"{'Jd01' if i < 20 else 'Jd02'};99000{i:04d};NUEVO{i:02d} PRUEBA;ESTUDIANTE;{1100 + i};{4 + i % 2};"
                     f"{'Femenino' if i % 2 else 'Masculino'}")
    comparar("crear enero 2041", py, rs, "POST", "/api/periodos", {"anio": 2041, "mes": 1})
    _, ps = py.pedir("GET", "/api/periodos")
    pid = next(p["id"] for p in ps if (p["anio"], p["mes"]) == (2041, 1))
    base = f"/api/periodos/{pid}"
    comparar("listado enero 2041", py, rs, "POST", base + "/listado",
             {"nombre": "listado_enero.csv", "contenido": b64_texto("\n".join(filas) + "\n")})
    comparar("conciliación enero", py, rs, "GET", base + "/syscolegios")
    _, c = py.pedir("GET", base + "/syscolegios")
    for tipo in ("ingreso", "retiro", "repitente"):
        comparar(f"registrar {tipo}", py, rs, "POST", base + "/sugerencias",
                 {"tipo": tipo, "docs": [e["doc"] for e in c["sugerencias"][tipo]]})
    _, d = py.pedir("GET", base)
    for n in d["novedades"]:
        e = dict(n, fecha="20-01-2041")
        if n["tipo"] in ("ingreso", "retiro"):
            e["obs_lista"] = "Asignación SED" if n["tipo"] == "ingreso" else "Cambio de ciudad"
        py.pedir("PUT", f"{base}/novedades/{n['id']}", e)
        rs.pedir("PUT", f"{base}/novedades/{n['id']}", e)
    comparar("matrículas desde listado enero", py, rs, "POST", base + "/matriculas-desde-listado", {})
    comparar("período enero 2041", py, rs, "GET", base)
    comparar("validar enero 2041", py, rs, "GET", base + "/validar")
    comparar("conciliación final", py, rs, "GET", base + "/syscolegios")
    comparar("serie", py, rs, "GET", "/api/serie")
    comparar("comparar dic-ene", py, rs, "GET", f"/api/comparar?a={dic_pid}&b={pid}")
    comparar("estado final", py, rs, "GET", "/api/estado")

    if con_excel:
        print("Con Excel: generar, enviar, ajustes, aprobar y cerrar (PDF)")
        comparar("generar enero 2041", py, rs, "POST", base + "/generar", {})
        comparar("período generado", py, rs, "GET", base)
        comparar("enviar", py, rs, "POST", base + "/enviar", {})
        comparar("ajustes sin motivo", py, rs, "POST", base + "/ajustes", {"motivo": "  "})
        comparar("ajustes", py, rs, "POST", base + "/ajustes", {"motivo": "Revisar un ingreso"})
        comparar("período V1", py, rs, "GET", base)
        comparar("enviar V1 (genera)", py, rs, "POST", base + "/enviar", {})
        comparar("aprobar", py, rs, "POST", base + "/aprobar", {})
        _, d = py.pedir("GET", base)
        for v in d["versiones_cerradas"]:
            comparar(f"versión cerrada {v['version']}", py, rs, "GET", f"/api/versiones/{v['id']}")
        comparar("modificar cerrado", py, rs, "POST", base + "/novedades", {"tipo": "ingreso", "curso": "101"})
        comparar("listado cerrado", py, rs, "POST", base + "/listado", {"nombre": "x.csv", "contenido": b64_texto(csv)})
        comparar("crear febrero 2041", py, rs, "POST", "/api/periodos", {"anio": 2041, "mes": 2})
        comparar("estado con generaciones", py, rs, "GET", "/api/estado")
        comparar_excel(py, rs, d)


def comparar_excel(py: Servidor, rs: Servidor, detalle: dict):
    """Los Excel generados por ambas versiones: mismas hojas y mismos valores en todas las celdas."""
    from openpyxl import load_workbook
    global comparaciones
    for v in detalle["versiones_cerradas"]:
        for clave in ("archivo", "pdf"):
            rel = v.get(clave)
            if not rel:
                continue
            a, b = py.base / "reportes" / rel, rs.base / "reportes" / rel
            comparaciones += 1
            if not (a.exists() and b.exists()):
                diferencias.append(f"[excel] {rel}: existe en Python={a.exists()} Rust={b.exists()}")
                continue
            if clave == "pdf":
                continue
            wa, wb = load_workbook(a), load_workbook(b)
            if wa.sheetnames != wb.sheetnames:
                diferencias.append(f"[excel] {rel}: hojas {wa.sheetnames} ≠ {wb.sheetnames}")
                continue
            for hoja in wa.sheetnames:
                for fila in wa[hoja].iter_rows():
                    for c in fila:
                        otro = wb[hoja][c.coordinate].value
                        if c.value != otro:
                            diferencias.append(f"[excel] {rel} {hoja}!{c.coordinate}: {c.value!r} ≠ {otro!r}")
                            break


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--python-ref", required=True, type=Path, help="carpeta con la versión Python (respaldo-python-v1)")
    ap.add_argument("--rust-exe", required=True, type=Path)
    ap.add_argument("--con-excel", action="store_true", help="incluye generar, enviar y cerrar (usa Microsoft Excel)")
    args = ap.parse_args()
    tmp = Path(tempfile.mkdtemp(prefix="fcol31_paridad_"))
    preparar_base(tmp / "py")
    preparar_base(tmp / "rs")
    py = Servidor("Python", [sys.executable, "-m", "app"], args.python_ref, tmp / "py")
    rs = Servidor("Rust", [str(args.rust_exe.resolve())], RAIZ, tmp / "rs")
    inicio = time.time()
    try:
        ejecutar(py, rs, args.con_excel)
    finally:
        py.cerrar()
        rs.cerrar()
    global comparaciones
    comparaciones += 1
    da, db = tablas_db(tmp / "py"), tablas_db(tmp / "rs")
    for t in da:
        d = primera_diferencia(da[t], db[t], t)
        if d:
            diferencias.append(f"[base de datos] {d}")
    print(f"\n{comparaciones} comparaciones en {time.time() - inicio:.0f} s; {len(diferencias)} diferencia(s).")
    for d in diferencias:
        print(" -", d)
    shutil.rmtree(tmp, ignore_errors=True)
    sys.exit(1 if diferencias else 0)


if __name__ == "__main__":
    main()
