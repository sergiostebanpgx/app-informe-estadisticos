"""Prueba integral (Fase 6) del Estadístico F-COL-31.

Ejecuta un año escolar completo sobre una carpeta temporal (no toca los datos reales):
  * importa el cuadro REAL de diciembre 2025 (docs/) como punto de partida,
  * registra novedades de enero a diciembre 2026, genera y cierra cada mes,
  * prueba cada regla de validación con datos erróneos,
  * prueba que el verificador de fidelidad detecta alteraciones del formato,
  * crea una corrección (V1) y comprueba que la V0 cerrada no cambia.

Uso:  python tests/prueba_integral.py
Resultado: docs/evidencias/REPORTE_PRUEBAS.md y la carpeta docs/evidencias/archivos_prueba/
"""
from __future__ import annotations

import datetime as dt
import json
import re
import os
import shutil
import sys
import tempfile
import time
import traceback
import warnings
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[1]
BASE = Path(tempfile.mkdtemp(prefix="fcol31_prueba_"))
(BASE / "plantilla").mkdir()
shutil.copy2(RAIZ / "F-COL-31_FORMATO_ESTADISTICO_MATRICULAS_COLEGIOS_V3_REVISADO.xlsx", BASE)
if (RAIZ / "plantilla" / "F-COL-31_V3_plantilla_limpia.xlsx").exists():
    shutil.copy2(RAIZ / "plantilla" / "F-COL-31_V3_plantilla_limpia.xlsx", BASE / "plantilla")
os.environ["FCOL31_BASE"] = str(BASE)
sys.path.insert(0, str(RAIZ))
warnings.simplefilter("ignore")

from openpyxl import load_workbook  # noqa: E402

from app import servicios as S  # noqa: E402
from app.dominio import calculo as R  # noqa: E402
from app.dominio import conciliacion as SY  # noqa: E402
from app.dominio import formato as F  # noqa: E402
from app.dominio import validacion as V  # noqa: E402
from app.excel import com as excel_com  # noqa: E402
from app.excel import fidelidad, generador, plantilla  # noqa: E402
from app.nucleo import db  # noqa: E402
from app.nucleo.rutas import PLANTILLA_LIMPIA, REPORTES_DIR, plantilla_original  # noqa: E402

DIC_REAL = next((RAIZ / "docs").glob("*DICIEMBRE_MARGARITAS*.xlsx"), None)
SALIDA = RAIZ / "docs" / "evidencias"
ARCHIVOS = SALIDA / "archivos_prueba"
resultados: list[dict] = []


def prueba(nombre):
    def deco(fn):
        def correr():
            t = time.time()
            try:
                detalle = fn() or ""
                resultados.append({"prueba": nombre, "ok": True, "detalle": detalle, "seg": round(time.time() - t, 1)})
                print(f"[OK]    {nombre} ({time.time() - t:.0f}s) {detalle}")
            except Exception as e:
                resultados.append({"prueba": nombre, "ok": False, "detalle": f"{e}\n{traceback.format_exc()[-1500:]}",
                                   "seg": round(time.time() - t, 1)})
                print(f"[FALLA] {nombre}: {e}")
        correr.__name__ = fn.__name__
        return correr
    return deco


def copiar(origen: Path) -> None:
    """Copia un archivo generado a la carpeta de evidencias (sin el atributo de solo lectura)."""
    destino = ARCHIVOS / origen.name
    shutil.copyfile(origen, destino)


def afirmar(cond, msg):
    if not cond:
        raise AssertionError(msg)


def nov(pid, tipo, fecha, curso, nombre, di, **extra):
    return S.guardar_novedad(pid, {"tipo": tipo, "fecha": fecha, "codigo": str(900 + int(di) % 100), "curso": curso,
                                   "nombres": nombre, "di": di, **extra})


def generar_y_cerrar(pid):
    r = generador.generar(pid)
    afirmar(r["ok"], f"Generación falló: {r.get('mensaje')} {[(v['codigo'], v['celda'], v['regla']) for v in r.get('validaciones', [])][:5]}")
    afirmar(r["paginas_estadistico"] == 1, f"Estadístico debe quedar en 1 página ({r['paginas_estadistico']})")
    c = S.cerrar_periodo(pid)           # envía la versión y la aprueba: se genera el PDF
    afirmar(c.get("pdf") and (REPORTES_DIR / c["pdf"]).exists(), "El PDF debe generarse al cerrar")
    return r


def codigos(pid):
    return {(v["severidad"], v["codigo"]) for v in V.validar(pid)}


# ====================================================================== pruebas
@prueba("P01 Plantilla de trabajo: solo cambian las 5 celdas de ejemplo; el original queda intacto")
def p01():
    antes = plantilla.sha256(plantilla_original())
    info = plantilla.preparar(forzar=True)
    afirmar(plantilla.sha256(plantilla_original()) == antes, "El formato original cambió")
    perm = {}
    for h, rg in F.CELDAS_EJEMPLO:
        perm.setdefault(h, set()).update(plantilla.celdas_de(rg))
    difs = fidelidad.comparar(plantilla_original(), PLANTILLA_LIMPIA, permitidas=perm)
    afirmar(not difs, f"Diferencias: {difs[:3]}")
    wb = load_workbook(PLANTILLA_LIMPIA)
    afirmar(wb[F.HOJA_EST]["C39"].value is None and wb[F.HOJA_EST]["G39"].value is None, "C39/G39 no se limpiaron")
    afirmar(wb[F.HOJA_DET]["G11"].value is None, "G11 no se limpió")
    return f"SHA-256 original {antes[:12]}… sin cambios; 0 diferencias de formato"


@prueba("P02 Importación del cuadro REAL de diciembre 2025")
def p02():
    db.iniciar()
    db.guardar_config({"rector_nombre": "Nombre Rectora Prueba", "rector_cargo": "Rectora",
                       "secretaria_nombre": "Nombre Secretario Prueba", "secretaria_cargo": "Secretario Académico"})
    afirmar(DIC_REAL is not None, "No se encontró el archivo de diciembre 2025 en docs/")
    r = S.importar_cuadro(DIC_REAL, 2025, 12)
    afirmar(r["total"]["C"] == 522 and r["total"]["G"] == 9 and r["total"]["K"] == 513, f"Totales importados {r['total']}")
    afirmar(not r["avisos"], f"Avisos: {r['avisos']}")
    return "C=522, G=9, K=513 (igual al TOTAL del archivo enviado)"


@prueba("P03 Enero 2026: cálculo del cuadro, inserción de filas, orden y listas desplegables")
def p03():
    pid = S.crear_periodo(2026, 1)["id"]
    dic = R.cuadro(R.periodo_por_mes(2025, 12)["id"])["cursos"]
    S.guardar_matriculas(pid, [{"curso": c, "valor": dic[c]["K"]} for c in F.CURSOS])
    # 12 ingresos en Jd01 (la tabla trae 3 filas: se insertan 9) y 2 en 101
    for i in range(12):
        nov(pid, "ingreso", f"{10 + i}-01-2026", "Jd01", f"APELLIDO{12 - i:02d} PRUEBA NOMBRE", str(3000 + i),
            obs_lista="Asignación SED")
    nov(pid, "ingreso", "20-01-2026", "101", "ZAPATA PRUEBA ANA", "3100", obs_lista="Tutela", obs_detalle="Soporte adjunto")
    nov(pid, "ingreso", "21-01-2026", "101", "ALVAREZ PRUEBA LUIS", "3101", obs_lista="Reintegro",
        nacionalidad="Venezolana", alianza_colegio="Jaime Garzón")
    nov(pid, "repitente", "21-01-2026", "101", "ALVAREZ PRUEBA LUIS", "3101", obs_lista="Estudiante nuevo")
    nov(pid, "cambio", "22-01-2026", "Jd01", "MORA PRUEBA EVA", "3200", curso_destino="Jd02")
    nov(pid, "pendiente", "31-01-2026", "501", "RUIZ PRUEBA TEO", "3300", obs_lista="Pendiente firma acudiente")
    nov(pid, "pendiente", "31-01-2026", "301", "CANO PRUEBA SOL", "3301")
    nov(pid, "extranjero", "15-01-2026", "701", "PAZ PRUEBA EDUARDO", "4899000", nacionalidad="Venezolana")
    q = R.cuadro(pid)
    c = q["cursos"]
    afirmar(c["Jd01"]["F"] == 12 and c["Jd01"]["J"] == -1 and c["Jd02"]["J"] == 1, "Columnas F/J de Jd01-Jd02")
    afirmar(c["Jd01"]["K"] == dic["Jd01"]["K"] + 12 - 1, "Fórmula K = C+D+F−G−H+J")
    afirmar(c["101"]["E"] == 1 and c["101"]["K"] == dic["101"]["K"] + 2, "Repitentes (E) no suman al TOTAL")
    afirmar(c["501"]["D"] == 1 and c["501"]["K"] == dic["501"]["K"] + 1, "Antiguos pendientes (D) suman")
    afirmar(q["total"]["J"] == 0, "Σ J = 0")
    r = generar_y_cerrar(pid)
    archivo = REPORTES_DIR / r["archivo"]
    wb = load_workbook(archivo)
    det, est = wb[F.HOJA_DET], wb[F.HOJA_EST]
    afirmar(est["D1"].value == "COLEGIO LAS MARGARITAS IED\nINFORME ESTADÍSTICO MES DE ENERO\nFECHA (31-01-2026)", "Encabezado D1")
    afirmar(det["E2"].value == est["D1"].value, "Encabezado del detalle = estadístico")
    nombres = [det[f"E{r_}"].value for r_ in range(11, 25)]
    afirmar(nombres[0] == "APELLIDO01 PRUEBA NOMBRE" and nombres[11] == "APELLIDO12 PRUEBA NOMBRE"
            and nombres[12] == "ALVAREZ PRUEBA LUIS", f"Orden por curso y apellido: {nombres}")
    afirmar([det[f"A{r_}"].value for r_ in range(11, 25)] == list(range(1, 15)), "Consecutivos 1..14")
    afirmar(det["B11"].value == "21-01-2026", f"Fecha DD-MM-AAAA ({det['B11'].value})")
    afirmar(r["filas_insertadas"] == 12, f"Filas insertadas {r['filas_insertadas']} (11 ingresos + 1 pendiente)")
    # Pedidos del colegio: sin nota de Syscolegios, sin colores, solo tablas con información
    afirmar(est["B4"].value is None and det["B5"].value is None, "La nota amarilla de Syscolegios no debe ir")
    afirmar(not est["B4"].fill.fill_type and not est["D47"].fill.fill_type, "Sin rellenos de color (B4, D47)")
    titulos = [c.value for c in det["A"] if isinstance(c.value, str) and c.value.startswith(("Novedades", "Consolidado"))]
    afirmar(titulos == ["Novedades ingresos:", "Novedades cambio grado / curso:", "Novedades estudiantes repitentes:",
                        "Novedades estudiantes antiguos pendientes por formalizar matrícula:"],
            f"Solo tablas con información: {titulos}")
    afirmar(est.sheet_properties.pageSetUpPr.fitToPage and est.page_setup.fitToHeight in (1, None), "Estadístico en 1 página")
    copiar(archivo)
    return (f"{archivo.name}: 12 filas insertadas, orden correcto, {len(titulos)} tablas con información, "
            f"sin colores ni nota; Estadístico 1 página, Detalle {r['paginas_detalle']}")


@prueba("P04 Validaciones: cada regla detecta su error (datos erróneos a propósito)")
def p04():
    pid = S.crear_periodo(2030, 1)["id"]
    afirmar(("error", "V06") in codigos(pid), "V06 matriculados vacíos")
    S.guardar_matriculas(pid, [{"curso": c, "valor": 1} for c in F.CURSOS])
    casos = []
    n1 = nov(pid, "retiro", "05-01-2030", "Noveno A", "PRUEBA CURSO MALO", "1")              # V16 + V17(lista)
    n2 = nov(pid, "retiro", "06-01-2030", "101", "PRUEBA LISTA", "2", obs_lista="Se fue")    # V18
    nov(pid, "retiro", "07-01-2030", "101", "PRUEBA DOBLE", "2", obs_lista="Otro")           # V20 + K negativo (V05)
    nov(pid, "ingreso", "15-02-2030", "201", "PRUEBA FECHA", "3", obs_lista="Tutela")        # V15 posterior al corte
    nov(pid, "repitente", "10-01-2030", "301", "PRUEBA REP A", "4")
    nov(pid, "repitente", "10-01-2030", "301", "PRUEBA REP B", "5")                          # V09 E > C+F
    nov(pid, "reprobado", "10-01-2030", "401", "PRUEBA REPROB", "6")                         # V11 reprobado fuera de nov.
    nov(pid, "cambio", "10-01-2030", "501", "PRUEBA CAMBIO", "7", curso_destino="501")       # V16 destino = origen
    S.guardar_novedad(pid, {"tipo": "desercion", "fecha": "10-01-2030", "curso": "601", "nombres": "", "di": "8"})  # V17
    cod = codigos(pid)
    for esperado in [("error", "V16"), ("error", "V17"), ("error", "V18"), ("error", "V20"), ("error", "V05"),
                     ("error", "V15"), ("error", "V09"), ("error", "V11"), ("advertencia", "V22")]:
        afirmar(esperado in cod, f"No se detectó {esperado}. Detectados: {sorted(cod)}")
        casos.append(esperado[1])
    v = next(x for x in V.validar(pid) if x["codigo"] == "V16" and x["valor"] == "Noveno A")
    afirmar(v["hoja"] == F.HOJA_DET and v["celda"].startswith("D") and v["correccion"], "Mensaje con hoja/celda/corrección")
    r = generador.generar(pid)
    afirmar(not r["ok"] and r["validaciones"], "Con errores no se debe generar")
    # V10: febrero con matriculados distintos al TOTAL de enero sin justificación
    S.eliminar_novedad(pid, n1); S.eliminar_novedad(pid, n2)
    S.eliminar_periodo(pid)
    return "Detectadas: " + ", ".join(sorted(set(casos))) + "; la generación se bloquea con errores"


@prueba("P05 Febrero: matriculados = TOTAL de enero (automático) y V10 exige justificación")
def p05():
    ene = R.cuadro(R.periodo_por_mes(2026, 1)["id"])["cursos"]
    pid = S.crear_periodo(2026, 2)["id"]
    c = R.cuadro(pid)["cursos"]
    afirmar(all(c[k]["C"] == ene[k]["K"] for k in F.CURSOS), "C(feb) ≠ K(ene)")
    S.guardar_matriculas(pid, [{"curso": "201", "valor": ene["201"]["K"] + 1}])
    afirmar(("error", "V10") in codigos(pid), "V10 sin justificación")
    S.guardar_matriculas(pid, [{"curso": "201", "valor": ene["201"]["K"] + 1, "justificacion": "Ajuste confirmado con SIMAT"}])
    afirmar(("advertencia", "V10") in codigos(pid) and ("error", "V10") not in codigos(pid), "V10 con justificación")
    S.guardar_matriculas(pid, [{"curso": "201", "valor": None}])
    nov(pid, "retiro", "10-02-2026", "Jd02", "LOPEZ PRUEBA MIA", "3400", obs_lista="Cambio de establecimiento educativo",
        alianza_colegio="Jaime Garzón", obs_detalle="Jaime Garzón")
    # Flujo de versiones: enviar V0 (sin PDF) → piden ajustes → V1 → aprobar y cerrar (PDF de la V1)
    env = S.enviar_version(pid)                       # genera el Excel automáticamente
    afirmar(R.periodo(pid)["estado"] == "enviado", "La V0 debe quedar enviada")
    afirmar(not (REPORTES_DIR / env["archivo"]).with_suffix(".pdf").exists(), "No debe haber PDF al enviar")
    hash_v0 = plantilla.sha256(REPORTES_DIR / env["archivo"])
    S.solicitar_ajustes(pid, "Corregir el país del retiro")
    afirmar(R.periodo(pid)["version"] == 1 and R.periodo(pid)["estado"] == "borrador", "Debe abrirse la V1")
    nov(pid, "retiro", "12-02-2026", "101", "ALVAREZ PRUEBA LUIS", "3101", obs_lista="Cambio de país", obs_detalle="Venezuela")
    g = generar_y_cerrar(pid)
    afirmar(g["archivo"].endswith("_V1.xlsx"), f"Archivo V1: {g['archivo']}")
    afirmar(plantilla.sha256(REPORTES_DIR / env["archivo"]) == hash_v0, "El Excel V0 enviado no debe cambiar")
    return (f"41 cursos con C = TOTAL de enero; V0 enviada sin PDF → ajustes → V1 aprobada con PDF; "
            f"total {R.cuadro(pid)['total']['K']}")


@prueba("P06 Marzo a diciembre: año completo con deserción, reprobados (nov.) y consolidados (dic.)")
def p06():
    for mes in range(3, 13):
        pid = S.crear_periodo(2026, mes)["id"]
        if mes == 5:
            nov(pid, "desercion", "20-05-2026", "1001", "GOMEZ PRUEBA DESERTOR", "3500", obs_lista="Inasistencia (acta adjunta)")
        if mes in (4, 9):
            nov(pid, "retiro", f"15-{mes:02d}-2026", "601", f"RETIRO PRUEBA MES{mes}", str(3600 + mes), obs_lista="Cambio de ciudad")
        if mes == 11:
            for i, cu in enumerate(("201", "401", "901")):
                nov(pid, "reprobado", "26-11-2026", cu, f"REPROBADO PRUEBA {i}", str(3700 + i), obs_lista="Extraedad" if i == 0 else None)
        if mes == 12:
            nov(pid, "retiro", "05-12-2026", "901", "REPROBADO PRUEBA 2", "3702", obs_lista="Cambio de establecimiento educativo")
            nov(pid, "pendiente", "15-12-2026", "1101", "PENDIENTE PRUEBA DIC", "3800")
        generar_y_cerrar(pid)
    pid = R.periodo_por_mes(2026, 12)["id"]
    tablas = R.filas_detalle(pid)
    afirmar(len(tablas["cons_desercion"]) == 1, "Consolidado desertores = 1")
    afirmar(len(tablas["cons_retiro"]) == 5, f"Consolidado retiros = 5 ({len(tablas['cons_retiro'])})")
    afirmar(len(tablas["cons_reprobado"]) == 3, "Consolidado reprobados = 3")
    rep = next(f for f in tablas["cons_reprobado"] if f["F"] == "3702")
    afirmar("Fecha de retiro: 05-12-2026" in (rep["H"] or ""), "Fecha de retiro del reprobado (Instructivo D82)")
    afirmar(len(tablas["cons_alianza"]) == 2, "Traslados Alianza = 2")
    ext = {f["E"]: f["H"] for f in tablas["cons_extranjero"]}
    afirmar(ext.get("ALVAREZ PRUEBA LUIS") == "Retirado" and ext.get("PAZ PRUEBA EDUARDO") == "Activo", f"Extranjeros {ext}")
    nov_ = R.cuadro(R.periodo_por_mes(2026, 11)["id"])["total"]
    afirmar(nov_["I"] == 3, "Reprobados en noviembre (columna I)")
    gen = db.fila("SELECT archivo FROM generacion WHERE periodo_id=? ORDER BY id DESC LIMIT 1", (pid,))
    archivo = REPORTES_DIR / gen["archivo"]
    wb = load_workbook(archivo)
    det = wb[F.HOJA_DET]
    textos = [str(c.value) for fila in det.iter_rows() for c in fila if c.value]
    afirmar(any("Fecha de retiro: 05-12-2026" in t for t in textos), "Fecha de retiro escrita en el archivo")
    afirmar(any(t.startswith("Consolidado retiros año 2026") for t in textos), "Año en títulos de consolidados")
    copiar(archivo)
    serie = S.serie(2026)
    return f"12 meses generados y cerrados; totales: " + ", ".join(f"{s['etiqueta'][:3]} {s['K']}" for s in serie)


@prueba("P07 Corrección: la versión V0 cerrada no cambia y se crea V1 con su propio archivo")
def p07():
    pid = R.periodo_por_mes(2026, 12)["id"]
    v0 = db.fila("SELECT * FROM version_cerrada WHERE periodo_id=? AND version=0", (pid,))
    hash_v0 = plantilla.sha256(REPORTES_DIR / v0["archivo"])
    r = S.crear_correccion(pid, "La oficina central pidió ajustar un retiro")
    afirmar(r["version"] == 1, "Versión 1")
    nov(pid, "retiro", "10-12-2026", "1101", "CORRECCION PRUEBA", "3900", obs_lista="Cambio de localidad")
    g = generar_y_cerrar(pid)
    afirmar(g["archivo"].endswith("_V1.xlsx"), f"Nombre V1: {g['archivo']}")
    afirmar(plantilla.sha256(REPORTES_DIR / v0["archivo"]) == hash_v0, "El archivo V0 cambió")
    afirmar(not os.access(REPORTES_DIR / v0["archivo"], os.W_OK), "El archivo V0 debe ser de solo lectura")
    try:
        S.guardar_novedad(pid, {"tipo": "ingreso", "curso": "101"})
        raise AssertionError("Se pudo modificar un período cerrado")
    except S.ErrorNegocio:
        pass
    vs = db.filas("SELECT version FROM version_cerrada WHERE periodo_id=? ORDER BY version", (pid,))
    copiar(REPORTES_DIR / g["archivo"])
    return f"V0 intacta (SHA-256 {hash_v0[:12]}…, solo lectura); versiones cerradas: {[v['version'] for v in vs]}"


@prueba("P08 Comparación entre períodos")
def p08():
    a, b = R.periodo_por_mes(2025, 12)["id"], R.periodo_por_mes(2026, 12)["id"]
    c = S.comparar(a, b)
    afirmar(c["variacion_total"] == c["total_b"]["K"] - c["total_a"]["K"], "Variación total")
    afirmar(len(c["filas"]) == 41, "41 cursos")
    return f"Dic 2025 {c['total_a']['K']} → Dic 2026 {c['total_b']['K']} (variación {c['variacion_total']:+d})"


@prueba("P09 El verificador de fidelidad detecta alteraciones (no es una verificación vacía)")
def p09():
    gen = db.fila("SELECT archivo FROM generacion ORDER BY id DESC LIMIT 1")
    origen = REPORTES_DIR / gen["archivo"]
    tmp = Path(tempfile.mkdtemp())
    # a) guardar con openpyxl (la librería descartada) pierde listas y encabezado/pie
    a = tmp / "openpyxl.xlsx"
    wb = load_workbook(origen); wb.save(a)
    da = fidelidad.comparar(PLANTILLA_LIMPIA, a, permitidas={F.HOJA_EST: {"*"}})
    aspectos = {d["aspecto"] for d in da}
    afirmar(any("lista" in x for x in aspectos) and any("encabezado" in x for x in aspectos), f"openpyxl: {aspectos}")
    # b) alterar una fórmula oficial y escribir fuera del formato
    b = tmp / "alterado.xlsx"
    shutil.copy2(PLANTILLA_LIMPIA, b)
    excel_com.ejecutar({"archivo": str(b), "guardar": True, "escribir": [
        {"hoja": F.HOJA_EST, "celda": "K10", "valor": 5, "texto": False},
        {"hoja": F.HOJA_EST, "celda": "M60", "valor": "nota", "texto": False}]})
    db_ = fidelidad.comparar(PLANTILLA_LIMPIA, b)
    celdas = {(d["celda"], d["aspecto"]) for d in db_}
    afirmar(("K10", "fórmula oficial") in celdas and any(c == "M60" for c, _ in celdas), f"Alteraciones: {celdas}")
    shutil.rmtree(tmp, ignore_errors=True)
    return f"openpyxl → {sorted(aspectos)}; fórmula K10 alterada y texto en M60 detectados"


@prueba("P10 Los archivos generados abren normalmente en Microsoft Excel")
def p10():
    archivos = sorted(ARCHIVOS.glob("*.xlsx"))
    afirmar(archivos, "No hay archivos de prueba")
    detalles = []
    for a in archivos:
        res = excel_com.ejecutar({"archivo": str(a), "guardar": False,
                                  "leer": [{"clave": "k", "hoja": F.HOJA_EST, "rango": "K47"},
                                           {"clave": "hojas", "hoja": F.HOJA_EST, "rango": "D1"}]})
        k = int(res["lecturas"]["k"][0][0])
        wb = load_workbook(a, data_only=True)
        oficiales = [s for s in wb.sheetnames if s in F.HOJAS]
        afirmar(oficiales == F.HOJAS and wb[F.HOJA_LISTAS].sheet_state == "hidden", f"Hojas oficiales y Hoja1 oculta: {wb.sheetnames}")
        detalles.append(f"{a.name}: K47={k}")
    return "; ".join(detalles)


@prueba("P11 Listado de Syscolegios: conciliación, sugerencias, matriculados de enero y hojas de soporte")
def p11():
    from collections import Counter
    from openpyxl import Workbook
    # Diciembre real con su listado (hoja «Reporte Syscolegios») como punto de partida, en un año aparte
    r = S.importar_cuadro(DIC_REAL, 2040, 12, DIC_REAL.name)
    afirmar(r["listado"] and r["listado"]["total"] == 513, f"Listado de diciembre importado: {r['listado']}")
    dic_pid = R.periodo_por_mes(2040, 12)["id"]
    c_dic = Counter(e["curso"] for e in SY.listado_de(dic_pid)["estudiantes"])
    q_dic = R.cuadro(dic_pid)["cursos"]
    afirmar(all(c_dic.get(k, 0) == q_dic[k]["K"] for k in F.CURSOS), "Listado real de diciembre = cuadro de diciembre")
    # Enero simulado desde el listado real: promoción, 11° graduados, 7 repitentes, 1 retiro, 39 ingresos
    repro = {"DOC_RETIRADO_1", "DOC_RETIRADO_2", "DOC_RETIRADO_3", "DOC_RETIRADO_4", "DOC_RETIRADO_5", "DOC_RETIRADO_6", "DOC_RETIRADO_7"}
    def promover(cu):
        if cu.startswith("Jd"):
            return "Tr" + cu[2:]
        if cu.startswith("Tr"):
            return "101"
        g = int(cu[:-2])
        return None if g == 11 else f"{g + 1}01"
    wb = Workbook(); ws = wb.active
    ws["A1"] = "LISTADO GENERAL DE ESTUDIANTES GENERADO EL 2041-01-30 10:15:00"
    ws.append(["Curso", "Doc", "Apellidos", "Nombres", "Codigo", "Edad del Estudiante", "Género del Estudiante"])
    for e in SY.listado_de(dic_pid)["estudiantes"]:
        if e["doc"] in ("DOC_RETIRADO_8", "DOC_RETIRADO_9"):
            continue
        cu = e["curso"] if e["doc"] in repro else promover(e["curso"])
        if cu:
            ws.append([cu, e["doc"], e["apellidos"], e["nombres"], e["codigo"], (e["edad"] or 0) + 1,
                       "Femenino" if e["genero"] == "F" else "Masculino"])
    for i in range(39):
        ws.append(["Jd01" if i < 20 else "Jd02", f"99000{i:04d}", f"NUEVO{i:02d} PRUEBA", "ESTUDIANTE", f"{1100 + i}",
                   4 + i % 2, "Femenino" if i % 2 else "Masculino"])
    ruta = BASE / "listado_enero.xlsx"
    wb.save(ruta)
    pid = S.crear_periodo(2041, 1)["id"]
    afirmar(S.guardar_listado(pid, ruta, "listado_enero.xlsx")["total"] == 519, "Listado de enero (519)")
    c = SY.conciliar(pid)
    n = {k: len(v) for k, v in c["sugerencias"].items()}
    afirmar(c["graduados"] == 32 and n == {"ingreso": 39, "retiro": 1, "cambio": 0, "repitente": 7, "pendiente": 0}, f"Sugerencias {n}, graduados {c['graduados']}")
    for tipo in ("ingreso", "retiro", "repitente"):
        S.registrar_sugerencias(pid, tipo, [e["doc"] for e in c["sugerencias"][tipo]])
    for nv in R.novedades(pid):
        d = dict(nv); d["fecha"] = "20-01-2041"
        if nv["tipo"] in ("ingreso", "retiro"):
            d["obs_lista"] = "Asignación SED" if nv["tipo"] == "ingreso" else "Cambio de ciudad"
        S.guardar_novedad(pid, d, nv["id"])
    S.matriculados_desde_listado(pid)
    q = R.cuadro(pid)["total"]
    afirmar(q["C"] == 481 and q["K"] == 519, f"Matriculados desde Syscolegios: C={q['C']} K={q['K']} (enero real: C=481)")
    avisos_sy = [v for v in V.validar(pid) if v["codigo"] in ("V27", "V28", "V29", "V30", "V31", "V32")]
    afirmar(not avisos_sy, f"Todo debe coincidir con Syscolegios: {[(v['codigo'], v['campo']) for v in avisos_sy][:5]}")
    # Una diferencia a propósito: un retiro de alguien que sigue activo → advertencias V29 y V27
    activo = next(e for e in SY.listado_de(pid)["estudiantes"] if e["curso"] == "301")
    nid = S.guardar_novedad(pid, {"tipo": "retiro", "fecha": "25-01-2041", "curso": "301", "codigo": activo["codigo"],
                                  "nombres": f"{activo['apellidos']} {activo['nombres']}", "di": activo["doc"],
                                  "obs_lista": "Cambio de ciudad"})
    cod = {v["codigo"] for v in V.validar(pid) if v["severidad"] == "advertencia"}
    afirmar({"V27", "V29"} <= cod, f"Debe advertir V27 y V29: {cod}")
    S.eliminar_novedad(pid, nid)
    # Generación con hojas de soporte y PDF de cierre con las 3 hojas
    g = generador.generar(pid)
    afirmar(g["ok"] and g["hojas_soporte"] == ["Conteo", "Genero", "Edad"], f"Generación: {g.get('mensaje')} {g.get('hojas_soporte')}")
    wbx = load_workbook(REPORTES_DIR / g["archivo"], data_only=True)
    afirmar(wbx.sheetnames[:5] == [F.HOJA_EST, F.HOJA_DET, "Conteo", "Genero", "Edad"], f"Hojas: {wbx.sheetnames}")
    afirmar(wbx["Conteo"]["D1"].value == wbx[F.HOJA_EST]["D1"].value, "Encabezado de las hojas de soporte = F-COL-31")
    cerrado = S.cerrar_periodo(pid)
    paginas = len(re.findall(rb"/Type\s*/Page[^s]", (REPORTES_DIR / cerrado["pdf"]).read_bytes()))
    afirmar(paginas >= 5, f"El PDF debe incluir Estadístico, Detalle y 3 soportes ({paginas} páginas)")
    copiar(REPORTES_DIR / g["archivo"])
    return (f"Dic. real: listado 513 = cuadro; enero: 39 ingresos, 1 retiro, 7 repitentes, 32 graduados detectados; "
            f"C=481 desde Syscolegios; diferencias V27/V29 advertidas; Excel con Conteo/Género/Edad; PDF de {paginas} páginas")


if __name__ == "__main__":
    if ARCHIVOS.exists():
        shutil.rmtree(ARCHIVOS, onerror=lambda f, p, e: (os.chmod(p, 0o666), f(p)))
    ARCHIVOS.mkdir(parents=True)
    inicio = time.time()
    for fn in (p01, p02, p03, p04, p05, p06, p07, p08, p09, p11, p10):
        fn()
    ok = sum(r["ok"] for r in resultados)
    lineas = [
        "# Reporte de pruebas – Estadístico F-COL-31",
        "",
        f"Fecha: {dt.datetime.now():%d-%m-%Y %H:%M} · Duración: {time.time() - inicio:.0f} s · "
        f"Resultado: **{ok} de {len(resultados)} pruebas superadas**",
        "",
        "Ejecutado con `python tests/prueba_integral.py` sobre una carpeta temporal (no usa los datos reales).",
        f"Punto de partida: cuadro real de diciembre 2025 (`{DIC_REAL.name if DIC_REAL else '—'}`).",
        "Los archivos Excel generados en la prueba están en `docs/evidencias/archivos_prueba/`.",
        "",
        "| # | Prueba | Resultado | Tiempo | Detalle |",
        "|---|---|---|---|---|",
    ]
    for r in resultados:
        det = r["detalle"].replace("|", "/").replace("\n", " ")[:400]
        lineas.append(f"| {r['prueba'][:3]} | {r['prueba'][4:]} | {'✅ OK' if r['ok'] else '❌ FALLA'} | {r['seg']} s | {det} |")
    (SALIDA / "REPORTE_PRUEBAS.md").write_text("\n".join(lineas) + "\n", encoding="utf-8")
    (SALIDA / "resultado_pruebas.json").write_text(json.dumps(resultados, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"\n{ok}/{len(resultados)} pruebas OK. Reporte: {SALIDA / 'REPORTE_PRUEBAS.md'}")
    shutil.rmtree(BASE, onerror=lambda f, p, e: (os.chmod(p, 0o666), f(p)))
    sys.exit(0 if ok == len(resultados) else 1)
