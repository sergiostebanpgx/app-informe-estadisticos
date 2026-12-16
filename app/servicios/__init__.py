"""Casos de uso de la herramienta (lo que la persona hace). La capa web solo usa este paquete.

    periodos     crear, consultar, fecha de corte, matriculados
    novedades    registrar, editar, pegar desde Excel, buscar estudiante
    versiones    enviar a revisión, ajustes (V1, V2…), aprobar y cerrar (PDF)
    importacion  cuadro de un F-COL-31 ya reportado
    syscolegios  listado de Syscolegios, sugerencias, matriculados de enero
    consultas    comparación entre períodos y serie de totales
"""
from ..nucleo.errores import ErrorListado, ErrorNegocio
from .consultas import comparar, serie
from .importacion import importar_cuadro
from .novedades import buscar_estudiante, eliminar_novedad, guardar_novedad, pegar_novedades
from .periodos import (actualizar_fecha_corte, crear_periodo, detalle_periodo, eliminar_periodo, guardar_matriculas,
                       listar_periodos)
from .syscolegios import guardar_listado, matriculados_desde_listado, registrar_sugerencias
from .versiones import (aprobar_y_cerrar, cerrar_periodo, crear_correccion, enviar_version, solicitar_ajustes,
                        ver_version_cerrada)

__all__ = [
    "ErrorListado", "ErrorNegocio", "actualizar_fecha_corte", "aprobar_y_cerrar", "buscar_estudiante", "cerrar_periodo",
    "comparar", "crear_correccion", "crear_periodo", "detalle_periodo", "eliminar_novedad", "eliminar_periodo",
    "enviar_version", "guardar_listado", "guardar_matriculas", "guardar_novedad", "importar_cuadro", "listar_periodos",
    "matriculados_desde_listado", "pegar_novedades", "registrar_sugerencias", "serie", "solicitar_ajustes",
    "ver_version_cerrada",
]
