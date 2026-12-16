"""Validaciones del formato F-COL-31 (V05–V22) y conciliación con Syscolegios (V27–V32).

Cada regla cita su fuente en el formato oficial (comentario, instrucción o fórmula) o una decisión
confirmada por el colegio (docs/FASES_1-4_Diagnostico_y_Propuesta.md, sección 10).
"""
from __future__ import annotations

import datetime as dt

from ..nucleo import db
from . import formato as F
from .calculo import (TIPOS, TIPOS_MENSUALES, cuadro, distribucion, filas_detalle, normalizar, novedades,
                      parse_fecha, periodo, periodo_por_mes)
from .conciliacion import advertencias as advertencias_syscolegios
from .mensajes import item


def leer_listas():
    """Catálogos de las listas desplegables del formato (Hoja1)."""
    from ..excel.plantilla import leer_listas as _leer
    return _leer()


# ----------------------------------------------------------------- validaciones
def validar(pid: int) -> list[dict]:
    p = periodo(pid)
    cfg = db.config()
    out: list[dict] = []
    E, A = "error", "advertencia"
    EST, DET = F.HOJA_EST, F.HOJA_DET

    if p["origen"] == "importado":
        return out

    q = cuadro(pid)
    cursos = q["cursos"]

    # --- Configuración (textos guía del formato)
    guias = [
        ("rector_nombre", F.FIRMAS_EST["nombre_rector"], "Nombre del Rector(a)", "Instructivo fila 19"),
        ("secretaria_nombre", F.FIRMAS_EST["nombre_secretaria"], "Nombre de Secretaría Académica", "Instructivo fila 20"),
        ("rector_cargo", F.FIRMAS_EST["cargo_rector"], "Cargo Rector / Rectora", "Comentario B55"),
        ("secretaria_cargo", F.FIRMAS_EST["cargo_secretaria"], "Cargo Secretaria / Secretario Académico", "Comentario H55"),
        ("colegio_nombre", F.ENCABEZADO_EST, "Nombre del colegio", "Instructivo fila 7"),
    ]
    for clave, celda, campo, fuente in guias:
        if not (cfg.get(clave) or "").strip():
            out.append(item(E, "V12", EST, celda, campo, "", f"Campo obligatorio sin diligenciar ({fuente}).",
                             "Complételo en Configuración.", {"vista": "config"}))

    # --- Fecha de corte
    fc = parse_fecha(p["fecha_corte"])
    ultimo = F.ultimo_dia_mes(p["anio"], p["mes"])
    if fc != ultimo:
        out.append(item(A, "V14", EST, "D1", "Fecha de corte", p["fecha_corte"],
                         "La fecha de corte debe ser el fin de mes (Instructivo fila 9).",
                         f"Verifique; normalmente es {F.fecha_texto(ultimo)}."))

    # --- Cuadro por curso
    for curso, c in cursos.items():
        fila = F.fila_curso(curso)
        if c["C"] is None:
            msg = ("En enero se diligencian los matriculados iniciales del año."
                   if p["mes"] == 1 else "No existe el período del mes anterior para tomar su TOTAL.")
            out.append(item(E, "V06", EST, f"C{fila}", f"Matriculados {curso}", "(vacío)",
                             "Matriculados es obligatorio en los 41 cursos; si el curso no existe se escribe 0 "
                             "(Instructivo A108).", msg + " Escriba el valor (0 si el curso no existe).",
                             {"vista": "cuadro", "curso": curso}))
        elif c["C"] < 0:
            out.append(item(E, "V05", EST, f"C{fila}", f"Matriculados {curso}", c["C"],
                             "No se permiten cantidades negativas.", "Corrija el valor.", {"vista": "cuadro", "curso": curso}))
        if c.get("C_fuente") == "manual" and c.get("C_auto") is not None and c["C"] != c["C_auto"]:
            if not (c.get("justificacion") or "").strip():
                out.append(item(E, "V10", EST, f"C{fila}", f"Matriculados {curso}", c["C"],
                                 f"Matriculados debe ser el corte del mes anterior (comentario C5): TOTAL anterior = {c['C_auto']}.",
                                 "Use el valor del mes anterior o escriba la justificación del cambio.",
                                 {"vista": "cuadro", "curso": curso}))
            else:
                out.append(item(A, "V10", EST, f"C{fila}", f"Matriculados {curso}", c["C"],
                                 f"Difiere del TOTAL del mes anterior ({c['C_auto']}).",
                                 f"Justificación registrada: {c['justificacion']}", {"vista": "cuadro", "curso": curso}))
        if c["C"] is not None and c["K"] < 0:
            out.append(item(E, "V05", EST, f"K{fila}", f"TOTAL {curso}", c["K"],
                             "El TOTAL del curso no puede ser negativo (K = C + D + F − G − H + J).",
                             "Revise retiros, desertores y cambios de curso registrados para este curso.",
                             {"vista": "novedades", "curso": curso}))
        if c["C"] is not None and c["E"] > c["C"] + c["F"]:
            out.append(item(E, "V09", EST, f"E{fila}", f"Repitentes {curso}", c["E"],
                             "Los repitentes hacen parte de los matriculados o de los ingresos (comentario E5): "
                             f"no pueden superar C + F = {c['C'] + c['F']}.",
                             "Revise los repitentes registrados o los matriculados del curso.",
                             {"vista": "novedades", "tipo": "repitente"}))
        if c["D"] and p["mes"] not in (12, 1):
            out.append(item(A, "V11", EST, f"D{fila}", f"Antiguos pendientes {curso}", c["D"],
                             "Esta información se reporta en diciembre y enero (Instructivo D11).",
                             "Confirme que corresponde reportarla este mes.", {"vista": "novedades", "tipo": "pendiente"}))
        for campo, valor in (("simat", c.get("simat")), ("syscolegios", c.get("syscolegios"))):
            if valor is not None and c["C"] is not None and valor != c["K"]:
                fuente = "SIMAT" if campo == "simat" else "Syscolegios"
                out.append(item(A, "V23", EST, f"K{fila}", f"TOTAL {curso} vs {fuente}", c["K"],
                                 f"El conteo de {fuente} ({valor}) no coincide con el TOTAL del curso.",
                                 "Si la diferencia es real, sopórtela con los correos enviados a la SED (Instructivo A108).",
                                 {"vista": "cuadro", "curso": curso}))

    # Cambios de curso: el neto del colegio debe ser 0
    if q["total"]["J"] != 0:
        out.append(item(E, "V08", EST, "J47", "Cambio grado / curso (total)", q["total"]["J"],
                         "Cada cambio resta 1 en el curso de origen y suma 1 en el de destino (Instructivo D17).",
                         "Revise los cambios de curso registrados.", {"vista": "novedades", "tipo": "cambio"}))

    # Oferta contractual (Instructivo A108 y datos del colegio)
    total = q["total"]["K"]
    try:
        oferta, colchon, maximo = int(cfg["oferta"]), int(cfg["colchon"]), int(cfg["maximo"])
    except (KeyError, ValueError):
        oferta = colchon = maximo = None
    if oferta and all(c["C"] is not None for c in cursos.values()):
        if p["mes"] not in (11, 12):
            if total < oferta:
                out.append(item(A, "V22", EST, "K47", "TOTAL general", total,
                                 f"El total está por debajo de la oferta contractual ({oferta}).",
                                 "Adjunte los correos enviados a Cobertura informando la disponibilidad de cupos "
                                 "(Instructivo A108).", {"vista": "cuadro"}))
            elif total < oferta + colchon:
                out.append(item(A, "V22", EST, "K47", "TOTAL general", total,
                                 f"El total no tiene el colchón de {colchon} estudiantes sobre la oferta ({oferta + colchon}).",
                                 "Gestione los cupos disponibles con Cobertura.", {"vista": "cuadro"}))
        if maximo and total > maximo:
            out.append(item(A, "V22", EST, "K47", "TOTAL general", total,
                             f"El total supera el máximo definido ({maximo} = oferta {oferta} + colchón {colchon}).",
                             "Verifique las cifras o informe a la oficina central.", {"vista": "cuadro"}))

    # --- Novedades (detalle)
    tablas = filas_detalle(pid)
    dist = distribucion(tablas)
    posicion = {}
    for clave, filas in tablas.items():
        if clave.startswith("cons_"):
            continue
        base = dist.primera_fila(clave)
        for i, f in enumerate(filas):
            posicion[f["id"]] = (clave, base + i)

    listas = {}
    try:
        listas = leer_listas()
    except Exception:
        pass
    inicio_mes = dt.date(p["anio"], p["mes"], 1)
    vistos: dict[tuple[str, str], int] = {}
    for n in novedades(pid):
        tipo = n["tipo"]
        clave, fila = posicion.get(n["id"], (None, None))
        celda = (lambda col: f"{col}{fila}") if fila else (lambda col: f"(registro de {TIPOS[tipo].lower()})")
        hoja = DET if fila else "Registro"
        nombre = n["nombres"] or "(sin nombre)"
        ref = {"vista": "novedades", "tipo": tipo, "id": n["id"]}
        etiqueta_t = TIPOS[tipo]

        for col, campo, valor in (("B", "Fecha", n["fecha"]), ("C", "Código", n["codigo"]),
                                  ("D", "Curso", n["curso"]), ("E", "Apellidos y nombres", n["nombres"]),
                                  ("F", "No. DI", n["di"])):
            if not (valor or "").strip():
                out.append(item(E, "V17", hoja, celda(col), f"{etiqueta_t}: {campo}", "(vacío)",
                                 f"El campo {campo} es obligatorio en el detalle (Instructivo filas 26-30).",
                                 f"Complete el campo para {nombre}.", ref))
        if n["curso"] and n["curso"] not in F.ORDEN_CURSO:
            out.append(item(E, "V16", hoja, celda("D"), f"{etiqueta_t}: Curso", n["curso"],
                             "El curso debe existir en el cuadro estadístico (B6:B46).", "Seleccione un curso válido.", ref))
        d = parse_fecha(n["fecha"])
        if n["fecha"] and not d:
            out.append(item(E, "V15", hoja, celda("B"), f"{etiqueta_t}: Fecha", n["fecha"],
                             "Fecha inválida. Formato DD-MM-AAAA.", "Corrija la fecha.", ref))
        elif d and tipo in TIPOS_MENSUALES:
            if d > ultimo:
                out.append(item(E, "V15", hoja, celda("B"), f"{etiqueta_t}: Fecha", F.fecha_texto(d),
                                 "La novedad es posterior a la fecha de corte del período.",
                                 "Regístrela en el período del mes correspondiente.", ref))
            elif d < inicio_mes:
                out.append(item(A, "V15", hoja, celda("B"), f"{etiqueta_t}: Fecha", F.fecha_texto(d),
                                 "La novedad tiene fecha de un mes anterior al período.",
                                 "Confirme que no fue reportada en el mes anterior.", ref))
        if tipo in ("ingreso", "retiro"):
            catalogo = listas.get("motivos_ingreso" if tipo == "ingreso" else "motivos_retiro") or []
            if not n["obs_lista"]:
                out.append(item(E, "V17", hoja, celda("G"), f"{etiqueta_t}: Observación", "(vacío)",
                                 "Se debe seleccionar una opción de la lista desplegable (Instructivo filas 31 y 38).",
                                 "Seleccione el motivo.", ref))
            elif catalogo and n["obs_lista"] not in catalogo:
                out.append(item(E, "V18", hoja, celda("G"), f"{etiqueta_t}: Observación", n["obs_lista"],
                                 "El valor no pertenece a la lista desplegable oficial (Hoja1).",
                                 "Seleccione una opción de la lista.", ref))
            if tipo == "ingreso" and normalizar(n["obs_lista"]).startswith(("UNFICACION", "UNIFICACION")) \
                    and not (n["obs_detalle"] or "").strip():
                out.append(item(A, "V17", hoja, celda("H"), f"{etiqueta_t}: Detalle", "(vacío)",
                                 "En unificación de hermanos se escribe el nombre del hermano matriculado en el "
                                 "colegio (Instructivo D31).", f"Escriba el nombre del hermano de {nombre}.", ref))
            if tipo == "retiro" and n["obs_lista"] == "Otro" and not (n["obs_detalle"] or "").strip():
                out.append(item(A, "V18", hoja, celda("H"), f"{etiqueta_t}: Detalle", "(vacío)",
                                 "Si el motivo es 'Otro' debe coincidir con SIMPADE (Instructivo D32).",
                                 "Escriba el detalle del motivo.", ref))
        if tipo == "desercion" and not (n["obs_lista"] or "").strip():
            out.append(item(E, "V17", hoja, celda("G"), f"{etiqueta_t}: Observación", "(vacío)",
                             "Se debe aclarar el motivo de la deserción (comentario G24).", "Escriba el motivo.", ref))
        if tipo == "cambio":
            if n["curso_destino"] not in F.ORDEN_CURSO:
                out.append(item(E, "V16", hoja, celda("G"), "Cambio: curso de destino", n["curso_destino"],
                                 "Se debe indicar a qué curso ingresa (comentario G31).", "Seleccione el curso de destino.", ref))
            elif n["curso_destino"] == n["curso"]:
                out.append(item(E, "V16", hoja, celda("G"), "Cambio: curso de destino", n["curso_destino"],
                                 "El curso de destino debe ser distinto al de origen.", "Corrija el curso.", ref))
        if tipo == "reprobado" and p["mes"] != 11:
            out.append(item(E, "V11", EST, "I47", "Reprobados", nombre,
                             "Los reprobados se reportan en noviembre (Instructivo D16, confirmado por el colegio).",
                             "Registre los reprobados en el período de noviembre.", ref))
        if tipo == "extranjero" and not (n["nacionalidad"] or "").strip():
            out.append(item(E, "V17", "Registro", "-", "Extranjero: nacionalidad", "(vacío)",
                             "Se debe digitar la nacionalidad (comentario G75).", "Escriba la nacionalidad.", ref))
        if n["di"]:
            k = (tipo, normalizar(n["di"]))
            if k in vistos:
                out.append(item(E, "V20", hoja, celda("F"), f"{etiqueta_t}: No. DI", n["di"],
                                 "El mismo documento aparece dos veces en la misma tabla del mes.",
                                 "Elimine el registro duplicado.", ref))
            vistos[k] = n["id"]

    dis = {normalizar(n["di"]) for n in novedades(pid, "retiro")}
    for n in novedades(pid, "desercion"):
        if normalizar(n["di"]) in dis:
            out.append(item(A, "V20", DET, "-", "Desertor también retirado", n["di"],
                             "El estudiante aparece como retirado y como desertor en el mismo mes; restaría dos veces.",
                             "Déjelo solo en la tabla que corresponda.", {"vista": "novedades", "tipo": "desercion", "id": n["id"]}))

    # Consolidados de diciembre: deben existir los meses anteriores del año
    if p["mes"] == 12:
        faltan = [F.MESES[m - 1].capitalize() for m in range(1, 12) if not periodo_por_mes(p["anio"], m)]
        if faltan:
            out.append(item(A, "V21", DET, "A44", "Consolidados del año", ", ".join(faltan),
                             "Los consolidados anuales se arman con las novedades de todos los meses registrados.",
                             "Los meses faltantes no aparecerán en los consolidados. Regístrelos si corresponde."))

    # Conciliación con el listado de Syscolegios (ADR-001): siempre como advertencias
    out.extend(advertencias_syscolegios(pid))

    orden = {"error": 0, "advertencia": 1}
    return sorted(out, key=lambda x: (orden[x["severidad"]], x["hoja"], x["codigo"]))
