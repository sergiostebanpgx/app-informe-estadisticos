"""Servidor web local (solo 127.0.0.1) con la API JSON y la interfaz. Sin dependencias externas."""
from __future__ import annotations

import base64
import json
import mimetypes
import os
import re
import tempfile
import traceback
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlparse

from .. import servicios as S
from ..dominio import calculo as R
from ..dominio import conciliacion as CO
from ..dominio import formato as F
from ..dominio import validacion as V
from ..excel import com as excel_com
from ..excel import generador, plantilla
from ..nucleo import db
from ..servicios import syscolegios as SY
from ..nucleo.rutas import REPORTES_DIR, STATIC_DIR


def _estado() -> dict:
    listas = {}
    try:
        plantilla.preparar()
        listas = plantilla.leer_listas()
        plantilla_ok = True
    except Exception as e:  # sin Excel o sin formato oficial
        plantilla_ok = str(e)
    return {
        "config": db.config(),
        "cursos": F.CURSOS,
        "meses": F.MESES,
        "tipos": R.TIPOS,
        "listas": listas,
        "plantilla": plantilla_ok,
        "periodos": S.listar_periodos(),
    }


RUTAS = []


def ruta(metodo, patron):
    def deco(fn):
        RUTAS.append((metodo, re.compile("^" + patron + "$"), fn))
        return fn
    return deco


@ruta("GET", "/api/estado")
def api_estado(q, b):
    return _estado()


@ruta("POST", "/api/config")
def api_config(q, b):
    db.guardar_config(b)
    return {"config": db.config()}


@ruta("GET", "/api/periodos")
def api_periodos(q, b):
    return S.listar_periodos()


@ruta("POST", "/api/periodos")
def api_crear(q, b):
    return S.crear_periodo(int(b["anio"]), int(b["mes"]))


@ruta("GET", r"/api/periodos/(\d+)")
def api_periodo(q, b, pid):
    return S.detalle_periodo(int(pid))


@ruta("DELETE", r"/api/periodos/(\d+)")
def api_eliminar(q, b, pid):
    S.eliminar_periodo(int(pid))
    return {"ok": True}


@ruta("POST", r"/api/periodos/(\d+)/fecha")
def api_fecha(q, b, pid):
    S.actualizar_fecha_corte(int(pid), b["fecha"])
    return {"ok": True}


@ruta("POST", r"/api/periodos/(\d+)/matriculas")
def api_matriculas(q, b, pid):
    S.guardar_matriculas(int(pid), b["datos"])
    return S.detalle_periodo(int(pid))


@ruta("POST", r"/api/periodos/(\d+)/novedades")
def api_nov_crear(q, b, pid):
    return {"id": S.guardar_novedad(int(pid), b)}


@ruta("PUT", r"/api/periodos/(\d+)/novedades/(\d+)")
def api_nov_editar(q, b, pid, nid):
    return {"id": S.guardar_novedad(int(pid), b, int(nid))}


@ruta("DELETE", r"/api/periodos/(\d+)/novedades/(\d+)")
def api_nov_eliminar(q, b, pid, nid):
    S.eliminar_novedad(int(pid), int(nid))
    return {"ok": True}


@ruta("POST", r"/api/periodos/(\d+)/pegar")
def api_pegar(q, b, pid):
    return S.pegar_novedades(int(pid), b["tipo"], b["texto"])


@ruta("GET", r"/api/periodos/(\d+)/validar")
def api_validar(q, b, pid):
    return V.validar(int(pid))


@ruta("GET", r"/api/periodos/(\d+)/detalle")
def api_filas_detalle(q, b, pid):
    return R.filas_detalle(int(pid))


@ruta("POST", r"/api/periodos/(\d+)/generar")
def api_generar(q, b, pid):
    return generador.generar(int(pid))


@ruta("POST", r"/api/periodos/(\d+)/enviar")
def api_enviar(q, b, pid):
    return S.enviar_version(int(pid))


@ruta("POST", r"/api/periodos/(\d+)/ajustes")
def api_ajustes(q, b, pid):
    return S.solicitar_ajustes(int(pid), b.get("motivo", ""))


@ruta("POST", r"/api/periodos/(\d+)/aprobar")
def api_aprobar(q, b, pid):
    return S.aprobar_y_cerrar(int(pid))


@ruta("GET", r"/api/versiones/(\d+)")
def api_version(q, b, vid):
    return S.ver_version_cerrada(int(vid))


@ruta("GET", "/api/estudiante")
def api_estudiante(q, b):
    return S.buscar_estudiante(q.get("di", [""])[0]) or {}


@ruta("GET", "/api/comparar")
def api_comparar(q, b):
    return S.comparar(int(q["a"][0]), int(q["b"][0]))


@ruta("GET", "/api/serie")
def api_serie(q, b):
    anio = q.get("anio", [None])[0]
    return S.serie(int(anio) if anio else None)


@ruta("POST", "/api/importar")
def api_importar(q, b):
    datos = base64.b64decode(b["contenido"])
    with tempfile.TemporaryDirectory() as tmp:
        ruta_tmp = Path(tmp) / "importado.xlsx"
        ruta_tmp.write_bytes(datos)
        return S.importar_cuadro(ruta_tmp, int(b["anio"]), int(b["mes"]), b.get("nombre"))


# ---------------------------------------------------------------- Syscolegios (ADR-001)
@ruta("POST", r"/api/periodos/(\d+)/listado")
def api_listado(q, b, pid):
    nombre = Path(b.get("nombre") or "listado.xlsx").name
    with tempfile.TemporaryDirectory() as tmp:
        ruta_tmp = Path(tmp) / ("listado" + (Path(nombre).suffix.lower() or ".xlsx"))
        ruta_tmp.write_bytes(base64.b64decode(b["contenido"]))
        return SY.guardar_listado(int(pid), ruta_tmp, nombre)


@ruta("GET", r"/api/periodos/(\d+)/syscolegios")
def api_syscolegios(q, b, pid):
    c = CO.conciliar(int(pid))
    c["soporte"] = CO.datos_soporte(int(pid))
    return c


@ruta("POST", r"/api/periodos/(\d+)/sugerencias")
def api_sugerencias(q, b, pid):
    return SY.registrar_sugerencias(int(pid), b["tipo"], b.get("docs") or [])


@ruta("POST", r"/api/periodos/(\d+)/matriculas-desde-listado")
def api_matriculas_listado(q, b, pid):
    return SY.matriculados_desde_listado(int(pid))


def _ruta_reporte(rel: str) -> Path:
    p = (REPORTES_DIR / rel).resolve()
    if REPORTES_DIR.resolve() not in p.parents or not p.exists():
        raise S.ErrorNegocio("Archivo no encontrado.")
    return p


@ruta("POST", "/api/abrir")
def api_abrir(q, b):
    """Abre el archivo (o su carpeta) en este equipo con el programa predeterminado."""
    p = _ruta_reporte(b["archivo"])
    os.startfile(p.parent if b.get("carpeta") else p)  # type: ignore[attr-defined]
    return {"ok": True}


class Manejador(BaseHTTPRequestHandler):
    server_version = "EstadisticoF-COL-31/1.0"

    def log_message(self, fmt, *args):
        pass

    def _json(self, codigo, datos):
        cuerpo = json.dumps(datos, ensure_ascii=False, default=str).encode("utf-8")
        self.send_response(codigo)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(cuerpo)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(cuerpo)

    def _archivo(self, ruta_archivo: Path, descarga: bool = False):
        datos = ruta_archivo.read_bytes()
        tipo = mimetypes.guess_type(str(ruta_archivo))[0] or "application/octet-stream"
        self.send_response(200)
        self.send_header("Content-Type", tipo + ("; charset=utf-8" if tipo.startswith("text/") or tipo.endswith("javascript") else ""))
        self.send_header("Content-Length", str(len(datos)))
        self.send_header("Cache-Control", "no-store")
        if descarga:
            self.send_header("Content-Disposition", f'attachment; filename="{ruta_archivo.name}"')
        self.end_headers()
        self.wfile.write(datos)

    def _despachar(self, metodo):
        u = urlparse(self.path)
        # Protección básica: solo peticiones del propio equipo
        if self.client_address[0] not in ("127.0.0.1", "::1"):
            return self._json(403, {"error": "Acceso solo local"})
        if not u.path.startswith("/api/"):
            if metodo != "GET":
                return self._json(405, {"error": "Método no permitido"})
            if u.path == "/descargar":
                try:
                    rel = parse_qs(u.query).get("archivo", [""])[0]
                    return self._archivo(_ruta_reporte(rel), descarga=True)
                except Exception as e:
                    return self._json(404, {"error": str(e)})
            nombre = "index.html" if u.path in ("/", "") else u.path.lstrip("/")
            destino = (STATIC_DIR / nombre).resolve()
            if STATIC_DIR.resolve() not in destino.parents or not destino.is_file():
                return self._json(404, {"error": "No encontrado"})
            return self._archivo(destino)
        cuerpo = {}
        if metodo in ("POST", "PUT"):
            n = int(self.headers.get("Content-Length") or 0)
            if n:
                cuerpo = json.loads(self.rfile.read(n).decode("utf-8"))
        q = parse_qs(u.query)
        for m, patron, fn in RUTAS:
            if m != metodo:
                continue
            coincide = patron.match(u.path)
            if coincide:
                try:
                    return self._json(200, fn(q, cuerpo, *coincide.groups()))
                except (S.ErrorNegocio, KeyError, ValueError) as e:
                    return self._json(400, {"error": str(e).strip("'\"")})
                except excel_com.ErrorExcel as e:
                    return self._json(500, {"error": str(e)})
                except Exception as e:
                    traceback.print_exc()
                    return self._json(500, {"error": f"Error inesperado: {e}"})
        return self._json(404, {"error": "Ruta no encontrada"})

    def do_GET(self):
        self._despachar("GET")

    def do_POST(self):
        self._despachar("POST")

    def do_PUT(self):
        self._despachar("PUT")

    def do_DELETE(self):
        self._despachar("DELETE")


class Servidor(ThreadingHTTPServer):
    # En Windows SO_REUSEADDR deja que dos instancias escuchen el mismo puerto
    # y la vieja siga respondiendo; sin él, la segunda falla y se detecta.
    allow_reuse_address = False
    daemon_threads = True


def servir(puerto: int = 8765) -> ThreadingHTTPServer:
    db.iniciar()
    return Servidor(("127.0.0.1", puerto), Manejador)
