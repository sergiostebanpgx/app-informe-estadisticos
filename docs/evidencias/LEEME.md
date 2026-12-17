# Evidencias

| Archivo | Qué muestra | Datos |
|---|---|---|
| `00_diciembre_2025_real_importado.jpg` | Cuadro de diciembre 2025 importado en la herramienta real: TOTAL 513, idéntico al archivo enviado (41 de 41 cursos comparados, 0 diferencias). | **Reales** |
| `DEMO_SIMULADA_01…05_*.jpg` | Recorrido de la interfaz: matriculados de enero, registro de un ingreso, validación que detecta errores, generación verificada y cierre del período. | **Simulados**: se hicieron antes de recibir el archivo real, con un diciembre inventado (TOTAL 533). Solo muestran el funcionamiento de las pantallas; sus cifras no corresponden al colegio. |
| `REPORTE_PRUEBAS.md`, `resultado_pruebas.json` | Resultado de la prueba automática integral de la versión Rust (`tests/integral.rs`, año completo partiendo del diciembre 2025 **real**). | Real (dic. 2025) + novedades de prueba |
| `rendimiento.json`, `rendimiento_tabla.md` | Medición de rendimiento: versión anterior (Python) frente a la versión Rust, con los mismos datos (`tests/rendimiento.py`). | Reales (copia) |
| `PRUEBAS_ACTUALIZACION.md`, `acerca_de.jpg`, `actualizaciones_*.jpg` | Instalación, actualización real entre versiones (1.1.0 → 1.1.1), descarga cortada, archivo dañado, sin conexión, rollback, desinstalación y reinstalación, con instalaciones reales en Windows (`tests/e2e/prueba_actualizacion.ps1`). Capturas del apartado Acerca de (versión, desarrollador y actualizaciones). | De prueba (colegio «PRUEBA E2E»), borrados al terminar |
| `VISTA_PREVIA_hojas_soporte_SIMULADO.pdf` | Hojas de soporte Conteo, Género y Edad generadas desde un listado de Syscolegios, con el encabezado F-COL-31 en celdas, logos y firmas. | **Simulados**: listado de enero armado a partir del listado real de diciembre (promociones, graduados, repitentes e ingresos ficticios). |

**Datos reales fuera del repositorio.** El repositorio es público y no guarda datos de estudiantes: la base de datos, los reportes, los listados de Syscolegios, el F-COL-31 real de diciembre 2025, la vista previa real de enero 2026 y los Excel que genera la prueba integral (`archivos_prueba/`) existen solo en el equipo del colegio (están en `.gitignore`).
