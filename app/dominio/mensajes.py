"""Formato común de los hallazgos de validación: hoja, celda, valor, regla incumplida y corrección."""


def item(sev, codigo, hoja, celda, campo, valor, regla, correccion, ref=None) -> dict:
    return {"severidad": sev, "codigo": codigo, "hoja": hoja, "celda": celda, "campo": campo,
            "valor": "" if valor is None else str(valor), "regla": regla, "correccion": correccion,
            "ref": ref or {}}
