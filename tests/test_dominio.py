"""Pruebas rápidas del dominio (sin Excel): python -m unittest tests.test_dominio

Cubren el cálculo del cuadro, la distribución del detalle, reglas de validación y la lectura del listado.
La prueba integral con Excel real está en tests/prueba_integral.py.
"""
import os
import sys
import tempfile
import unittest
from pathlib import Path

BASE = Path(tempfile.mkdtemp(prefix="fcol31_dominio_"))
os.environ["FCOL31_BASE"] = str(BASE)
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from app import servicios as S  # noqa: E402
from app.dominio import calculo as C  # noqa: E402
from app.dominio import formato as F  # noqa: E402
from app.dominio import validacion as V  # noqa: E402
from app.excel.listado import leer_listado  # noqa: E402
from app.nucleo import db  # noqa: E402

db.iniciar()


def nov(pid, tipo, curso, di, **extra):
    return S.guardar_novedad(pid, {"tipo": tipo, "fecha": "10-01-2030", "codigo": "1", "curso": curso,
                                   "nombres": f"PRUEBA {di}", "di": di, **extra})


class DistribucionDetalle(unittest.TestCase):
    def test_elimina_tablas_vacias_e_inserta_filas(self):
        d = F.Distribucion({"ingreso": 14, "cambio": 1, "repitente": 1, "pendiente": 2})
        self.assertEqual(d.eliminaciones, [(44, 79), (41, 42), (33, 34), (15, 28)])
        self.assertEqual(d.inserciones, [(30, 1), (13, 11)])
        self.assertEqual(d.mapa_inverso(37), 80)            # título de antiguos pendientes
        self.assertIsNone(d.fila(20))                       # tabla de retiros eliminada
        self.assertEqual(d.fila(F.FILA_ULTIMA_DET), 47)

    def test_sin_novedades_solo_quedan_encabezado_y_firmas(self):
        d = F.Distribucion({})
        self.assertFalse(any(d.existe(t.clave) for t in F.TABLAS))
        self.assertEqual(d.fila(6), 6)                      # "DETALLE NOVEDADES"


class CalculoYValidacion(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.pid = S.crear_periodo(2030, 1)["id"]
        S.guardar_matriculas(cls.pid, [{"curso": c, "valor": 10} for c in F.CURSOS])
        nov(cls.pid, "ingreso", "101", "1", obs_lista="Tutela")
        nov(cls.pid, "retiro", "201", "2", obs_lista="Cambio de ciudad")
        nov(cls.pid, "cambio", "301", "3", curso_destino="302")
        nov(cls.pid, "repitente", "101", "4", obs_lista="Estudiante antiguo")
        nov(cls.pid, "pendiente", "401", "5")

    def test_formula_total_oficial(self):
        c = C.cuadro(self.pid)["cursos"]
        self.assertEqual(c["101"]["K"], 11)                 # C + F; E (repitentes) no suma
        self.assertEqual(c["201"]["K"], 9)                  # C − G
        self.assertEqual((c["301"]["J"], c["302"]["J"]), (-1, 1))
        self.assertEqual(c["401"]["K"], 11)                 # C + D
        self.assertEqual(C.cuadro(self.pid)["total"]["J"], 0)

    def test_detalle_ordenado_y_sin_consolidados_fuera_de_diciembre(self):
        t = C.filas_detalle(self.pid)
        self.assertEqual(len(t["ingreso"]), 1)
        self.assertEqual(t["cambio"][0]["G"], "Sale de 301 e ingresa a 302")
        self.assertFalse(t["cons_retiro"])

    def test_curso_inexistente_es_error(self):
        nid = nov(self.pid, "ingreso", "Noveno A", "9", obs_lista="Tutela")
        try:
            v = next(x for x in V.validar(self.pid) if x["codigo"] == "V16")
            self.assertEqual((v["severidad"], v["valor"], v["hoja"]), ("error", "Noveno A", F.HOJA_DET))
        finally:
            S.eliminar_novedad(self.pid, nid)

    def test_sin_listado_advierte_v32(self):
        self.assertIn("V32", {x["codigo"] for x in V.validar(self.pid)})


class LecturaListado(unittest.TestCase):
    def test_csv_con_curso_invalido(self):
        ruta = BASE / "listado.csv"
        ruta.write_text("LISTADO GENERAL DE ESTUDIANTES GENERADO EL 2030-01-30 10:00:00\n"
                        "Curso;Doc;Apellidos;Nombres;Codigo;Edad del Estudiante;Género del Estudiante\n"
                        "101;1001;PEREZ;ANA;00010;6;Femenino\n"
                        "jd01;1002;GOMEZ;LUIS;00011;4;Masculino\n"
                        "Noveno A;1003;RUIZ;EVA;00012;14;Femenino\n", encoding="utf-8")
        r = leer_listado(ruta)
        self.assertEqual(r["fecha_generacion"], "2030-01-30 10:00:00")
        self.assertEqual([e["curso"] for e in r["estudiantes"]], ["101", "Jd01"])
        self.assertEqual(r["estudiantes"][0]["codigo"], "00010")      # conserva ceros a la izquierda
        self.assertEqual(len(r["errores"]), 1)
        self.assertEqual({e["estado"] for e in r["estudiantes"]}, {"activo"})   # sin columna Estado: todos activos

    def test_reporte_mensual_con_estado(self):
        """Hoja BD del «Reporte mensual de matrículas»: Activo, No legalizado y Retirado (caso real de enero 2026)."""
        ruta = BASE / "reporte_mensual.csv"
        ruta.write_text("Código;Grado;Curso;Documento;Nombres;Apellidos;Estado\n"
                        "01012;JARDIN;Jd01;1001;ANA;PEREZ;Activo\n"
                        "00929;TRANSICIÓN;Tr01;1002;EVELYN;ROJAS;No legalizado\n"
                        "00918;TRANSICIÓN;Tr02;1003;VALERY;MONTAÑA;Retirado\n", encoding="utf-8")
        r = leer_listado(ruta)
        self.assertEqual([e["estado"] for e in r["estudiantes"]], ["activo", "pendiente", "retirado"])
        self.assertNotIn("edad", r["columnas"])
        self.assertIn("estado", r["columnas"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
