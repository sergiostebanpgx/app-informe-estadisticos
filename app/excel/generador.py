"""Generación del archivo Excel oficial a partir de los datos del período.

Pasos:
1. Validar los datos (los errores bloquean).
2. Copiar la plantilla limpia (copia del formato oficial) y pedirle a Excel que escriba los datos,
   insertando filas en el detalle cuando hagan falta.
3. Verificar el archivo resultante: fórmulas y totales recalculados por Excel, coincidencia
   detalle-cuadro leída del propio archivo, ausencia de XXX y textos guía, y fidelidad del formato.
4. Solo si todo pasa, el archivo queda en la carpeta de reportes.
"""
from __future__ import annotations

import hashlib
import json
import re
import shutil
import warnings
from pathlib import Path

from openpyxl import load_workbook

from ..dominio import calculo as R
from ..dominio import conciliacion as SY
from ..dominio import formato as F
from ..dominio import validacion as V
from ..dominio.mensajes import item
from ..nucleo import db
from . import com as excel_com
from . import fidelidad, soportes
from .plantilla import preparar, sha256
from ..nucleo.rutas import PLANTILLA_LIMPIA, REPORTES_DIR

_PARECE_NUMERO_O_FECHA = re.compile(r"^\s*[-+=@]|^\s*[\d.,/\- ]+\s*$")


def _w(hoja, celda, valor, texto=None):
    if texto is None:
        texto = isinstance(valor, str) and bool(_PARECE_NUMERO_O_FECHA.match(valor))
    return {"hoja": hoja, "celda": celda, "valor": valor, "texto": bool(texto)}


def huella_datos(pid: int) -> str:
    q = R.cuadro(pid)
    datos = {
        "cuadro": {c: {k: v for k, v in d.items() if k in "CDEFGHIJK"} for c, d in q["cursos"].items()},
        "detalle": R.filas_detalle(pid),
        "periodo": {k: q["periodo"][k] for k in ("anio", "mes", "fecha_corte", "version")},
        "config": {k: v for k, v in db.config().items()},
    }
    return hashlib.sha256(json.dumps(datos, sort_keys=True, ensure_ascii=False, default=str).encode()).hexdigest()


def ruta_salida(p: dict, extension: str) -> Path:
    cfg = db.config()
    fc = R.parse_fecha(p["fecha_corte"])
    carpeta = REPORTES_DIR / str(p["anio"]) / f"{p['mes']:02d}_{F.MESES[p['mes'] - 1]}"
    carpeta.mkdir(parents=True, exist_ok=True)
    return carpeta / (F.nombre_archivo(fc, p["mes"], cfg["colegio_corto"], p["version"]) + extension)


def construir_trabajo(pid: int, archivo: Path) -> tuple[dict, F.Distribucion, dict]:
    p = R.periodo(pid)
    cfg = db.config()
    q = R.cuadro(pid)
    tablas = R.filas_detalle(pid)
    dist = R.distribucion(tablas)
    fc = R.parse_fecha(p["fecha_corte"])
    encabezado = F.texto_encabezado(cfg["colegio_nombre"], p["mes"], fc)
    EST, DET = F.HOJA_EST, F.HOJA_DET
    esc = []
    permitidas = {EST: set(), DET: set()}
    formato_libre, altos_libres = {DET: set()}, {DET: set()}
    ajustar = []

    def w(hoja, celda, valor, texto=None):
        esc.append(_w(hoja, celda, valor, texto))
        permitidas[hoja].add(celda)

    # Nota de Syscolegios (resaltada en amarillo en la plantilla): no va en el reporte entregado,
    # igual que en los reportes enviados por el colegio.
    for hoja, rango in F.NOTAS_SYSCOLEGIOS:
        permitidas[hoja].add(rango.split(":")[0])

    # Estadístico: encabezado, cuadro y firmas
    w(EST, F.ENCABEZADO_EST, encabezado, False)
    for curso, c in q["cursos"].items():
        fila = F.fila_curso(curso)
        w(EST, f"C{fila}", int(c["C"] or 0))  # Instructivo A108: si el curso no existe se escribe 0
        for col in "DEFGHIJ":
            w(EST, f"{col}{fila}", int(c[col]) if c[col] else None)
    w(EST, F.FIRMAS_EST["nombre_rector"], cfg["rector_nombre"])
    w(EST, F.FIRMAS_EST["nombre_secretaria"], cfg["secretaria_nombre"])
    w(EST, F.FIRMAS_EST["cargo_rector"], cfg["rector_cargo"])
    w(EST, F.FIRMAS_EST["cargo_secretaria"], cfg["secretaria_cargo"])

    # Detalle novedades: solo las tablas con información (comentario A6 del formato)
    w(DET, F.ENCABEZADO_DET, encabezado, False)
    for celda, plantilla_txt in F.TITULOS_ANIO.items():
        fila = dist.fila(int(celda[1:]))
        if fila is not None:
            w(DET, f"{celda[0]}{fila}", plantilla_txt.format(anio=p["anio"]), False)
    for t in F.TABLAS:
        if not dist.existe(t.clave):
            continue
        filas = tablas[t.clave]
        base = dist.primera_fila(t.clave)
        n = dist.filas_usadas(t.clave)
        for i, f in enumerate(filas):
            r = base + i
            if n > t.cupos:  # tabla con filas insertadas: se renumera el consecutivo
                w(DET, f"A{r}", i + 1)
            fecha = R.parse_fecha(f["B"])
            w(DET, f"B{r}", F.fecha_texto(fecha) if fecha else f["B"], True)
            w(DET, f"C{r}", f["C"], True)
            w(DET, f"D{r}", f["D"], True)
            w(DET, f"E{r}", f["E"])
            w(DET, f"F{r}", f["F"], True)
            w(DET, f"G{r}", f["G"])
            w(DET, f"H{r}", f["H"])
        # Textos completos: ajuste de texto y alto de fila según el contenido
        filas_tabla = list(range(base, base + n))
        ajustar.append({"hoja": DET, "rango": f"B{base}:H{base + n - 1}", "filas": filas_tabla})
        altos_libres[DET].update(filas_tabla)
        formato_libre[DET].update(f"{c}{r}" for r in filas_tabla for c in "BCDEFGH")
    for clave, celda in F.FIRMAS_DET.items():
        col, fila = celda[0], int(celda[1:])
        cfg_clave = {"nombre_rector": "rector_nombre", "nombre_secretaria": "secretaria_nombre",
                     "cargo_rector": "rector_cargo", "cargo_secretaria": "secretaria_cargo"}[clave]
        w(DET, f"{col}{dist.fila(fila)}", cfg[cfg_clave])
    permitidas[DET].add(F.PAGINA_DET)
    ultima_det = dist.fila(F.FILA_ULTIMA_DET)

    trabajo = {
        "archivo": str(archivo),
        "limpiar": [{"hoja": h, "rango": r} for h, r in F.NOTAS_SYSCOLEGIOS],
        "eliminar": [{"hoja": DET, "desde": a, "hasta": b} for a, b in dist.eliminaciones],
        "insertar": [{"hoja": DET, "fila": fila, "cantidad": k} for fila, k in dist.inserciones],
        "escribir": esc,
        # Reporte en blanco y negro (la plantilla trae resaltados en amarillo, verde y textos en color)
        "sin_color": [{"hoja": EST, "rango": "A1:K55"}, {"hoja": DET, "rango": f"A1:K{ultima_det}"}],
        "ajustar": ajustar,
        # Estadístico en una sola hoja con firmas; Detalle ajustado al ancho de la hoja (vertical)
        "impresion": [
            {"hoja": EST, "area": F.AREA_IMPRESION_EST, "ancho": 1, "alto": 1},
            {"hoja": DET, "area": f"$A$1:$H${ultima_det}", "ancho": 1, "alto": 0},
        ],
        "paginas": {"hoja": DET, "celda": F.PAGINA_DET, "plantilla": "Página 1 de {N}"},
        "leer": [{"clave": "cuadro", "hoja": EST, "rango": "C6:K47"}],
        "guardar": True,
    }
    extras = {"permitidas": permitidas, "formato_libre": formato_libre, "altos_libres": altos_libres,
              "ultima_det": ultima_det, "detalle_vacio": not any(dist.existe(t.clave) for t in F.TABLAS),
              "hojas_soporte": [], "totales_soporte": {}}

    # Hojas de soporte desde el listado de Syscolegios (ADR-001): Conteo, Género y Edad
    datos = SY.datos_soporte(pid)
    if datos:
        textos = {"titulo": encabezado, "version": F.VERSION_FORMATO, "codigo": F.CODIGO_FORMATO}
        hojas = soportes.construir(datos, textos, cfg)
        trabajo["hojas_nuevas"] = [{k: v for k, v in h.items() if k != "celda_total"} for h in hojas]
        extras["hojas_soporte"] = [h["nombre"] for h in hojas]
        esperado = {"Conteo": datos["total"],
                    "Genero": sum(m + h for _, m, h in (datos["genero"] or [])),
                    "Edad": sum(sum(v) for _, v in (datos["edad"] or []))}
        extras["totales_soporte"] = {h["nombre"]: (h["celda_total"], esperado[h["nombre"]]) for h in hojas}
    return trabajo, dist, extras


def _texto_celdas(ws) -> list[tuple[str, str]]:
    out = []
    for fila in ws.iter_rows():
        for c in fila:
            if isinstance(c.value, str):
                out.append((c.coordinate, c.value))
    return out


def _color(c):
    try:
        if c is None:
            return None
        if c.type == "rgb":
            return None if c.rgb in ("FF000000", "FFFFFFFF", "00000000") else c.rgb
        if c.type == "theme":
            return None if c.theme in (0, 1) else f"tema {c.theme}"
        if c.type == "indexed":
            return None if c.indexed in (8, 9, 64, 65) else f"índice {c.indexed}"
    except Exception:
        return None
    return None


def verificar_archivo(pid: int, archivo: Path, dist: F.Distribucion, extras: dict,
                      lecturas: dict) -> list[dict]:
    """Verificaciones posteriores sobre el archivo ya generado. Devuelve los fallos."""
    q = R.cuadro(pid)
    fallos = []

    def f(codigo, hoja, celda, campo, valor, regla, correccion):
        fallos.append(item("error", codigo, hoja, celda, campo, valor, regla, correccion))

    # 1) Excel recalculó las fórmulas oficiales y coinciden con el cálculo de la herramienta (V01, V02)
    filas = lecturas.get("cuadro") or []
    cols = "CDEFGHIJK"
    for idx, curso in enumerate(F.CURSOS + ["TOTAL"]):
        esperado = q["total"] if curso == "TOTAL" else q["cursos"][curso]
        valores = filas[idx] if idx < len(filas) else []
        for j, col in enumerate(cols):
            real = valores[j] if j < len(valores) else None
            real = int(real or 0)
            if real != int(esperado[col] or 0):
                f("V01", F.HOJA_EST, f"{col}{6 + idx}", f"{F.COLUMNAS[col]} {curso}", real,
                  "El valor calculado por Excel no coincide con el cálculo de la herramienta.",
                  "Informe este caso: el archivo no se entregó.")

    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        wb = load_workbook(archivo)
    est, det = wb[F.HOJA_EST], wb[F.HOJA_DET]

    # 2) Sin XXX ni textos guía pendientes (V12) y encabezados iguales (V13)
    for ws in (est, det):
        for coord, txt in _texto_celdas(ws):
            if "XXX" in txt.upper() or F.TEXTO_GUIA_NOMBRE.lower() in txt.lower() \
                    or txt.strip() in ("Rector(a)", "Rector (a)", "Secretaria(o) Académica(o)", "(DD-MM-AAAA)") \
                    or "(DD-MM-AAAA)" in txt or "se genera directamente desde Syscolegios" in txt:
                f("V12", ws.title, coord, "Texto pendiente", txt.replace("\n", " / "),
                  "No deben quedar XXX, textos guía ni la nota de Syscolegios.", "Complete la configuración o los datos.")
    if est[F.ENCABEZADO_EST].value != det[F.ENCABEZADO_DET].value:
        f("V13", F.HOJA_DET, F.ENCABEZADO_DET, "Encabezado", det[F.ENCABEZADO_DET].value,
          "El encabezado del detalle debe ser igual al del estadístico.", "Informe este caso.")

    # 3) El detalle del archivo cuadra con el cuadro del archivo (V07), leído del propio Excel
    conteos = {c: {k: 0 for k in "DEFGHJ"} for c in F.CURSOS}
    col_tabla = {"ingreso": "F", "retiro": "G", "desercion": "H", "repitente": "E", "pendiente": "D"}
    for t in F.TABLAS:
        if not dist.existe(t.clave):
            continue
        base = dist.primera_fila(t.clave)
        for i in range(dist.filas_usadas(t.clave)):
            r = base + i
            curso = det[f"D{r}"].value
            if not curso:
                continue
            if t.clave in col_tabla and curso in conteos:
                conteos[curso][col_tabla[t.clave]] += 1
            elif t.clave == "cambio":
                m = re.search(r"ingresa a (\S+)", str(det[f"G{r}"].value or ""))
                if curso in conteos:
                    conteos[curso]["J"] -= 1
                if m and m.group(1) in conteos:
                    conteos[m.group(1)]["J"] += 1
    for curso in F.CURSOS:
        fila = F.fila_curso(curso)
        for col in "DEFGHJ":
            en_cuadro = int(est[f"{col}{fila}"].value or 0)
            if en_cuadro != conteos[curso][col]:
                f("V07", F.HOJA_EST, f"{col}{fila}", f"{F.COLUMNAS[col]} {curso}", en_cuadro,
                  f"El detalle del archivo tiene {conteos[curso][col]} registro(s) y el cuadro {en_cuadro}.",
                  "Informe este caso: el archivo no se entregó.")

    # 4) Blanco y negro (V25): sin rellenos ni letras de color en lo que se imprime
    for ws, ultima in ((est, 55), (det, extras["ultima_det"])):
        for fila in ws.iter_rows(min_row=1, max_row=ultima, max_col=11):
            for c in fila:
                if getattr(c, "_style", None) is None:
                    continue
                relleno = _color(c.fill.fgColor) if c.fill is not None and c.fill.fill_type else None
                letra = _color(c.font.color) if c.font is not None else None
                if relleno or letra:
                    f("V25", ws.title, c.coordinate, "Color", relleno or letra,
                      "El reporte se entrega sin colores.", "Informe este caso: el archivo no se entregó.")
                    break

    # 5) Impresión (V26): Estadístico en una sola página con firmas; Detalle ajustado al ancho, vertical
    for ws, area, alto in ((est, F.AREA_IMPRESION_EST, 1), (det, f"$A$1:$H${extras['ultima_det']}", 0)):
        ps, ajuste = ws.page_setup, ws.sheet_properties.pageSetUpPr
        problemas = []
        if (ws.print_area or "").replace("'", "").split("!")[-1] != area:
            problemas.append(f"área {ws.print_area}")
        if not (ajuste is not None and ajuste.fitToPage):
            problemas.append("sin ajuste a página")
        if int(ps.fitToWidth or 1) != 1 or (alto and int(ps.fitToHeight or 1) != alto) or (not alto and int(ps.fitToHeight or 0) != 0):
            problemas.append(f"ajuste {ps.fitToWidth}×{ps.fitToHeight}")
        if ps.orientation not in (None, "portrait"):
            problemas.append(f"orientación {ps.orientation}")
        if problemas:
            f("V26", ws.title, "-", "Impresión", "; ".join(problemas),
              "La hoja debe imprimirse vertical, ajustada al ancho (Estadístico en una sola página).",
              "Informe este caso: el archivo no se entregó.")
    wb.close()

    # 6) Hojas de soporte (V33): los totales calculados por Excel coinciden con el listado de Syscolegios
    if extras.get("totales_soporte"):
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            wv = load_workbook(archivo, data_only=True, read_only=True)
        for hoja, (celda, esperado) in extras["totales_soporte"].items():
            real = wv[hoja][celda].value if hoja in wv.sheetnames else None
            if int(real or 0) != int(esperado):
                f("V33", hoja, celda, "Total de la hoja de soporte", real,
                  f"El total debe ser {esperado} según el listado de Syscolegios.", "Informe este caso: el archivo no se entregó.")
        wv.close()

    # 7) Formato idéntico al oficial (V24) y fórmulas intactas (V03)
    for d in fidelidad.comparar(PLANTILLA_LIMPIA, archivo, {F.HOJA_DET: dist}, extras["permitidas"],
                                sin_color={F.HOJA_EST, F.HOJA_DET},
                                formato_libre=extras["formato_libre"], altos_libres=extras["altos_libres"],
                                impresion_libre={F.HOJA_EST, F.HOJA_DET}):
        codigo = "V03" if "fórmula" in d["aspecto"] else "V24"
        f(codigo, d["hoja"], d["celda"], d["aspecto"], d["encontrado"],
          f"El formato oficial cambió. Esperado: {d['esperado']}", "Informe este caso: el archivo no se entregó.")
    return fallos


def generar(pid: int) -> dict:
    """Genera el Excel de la versión en curso (el PDF se genera al cerrar el período)."""
    p = R.periodo(pid)
    if p["estado"] != "borrador":
        return {"ok": False, "mensaje": "Esta versión ya fue enviada. Si piden ajustes, use «Registrar ajustes solicitados»."}
    errores = [v for v in V.validar(pid) if v["severidad"] == "error"]
    if errores:
        return {"ok": False, "mensaje": f"Hay {len(errores)} error(es) por corregir antes de generar.",
                "validaciones": errores}
    preparar()
    destino = ruta_salida(p, ".xlsx")
    tmp = destino.with_name("~tmp_" + destino.name)
    shutil.copy2(PLANTILLA_LIMPIA, tmp)
    try:
        trabajo, dist, extras = construir_trabajo(pid, tmp)
        res = excel_com.ejecutar(trabajo)
        fallos = verificar_archivo(pid, tmp, dist, extras, res.get("lecturas") or {})
        if fallos:
            return {"ok": False, "mensaje": "El archivo generado no superó las verificaciones y no se entregó.",
                    "validaciones": fallos}
        tmp.replace(destino)
    finally:
        tmp.unlink(missing_ok=True)

    huella = huella_datos(pid)
    resultado = {
        "paginas_detalle": res.get("paginas"),
        "paginas_estadistico": (res.get("paginas_por_hoja") or {}).get(F.HOJA_EST),
        "filas_insertadas": sum(k for _, k in dist.inserciones),
        "tablas_detalle": [t.titulo for t in F.TABLAS if dist.existe(t.clave)],
        "hojas_soporte": extras["hojas_soporte"],
        "detalle_vacio": extras["detalle_vacio"],
        "avisos": res.get("avisos") or [],
        "verificaciones": [
            "Fórmulas oficiales intactas y recalculadas por Excel (K6:K47, C47:J47).",
            "Totales de Excel = cálculo de la herramienta en los 41 cursos.",
            "Detalle novedades del archivo cuadra con las columnas D, E, F, G, H y J del cuadro.",
            "Solo las tablas del detalle con información; textos completos (ajuste de texto y alto de fila).",
            "Sin XXX, textos guía ni nota de Syscolegios; encabezados de ambas hojas iguales.",
            "Sin colores: rellenos y letras en blanco y negro.",
            "Impresión vertical: Estadístico en una sola página con firmas; Detalle ajustado al ancho.",
            "Formato oficial conservado: fuentes, bordes, combinadas, anchos, comentarios, listas, imágenes y encabezado/pie.",
        ],
    }
    archivo_rel = str(destino.relative_to(REPORTES_DIR))
    db.ejecutar("INSERT INTO generacion (periodo_id, version, fecha, archivo, pdf, sha256, huella_datos, resultado) "
                "VALUES (?,?,?,?,?,?,?,?)",
                (pid, p["version"], db.ahora(), archivo_rel, None, sha256(destino), huella,
                 json.dumps(resultado, ensure_ascii=False)))
    db.auditar("generar", pid, {"archivo": archivo_rel, "version": p["version"]})
    return {"ok": True, "archivo": archivo_rel, **resultado}


def exportar_pdf(archivo_rel: str, detalle_vacio: bool, hojas_soporte: list[str] | None = None) -> str:
    """PDF del Excel ya enviado y aprobado (se usa al cerrar el período). Si no hubo novedades,
    solo se incluye el cuadro estadístico (Instructivo A21)."""
    xlsx = REPORTES_DIR / archivo_rel
    pdf = xlsx.with_suffix(".pdf")
    tmp = pdf.with_name("~tmp_" + pdf.name)
    # Orden del Instructivo (A109): Estadístico, Detalle, Syscolegios conteo, género y edad
    hojas = ([F.HOJA_EST] if detalle_vacio else [F.HOJA_EST, F.HOJA_DET]) + list(hojas_soporte or [])
    try:
        excel_com.ejecutar({"archivo": str(xlsx), "guardar": False, "pdf": {"ruta": str(tmp), "hojas": hojas}})
        tmp.replace(pdf)
    finally:
        tmp.unlink(missing_ok=True)
    return str(pdf.relative_to(REPORTES_DIR))
