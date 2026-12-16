"""Medición de rendimiento: versión anterior (Python) frente a la versión Rust, con los mismos datos.

Cada servidor arranca sobre una copia de los datos reales (datos/, plantilla/, reportes/) y se mide:
  * tiempo de arranque hasta la primera respuesta de /api/estado,
  * memoria (working set) en reposo, máxima tras la carga, y CPU consumida,
  * latencia (mediana y p95) de las consultas de la interfaz,
  * lectura de un listado real de Syscolegios (.xlsx) e importación del F-COL-31 real,
  * carga concurrente (varios hilos a la vez),
  * con --con-excel: generación completa del Excel (Excel COM + verificación).

Uso:
    python tests/rendimiento.py --python-ref <carpeta respaldo-python-v1> --rust-exe target/release/InformeEstadistico.exe
                                [--python-exe <EstadisticoF-COL-31.exe anterior, empaquetado con PyInstaller>] [--con-excel]
Escribe docs/RENDIMIENTO.md y docs/evidencias/rendimiento.json.
"""
from __future__ import annotations

import argparse
import base64
import json
import os
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[1]


def puerto_libre() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def ps(script: str) -> str:
    return subprocess.run(["powershell", "-NoProfile", "-Command", script], capture_output=True, text=True).stdout.strip()


def procesos(pid: int) -> list[int]:
    """El proceso y sus hijos (el ejecutable de PyInstaller corre Python en un proceso hijo)."""
    hijos = ps(f"(Get-CimInstance Win32_Process -Filter 'ParentProcessId={pid}').ProcessId")
    return [pid] + [int(x) for x in hijos.split() if x.strip().isdigit()]


def memoria_cpu(pid: int) -> dict:
    ids = ",".join(str(p) for p in procesos(pid))
    salida = ps(f"Get-Process -Id {ids} | ForEach-Object {{ \"$($_.WorkingSet64) $($_.PeakWorkingSet64) "
                f"$($_.TotalProcessorTime.TotalMilliseconds) $($_.PrivateMemorySize64)\" }}")
    ws = pico = cpu = priv = 0.0
    for linea in salida.splitlines():
        a, b, c, d = (float(x.replace(",", ".")) for x in linea.split())
        ws, pico, cpu, priv = ws + a, pico + b, cpu + c, priv + d
    return {"ws_mb": round(ws / 2**20, 1), "pico_mb": round(pico / 2**20, 1), "privada_mb": round(priv / 2**20, 1),
            "cpu_ms": round(cpu)}


def preparar_base(destino: Path):
    destino.mkdir(parents=True)
    shutil.copy2(RAIZ / "F-COL-31_FORMATO_ESTADISTICO_MATRICULAS_COLEGIOS_V3_REVISADO.xlsx", destino)
    shutil.copytree(RAIZ / "plantilla", destino / "plantilla")
    shutil.copytree(RAIZ / "datos", destino / "datos")
    shutil.copytree(RAIZ / "reportes", destino / "reportes")


def pedir(puerto, metodo, ruta, cuerpo=None):
    datos = None if cuerpo is None else json.dumps(cuerpo).encode()
    req = urllib.request.Request(f"http://127.0.0.1:{puerto}{ruta}", data=datos, method=metodo,
                                 headers={"Content-Type": "application/json"})
    try:
        # Sin timeout: con timeout, Python espera con select() y en Windows cada respuesta se redondea
        # al tick del temporizador (15,6 ms), lo que oculta las diferencias por debajo de ese valor.
        with urllib.request.urlopen(req) as r:
            return r.status, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()


def cronometrar(fn, n):
    tiempos = []
    for _ in range(n):
        t = time.perf_counter()
        fn()
        tiempos.append((time.perf_counter() - t) * 1000)
    tiempos.sort()
    return {"mediana_ms": round(statistics.median(tiempos), 2), "p95_ms": round(tiempos[int(len(tiempos) * 0.95) - 1], 2),
            "n": n}


def medir(nombre: str, cmd: list[str], cwd: Path, con_excel: bool) -> dict:
    tmp = Path(tempfile.mkdtemp(prefix="fcol31_rend_"))
    base = tmp / "base"
    preparar_base(base)
    puerto = puerto_libre()
    env = dict(os.environ, FCOL31_BASE=str(base))
    r: dict = {"version": nombre}
    t0 = time.perf_counter()
    proc = subprocess.Popen(cmd + ["--puerto", str(puerto), "--sin-navegador"], cwd=cwd, env=env,
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        while True:
            try:
                if pedir(puerto, "GET", "/api/estado")[0] == 200:
                    break
            except OSError:
                time.sleep(0.005)
        r["arranque_ms"] = round((time.perf_counter() - t0) * 1000)
        time.sleep(1.0)
        r["reposo"] = memoria_cpu(proc.pid)

        consultas = ["/api/estado", "/api/periodos", "/api/periodos/2", "/api/periodos/2/validar",
                     "/api/periodos/2/syscolegios", "/api/periodos/1/syscolegios", "/api/serie", "/api/comparar?a=1&b=2"]
        r["latencias"] = {u: cronometrar(lambda u=u: pedir(puerto, "GET", u), 40) for u in consultas}

        listado = sorted((RAIZ / "reportes").rglob("LISTADO_SYSCOLEGIOS_*.xlsx"))[-1]
        cuerpo = {"nombre": listado.name, "contenido": base64.b64encode(listado.read_bytes()).decode()}
        r["listado_xlsx"] = cronometrar(lambda: pedir(puerto, "POST", "/api/periodos/2/listado", cuerpo), 8)

        dic = next((RAIZ / "docs").glob("*DICIEMBRE_MARGARITAS*.xlsx"))
        contenido = base64.b64encode(dic.read_bytes()).decode()
        anios = iter(range(2050, 2100))
        r["importar_fcol31"] = cronometrar(
            lambda: pedir(puerto, "POST", "/api/importar", {"contenido": contenido, "anio": next(anios), "mes": 12}), 6)

        # Carga concurrente: 8 hilos × 30 consultas mezcladas
        mezcla = consultas * 30
        errores = []
        tiempos: list[float] = []
        candado = threading.Lock()

        def trabajador(rutas):
            for u in rutas:
                t = time.perf_counter()
                s, _ = pedir(puerto, "GET", u)
                with candado:
                    tiempos.append((time.perf_counter() - t) * 1000)
                    if s != 200:
                        errores.append(s)

        hilos = [threading.Thread(target=trabajador, args=(mezcla[i::8],)) for i in range(8)]
        t = time.perf_counter()
        for h in hilos:
            h.start()
        for h in hilos:
            h.join()
        dur = time.perf_counter() - t
        tiempos.sort()
        r["carga"] = {"peticiones": len(tiempos), "hilos": 8, "duracion_s": round(dur, 2),
                      "por_segundo": round(len(tiempos) / dur, 1), "p95_ms": round(tiempos[int(len(tiempos) * 0.95) - 1], 1),
                      "errores": len(errores)}

        if con_excel:
            # Período nuevo con listado y novedades sugeridas (como P11), generado dos veces
            pedir(puerto, "POST", "/api/periodos", {"anio": 2041, "mes": 1})
            pid = next(p["id"] for p in json.loads(pedir(puerto, "GET", "/api/periodos")[1]) if p["anio"] == 2041)
            datos = [{"curso": c, "valor": 12} for c in json.loads(pedir(puerto, "GET", "/api/estado")[1])["cursos"]]
            pedir(puerto, "POST", f"/api/periodos/{pid}/matriculas", {"datos": datos})
            for i in range(14):
                pedir(puerto, "POST", f"/api/periodos/{pid}/novedades",
                      {"tipo": "ingreso", "fecha": f"{10 + i}-01-2041", "codigo": str(i), "curso": "Jd01",
                       "nombres": f"PRUEBA {i:02d}", "di": str(5000 + i), "obs_lista": "Asignación SED"})
            def generar():
                s, b = pedir(puerto, "POST", f"/api/periodos/{pid}/generar", {})
                ok = json.loads(b).get("ok")
                if not ok:
                    raise RuntimeError(b[:400])
                # Un cambio mínimo para que la siguiente generación no sea idéntica
                pedir(puerto, "POST", "/api/config", {"oferta": "520"})
            r["generar_excel"] = cronometrar(generar, 2)
        r["final"] = memoria_cpu(proc.pid)
    finally:
        proc.kill()
        proc.wait()
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(proc.pid)], capture_output=True)
        shutil.rmtree(tmp, ignore_errors=True)
    return r


def tabla(res: list[dict], exe_tam: dict) -> str:
    def fila(etiqueta, f, mejor_menor=True):
        vals = [f(r) for r in res]
        celdas = " | ".join(str(v) for v in vals)
        mejora = ""
        if len(vals) >= 2 and isinstance(vals[0], (int, float)) and isinstance(vals[-1], (int, float)) and vals[-1]:
            factor = vals[0] / vals[-1] if mejor_menor else vals[-1] / vals[0]
            mejora = f" | ×{factor:.1f}"
        return f"| {etiqueta} | {celdas}{mejora} |"

    cab = " | ".join(r["version"] for r in res)
    out = [f"| Métrica | {cab} | Mejora (primera ÷ Rust) |", "|---|" + "---|" * (len(res) + 1)]
    out.append(fila("Arranque hasta la primera respuesta (ms)", lambda r: r["arranque_ms"]))
    out.append(fila("Memoria en reposo, working set (MB)", lambda r: r["reposo"]["ws_mb"]))
    out.append(fila("Memoria máxima tras la carga (MB)", lambda r: r["final"]["pico_mb"]))
    out.append(fila("CPU total consumida en la sesión (ms)", lambda r: r["final"]["cpu_ms"]))
    for u in res[0]["latencias"]:
        out.append(fila(f"GET {u} – mediana (ms)", lambda r, u=u: r["latencias"][u]["mediana_ms"]))
    out.append(fila("Cargar listado real de Syscolegios .xlsx – mediana (ms)", lambda r: r["listado_xlsx"]["mediana_ms"]))
    out.append(fila("Importar F-COL-31 real – mediana (ms)", lambda r: r["importar_fcol31"]["mediana_ms"]))
    out.append(fila("Carga concurrente: peticiones por segundo (8 hilos)", lambda r: r["carga"]["por_segundo"], False))
    out.append(fila("Carga concurrente: p95 (ms)", lambda r: r["carga"]["p95_ms"]))
    if "generar_excel" in res[0]:
        out.append(fila("Generar el Excel (Excel COM + verificación) – mediana (ms)", lambda r: r["generar_excel"]["mediana_ms"]))
    out.append("")
    out.append("| Ejecutable | Tamaño |")
    out.append("|---|---|")
    for k, v in exe_tam.items():
        out.append(f"| {k} | {v} |")
    return "\n".join(out)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--python-ref", required=True, type=Path)
    ap.add_argument("--rust-exe", required=True, type=Path)
    ap.add_argument("--python-exe", type=Path, help="ejecutable de la versión anterior (PyInstaller)")
    ap.add_argument("--con-excel", action="store_true")
    args = ap.parse_args()
    res = []
    if args.python_exe:
        print("Midiendo el ejecutable anterior (PyInstaller)…")
        res.append(medir("Python (EXE PyInstaller)", [str(args.python_exe.resolve())], RAIZ, args.con_excel))
    print("Midiendo Python (python -m app)…")
    res.append(medir("Python (python -m app)", [sys.executable, "-m", "app"], args.python_ref, args.con_excel))
    print("Midiendo Rust…")
    res.append(medir("Rust", [str(args.rust_exe.resolve())], RAIZ, args.con_excel))
    tam = {"Rust (un archivo, sin dependencias)": f"{args.rust_exe.stat().st_size / 2**20:.1f} MB"}
    if args.python_exe:
        tam["Python (PyInstaller, un archivo con el intérprete)"] = f"{args.python_exe.stat().st_size / 2**20:.1f} MB"
    texto = tabla(res, tam)
    print(texto)
    (RAIZ / "docs" / "evidencias" / "rendimiento.json").write_text(json.dumps(res, ensure_ascii=False, indent=1), encoding="utf-8")
    (RAIZ / "docs" / "evidencias" / "rendimiento_tabla.md").write_text(texto + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
