# Evidencias

| Archivo | Qué muestra | Datos |
|---|---|---|
| `00_diciembre_2025_real_importado.jpg` | Cuadro de diciembre 2025 importado en la herramienta real: TOTAL 513, idéntico al archivo enviado (41 de 41 cursos comparados, 0 diferencias). | **Reales** |
| `DEMO_SIMULADA_01…05_*.jpg` | Recorrido de la interfaz: matriculados de enero, registro de un ingreso, validación que detecta errores, generación verificada y cierre del período. | **Simulados**: se hicieron antes de recibir el archivo real, con un diciembre inventado (TOTAL 533). Solo muestran el funcionamiento de las pantallas; sus cifras no corresponden al colegio. |
| `REPORTE_PRUEBAS.md`, `resultado_pruebas.json` | Resultado de la prueba automática integral de la versión Rust (`tests/integral.rs`, año completo partiendo del diciembre 2025 **real**). | Real (dic. 2025) + novedades de prueba |
| `rendimiento.json`, `rendimiento_tabla.md` | Medición de rendimiento: versión anterior (Python) frente a la versión Rust, con los mismos datos (`tests/rendimiento.py`). | Reales (copia) |
| `archivos_prueba/` | Archivos Excel generados durante la prueba automática. | Ídem |
| `VISTA_PREVIA_enero_2026_V0.pdf` | Vista previa del reporte real de enero 2026: Estadístico en una página con firmas, detalle solo con las tablas con información, sin colores. | **Reales** |
| `VISTA_PREVIA_hojas_soporte_SIMULADO.pdf` | Hojas de soporte Conteo, Género y Edad generadas desde un listado de Syscolegios, con el encabezado F-COL-31 en celdas, logos y firmas. | **Simulados**: listado de enero armado a partir del listado real de diciembre (promociones, graduados, repitentes e ingresos ficticios). |
