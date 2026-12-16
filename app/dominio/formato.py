"""Conocimiento del formato oficial F-COL-31 V3.

Todo lo que aquí aparece proviene del análisis del archivo (ver docs/FASES_1-4_Diagnostico_y_Propuesta.md):
posiciones de celdas, tablas del detalle, fórmulas oficiales y textos guía.
Las posiciones de filas están en coordenadas de la PLANTILLA (antes de insertar filas).
"""
from __future__ import annotations

import calendar
import datetime as dt
from dataclasses import dataclass

HOJA_EST = "Estadístico"
HOJA_DET = "Detalle novedades"
HOJA_LISTAS = "Hoja1"
HOJA_INS = "Instructivo"
HOJA_CTRL = "Control de cambios"
HOJAS = [HOJA_EST, HOJA_DET, HOJA_LISTAS, HOJA_INS, HOJA_CTRL]

# 41 cursos en el orden exacto de Estadístico!B6:B46
CURSOS = (
    ["Jd01", "Jd02", "Jd03", "Jd04", "Tr01", "Tr02", "Tr03", "Tr04"]
    + [f"{g}{n:02d}" for g in range(1, 12) for n in (1, 2, 3)]
)
FILA_PRIMER_CURSO = 6
FILA_TOTAL = 47
ORDEN_CURSO = {c: i for i, c in enumerate(CURSOS)}


def fila_curso(curso: str) -> int:
    return FILA_PRIMER_CURSO + ORDEN_CURSO[curso]


# Columnas del cuadro estadístico
COLUMNAS = {
    "C": "Matriculados",
    "D": "Antiguos pendientes por formalizar matrícula",
    "E": "Repitentes",
    "F": "Ingresos",
    "G": "Retiros",
    "H": "Desertores",
    "I": "Reprobados",
    "J": "Cambio grado / curso",
    "K": "TOTAL",
}

# Fórmulas oficiales (texto exacto que debe permanecer en el archivo)
def formula_total_curso(fila: int) -> str:
    return f"=IFERROR(C{fila}+D{fila}+F{fila}-G{fila}-H{fila}+J{fila},0)"


FORMULAS_OFICIALES = {
    HOJA_EST: {
        **{f"K{f}": formula_total_curso(f) for f in range(6, 47)},
        **{f"{c}47": f"=SUM({c}6:{c}46)" for c in "CDEFGHIJ"},
        "K47": "=IFERROR(C47+D47+F47-G47-H47+J47,0)",
    },
    HOJA_DET: {"H2": "=Estadístico!J1"},
    HOJA_CTRL: {"B2": "=Estadístico!J2", "E2": "=Estadístico!D1"},
}

# Celdas de encabezado y firmas
ENCABEZADO_EST = "D1"
ENCABEZADO_DET = "E2"
PAGINA_DET = "H4"
FIRMAS_EST = {"nombre_rector": "B54", "nombre_secretaria": "H54", "cargo_rector": "B55", "cargo_secretaria": "H55"}
FIRMAS_DET = {"nombre_rector": "B88", "nombre_secretaria": "F88", "cargo_rector": "B89", "cargo_secretaria": "F89"}
TEXTO_GUIA_NOMBRE = "Escribir nombre en esta fila"

# Área impresa del formato (para el PDF y el conteo de páginas; el .xlsx no se modifica):
# Estadístico hasta las firmas (fila 55); Detalle columnas A:H hasta las firmas (fila 89 de la plantilla).
VERSION_FORMATO = "V.3 -  30/06/2025"     # Estadístico!J1 (se repite en el encabezado de las hojas de soporte)
CODIGO_FORMATO = "Código: F-COL-31"       # Estadístico!J2

AREA_IMPRESION_EST = "$A$1:$K$55"
FILA_ULTIMA_DET = 89

# Nota "*Este reporte se genera directamente desde Syscolegios…" (resaltada en amarillo):
# instrucción interna que no va en el reporte entregado (en los reportes enviados por el colegio está borrada).
NOTAS_SYSCOLEGIOS = [("Estadístico", "B4:K4"), ("Detalle novedades", "B5:G5")]

# Datos de ejemplo que trae la plantilla y que se limpian (confirmado por el colegio)
CELDAS_EJEMPLO = [
    (HOJA_EST, "C39"), (HOJA_EST, "G39"),
    (HOJA_DET, "G11"), (HOJA_DET, "G18:G20"),
]

# Títulos con año "XXX"
TITULOS_ANIO = {
    "A44": "Consolidado desertores año {anio}:",
    "A51": "Consolidado reprobados año {anio}:",
    "A59": "Consolidado retiros año {anio}:",
    "A66": "Consolidado traslados colegios Alianza año {anio}:",
    "A73": "Consolidado estudiantes extranjeros durante el año {anio} ",
}

MESES = ["ENERO", "FEBRERO", "MARZO", "ABRIL", "MAYO", "JUNIO", "JULIO",
         "AGOSTO", "SEPTIEMBRE", "OCTUBRE", "NOVIEMBRE", "DICIEMBRE"]


@dataclass(frozen=True)
class Tabla:
    clave: str          # identificador interno
    titulo: str         # título en la hoja (columna A)
    fila_titulo: int
    primera: int        # primera fila de datos en la plantilla
    cupos: int          # filas de datos que trae la plantilla
    consolidado: bool   # solo se diligencia en diciembre
    columna_estadistico: str | None  # columna del cuadro con la que debe cuadrar

    @property
    def fila_insercion(self) -> int:
        """Fila donde se insertan filas adicionales (siempre dentro de la tabla o justo debajo)."""
        return self.primera + self.cupos - 1 if self.cupos > 1 else self.primera + 1


TABLAS = [
    Tabla("ingreso", "Novedades ingresos", 8, 11, 3, False, "F"),
    Tabla("retiro", "Novedades retiros", 15, 18, 3, False, "G"),
    Tabla("desercion", "Novedades desertores", 22, 25, 3, False, "H"),
    Tabla("cambio", "Novedades cambio grado / curso", 29, 32, 3, False, "J"),
    Tabla("repitente", "Novedades estudiantes repitentes", 37, 40, 3, False, "E"),
    Tabla("cons_desercion", "Consolidado desertores año", 44, 47, 3, True, None),
    Tabla("cons_reprobado", "Consolidado reprobados año", 51, 54, 3, True, None),
    Tabla("cons_retiro", "Consolidado retiros año", 59, 62, 3, True, None),
    Tabla("cons_alianza", "Consolidado traslados colegios Alianza año", 66, 69, 3, True, None),
    Tabla("cons_extranjero", "Consolidado estudiantes extranjeros", 73, 76, 3, True, None),
    Tabla("pendiente", "Novedades estudiantes antiguos pendientes por formalizar matrícula", 80, 83, 1, False, "D"),
]
TABLA_POR_CLAVE = {t.clave: t for t in TABLAS}

# Columnas de las tablas del detalle
COLS_DETALLE = ["A", "B", "C", "D", "E", "F", "G", "H"]


MAX_FILA_DET = 1010  # filas de la hoja Detalle en la plantilla (A1:Y999) con margen


def fin_bloque(t: Tabla) -> int:
    """Última fila del bloque de una tabla (título, encabezado, datos y espacio hasta la siguiente).

    Para la última tabla (antiguos pendientes) el bloque termina en su fila de datos: las filas en
    blanco que siguen separan el detalle de las firmas y se conservan.
    """
    i = TABLAS.index(t)
    return TABLAS[i + 1].fila_titulo - 1 if i + 1 < len(TABLAS) else t.primera + t.cupos - 1


class Distribucion:
    """Distribución final de la hoja 'Detalle novedades' para un período.

    Comentario A6 del formato: "De acuerdo a las novedades se utiliza solamente el cuadro
    correspondiente". Por eso:
      * una tabla sin registros se elimina completa (título, encabezado, filas y espacio);
      * una tabla con menos registros que filas en la plantilla elimina las filas sobrantes;
      * una tabla con más registros inserta las filas que falten (copiando el formato).
    Calcula a qué fila del archivo generado corresponde cada fila de la plantilla y las
    operaciones que debe hacer Excel (primero eliminar y luego insertar, de abajo hacia arriba).
    """

    def __init__(self, filas_por_tabla: dict[str, int]):
        self.filas_por_tabla = {t.clave: filas_por_tabla.get(t.clave, 0) for t in TABLAS}
        borrar: set[int] = set()
        insertar: dict[int, int] = {}          # fila de plantilla -> cantidad a insertar antes de ella
        for t in TABLAS:
            n = self.filas_por_tabla[t.clave]
            if n == 0:
                borrar.update(range(t.fila_titulo, fin_bloque(t) + 1))
            elif n < t.cupos:
                borrar.update(range(t.primera + n, t.primera + t.cupos))
            elif n > t.cupos:
                insertar[t.fila_insercion] = n - t.cupos
        self.borradas = borrar

        # Mapa plantilla -> salida, y salida -> plantilla (las insertadas apuntan a su fila modelo)
        self._map: dict[int, int | None] = {}
        self._inv: dict[int, int] = {}
        self.insertadas: dict[int, int] = {}    # fila de salida -> fila de plantilla de la que copia el formato
        salida = 0
        for r in range(1, MAX_FILA_DET + 1):
            if r in borrar:
                self._map[r] = None
                continue
            for _ in range(insertar.get(r, 0)):
                salida += 1
                self.insertadas[salida] = r - 1
                self._inv[salida] = r - 1
            salida += 1
            self._map[r] = salida
            self._inv[salida] = r
        self.max_salida = salida

        # Operaciones para Excel: eliminaciones en coordenadas de plantilla (de abajo hacia arriba)
        rangos, actual = [], None
        for r in sorted(borrar):
            if actual and r == actual[1] + 1:
                actual[1] = r
            else:
                actual = [r, r]
                rangos.append(actual)
        self.eliminaciones = [tuple(x) for x in sorted(rangos, reverse=True)]
        # Inserciones en coordenadas posteriores a las eliminaciones (de abajo hacia arriba)
        self.inserciones = sorted(
            ((p - sum(1 for b in borrar if b < p), k) for p, k in insertar.items()), reverse=True)

    def fila(self, fila_plantilla: int) -> int | None:
        return self._map.get(fila_plantilla, fila_plantilla + self.max_salida - MAX_FILA_DET)

    def existe(self, clave: str) -> bool:
        return self.filas_por_tabla[clave] > 0

    def primera_fila(self, clave: str) -> int | None:
        return self.fila(TABLA_POR_CLAVE[clave].primera)

    def filas_usadas(self, clave: str) -> int:
        return self.filas_por_tabla[clave]

    def filas_insertadas_salida(self) -> set[int]:
        """Filas (en el archivo generado) que son nuevas."""
        return set(self.insertadas)

    def mapa_inverso(self, fila_salida: int) -> int | None:
        """Fila de plantilla equivalente; para filas insertadas, la fila de la que copió el formato."""
        if fila_salida in self._inv:
            return self._inv[fila_salida]
        return fila_salida - self.max_salida + MAX_FILA_DET if fila_salida > self.max_salida else None


def ultimo_dia_mes(anio: int, mes: int) -> dt.date:
    return dt.date(anio, mes, calendar.monthrange(anio, mes)[1])


def fecha_texto(d: dt.date) -> str:
    return d.strftime("%d-%m-%Y")


def texto_encabezado(colegio: str, mes: int, fecha_corte: dt.date) -> str:
    """Reemplaza los XXXXX y el DD-MM-AAAA del encabezado oficial de tres líneas.

    Se conservan los paréntesis de "FECHA (DD-MM-AAAA)", como en el reporte de diciembre 2025 del colegio.
    """
    return (f"COLEGIO {colegio.upper()} IED\n"
            f"INFORME ESTADÍSTICO MES DE {MESES[mes - 1]}\n"
            f"FECHA ({fecha_texto(fecha_corte)})")


def nombre_archivo(fecha_corte: dt.date, mes: int, colegio_corto: str, version: int) -> str:
    """Convención del Instructivo: AAAAMMDD_ESTADISTICO_MES_COLEGIO_Vn (mayúsculas, sin tildes)."""
    import unicodedata
    corto = unicodedata.normalize("NFKD", colegio_corto).encode("ascii", "ignore").decode().upper()
    corto = "".join(ch for ch in corto if ch.isalnum())
    return f"{fecha_corte:%Y%m%d}_ESTADISTICO_{MESES[mes - 1]}_{corto}_V{version}"
