# Estadístico de matrículas F-COL-31 – Colegio Las Margaritas IED

Herramienta local para Windows. Registra las novedades mensuales de matrícula, concilia con el listado de Syscolegios, valida las reglas del formato oficial y genera el Excel F-COL-31 V3 (con hojas de soporte) y su PDF, **sin alterar el diseño original**. Conserva un histórico por períodos y versiones.

- Usuarios: [docs/INSTRUCTIVO_DE_USO.md](docs/INSTRUCTIVO_DE_USO.md)
- Arquitectura del sistema (capas, datos, API y compromisos): [docs/ARQUITECTURA.md](docs/ARQUITECTURA.md)
- Diagnóstico, matriz de campos y propuesta: [docs/FASES_1-4_Diagnostico_y_Propuesta.md](docs/FASES_1-4_Diagnostico_y_Propuesta.md)
- Decisión de arquitectura del listado de Syscolegios: [docs/ADR-001-listado-syscolegios-y-hojas-de-soporte.md](docs/ADR-001-listado-syscolegios-y-hojas-de-soporte.md)
- Pruebas y evidencias: [docs/evidencias/REPORTE_PRUEBAS.md](docs/evidencias/REPORTE_PRUEBAS.md)

## Ejecutar
```
Iniciar_Estadistico.bat          (o: python -m app)
```
Requisitos: Windows, Microsoft Excel, Python 3.11+ con `openpyxl`. Para el ejecutable sin Python: `scripts\empaquetar.bat` (PyInstaller) deja `EstadisticoF-COL-31.exe` en esta carpeta, junto al formato oficial.

## Estructura
```
informe-estadisticos/
├─ app/                          código de la herramienta (capas; ver docs/ARQUITECTURA.md)
│  ├─ nucleo/                    rutas de carpetas, base de datos SQLite, errores comunes
│  ├─ dominio/                   formato F-COL-31 y sus reglas: cálculo, validación, conciliación con Syscolegios
│  ├─ excel/                     Excel: motor COM (motor.ps1), plantilla, generador, hojas de soporte, fidelidad, lectura del listado
│  ├─ servicios/                 casos de uso: períodos, novedades, versiones, importación, Syscolegios, consultas
│  └─ web/                       servidor local (servidor.py) e interfaz (static/: css/, js/, img/)
├─ tests/                        test_dominio.py (rápidas, sin Excel) · prueba_integral.py (año completo con Excel)
├─ scripts/                      empaquetar.bat y lanzador.py (ejecutable de Windows)
├─ docs/                         instructivo, arquitectura, diagnóstico, ADR y evidencias
├─ plantilla/  datos/  reportes/ archivos de trabajo: plantilla limpia y logos, base de datos, Excel y PDF generados
├─ F-COL-31_…_V3_REVISADO.xlsx   formato oficial (nunca se modifica)
└─ Iniciar_Estadistico.bat · EstadisticoF-COL-31.exe
```

Regla de dependencias: `web → servicios → (dominio, excel) → nucleo`. El dominio no conoce Excel ni HTTP.

La interfaz usa el sistema visual de ReserGo. `css/tokens.css` es la única fuente de los colores y la tipografía (DM Sans y Bricolage Grotesque). Los scripts de `js/` se cargan en orden: núcleo, controles, una vista por archivo y arranque.

¿Por qué Excel (COM) y no openpyxl para escribir? Al guardar, openpyxl elimina las listas desplegables (extensión x14) y el encabezado/pie de impresión del formato. La prueba P09 lo demuestra.

## Pruebas
```
python -m unittest tests.test_dominio      # segundos, sin Excel
python tests/prueba_integral.py             # ~10 min: año completo con Excel real; reporte en docs/evidencias/
```
