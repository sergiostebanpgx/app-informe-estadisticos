# Migración a Rust – Informe

> Nota posterior: desde la versión 1.0.0 el programa se llama **Informe Estadístico** (`InformeEstadistico.exe`), se instala con un instalador, abre en su propia ventana y se actualiza solo. Los nombres de este informe corresponden al momento de la migración.

Fecha: 16-12-2026 · Rama `migracion-rust` · Respaldo de la versión anterior: etiqueta git **`respaldo-python-v1`**

La herramienta se reescribió en Rust conservando exactamente la interfaz, la base de datos, la API y las reglas del formato F-COL-31. La versión anterior queda intacta en la etiqueta `respaldo-python-v1` y se puede volver a ella en cualquier momento (sección 10).

Referencia técnica: la skill [rust-anything](https://github.com/erkamyaman/rust-anything). No estaba instalada en el equipo y, de común acuerdo, no se instaló su CLI (su flujo graba y compara funciones sueltas; esta aplicación es un servidor HTTP con SQLite y Excel COM). Se aplicó su método:
- **la versión anterior es la verdad**: se grabaron sus respuestas y se compararon con las de Rust sobre los mismos datos (`tests/paridad.py`), en lugar de suponer equivalencias;
- **mismo comportamiento, errores incluidos**: mismos mensajes de error, mismos códigos HTTP, mismo orden de hallazgos, mismo JSON guardado (la huella de datos de cada generación se calcula con el mismo texto que `json.dumps`, para que las generaciones ya registradas sigan siendo vigentes);
- **sin `unwrap`/`expect`/`panic!` donde el original devolvía un error** (lo impiden los lints del proyecto), un único `unsafe` aislado y documentado, `clippy -D warnings` y `rustfmt` sin observaciones;
- **un módulo de pruebas por regla** y la prueba integral original portada a Rust.

## 1. Arquitectura original (Python)

| Capa | Tecnología | Archivos |
|---|---|---|
| Interfaz | HTML + CSS + JS sin compilador | `app/web/static/` (23 archivos) |
| Servidor | `http.server` (ThreadingHTTPServer) | `app/web/servidor.py` |
| Casos de uso | Python | `app/servicios/*.py` |
| Dominio | Python (cálculo, validación V05–V32, conciliación) | `app/dominio/*.py` |
| Excel | openpyxl (lectura, verificación, fidelidad) + PowerShell/COM (escritura) | `app/excel/*.py`, `app/excel/motor.ps1` |
| Datos | SQLite (`sqlite3`) | `app/nucleo/db.py` |
| Empaquetado | PyInstaller (un .exe de 32 MB que extrae Python a una carpeta temporal en cada arranque) | `scripts/empaquetar.bat`, `scripts/lanzador.py`, `build/` |

3 438 líneas de Python más 250 de PowerShell. Dependencias: Python 3.11+, `openpyxl` (y Pillow, que openpyxl usa para leer las imágenes en la verificación de fidelidad).

## 2. Arquitectura nueva (Rust)

```
web/ (interfaz, sin cambios) ─┐                       excel/motor.ps1 (sin cambios)
                              │ incrustados por build.rs        ▲  trabajo JSON
src/web      servidor · api · estáticos · sistema           │
src/servicios periodos · novedades · versiones · importación · syscolegios · consultas
src/dominio  formato · cálculo · validación · conciliación · mensajes
src/excel    com · plantilla · generador · soportes · fidelidad · listado
src/xlsx     lector .xlsx propio (zip + XML): valores, fórmulas compartidas, estilos, combinadas…
src/nucleo   rutas · db (SQLite) · errores · texto · json_py
```

Detalle de capas, datos, API y compromisos: [ARQUITECTURA.md](ARQUITECTURA.md). Decisiones principales:

- **Un solo ejecutable** (`EstadisticoF-COL-31.exe`): la interfaz, el motor de Excel y SQLite van dentro. Arranca directamente, sin extraer un intérprete.
- **Lector .xlsx propio** en lugar de una biblioteca: la verificación de fidelidad compara exactamente lo que comparaba openpyxl (fuente, relleno, bordes, alineación, formato numérico, protección, combinadas, anchos, altos fijos, comentarios, imágenes, formato condicional, encabezado/pie, impresión y listas desplegables x14). Se replicaron sus reglas de lectura: fórmulas compartidas trasladadas a cada celda, `<u/>` = subrayado sencillo, «none» = sin valor, fin de línea de XML (`\r\n` → `\n`), modo «solo lectura» con la dimensión declarada, fechas por formato numérico, etc.
- **Una sola lectura por archivo**: de cada celda se guardan la fórmula y el último valor calculado; la verificación posterior a la generación abre el archivo una vez (antes lo cargaba tres veces y la plantilla otra más) y las firmas de estilo se calculan una vez por estilo, no por celda.
- **El dominio ya no lee Excel**: la validación recibe los catálogos de Hoja1 como parámetro; los catálogos se guardan en memoria mientras la plantilla no cambie.
- **Errores tipados** (`Negocio` → 400, `Excel` → 500, `Interno` → 500 «Error inesperado») con los mismos textos de antes.

## 3. Archivos y módulos migrados

| Python (antes) | Rust (ahora) | Notas |
|---|---|---|
| `app/__main__.py`, `scripts/lanzador.py` | `src/main.rs` | mismas opciones `--puerto` y `--sin-navegador`; si el puerto está ocupado abre la instancia existente |
| `app/nucleo/rutas.py` | `src/nucleo/rutas.rs` | misma carpeta base y `FCOL31_BASE` |
| `app/nucleo/db.py` | `src/nucleo/db.rs` | mismo esquema, migraciones y configuración por defecto |
| `app/nucleo/errores.py` | `src/nucleo/errores.rs` | |
| — | `src/nucleo/texto.rs`, `json_py.rs` | semántica de Python que la lógica necesitaba: `normalizar`, `strptime`, `int()`, `str()`, `split`, `splitlines`, `repr(float)`, `json.dumps` |
| `app/dominio/formato.py` | `src/dominio/formato.rs` | `Distribucion` con vectores en lugar de diccionarios |
| `app/dominio/calculo.py` | `src/dominio/calculo.rs` | tipos `Periodo`, `Novedad`, `CursoCuadro`, `Cuadro`, `FilaDetalle` |
| `app/dominio/validacion.py` | `src/dominio/validacion.rs` | V05–V23 |
| `app/dominio/conciliacion.py` | `src/dominio/conciliacion.rs` | V27–V32 y datos de soporte |
| `app/dominio/mensajes.py` | `src/dominio/mensajes.rs` | |
| openpyxl (biblioteca) | `src/xlsx/` | lector propio |
| `app/excel/com.py` | `src/excel/com.rs` | motor incrustado; candado de proceso; tiempo máximo 300 s |
| `app/excel/plantilla.py` | `src/excel/plantilla.rs` | |
| `app/excel/generador.py` | `src/excel/generador.rs` | construcción del trabajo y verificaciones V01–V33 |
| `app/excel/soportes.py` | `src/excel/soportes.rs` | |
| `app/excel/fidelidad.py` | `src/excel/fidelidad.rs` | |
| `app/excel/listado.py` | `src/excel/listado.rs` | CSV con el dialecto de Excel, sin biblioteca |
| `app/servicios/*.py` | `src/servicios/*.rs` | |
| `app/web/servidor.py` | `src/web/servidor.rs`, `api.rs`, `estaticos.rs`, `sistema.rs` | |
| `tests/test_dominio.py` | pruebas en los módulos + `tests/dominio.rs` | |
| `tests/prueba_integral.py` | `tests/integral.rs` | P01–P11 |
| `scripts/empaquetar.bat` (PyInstaller) | `scripts/compilar.bat` (cargo) | |

Se eliminaron, por quedar reemplazados (siguen en `respaldo-python-v1`): `app/**/*.py`, `tests/test_dominio.py`, `tests/prueba_integral.py`, `scripts/empaquetar.bat`, `scripts/lanzador.py`, `requirements.txt` y `build/` (archivos intermedios de PyInstaller). `EstadisticoF-COL-31.exe` se reemplazó por el ejecutable en Rust (mismo nombre y lugar, así `Iniciar_Estadistico.bat` no cambia de uso).

## 4. Tecnologías y dependencias

| Dependencia | Para qué | Por qué esta |
|---|---|---|
| `rusqlite` (con SQLite incluido) | base de datos | SQLite compilado dentro del .exe: nada que instalar |
| `tiny_http` | servidor HTTP local | síncrono y mínimo; la carga es de una persona, no hace falta un runtime asíncrono |
| `serde`, `serde_json` (orden de claves conservado), `indexmap` | JSON de la API | el orden de claves igual al de los diccionarios de Python |
| `zip` (solo deflate), `quick-xml` | lector .xlsx | piezas básicas del formato, sin dependencias nativas |
| `chrono` | fechas | |
| `sha2` | SHA-256 de archivos y huella de datos | |
| `unicode-normalization` | quitar tildes (NFKD) igual que antes | |
| `regex` | patrones que ya usaba la versión anterior | |
| `base64`, `tempfile` | archivos subidos desde la interfaz | |
| `windows-sys` (solo Windows) | `ShellExecuteW` para abrir archivos y el navegador | equivale a `os.startfile` |

No se usó un framework web, ORM ni runtime asíncrono: no aportaban nada a una herramienta local de una sola usuaria.

## 5. Componentes que se conservaron y por qué

| Componente | Motivo |
|---|---|
| Interfaz `web/` (HTML, CSS, JS, logo) | requisito de identidad visual: se movió con `git mv` y se sirve byte a byte igual (verificado archivo por archivo); colores, tipografías, tamaños, espacios, animaciones y componentes no cambian |
| `excel/motor.ps1` (Excel COM) | es la única forma de escribir el formato oficial sin perder las listas desplegables x14 ni el encabezado/pie de impresión (hallazgo 1.7-19 del diagnóstico, prueba P09). No hay una biblioteca de Rust que reescriba el .xlsx sin esas pérdidas |
| Esquema de la base de datos y estructura de `reportes/` | compatibilidad total con los datos existentes; la misma base sirve a ambas versiones |
| Tipo MIME de los .js (`application/javascript`) | la versión anterior lo tomaba del registro de Windows; se mantuvo para servir exactamente lo mismo |

## 6. Funcionalidades verificadas

Todas las rutas de la API y todas las pantallas que dependen de ellas: períodos (crear, fecha de corte, eliminar), matriculados (manual, automático del mes anterior, congelado), novedades (los 8 tipos, edición, eliminación, pegado desde Excel), validaciones V05–V23 con sus mensajes, conciliación con Syscolegios V27–V32 (sugerencias de ingreso, retiro, cambio, repitente y antiguos pendientes, graduados, listados CSV y Excel, complementación de dos exportaciones), matriculados desde el listado, importación del F-COL-31 real con su listado, comparación y serie, generación del Excel con hojas de soporte, verificación posterior y fidelidad, envío, ajustes (V1), aprobación y cierre con PDF, descargas y servicio de la interfaz.

## 7. Resultados de las pruebas

| Prueba | Qué cubre | Resultado |
|---|---|---|
| `cargo test` – pruebas unitarias (18) | utilidades con semántica de Python (normalizar, fechas, `repr(float)`, `splitlines`, `int()`, JSON), distribución del detalle, nombre de archivo y encabezado, coordenadas, traslado de fórmulas compartidas, formatos de fecha, lectura de listados CSV, interfaz incrustada y MIME, `parse_qs` | ✅ 18/18 |
| `cargo test` – `tests/dominio.rs` (5) | las pruebas de `test_dominio.py` con base de datos: fórmula K, detalle ordenado, V16, V32, mensajes de error exactos | ✅ 5/5 |
| `tests/integral.rs` (P01–P11, con Excel real) | año escolar completo desde el diciembre 2025 **real**: plantilla limpia, importación, inserción de filas, cada regla de validación, versiones V0/V1, consolidados de diciembre, corrección, comparación, detección de alteraciones del formato, apertura en Excel, Syscolegios con hojas de soporte y PDF | ✅ **11/11** en 857 s (la versión Python: 11/11 en 951 s). Mismos resultados en cada prueba: totales mes a mes (Ene 529 … Dic 524), Dic 2025 513 → Dic 2026 523, los mismos 8 aspectos detectados en P09, PDF de 5 páginas. Reporte: [evidencias/REPORTE_PRUEBAS.md](evidencias/REPORTE_PRUEBAS.md) |
| `tests/paridad.py` (sin Excel) | la versión Python y la Rust sobre copias idénticas de los datos reales: 146 comparaciones (23 archivos de la interfaz, todas las consultas, 60+ escrituras válidas e inválidas, errores 400/404/405, listados CSV y Excel reales, complementación, sugerencias, importación del F-COL-31 real, enero simulado como P11) y el contenido final de las 10 tablas de la base | ✅ **0 diferencias** |
| `tests/paridad.py --con-excel` | lo anterior más generar, enviar, ajustes, V1, aprobar con PDF, versiones cerradas y la comparación **celda por celda** de los Excel generados por cada versión | ✅ 163 comparaciones, **0 diferencias** (ver nota) |
| Huella visual en el navegador | estilos calculados de cada elemento (color, fondo, tipografía, tamaños, espaciados, bordes, radios, sombras, rejillas, transiciones) en 10 pantallas, versión Python frente a Rust | ✅ 10/10 pantallas idénticas; sin errores en la consola |
| `cargo clippy --all-targets -- -D warnings` y `cargo fmt --check` | calidad del código | ✅ sin observaciones |

Nota sobre la paridad con Excel: en la primera corrida las únicas diferencias fueron el SHA-256 de los .xlsx guardados por Excel, que cambia en cada guardado porque Excel escribe la hora en `docProps/core.xml` (`dcterms:modified`); el arnés lo trata como dato volátil, igual que las fechas de creación.

Hallazgos de la paridad que se corrigieron en Rust antes de entregar (todos eran diferencias reales con la versión anterior): el fin de línea de XML (`\r\n` → `\n`, que openpyxl hace por norma), el tipo MIME de los .js que la versión anterior tomaba del registro de Windows, y el mensaje de archivo zip inválido.

## 8. Comparativa de rendimiento

Medido con `tests/rendimiento.py` en este equipo, sobre copias de los datos reales, con el mismo cliente y la misma secuencia para cada versión. Se hicieron dos corridas sin Excel y una con Excel; la tabla muestra, para cada versión, el mejor valor de las corridas (criterio simétrico; las cifras de Python variaron bastante entre corridas, las de Rust no). Detalle completo en [evidencias/rendimiento.json](evidencias/rendimiento.json).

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

Lectura de los resultados:
- **Arranque, memoria y CPU** son las mejoras más grandes: el .exe anterior descomprime el intérprete de Python en cada arranque (2,7 s) y ocupa 64 MB en reposo; el de Rust arranca en 0,6 s (la mayor parte es leer la plantilla para los catálogos) y ocupa 10 MB.
- **Validación y estado** (las pantallas que más se abren) bajan de 76–117 ms a 7–16 ms: la versión anterior abría una conexión a SQLite por consulta y releía la plantilla de Excel en cada validación; ahora hay una conexión por petición y los catálogos quedan en memoria.
- **Carga concurrente**: Python atendía unas 20 peticiones por segundo (limitado por el GIL); Rust atiende unas 200, diez veces más, con un p95 seis veces menor.
- **Lectura de listados e importación**: 1,4× más rápidas. Ahí pesa la escritura de unas mil filas en SQLite y la copia del archivo, no solo la lectura.
- **Generar el Excel**: 1,1× (de 21,7 s a 19,2 s). Casi todo el tiempo es Excel COM, que se conserva igual por fidelidad; lo que bajó es la verificación posterior (una sola lectura del archivo en lugar de cuatro). En la prueba integral, el año completo (P06, diez generaciones y cierres con PDF) pasó de 520 s a 322 s.
- **Ejecutable**: de 30,6 MB a 5,1 MB, sin intérprete ni bibliotecas.

Nota de método: la primera versión del script medía con `urllib` con *timeout*. Así Python espera con `select()` y en Windows cada respuesta se redondea al tick del temporizador (15,6 ms), lo que ocultaba las respuestas de Rust por debajo de ese valor. Se corrigió antes de tomar las cifras de la tabla.

## 9. Compilar y ejecutar

**Ejecutar (equipo del colegio):** desde la versión 1.0.0 el programa se llama **Informe Estadístico**, se instala con `InformeEstadistico-instalador.exe` y abre en su propia ventana (ver [INSTALACION_Y_ACTUALIZACIONES.md](INSTALACION_Y_ACTUALIZACIONES.md)). Solo requiere Windows y Microsoft Excel.

**Compilar (equipo de desarrollo):**
1. Instalar Rust y un compilador de C para SQLite. En este equipo se usó, sin permisos de administrador:
   ```
   scoop install rustup mingw
   rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal -c clippy -c rustfmt
   rustup default stable-x86_64-pc-windows-gnu
   ```
   (Alternativa: Rust con MSVC y la carga «Desarrollo de escritorio con C++» de Visual Studio Build Tools.)
2. `scripts\compilar.bat` → deja `InformeEstadistico.exe` en la carpeta principal.

**Probar:**
```
cargo test                                                   (unitarias y dominio, segundos)
cargo test --release --test integral -- --ignored --nocapture   (año completo con Excel, ~10 min)
git worktree add ..\respaldo respaldo-python-v1
python tests\paridad.py --python-ref ..\respaldo --rust-exe target\release\InformeEstadistico.exe --con-excel
python tests\rendimiento.py --python-ref ..\respaldo --rust-exe target\release\InformeEstadistico.exe --python-exe <exe anterior>
```
El arnés de paridad y la medición usan Python solo como herramienta de prueba (para correr la versión de referencia). La prueba integral, la paridad y la medición necesitan los datos reales del colegio, que no están en el repositorio público: solo corren en el equipo que los tiene.

## 10. Pendientes, limitaciones y cómo volver atrás

- **La generación sigue tardando lo que tarda Excel** (30-60 s): el tiempo lo pone Excel COM, no el código. Escribir el XML directamente eliminaría esa espera, pero cambiaría la forma de producir el archivo oficial; queda fuera de esta fase, que no cambia procesos.
- **Compilar requiere Rust y un compilador de C**; usar la herramienta no requiere nada.
- **Diferencias de comportamiento que se mantienen a propósito o no son observables:**
  - el orden entre advertencias de conciliación con la misma clave de orden dependía del hash aleatorio de Python; ahora es estable (mismo conjunto de advertencias);
  - un cuerpo JSON mal formado en la API respondía cortando la conexión; ahora responde 400 con el detalle (la interfaz siempre envía JSON válido);
  - los mensajes de diagnóstico internos del verificador de fidelidad («esperado»/«encontrado») describen los estilos con otro texto; los aspectos, hojas y celdas reportados son los mismos.
- **Casos límite de lectura** que openpyxl tampoco cubría del todo (referencias a columnas o filas completas en fórmulas compartidas, valores de tiempo sin fecha) se leen como número.
- **Volver a la versión Python:** `git checkout respaldo-python-v1` (o restaurar `EstadisticoF-COL-31.exe` desde esa etiqueta). La base de datos y los reportes son compatibles en ambos sentidos.
