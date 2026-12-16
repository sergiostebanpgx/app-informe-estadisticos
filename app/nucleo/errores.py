"""Errores comunes que la interfaz muestra a la persona (HTTP 400)."""


class ErrorNegocio(ValueError):
    """Una regla de uso impide la operación (por ejemplo, la versión ya fue enviada)."""


class ErrorListado(ValueError):
    """El archivo del listado de Syscolegios no se pudo leer o no corresponde."""
