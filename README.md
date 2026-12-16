# Informe Estadístico – matrículas F-COL-31 – Colegio Las Margaritas IED

Herramienta local para Windows. Registra las novedades mensuales de matrícula, concilia con el listado de Syscolegios, valida las reglas del formato oficial y genera el Excel F-COL-31 V3 (con hojas de soporte) y su PDF, **sin alterar el diseño original**. Conserva un histórico por períodos y versiones.

La herramienta está escrita en **Rust** y desde la versión 1.0.0 se llama **Informe Estadístico**: un programa con ventana propia, un solo ejecutable de pocos MB, sin Python ni bibliotecas que instalar. La interfaz, la base de datos y el comportamiento son los mismos (ver [docs/MIGRACION_RUST.md](docs/MIGRACION_RUST.md)). La versión anterior en Python queda en la etiqueta de git `respaldo-python-v1`.

- Usuarios: [docs/INSTRUCTIVO_DE_USO.md](docs/INSTRUCTIVO_DE_USO.md)
- Arquitectura del sistema (capas, datos, API y compromisos): [docs/ARQUITECTURA.md](docs/ARQUITECTURA.md)
- Migración a Rust (informe, pruebas y rendimiento): [docs/MIGRACION_RUST.md](docs/MIGRACION_RUST.md)
- Diagnóstico, matriz de campos y propuesta: [docs/FASES_1-4_Diagnostico_y_Propuesta.md](docs/FASES_1-4_Diagnostico_y_Propuesta.md)
- Decisión de arquitectura del listado de Syscolegios: [docs/ADR-001-listado-syscolegios-y-hojas-de-soporte.md](docs/ADR-001-listado-syscolegios-y-hojas-de-soporte.md)
- Importar un mes enviado y en revisión: [docs/ADR-002-enero-2026-enviado-fuera-de-la-app.md](docs/ADR-002-enero-2026-enviado-fuera-de-la-app.md)
- Actualizaciones con confirmación: [docs/ADR-003-actualizaciones-con-confirmacion.md](docs/ADR-003-actualizaciones-con-confirmacion.md)
- Aprobar y congelar cada mes antes del siguiente: [docs/ADR-004-aprobar-y-congelar-antes-del-mes-siguiente.md](docs/ADR-004-aprobar-y-congelar-antes-del-mes-siguiente.md)
- Pruebas y evidencias: [docs/evidencias/REPORTE_PRUEBAS.md](docs/evidencias/REPORTE_PRUEBAS.md)

## Instalar y actualizar
Descargar `InformeEstadistico-instalador.exe` de la [última versión](https://github.com/sergiostebanpgx/app-informe-estadisticos/releases/latest). Se instala por usuario, sin administrador, en `%LOCALAPPDATA%\Programs\InformeEstadistico`, con accesos «Informe Estadístico» en el menú Inicio y el escritorio. Abre en su propia ventana (WebView2, incluido en Windows 10 y 11). Los datos quedan en `Documentos\Informe Estadistico`.

**Cada push a `main` publica una versión** (GitHub Actions: formato, lints, pruebas, ejecutable, instalador y Release `v1.0.N`: el parche sigue al último publicado y el mayor y menor salen de `Cargo.toml`; los cambios solo de documentación no publican). Al abrirse, el programa instalado consulta la última Release, descarga el ejecutable, verifica su SHA-256, se reemplaza y se reabre. Detalle en [docs/INSTALACION_Y_ACTUALIZACIONES.md](docs/INSTALACION_Y_ACTUALIZACIONES.md).

El `.exe` suelto de cada versión también funciona sin instalar (guarda los datos en Documentos, pero no se actualiza solo). Copia portátil con los datos en su propia carpeta: `Iniciar_Estadistico.bat` o `InformeEstadistico.exe [--puerto 8765] [--sin-navegador] [--sin-actualizar]` (`--sin-navegador` levanta solo el servidor, sin ventana). Requisitos en el equipo del colegio: Windows y Microsoft Excel.

## Compilar
```
scripts\compilar.bat             (cargo build --release y copia el .exe a esta carpeta)
```
Requiere Rust y un compilador de C para SQLite (instrucciones en [docs/MIGRACION_RUST.md](docs/MIGRACION_RUST.md), sección 9).

## Estructura
```
informe-estadisticos/
├─ src/                          código en Rust (capas; ver docs/ARQUITECTURA.md)
│  ├─ nucleo/                    rutas de carpetas, base de datos SQLite, errores, utilidades de texto y JSON
│  ├─ dominio/                   formato F-COL-31 y sus reglas: cálculo, validación, conciliación con Syscolegios
│  ├─ xlsx/                      lector de .xlsx propio (valores, fórmulas, estilos, combinadas, listas…)
│  ├─ excel/                     puente con el motor COM, plantilla, generador, hojas de soporte, fidelidad, listado, detalle
│  ├─ servicios/                 casos de uso: períodos, novedades, versiones, importación, Syscolegios, consultas
│  ├─ web/                       servidor local, rutas de la API e interfaz incrustada
│  ├─ actualizacion.rs           actualización automática desde las Releases de GitHub
│  ├─ main.rs · ventana.rs       arranque y ventana propia (WebView2)
│  └─ main.rs                    arranque
├─ web/                          interfaz sin cambios (css/, js/, img/, index.html), incrustada en el .exe
├─ excel/motor.ps1               motor de escritura con Microsoft Excel (COM), incrustado en el .exe
├─ tests/                        dominio.rs · importacion.rs · integral.rs (año completo con Excel) · paridad.py · rendimiento.py
├─ instalador/                   instalador de Inno Setup y marca de instalación
├─ .github/workflows/publicar.yml compila, prueba y publica una versión en cada push a main
├─ scripts/compilar.bat          compila y copia el ejecutable
├─ docs/                         instructivo, arquitectura, migración, diagnóstico, ADR y evidencias
├─ plantilla/                    plantilla limpia y logos (sin datos)
├─ datos/  reportes/             datos reales: solo en el equipo, fuera del repositorio (.gitignore)
├─ F-COL-31_…_V3_REVISADO.xlsx   formato oficial (nunca se modifica)
├─ recursos/                    icono del programa
└─ Iniciar_Estadistico.bat · Cargo.toml · build.rs   (InformeEstadistico.exe se compila o se descarga)
```

Regla de dependencias: `web → servicios → (dominio, excel) → (xlsx, nucleo)`. El dominio no conoce Excel ni HTTP.

La interfaz usa el sistema visual de ReserGo. `web/css/tokens.css` es la única fuente de los colores y la tipografía (DM Sans y Bricolage Grotesque).

¿Por qué Excel (COM) y no una biblioteca para escribir? Las bibliotecas que reescriben el .xlsx eliminan las listas desplegables (extensión x14) y el encabezado/pie de impresión del formato. La prueba P09 demuestra que el verificador detecta esa pérdida.

## Pruebas
```
cargo test                                                  # segundos, sin Excel (unitarias y dominio)
cargo test --release --test integral -- --ignored           # ~10 min: año completo con Excel real; reporte en docs/evidencias/
python tests/paridad.py --python-ref <respaldo> --rust-exe target/release/InformeEstadistico.exe [--con-excel]
python tests/rendimiento.py --python-ref <respaldo> --rust-exe target/release/InformeEstadistico.exe
```
`<respaldo>` es una copia de la versión Python: `git worktree add <carpeta> respaldo-python-v1`.

La prueba integral, la paridad y la medición de rendimiento usan los datos reales del colegio (`datos/`, `reportes/` y el F-COL-31 real de diciembre en `docs/`), que **no están en el repositorio** (es público): solo corren en el equipo que tiene esos archivos. `cargo test` y la publicación en GitHub no los necesitan.
