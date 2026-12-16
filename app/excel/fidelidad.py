"""Verificador de fidelidad: el archivo generado debe ser visualmente idéntico al formato oficial.

Compara la plantilla contra el archivo generado y reporta cualquier diferencia que NO sea
un dato permitido: estilos (fuente, relleno, bordes, alineación, formato numérico), celdas
combinadas, anchos de columna, altos de fila, fórmulas, textos fijos, comentarios, listas
desplegables, imágenes, paneles inmovilizados y configuración de impresión.

Solo lee archivos (openpyxl en modo lectura y el XML interno); nunca los modifica.
"""
from __future__ import annotations

import re
import warnings
import zipfile
from pathlib import Path
from xml.etree import ElementTree as ET

from openpyxl import load_workbook
from openpyxl.cell.cell import MergedCell
from openpyxl.utils import get_column_letter, range_boundaries
from openpyxl.utils.cell import coordinate_from_string, column_index_from_string

from ..dominio import formato as F

NS = {
    "m": "http://schemas.openxmlformats.org/spreadsheetml/2006/main",
    "r": "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
    "x14": "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main",
    "xm": "http://schemas.microsoft.com/office/excel/2006/main",
}


class SinInserciones:
    """Distribución identidad para hojas sin filas insertadas ni eliminadas."""

    insertadas: dict = {}

    def fila(self, r):
        return r

    def mapa_inverso(self, r):
        return r

    def filas_insertadas_salida(self):
        return set()


def _cargar(ruta):
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        return load_workbook(ruta)


def _estilo(cell, cache, sin_color: bool = False):
    """Firma del formato de una celda. Con sin_color se ignoran relleno y color de letra
    (el reporte se entrega en blanco y negro), pero se exigen fuente, tamaño, negrita,
    bordes, alineación y formato numérico."""
    if isinstance(cell, MergedCell):  # celda interna de un rango combinado
        return ("combinada",)
    estilo = getattr(cell, "_style", None)
    clave = id(cell.parent.parent), tuple(estilo) if estilo is not None else (), sin_color
    if clave not in cache:
        f = cell.font
        fuente = ((f.name, f.sz, f.b, f.i, f.u, f.strike, f.vertAlign) if sin_color else repr(f))
        cache[clave] = (
            fuente, None if sin_color else repr(cell.fill), repr(cell.border), repr(cell.alignment),
            cell.number_format, repr(cell.protection),
        )
    return cache[clave]


def _anchos(ws):
    out = {}
    for _, dim in ws.column_dimensions.items():
        if dim.min is None:
            continue
        for c in range(dim.min, (dim.max or dim.min) + 1):
            out[c] = (round(dim.width or 0, 2), bool(dim.hidden))
    return out


# ----------------------------------------------------------------- XML interno
def _partes_hojas(ruta) -> dict[str, str]:
    with zipfile.ZipFile(ruta) as z:
        wbx = ET.fromstring(z.read("xl/workbook.xml"))
        rels = ET.fromstring(z.read("xl/_rels/workbook.xml.rels"))
    destino = {r.get("Id"): r.get("Target") for r in rels}
    partes = {}
    for s in wbx.find("m:sheets", NS):
        t = destino[s.get(f"{{{NS['r']}}}id")].lstrip("/")
        partes[s.get("name")] = t if t.startswith("xl/") else "xl/" + t
    return partes


def _celdas_sqref(sqref: str) -> set[tuple[int, int]]:
    celdas = set()
    for parte in sqref.split():
        c1, r1, c2, r2 = range_boundaries(parte)
        for r in range(r1, r2 + 1):
            for c in range(c1, c2 + 1):
                celdas.add((c, r))
    return celdas


def _validaciones(xml: bytes) -> list[tuple[str, set]]:
    raiz = ET.fromstring(xml)
    out = []
    dvs = raiz.find("m:dataValidations", NS)
    if dvs is not None:
        for dv in dvs:
            f1 = dv.find("m:formula1", NS)
            out.append(((f1.text if f1 is not None else "").lstrip("="), _celdas_sqref(dv.get("sqref", ""))))
    for dv in raiz.iter(f"{{{NS['x14']}}}dataValidation"):
        f = dv.find("x14:formula1/xm:f", NS)
        sq = dv.find("xm:sqref", NS)
        out.append(((f.text if f is not None else "").lstrip("="), _celdas_sqref(sq.text if sq is not None else "")))
    return out


def _filas_alto_fijo(ruta) -> dict[str, set[int]]:
    """Filas con alto fijo (customHeight=1) por hoja, leídas del XML."""
    partes = _partes_hojas(ruta)
    out = {}
    with zipfile.ZipFile(ruta) as z:
        for hoja, parte in partes.items():
            xml = z.read(parte)
            out[hoja] = {int(m.group(1)) for m in re.finditer(rb'<row r="(\d+)"[^>]*?customHeight="(?:1|true)"', xml)}
    return out


def _encabezado_pie(xml: bytes) -> str:
    m = re.search(rb"<headerFooter.*?</headerFooter>|<headerFooter[^>]*/>", xml, re.S)
    return m.group(0).decode("utf-8") if m else ""


def _config_impresion(xml: bytes) -> dict:
    raiz = ET.fromstring(xml)
    out = {}
    for etiqueta in ("pageSetup", "pageMargins", "printOptions"):
        e = raiz.find(f"m:{etiqueta}", NS)
        if e is not None:
            out[etiqueta] = {k: v for k, v in e.attrib.items() if not k.endswith("}id")}
    return out


# ----------------------------------------------------------------- comparación
def comparar(plantilla: Path, generado: Path, distribuciones: dict | None = None,
             permitidas: dict[str, set[str]] | None = None, *,
             sin_color: set[str] | None = None,
             formato_libre: dict[str, set[str]] | None = None,
             altos_libres: dict[str, set[int]] | None = None,
             impresion_libre: set[str] | None = None) -> list[dict]:
    """Devuelve la lista de diferencias no permitidas (vacía = formato intacto).

    distribuciones : {hoja: Distribucion} para hojas con filas insertadas o eliminadas.
    permitidas     : {hoja: {"C6", ...}} celdas (del archivo generado) cuyo VALOR puede cambiar.
    sin_color      : hojas que se entregan en blanco y negro (no se comparan rellenos ni color de letra).
    formato_libre  : {hoja: {celdas}} celdas cuya alineación puede cambiar (ajuste de texto en filas de datos).
    altos_libres   : {hoja: {filas}} filas del archivo generado cuyo alto se ajusta al contenido.
    impresion_libre: hojas cuya configuración de impresión se ajusta (se verifica aparte).
    """
    distribuciones = distribuciones or {}
    permitidas = permitidas or {}
    sin_color = sin_color or set()
    formato_libre = formato_libre or {}
    altos_libres = altos_libres or {}
    impresion_libre = impresion_libre or set()
    hall: list[dict] = []

    def h(hoja, celda, aspecto, esperado, encontrado):
        hall.append({"hoja": hoja, "celda": celda, "aspecto": aspecto,
                     "esperado": str(esperado)[:200], "encontrado": str(encontrado)[:200]})

    wa, wb = _cargar(plantilla), _cargar(generado)
    # Las hojas oficiales deben estar todas y en el mismo orden; se admiten hojas de soporte adicionales
    # (Conteo, Genero, Edad), que no forman parte del formato y no se comparan.
    if [s for s in wb.sheetnames if s in wa.sheetnames] != wa.sheetnames:
        h("(libro)", "-", "hojas y orden", wa.sheetnames, wb.sheetnames)
        return hall

    cache: dict = {}
    fijas = _filas_alto_fijo(plantilla)
    for nombre in wa.sheetnames:
        a, b = wa[nombre], wb[nombre]
        dist = distribuciones.get(nombre, SinInserciones())
        perm = permitidas.get(nombre, set())
        libres = formato_libre.get(nombre, set())
        sc = nombre in sin_color
        insertadas = dist.filas_insertadas_salida()

        if a.sheet_state != b.sheet_state:
            h(nombre, "-", "visibilidad de la hoja", a.sheet_state, b.sheet_state)
        if a.freeze_panes != b.freeze_panes:
            h(nombre, "-", "paneles inmovilizados", a.freeze_panes, b.freeze_panes)

        # Celdas: estilo y valor
        a_max_r = a.max_row
        max_r = b.max_row
        max_c = max(a.max_column, b.max_column)
        for r in range(1, max_r + 1):
            ra = dist.mapa_inverso(r)
            for c in range(1, max_c + 1):
                cb = b.cell(r, c)
                coord = cb.coordinate
                if ra is None or ra > a_max_r:
                    if cb.value not in (None, "") and coord not in perm:
                        h(nombre, coord, "valor fuera del formato", None, cb.value)
                    continue
                ca = a.cell(ra, c)
                ea, eb = _estilo(ca, cache, sc), _estilo(cb, cache, sc)
                if coord in libres and ea != eb:
                    ea, eb = ea[:3] + ea[4:], eb[:3] + eb[4:]   # se permite cambiar solo la alineación
                if ea != eb:
                    h(nombre, coord, "formato de celda", ea, eb)
                if coord in perm:
                    continue
                va = None if r in insertadas else ca.value
                if va != cb.value:
                    h(nombre, coord, "valor/fórmula", va, cb.value)

        # Celdas combinadas (las de filas eliminadas desaparecen con ellas)
        def mapear_rango(rng):
            c1, r1, c2, r2 = range_boundaries(str(rng))
            f1, f2 = dist.fila(r1), dist.fila(r2)
            if f1 is None or f2 is None:
                return None
            return f"{get_column_letter(c1)}{f1}:{get_column_letter(c2)}{f2}"

        esperadas = {x for x in (mapear_rango(m) for m in a.merged_cells.ranges) if x}
        actuales = {str(m) for m in b.merged_cells.ranges}
        if esperadas != actuales:
            h(nombre, "-", "celdas combinadas", sorted(esperadas - actuales), sorted(actuales - esperadas))

        # Anchos de columna
        aa, ab = _anchos(a), _anchos(b)
        for col in sorted(set(aa) | set(ab)):
            wa_, wb_ = aa.get(col, (None, False)), ab.get(col, (None, False))
            # Excel ajusta el ancho guardado a su cuadrícula de píxeles (≤ 1 px ≈ 0,15 caracteres)
            if wa_[1] == wb_[1] and wa_[0] is not None and wb_[0] is not None and abs(wa_[0] - wb_[0]) <= 0.15:
                continue
            if wa_ != wb_:
                h(nombre, get_column_letter(col), "ancho de columna", wa_, wb_)

        # Altos de fila
        for r in range(1, max_r + 1):
            ra = dist.mapa_inverso(r)
            if ra is None or r in altos_libres.get(nombre, set()):
                continue
            da, db = a.row_dimensions.get(ra), b.row_dimensions.get(r)
            if ra not in fijas.get(nombre, set()) and not (da is not None and da.hidden):
                continue  # alto automático: Excel lo recalcula al abrir el archivo
            ha = (round(da.height, 2) if da and da.height else None, bool(da.hidden) if da else False)
            hb = (round(db.height, 2) if db and db.height else None, bool(db.hidden) if db else False)
            # Excel ajusta el alto guardado a su cuadrícula de píxeles (1 px = 0,75 pt)
            if ha[1] == hb[1] and ha[0] is not None and hb[0] is not None and abs(ha[0] - hb[0]) <= 0.75:
                continue
            if ha != hb:
                h(nombre, f"fila {r}", "alto de fila", ha, hb)

        # Comentarios
        def comentarios(ws, mapear):
            out = {}
            for fila in ws.iter_rows():
                for cel in fila:
                    if cel.comment:
                        f = mapear(cel.row)
                        if f is not None:
                            out[f"{cel.column_letter}{f}"] = cel.comment.text.strip()
            return out

        ka, kb = comentarios(a, dist.fila), comentarios(b, lambda x: x)
        if ka != kb:
            for k in sorted(set(ka) | set(kb)):
                if ka.get(k) != kb.get(k):
                    h(nombre, k, "comentario", ka.get(k), kb.get(k))

        # Imágenes (logos)
        def imagenes(ws, mapear):
            out = []
            for im in ws._images:
                ancla = getattr(im.anchor, "_from", None)
                out.append((ancla.col, mapear(ancla.row + 1)) if ancla else ("?", "?"))
            return sorted(out, key=str)

        if imagenes(a, dist.fila) != imagenes(b, lambda x: x):
            h(nombre, "-", "imágenes", imagenes(a, dist.fila), imagenes(b, lambda x: x))

        if len(a.conditional_formatting) != len(b.conditional_formatting):
            h(nombre, "-", "formato condicional", len(a.conditional_formatting), len(b.conditional_formatting))

    # Fórmulas oficiales presentes
    for hoja, formulas in F.FORMULAS_OFICIALES.items():
        dist = distribuciones.get(hoja, SinInserciones())
        for celda, formula in formulas.items():
            col, fila = coordinate_from_string(celda)
            f = dist.fila(fila)
            real = wb[hoja][f"{col}{f}"].value
            if real != formula:
                h(hoja, f"{col}{f}", "fórmula oficial", formula, real)

    # XML: listas desplegables, encabezado/pie e impresión
    pa, pb = _partes_hojas(plantilla), _partes_hojas(generado)
    with zipfile.ZipFile(plantilla) as za, zipfile.ZipFile(generado) as zb:
        for nombre in wa.sheetnames:
            xa, xb = za.read(pa[nombre]), zb.read(pb[nombre])
            dist = distribuciones.get(nombre, SinInserciones())
            if _encabezado_pie(xa) != _encabezado_pie(xb):
                h(nombre, "-", "encabezado / pie de impresión", _encabezado_pie(xa), _encabezado_pie(xb))
            if nombre not in impresion_libre:
                ia, ib = _config_impresion(xa), _config_impresion(xb)
                if ia != ib:
                    h(nombre, "-", "configuración de impresión", ia, ib)
            dva, dvb = _validaciones(xa), _validaciones(xb)
            for formula, celdas in dva:
                esperado = {(c, dist.fila(r)) for c, r in celdas if dist.fila(r) is not None}
                filas_dv = {r for _, r in celdas}
                # las filas insertadas heredan la lista de su fila modelo
                for salida, fuente in dist.insertadas.items():
                    if fuente in filas_dv:
                        esperado |= {(c, salida) for c, r in celdas if r == fuente}
                cubierto = set().union(*[s for f, s in dvb if f == formula]) if dvb else set()
                faltan = esperado - cubierto
                if faltan:
                    muestra = sorted(f"{get_column_letter(c)}{r}" for c, r in faltan)[:6]
                    h(nombre, ", ".join(muestra), "lista desplegable", formula, "no aplicada")
    return hall
