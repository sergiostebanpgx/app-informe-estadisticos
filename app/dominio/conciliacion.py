"""Conciliación con el listado de Syscolegios y datos de las hojas de soporte (ADR-001).

Compara el listado del período con el cuadro, las novedades registradas y el listado del mes anterior.
Toda diferencia es una ADVERTENCIA (nunca se corrige sola).
"""
from __future__ import annotations

import json
from collections import Counter, defaultdict

from ..nucleo import db
from . import calculo as C
from . import formato as F
from .mensajes import item as _item

GRADOS = ["Jardín", "Transición", "Primero", "Segundo", "Tercero", "Cuarto", "Quinto", "Sexto",
          "Séptimo", "Octavo", "Noveno", "Décimo", "Undécimo"]
EDAD_MIN, EDAD_MAX = 4, 20          # columnas de edad del soporte que usa el colegio


def grado(curso: str) -> int:
    """0 = Jardín, 1 = Transición, 2 = Primero … 12 = Undécimo."""
    if curso.startswith("Jd"):
        return 0
    if curso.startswith("Tr"):
        return 1
    return int(curso[:-2]) + 1


def nombre_grado(curso: str) -> str:
    return GRADOS[grado(curso)]




def listado_de(pid: int) -> dict | None:
    meta = db.fila("SELECT * FROM listado WHERE periodo_id=?", (pid,))
    if not meta:
        return None
    todos = db.filas("SELECT curso, doc, apellidos, nombres, codigo, edad, genero, COALESCE(estado, 'activo') AS estado "
                     "FROM listado_estudiante WHERE listado_id=? ORDER BY rowid", (meta["id"],))
    meta["todos"] = todos
    # Vigentes = activos + no legalizados (antiguos pendientes por formalizar, que también suman al TOTAL del
    # cuadro en la columna D). Los retirados y otros estados no se cuentan.
    meta["estudiantes"] = [e for e in todos if e["estado"] in ("activo", "pendiente")]
    meta["retirados"] = [e for e in todos if e["estado"] not in ("activo", "pendiente")]
    cols = json.loads(meta.get("columnas") or "null")
    meta["lista_columnas"] = cols if cols is not None else ["codigo", "edad", "genero", "nombres"]
    return meta

# ----------------------------------------------------------------- conciliación
def _nombre_completo(e: dict) -> str:
    return " ".join(x for x in (e.get("apellidos"), e.get("nombres")) if x)


def _mismo_codigo(a, b) -> bool:
    return (str(a or "").lstrip("0") or "0") == (str(b or "").lstrip("0") or "0")


def conciliar(pid: int) -> dict:
    """Compara el listado del período con el cuadro, las novedades y el listado del mes anterior."""
    p = C.periodo(pid)
    lst = listado_de(pid)
    res = {"listado": None, "anterior": None, "por_curso": [], "sugerencias": {}, "advertencias": [], "graduados": 0}
    if not lst:
        return res
    ant_p = C.periodo_por_mes(*C.mes_anterior(p["anio"], p["mes"]))
    ant = listado_de(ant_p["id"]) if ant_p else None
    res["listado"] = {k: lst[k] for k in ("archivo", "nombre_original", "fecha_generacion", "total", "cargado")}
    estados = Counter(e["estado"] for e in lst["todos"])
    res["listado"].update(filas=len(lst["todos"]), activos=estados.get("activo", 0), pendientes=estados.get("pendiente", 0),
                          excluidos=len(lst["retirados"]), columnas=lst["lista_columnas"],
                          estados_excluidos=dict(Counter(e["estado"] for e in lst["retirados"])))
    if ant:
        res["anterior"] = {"periodo": C.etiqueta(ant_p), "fecha_generacion": ant["fecha_generacion"], "total": ant["total"]}

    A, EST, DET = "advertencia", F.HOJA_EST, F.HOJA_DET
    adv = res["advertencias"]

    def item(codigo, hoja, celda, campo, valor, regla, correccion, ref=None):
        adv.append(_item(A, codigo, hoja, celda, campo, valor, regla, correccion, ref))

    cur = {C.normalizar(e["doc"]): e for e in lst["estudiantes"]}
    conteo = Counter(e["curso"] for e in lst["estudiantes"])

    # V31: calidad del propio listado
    errores_lectura = json.loads(lst.get("errores") or "[]")
    if errores_lectura:
        item("V31", "Syscolegios", "-", "Filas del listado no leídas", len(errores_lectura),
             "Algunas filas del listado no se pudieron leer: " + "; ".join(errores_lectura[:3])
             + ("…" if len(errores_lectura) > 3 else ""),
             "Corrija esas filas en Syscolegios (curso o documento) y vuelva a cargar el listado.", {"vista": "syscolegios"})
    faltan_cols = [c for c in ("edad", "genero") if c not in lst["lista_columnas"]]
    if faltan_cols:
        item("V31", "Syscolegios", "-", "Edad y género", "no vienen en el archivo",
             f"El archivo cargado ({lst['nombre_original']}) no trae {' ni '.join('edad' if c == 'edad' else 'género' for c in faltan_cols)}"
             ": no se pueden generar las hojas de soporte de Género y Edad.",
             "Cargue también el «Listado general de estudiantes» del mismo mes (con Edad y Género); "
             "la herramienta lo combina automáticamente con este archivo.", {"vista": "syscolegios"})
    sin_genero = [e for e in lst["estudiantes"] if not e["genero"]] if "genero" in lst["lista_columnas"] else []
    sin_edad = [e for e in lst["estudiantes"] if e["edad"] is None] if "edad" in lst["lista_columnas"] else []
    for faltan, campo in ((sin_genero, "género"), (sin_edad, "edad")):
        if faltan:
            item("V31", "Syscolegios", "-", f"Estudiantes sin {campo}", len(faltan),
                 f"{len(faltan)} estudiante(s) no tienen {campo} en Syscolegios (ej.: {_nombre_completo(faltan[0])}); "
                 f"no se cuentan en la hoja de soporte de {campo}.",
                 f"Complete el {campo} en Syscolegios y vuelva a cargar el listado.", {"vista": "syscolegios"})

    # V27: TOTAL por curso del cuadro = estudiantes del curso en Syscolegios
    q = C.cuadro(pid)
    for curso in F.CURSOS:
        k = q["cursos"][curso]["K"] if q["cursos"][curso]["C"] is not None else None
        n = conteo.get(curso, 0)
        if k or n:
            res["por_curso"].append({"curso": curso, "syscolegios": n, "cuadro": k,
                                     "diferencia": None if k is None else k - n})
        if k is not None and k != n:
            pend = sum(1 for e in lst["estudiantes"] if e["curso"] == curso and e["estado"] == "pendiente")
            detalle = f" ({n - pend} activos + {pend} no legalizados)" if pend else ""
            item("V27", EST, f"K{F.fila_curso(curso)}", f"TOTAL {curso}", k,
                 f"Syscolegios tiene {n} estudiante(s) vigentes en {curso}{detalle} y el cuadro {k} "
                 f"(listado {'generado ' + lst['fecha_generacion'] if lst['fecha_generacion'] else 'sin fecha de generación'}).",
                 "Revise matriculados y novedades del curso hasta que coincidan, o confirme que el listado se descargó en la fecha de corte.",
                 {"vista": "syscolegios", "curso": curso})
    if q["total"]["K"] != lst["total"] and all(c["C"] is not None for c in q["cursos"].values()):
        item("V27", EST, "K47", "TOTAL general", q["total"]["K"],
             f"El total del cuadro ({q['total']['K']}) no coincide con Syscolegios ({lst['total']}).",
             "Corrija las diferencias por curso.", {"vista": "syscolegios"})

    # Novedades registradas
    nov = defaultdict(dict)
    for n in C.novedades(pid):
        if n["di"]:
            nov[n["tipo"]][C.normalizar(n["di"])] = n
    reg = lambda *tipos: set().union(*[set(nov[t]) for t in tipos])

    # V31: datos de las novedades frente a Syscolegios (curso, nombre, código)
    for tipo, por_doc in nov.items():
        for doc, n in por_doc.items():
            e = cur.get(doc)
            if not e:
                continue
            ref = {"vista": "novedades", "tipo": tipo, "id": n["id"]}
            esperado_curso = n["curso_destino"] if tipo == "cambio" else n["curso"]
            if tipo in ("ingreso", "repitente", "cambio", "extranjero") and esperado_curso and esperado_curso != e["curso"]:
                item("V31", DET, "-", f"{C.TIPOS[tipo]}: Curso", esperado_curso,
                     f"En Syscolegios {n['nombres']} está en el curso {e['curso']}.", "Corrija el curso del registro.", ref)
            if n["nombres"] and C.normalizar(n["nombres"]) != C.normalizar(_nombre_completo(e)):
                item("V31", DET, "-", f"{C.TIPOS[tipo]}: Apellidos y nombres", n["nombres"],
                     f"En Syscolegios el documento {e['doc']} es «{_nombre_completo(e)}».",
                     "Verifique el nombre o el documento.", ref)
            if n["codigo"] and e["codigo"] and not _mismo_codigo(n["codigo"], e["codigo"]):
                item("V31", DET, "-", f"{C.TIPOS[tipo]}: Código", n["codigo"],
                     f"En Syscolegios el código de {_nombre_completo(e)} es {e['codigo']}.", "Corrija el código.", ref)

    # Ingresos registrados que no cuadran con Syscolegios
    for doc, n in nov["ingreso"].items():
        ref = {"vista": "novedades", "tipo": "ingreso", "id": n["id"]}
        if doc not in cur:
            item("V28", DET, "-", "Ingreso", n["nombres"], "El ingreso registrado no aparece en el listado de Syscolegios.",
                 "Verifique el documento o si la matrícula está activa en Syscolegios.", ref)
        elif ant and doc in {C.normalizar(x["doc"]) for x in ant["estudiantes"]}:
            item("V28", DET, "-", "Ingreso", n["nombres"],
                 f"El estudiante ya estaba en el listado de {res['anterior']['periodo']}: no es un ingreso nuevo.",
                 "Revise si corresponde a otro tipo de novedad.", ref)
    # Retiros/deserciones registrados de estudiantes que siguen activos
    for tipo in ("retiro", "desercion"):
        for doc, n in nov[tipo].items():
            if doc in cur:
                item("V29", DET, "-", C.TIPOS[tipo], n["nombres"],
                     f"Registrado como {C.TIPOS[tipo].lower()} pero sigue activo en Syscolegios ({cur[doc]['curso']}).",
                     "Retírelo en Syscolegios o corrija el registro.", {"vista": "novedades", "tipo": tipo, "id": n["id"]})

    # Antiguos pendientes por formalizar matrícula: «No legalizado» en Syscolegios ↔ columna D del cuadro
    sug = {"ingreso": [], "retiro": [], "cambio": [], "repitente": [], "pendiente": []}
    for doc, e in sorted(cur.items(), key=lambda x: (F.ORDEN_CURSO[x[1]["curso"]], _nombre_completo(x[1]))):
        if e["estado"] == "pendiente" and doc not in reg("pendiente"):
            sug["pendiente"].append(e)
            item("V30", DET, "-", "Antiguo pendiente sin registrar", f"{_nombre_completo(e)} ({e['curso']})",
                 "Figura como «No legalizado» en Syscolegios: es un antiguo pendiente por formalizar matrícula (columna D).",
                 "Regístrelo desde la pestaña Syscolegios → Sugerencias y no lo cuente en matriculados (C).",
                 {"vista": "syscolegios"})
    for doc, n in nov["pendiente"].items():
        if doc in cur and cur[doc]["estado"] == "activo":
            item("V30", DET, "-", "Antiguo pendiente", n["nombres"],
                 "Está registrado como antiguo pendiente, pero en Syscolegios ya figura como Activo (formalizó la matrícula).",
                 "Quítelo de antiguos pendientes y cuéntelo en matriculados.", {"vista": "novedades", "tipo": "pendiente", "id": n["id"]})
    retirados_actual = {C.normalizar(e["doc"]): e for e in lst["retirados"]}

    # Comparación con el mes anterior: sugerencias y novedades no registradas
    if ant:
        prev = {C.normalizar(e["doc"]): e for e in ant["estudiantes"]}
        actual = cur
        enero = p["mes"] == 1
        for doc in sorted(set(actual) - set(prev), key=lambda d: (F.ORDEN_CURSO[actual[d]["curso"]], _nombre_completo(actual[d]))):
            if doc not in reg("ingreso"):
                e = actual[doc]
                sug["ingreso"].append(e)
                item("V28", DET, "-", "Ingreso sin registrar", f"{_nombre_completo(e)} ({e['curso']})",
                     "El estudiante es nuevo en Syscolegios respecto al mes anterior y no tiene ingreso registrado.",
                     "Regístrelo desde la pestaña Syscolegios → Sugerencias.", {"vista": "syscolegios"})
        for doc in sorted(set(prev) - set(actual), key=lambda d: (F.ORDEN_CURSO[prev[d]["curso"]], _nombre_completo(prev[d]))):
            e = prev[doc]
            if enero and grado(e["curso"]) == 12:
                res["graduados"] += 1          # Undécimo de diciembre: graduados
                continue
            tipos = ("retiro", "desercion", "pendiente") if enero else ("retiro", "desercion")
            if doc not in reg(*tipos):
                sug["retiro"].append(e)
                r = retirados_actual.get(doc)
                estado_txt = (f" En Syscolegios figura como «{r['estado'].capitalize()}»." if r else "")
                nota = (" Si el retiro ocurrió después de descargar el listado del mes anterior, ya se reportó ese mes."
                        if r else "")
                item("V29", DET, "-", "Salida sin registrar", f"{_nombre_completo(e)} ({e['curso']})",
                     f"El estudiante estaba vigente en el listado de {res['anterior']['periodo']} y este mes no; no tiene "
                     + ("retiro, deserción ni antiguo pendiente registrado." if enero else "retiro ni deserción registrados.")
                     + estado_txt + nota,
                     "Regístrelo desde la pestaña Syscolegios → Sugerencias (o verifique Syscolegios).", {"vista": "syscolegios"})
        for doc in sorted(set(prev) & set(actual), key=lambda d: F.ORDEN_CURSO[actual[d]["curso"]]):
            a, e = prev[doc], actual[doc]
            if enero:
                salto = grado(e["curso"]) - grado(a["curso"])
                if salto == 0 and doc not in reg("repitente"):
                    sug["repitente"].append({**e, "curso_anterior": a["curso"]})
                    item("V30", DET, "-", "Repitente sin registrar", f"{_nombre_completo(e)} ({e['curso']})",
                         f"En diciembre estaba en {a['curso']} y en enero sigue en el mismo grado.",
                         "Regístrelo como repitente desde la pestaña Syscolegios → Sugerencias.", {"vista": "syscolegios"})
                elif salto not in (0, 1):
                    item("V30", DET, "-", "Grado inusual", f"{_nombre_completo(e)}: {a['curso']} → {e['curso']}",
                         "El cambio de grado entre diciembre y enero no es la promoción normal.",
                         "Verifique el curso en Syscolegios (o regístrelo como cambio de grado).", {"vista": "syscolegios"})
            elif a["curso"] != e["curso"]:
                n = nov["cambio"].get(doc)
                if not n:
                    sug["cambio"].append({**e, "curso_anterior": a["curso"]})
                    item("V30", DET, "-", "Cambio de curso sin registrar", f"{_nombre_completo(e)}: {a['curso']} → {e['curso']}",
                         "El estudiante cambió de curso en Syscolegios y no tiene el cambio registrado.",
                         "Regístrelo desde la pestaña Syscolegios → Sugerencias.", {"vista": "syscolegios"})
                elif n["curso"] != a["curso"]:
                    item("V30", DET, "-", "Cambio de curso: origen", n["curso"],
                         f"Según Syscolegios sale de {a['curso']}.", "Corrija el curso de origen.",
                         {"vista": "novedades", "tipo": "cambio", "id": n["id"]})
        if enero:
            for doc, n in nov["repitente"].items():
                if doc in prev and doc in actual and grado(actual[doc]["curso"]) != grado(prev[doc]["curso"]):
                    item("V30", DET, "-", "Repitente", n["nombres"],
                         f"En Syscolegios pasó de {prev[doc]['curso']} a {actual[doc]['curso']} (fue promovido).",
                         "Verifique si realmente repite el grado.", {"vista": "novedades", "tipo": "repitente", "id": n["id"]})
    res["sugerencias"] = sug
    return res


def advertencias(pid: int) -> list[dict]:
    """Advertencias de conciliación para la validación general (V27–V32)."""
    p = C.periodo(pid)
    if p["origen"] == "importado":
        return []
    if not db.fila("SELECT 1 FROM listado WHERE periodo_id=?", (pid,)):
        return [_item("advertencia", "V32", "Syscolegios", "-", "Listado de Syscolegios", "(no cargado)",
                        "Sin el listado del mes no se concilia con Syscolegios ni se generan las hojas de soporte "
                        "(Conteo, Género y Edad).",
                        "Cargue el listado general de estudiantes en la pestaña Syscolegios.", {"vista": "syscolegios"})]
    return conciliar(pid)["advertencias"]

# ----------------------------------------------------------------- soportes
def datos_soporte(pid: int) -> dict | None:
    lst = listado_de(pid)
    if not lst:
        return None
    est = lst["estudiantes"]                     # vigentes: activos + no legalizados
    conteo = Counter(e["curso"] for e in est)
    pendientes = Counter(e["curso"] for e in est if e["estado"] == "pendiente")
    con_genero = "genero" in lst["lista_columnas"]
    con_edad = "edad" in lst["lista_columnas"]
    por_grado = defaultdict(lambda: {"F": 0, "M": 0, "": 0})
    edades = defaultdict(Counter)
    for e in est:
        g = grado(e["curso"])
        por_grado[g][e["genero"] or ""] += 1
        if e["edad"] is not None:
            edades[g][e["edad"]] += 1
    todas = [x for c in edades.values() for x in c]
    emin = min([EDAD_MIN] + todas) if todas else EDAD_MIN
    emax = max([EDAD_MAX] + todas) if todas else EDAD_MAX
    sin_genero = sum(v[""] for v in por_grado.values())
    sin_edad = sum(1 for e in est if e["edad"] is None)
    return {
        "fecha_generacion": lst["fecha_generacion"], "total": len(est),
        # (curso, activos, no legalizados): el total del curso es la suma, igual que el TOTAL del cuadro
        "conteo": [(c, conteo[c] - pendientes.get(c, 0), pendientes.get(c, 0)) for c in F.CURSOS if conteo.get(c)],
        "con_pendientes": sum(pendientes.values()) > 0,
        # Si el archivo no trae género o edad, esas hojas no se generan (se advierte en la conciliación)
        "genero": [(GRADOS[g], por_grado[g]["F"], por_grado[g]["M"]) for g in range(len(GRADOS))] if con_genero else None,
        "edades": list(range(emin, emax + 1)),
        "edad": ([(GRADOS[g], [edades[g].get(x, 0) for x in range(emin, emax + 1)]) for g in range(len(GRADOS))]
                 if con_edad else None),
        "sin_genero": sin_genero, "sin_edad": sin_edad,
    }
