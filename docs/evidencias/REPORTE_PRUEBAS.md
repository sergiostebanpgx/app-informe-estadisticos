# Reporte de pruebas – Estadístico F-COL-31 (versión Rust)

Fecha: 16-12-2026 11:08 · Duración: 857 s · Resultado: **11 de 11 pruebas superadas**

Ejecutado con `cargo test --release --test integral -- --ignored` sobre una carpeta temporal (no usa los datos reales).
Punto de partida: cuadro real de diciembre 2025 (`202151219_ESTADISTICO_DICIEMBRE_MARGARITAS_V1.xlsx`).
Los archivos Excel generados en la prueba están en `docs/evidencias/archivos_prueba/`.

| # | Prueba | Resultado | Tiempo | Detalle |
|---|---|---|---|---|
| P01 | Plantilla de trabajo: solo cambian las 5 celdas de ejemplo; el original queda intacto | ✅ OK | 8.2 s | SHA-256 original b52ce6ae7122… sin cambios; 0 diferencias de formato |
| P02 | Importación del cuadro REAL de diciembre 2025 | ✅ OK | 0.2 s | C=522, G=9, K=513 (igual al TOTAL del archivo enviado) |
| P03 | Enero 2026: cálculo del cuadro, inserción de filas, orden y listas desplegables | ✅ OK | 49.9 s | 20260131_ESTADISTICO_ENERO_MARGARITAS_V0.xlsx: 12 filas insertadas, orden correcto, 4 tablas con información, sin colores ni nota; Estadístico 1 página, Detalle 1 |
| P04 | Validaciones: cada regla detecta su error (datos erróneos a propósito) | ✅ OK | 0.2 s | Detectadas: V05, V09, V11, V15, V16, V17, V18, V20, V22; la generación se bloquea con errores |
| P05 | Febrero: matriculados = TOTAL de enero (automático) y V10 exige justificación | ✅ OK | 48.9 s | 41 cursos con C = TOTAL de enero; V0 enviada sin PDF → ajustes → V1 aprobada con PDF; total 527 |
| P06 | Marzo a diciembre: año completo con deserción, reprobados (nov.) y consolidados (dic.) | ✅ OK | 322.3 s | 12 meses generados y cerrados; totales: Ene 529, Feb 527, Mar 527, Abr 526, May 525, Jun 525, Jul 525, Ago 525, Sep 524, Oct 524, Nov 524, Dic 524 |
| P07 | Corrección: la versión V0 cerrada no cambia y se crea V1 con su propio archivo | ✅ OK | 46.0 s | V0 intacta (SHA-256 8dd60c2ce07e…, solo lectura); versiones cerradas: [0, 1] |
| P08 | Comparación entre períodos | ✅ OK | 0.0 s | Dic 2025 513 → Dic 2026 523 (variación +10) |
| P09 | El verificador de fidelidad detecta alteraciones (no es una verificación vacía) | ✅ OK | 5.4 s | sin listas ni encabezado → ["alto de fila", "celdas combinadas", "comentario", "configuración de impresión", "encabezado / pie de impresión", "formato de celda", "lista desplegable", "valor/fórmula"]; fórmula K10 alterada y texto en M60 detectados |
| P11 | Listado de Syscolegios: conciliación, sugerencias, matriculados de enero y hojas de soporte | ✅ OK | 124.5 s | Dic. real: listado 513 = cuadro; enero: 39 ingresos, 1 retiro, 7 repitentes, 32 graduados detectados; C=481 desde Syscolegios; diferencias V27/V29 advertidas; Excel con Conteo/Género/Edad; PDF de 5 páginas |
| P10 | Los archivos generados abren normalmente en Microsoft Excel | ✅ OK | 251.5 s | 20260131_ESTADISTICO_ENERO_MARGARITAS_V0.xlsx: K47=529; 20261231_ESTADISTICO_DICIEMBRE_MARGARITAS_V0.xlsx: K47=524; 20261231_ESTADISTICO_DICIEMBRE_MARGARITAS_V1.xlsx: K47=523; 20410131_ESTADISTICO_ENERO_MARGARITAS_V0.xlsx: K47=519 |
