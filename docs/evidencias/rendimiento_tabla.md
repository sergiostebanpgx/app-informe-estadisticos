| Métrica | Python (EXE PyInstaller) | Python (python -m app) | Rust | Mejora (primera ÷ Rust) |
|---|---|---|---|---|
| Arranque hasta la primera respuesta (ms) | 2681 | 2208 | 565 | ×4.7 |
| Memoria en reposo, working set (MB) | 64.5 | 54.1 | 9.7 | ×6.6 |
| Memoria máxima tras la carga (MB) | 75.0 | 64.9 | 45.5 | ×1.6 |
| CPU total consumida en la sesión (ms) | 41359 | 68828 | 7984 | ×5.2 |
| GET /api/estado – mediana (ms) | 76.22 | 146.78 | 6.62 | ×11.5 |
| GET /api/periodos – mediana (ms) | 13.63 | 28.36 | 5.83 | ×2.3 |
| GET /api/periodos/2 – mediana (ms) | 17.71 | 39.66 | 10.85 | ×1.6 |
| GET /api/periodos/2/validar – mediana (ms) | 117.43 | 244.1 | 16.24 | ×7.2 |
| GET /api/periodos/2/syscolegios – mediana (ms) | 53.94 | 94.32 | 14.98 | ×3.6 |
| GET /api/periodos/1/syscolegios – mediana (ms) | 14.43 | 26.41 | 8.65 | ×1.7 |
| GET /api/serie – mediana (ms) | 12.45 | 16.49 | 4.49 | ×2.8 |
| GET /api/comparar?a=1&b=2 – mediana (ms) | 9.65 | 16.15 | 6.1 | ×1.6 |
| Cargar listado real de Syscolegios .xlsx – mediana (ms) | 119.02 | 194.08 | 88.1 | ×1.4 |
| Importar F-COL-31 real – mediana (ms) | 429.11 | 751.91 | 313.42 | ×1.4 |
| Carga concurrente: peticiones por segundo (8 hilos) | 20.3 | 12.9 | 203.3 | ×10.0 |
| Carga concurrente: p95 (ms) | 471.6 | 755.8 | 76.3 | ×6.2 |
| Generar el Excel (Excel COM + verificación) – mediana (ms) | 21681.14 | 21055.78 | 19190.49 | ×1.1 |

| Ejecutable | Tamaño |
|---|---|
| Rust (un archivo, sin dependencias) | 5.1 MB |
| Python (PyInstaller, un archivo con el intérprete) | 30.6 MB |
