"""Hojas de soporte del reporte (Instructivo A108-A109): Syscolegios conteo por curso, género por grado
y edad por grado (ADR-001).

Se construyen desde el listado de Syscolegios del período, con el MISMO encabezado del F-COL-31 hecho en
celdas (colegio, mes, fecha, versión, código y logos del formato) y las firmas, en una página vertical.
"""
from __future__ import annotations

import re
import zipfile
from pathlib import Path
from xml.etree import ElementTree as ET

from openpyxl.utils import get_column_letter

from ..dominio import formato as F
from ..nucleo.rutas import PLANTILLA_DIR, plantilla_original

NOMBRES = ["Conteo", "Genero", "Edad"]          # mismos nombres de hoja que usa el colegio
EMU_POR_PUNTO = 12700
NS = {"xdr": "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing",
      "a": "http://schemas.openxmlformats.org/drawingml/2006/main",
      "r": "http://schemas.openxmlformats.org/officeDocument/2006/relationships"}


def logos_formato() -> dict:
    """Extrae una sola vez los logos del encabezado del formato oficial (Alianza Educativa y escudo SED)."""
    carpeta = PLANTILLA_DIR / "logos"
    info = carpeta / "logos.txt"
    if info.exists():
        datos = {}
        for linea in info.read_text(encoding="utf-8").splitlines():
            clave, archivo, ancho, alto = linea.split("|")
            datos[clave] = {"archivo": str(carpeta / archivo), "ancho": float(ancho), "alto": float(alto)}
        return datos
    carpeta.mkdir(parents=True, exist_ok=True)
    datos = {}
    with zipfile.ZipFile(plantilla_original()) as z:
        dibujo = ET.fromstring(z.read("xl/drawings/drawing1.xml"))
        rels = ET.fromstring(z.read("xl/drawings/_rels/drawing1.xml.rels"))
        destino = {r.get("Id"): r.get("Target") for r in rels}
        for ancla in dibujo:
            col = ancla.find("xdr:from/xdr:col", NS)
            ext = ancla.find("xdr:ext", NS)
            blip = ancla.find(".//a:blip", NS)
            if col is None or ext is None or blip is None:
                continue
            clave = "logo" if int(col.text) < 5 else "escudo"
            objetivo = destino[blip.get(f"{{{NS['r']}}}embed")]
            nombre = Path(objetivo).name
            (carpeta / nombre).write_bytes(z.read("xl/media/" + nombre))
            datos[clave] = {"archivo": str(carpeta / nombre),
                            "ancho": int(ext.get("cx")) / EMU_POR_PUNTO, "alto": int(ext.get("cy")) / EMU_POR_PUNTO}
    info.write_text("\n".join(f"{k}|{Path(v['archivo']).name}|{v['ancho']}|{v['alto']}" for k, v in datos.items()),
                    encoding="utf-8")
    return datos


def _encabezado(celdas, rangos: dict, textos: dict):
    """Encabezado F-COL-31 en celdas: logo | colegio-mes-fecha | escudo | versión / código / página."""
    celdas += [
        {"rango": rangos["logo"], "combinar": True, "borde": True},
        {"rango": rangos["titulo"], "combinar": True, "borde": True, "negrita": True, "tam": 10, "ajustar": True,
         "valor": textos["titulo"]},
        {"rango": rangos["escudo"], "combinar": True, "borde": True},
        {"rango": rangos["version"], "combinar": True, "borde": True, "negrita": True, "tam": 9, "valor": textos["version"]},
        {"rango": rangos["codigo"], "combinar": True, "borde": True, "negrita": True, "tam": 9, "valor": textos["codigo"]},
        {"rango": rangos["pagina"], "combinar": True, "borde": True, "negrita": True, "tam": 9, "valor": "Página 1 de 1"},
    ]


def _firmas(celdas, fila: int, izq: tuple[str, str], der: tuple[str, str], cfg: dict):
    """Firmas como en el Estadístico: línea, nombre y cargo de Rectoría y Secretaría Académica."""
    for (a, b), nombre, cargo in ((izq, cfg["rector_nombre"], cfg["rector_cargo"]),
                                  (der, cfg["secretaria_nombre"], cfg["secretaria_cargo"])):
        celdas += [
            {"rango": f"{a}{fila}:{b}{fila}", "combinar": True, "linea_abajo": True},
            {"rango": f"{a}{fila + 1}:{b}{fila + 1}", "combinar": True, "valor": nombre, "alinear": "izquierda", "tam": 11},
            {"rango": f"{a}{fila + 2}:{b}{fila + 2}", "combinar": True, "valor": cargo, "alinear": "izquierda", "tam": 11,
             "negrita": True},
        ]


def _hoja(nombre, despues_de, anchos, rangos, textos, logos, cuerpo, ultima_col, ultima_fila, altos):
    celdas = []
    _encabezado(celdas, rangos, textos)
    celdas += cuerpo
    spec_logos = [{**logos[k], "rango": rangos[k]} for k in ("logo", "escudo") if k in logos]
    return {"nombre": nombre, "despues_de": despues_de, "anchos": anchos,
            "altos": [[1, 22.5], [2, 22.5], [3, 22.5]] + altos, "celdas": celdas, "logos": spec_logos,
            "area": f"$A$1:${ultima_col}${ultima_fila}"}


# Columnas y encabezado iguales al Estadístico (A:K)
ANCHOS_EST = [["A", 1.27], ["B", 11.54], ["C", 11.09], ["D", 11.09], ["E", 11.09], ["F", 11.45],
              ["G", 11.09], ["H", 11.09], ["I", 12.73], ["J", 12.73], ["K", 7.27]]
RANGOS_EST = {"logo": "B1:C3", "titulo": "D1:H3", "escudo": "I1:I3",
              "version": "J1:K1", "codigo": "J2:K2", "pagina": "J3:K3"}


def _titulo(celdas, fila, rango_cols, titulo, fuente):
    a, b = rango_cols
    celdas += [
        {"rango": f"{a}{fila}:{b}{fila}", "combinar": True, "negrita": True, "tam": 11, "valor": titulo},
        {"rango": f"{a}{fila + 1}:{b}{fila + 1}", "combinar": True, "tam": 8, "cursiva": True, "valor": fuente},
    ]


def construir(datos: dict, textos: dict, cfg: dict) -> list[dict]:
    """Especificaciones de las tres hojas para el motor de Excel."""
    logos = logos_formato()
    fuente = ("Fuente: Syscolegios · Listado general de estudiantes"
              + (f" generado el {datos['fecha_generacion']}" if datos.get("fecha_generacion") else ""))
    hojas = []

    # ---- Conteo por curso
    cuerpo, fila0 = [], 5
    _titulo(cuerpo, fila0, ("B", "K"), "REPORTE SYSCOLEGIOS · CONTEO DE ESTUDIANTES POR CURSO", fuente)
    h = fila0 + 3
    if datos.get("con_pendientes"):
        # Activos + no legalizados (antiguos pendientes por formalizar, columna D del cuadro) = TOTAL del curso
        cols = [("CURSO", "B", "C"), ("ACTIVOS", "D", "E"), ("NO LEGALIZADOS (ANTIGUOS PENDIENTES)", "F", "H"), ("TOTAL", "I", "K")]
    else:
        cols = [("CURSO", "D", "F"), ("ESTUDIANTES", "G", "H")]
    cuerpo += [{"rango": f"{a}{h}:{b}{h}", "combinar": True, "borde": True, "negrita": True, "ajustar": True, "valor": t}
               for t, a, b in cols]
    r = h
    for curso, activos, pend in datos["conteo"]:
        r += 1
        fila = [curso, activos, pend, f"={cols[1][1]}{r}+{cols[2][1]}{r}"] if len(cols) == 4 else [curso, activos + pend]
        for (t, a, b), v in zip(cols, fila):
            cuerpo.append({"rango": f"{a}{r}:{b}{r}", "combinar": True, "borde": True, "valor": v,
                           "negrita": t in ("CURSO", "TOTAL"), "texto": t == "CURSO"})
    r += 1
    cuerpo.append({"rango": f"{cols[0][1]}{r}:{cols[0][2]}{r}", "combinar": True, "borde": True, "negrita": True, "valor": "TOTAL"})
    cuerpo += [{"rango": f"{a}{r}:{b}{r}", "combinar": True, "borde": True, "negrita": True,
                "valor": f"=SUM({a}{h + 1}:{a}{r - 1})"} for _, a, b in cols[1:]]
    total_conteo = f"{cols[-1][1]}{r}"
    firmas = r + 5
    _firmas(cuerpo, firmas, ("B", "E"), ("H", "K"), cfg)
    conteo = _hoja("Conteo", F.HOJA_DET, ANCHOS_EST, RANGOS_EST, textos, logos, cuerpo, "K", firmas + 2, [[h, 30]])
    conteo["celda_total"] = total_conteo
    hojas.append(conteo)

    anterior = "Conteo"

    # ---- Género por grado (solo si el listado trae el género)
    if datos.get("genero"):
        hojas.append(_hoja_genero(datos, textos, logos, fuente, cfg, fila0, h, anterior))
        anterior = "Genero"
    # ---- Edad por grado (solo si el listado trae la edad)
    if datos.get("edad"):
        hojas.append(_hoja_edad(datos, textos, logos, fuente, cfg, fila0, h, anterior))
    return hojas


def _hoja_genero(datos, textos, logos, fuente, cfg, fila0, h, anterior):
    cuerpo = []
    _titulo(cuerpo, fila0, ("B", "K"), "REPORTE SYSCOLEGIOS · ESTUDIANTES POR GÉNERO Y GRADO", fuente)
    cols = [("GRADO", "B", "D"), ("MUJERES", "E", "F"), ("HOMBRES", "G", "H"), ("TOTAL", "I", "K")]
    cuerpo += [{"rango": f"{a}{h}:{b}{h}", "combinar": True, "borde": True, "negrita": True, "valor": t} for t, a, b in cols]
    r = h
    for g, muj, hom in datos["genero"]:
        r += 1
        cuerpo += [{"rango": f"B{r}:D{r}", "combinar": True, "borde": True, "negrita": True, "valor": g, "alinear": "izquierda"},
                   {"rango": f"E{r}:F{r}", "combinar": True, "borde": True, "valor": muj},
                   {"rango": f"G{r}:H{r}", "combinar": True, "borde": True, "valor": hom},
                   {"rango": f"I{r}:K{r}", "combinar": True, "borde": True, "negrita": True, "valor": f"=E{r}+G{r}"}]
    r += 1
    cuerpo += [{"rango": f"B{r}:D{r}", "combinar": True, "borde": True, "negrita": True, "valor": "TOTAL"}]
    cuerpo += [{"rango": f"{a}{r}:{b}{r}", "combinar": True, "borde": True, "negrita": True,
                "valor": f"=SUM({a}{h + 1}:{a}{r - 1})"} for _, a, b in cols[1:]]
    firmas = r + 5
    _firmas(cuerpo, firmas, ("B", "E"), ("H", "K"), cfg)
    hoja = _hoja("Genero", anterior, ANCHOS_EST, RANGOS_EST, textos, logos, cuerpo, "K", firmas + 2, [])
    hoja["celda_total"] = f"I{r}"
    return hoja


def _hoja_edad(datos, textos, logos, fuente, cfg, fila0, h, anterior):
    """Una columna por edad, como el soporte del colegio."""
    edades = datos["edades"]
    n = len(edades)
    col = lambda i: get_column_letter(3 + i)          # C, D, …
    ult_edad, col_total = col(n - 1), col(n)
    anchos = [["A", 1.27], ["B", 12.5]] + [[col(i), 4.4] for i in range(n)] + [[col_total, 9.0]]
    # Encabezado repartido como en el Estadístico: logo ~20 %, título ~48 %, escudo ~10 %, códigos ~20 %
    rangos = {"logo": f"B1:{col(1)}3", "titulo": f"{col(2)}1:{col(n - 6)}3", "escudo": f"{col(n - 5)}1:{col(n - 4)}3",
              "version": f"{col(n - 3)}1:{col_total}1", "codigo": f"{col(n - 3)}2:{col_total}2",
              "pagina": f"{col(n - 3)}3:{col_total}3"}
    cuerpo = []
    _titulo(cuerpo, fila0, ("B", col_total), "REPORTE SYSCOLEGIOS · ESTUDIANTES POR EDAD Y GRADO", fuente)
    cuerpo += [{"rango": f"C{h - 1}:{ult_edad}{h - 1}", "combinar": True, "borde": True, "negrita": True, "valor": "EDAD (AÑOS)"},
               {"rango": f"B{h}", "borde": True, "negrita": True, "valor": "GRADO"},
               {"rango": f"{col_total}{h}", "borde": True, "negrita": True, "valor": "TOTAL"}]
    cuerpo += [{"rango": f"{col(i)}{h}", "borde": True, "negrita": True, "valor": e} for i, e in enumerate(edades)]
    r = h
    for g, valores in datos["edad"]:
        r += 1
        cuerpo.append({"rango": f"B{r}", "borde": True, "negrita": True, "valor": g, "alinear": "izquierda"})
        cuerpo += [{"rango": f"{col(i)}{r}", "borde": True, "valor": v or None} for i, v in enumerate(valores)]
        cuerpo.append({"rango": f"{col_total}{r}", "borde": True, "negrita": True, "valor": f"=SUM(C{r}:{ult_edad}{r})"})
    r += 1
    cuerpo.append({"rango": f"B{r}", "borde": True, "negrita": True, "valor": "TOTAL"})
    cuerpo += [{"rango": f"{col(i)}{r}", "borde": True, "negrita": True, "valor": f"=SUM({col(i)}{h + 1}:{col(i)}{r - 1})"}
               for i in range(n + 1)]
    firmas = r + 5
    mitad = col(n // 2 + 1)
    _firmas(cuerpo, firmas, ("B", col(n // 2 - 2)), (mitad, col_total), cfg)
    hoja = _hoja("Edad", anterior, anchos, rangos, textos, logos, cuerpo, col_total, firmas + 2, [[h - 1, 15]])
    hoja["celda_total"] = f"{col_total}{r}"
    return hoja
