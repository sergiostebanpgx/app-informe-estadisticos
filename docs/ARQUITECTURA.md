# Arquitectura – Estadístico de matrículas F-COL-31

Documento de diseño del sistema (16-12-2026; Informe Estadístico 1.0, en Rust). Describe cómo está organizado el proyecto, por qué y qué revisar si crece.
La migración a Rust **no cambia el comportamiento ni el aspecto**: la interfaz (colores, tipografía, componentes) se sirve byte a byte igual, la API responde lo mismo y la base de datos es la misma. El detalle de la migración y sus mediciones está en [MIGRACION_RUST.md](MIGRACION_RUST.md). La versión anterior (Python) queda en la etiqueta de git `respaldo-python-v1`.

## 1. Requisitos

**Funcionales**
- Registrar por período (mes) los matriculados y las novedades por estudiante; calcular el cuadro F-COL-31.
- Validar las reglas del formato y conciliar con el listado de Syscolegios (todas las diferencias como advertencias).
- Generar el Excel oficial y sus hojas de soporte, verificar que conserve el formato y generar el PDF al cerrar.
- Manejar versiones: enviar a revisión, abrir ajustes (V1, V2…) y aprobar y cerrar. Conservar el histórico y comparar meses.

**No funcionales**
- Un equipo Windows con Microsoft Excel y una sola usuaria a la vez. Unos 520 estudiantes y unas 12 generaciones al año.
- Sin internet, salvo las fuentes tipográficas, que son opcionales. Los datos de menores no salen del equipo.
- Fidelidad absoluta al formato oficial y trazabilidad: se conservan todas las versiones enviadas.
- Un solo ejecutable sin instalar nada más (ni Python ni bibliotecas): interfaz, motor de Excel y SQLite van dentro.

**Restricciones:** Excel es la única forma confiable de escribir el formato sin perder listas desplegables ni encabezados (ver diagnóstico, hallazgo 1.7-19). Por eso la escritura sigue en `excel/motor.ps1` (Excel COM); todo lo demás es Rust.

## 2. Diseño general (capas)

```
            Navegador (127.0.0.1)                          Microsoft Excel (COM)
  ┌──────────────────────────────────┐                  ┌──────────────────────────┐
  │ web/  (HTML + CSS + JS, sin      │                  │ excel/motor.ps1          │
  │ cambios; incrustados en el .exe) │                  │  escribe, inserta filas, │
  └───────────────┬──────────────────┘                  │  hojas de soporte, PDF   │
                  │ JSON (fetch)                        └────────────▲─────────────┘
  ┌───────────────▼──────────────────┐   ┌──────────────────────────┴─────────────┐
  │ src/web  servidor · api · estát. │   │ src/excel  com · plantilla · generador · │
  └───────────────┬──────────────────┘   │   soportes · fidelidad · listado         │
                  │ casos de uso         └──────────────▲───────────▲──────────────┘
  ┌───────────────▼──────────────────────────────────────┴─┐         │ lee .xlsx
  │ src/servicios  periodos · novedades · versiones ·       │   ┌─────┴──────────────┐
  │               importacion · syscolegios · consultas     │   │ src/xlsx (lector   │
  └───────────────┬─────────────────────────────────────────┘   │ propio: zip + XML) │
                  │ reglas puras + consultas                    └────────────────────┘
  ┌───────────────▼─────────────────────────────────────────┐
  │ src/dominio  formato · calculo · validacion ·           │
  │              conciliacion · mensajes                    │
  └───────────────┬─────────────────────────────────────────┘
  ┌───────────────▼─────────────────────────────────────────┐
  │ src/nucleo  rutas · db (SQLite) · errores · texto ·     │
  │             json_py                                     │
  └─────────────────────────────────────────────────────────┘
```

**Regla de dependencias:** `web → servicios → (dominio, excel) → (xlsx, nucleo)`. El dominio no conoce Excel ni HTTP: los catálogos de las listas desplegables que necesita la validación se le pasan como parámetro (`validar(db, pid, &listas)`), en lugar de leerlos él mismo como hacía la versión anterior.

| Módulo | Responsabilidad | Archivos |
|---|---|---|
| `nucleo/` | Rutas de carpetas, SQLite, errores, utilidades con la semántica de la versión anterior | `rutas.rs`, `db.rs`, `errores.rs`, `texto.rs` (normalizar, fechas, `int()`, `split`…), `json_py.rs` (JSON idéntico a `json.dumps`) |
| `dominio/` | El formato F-COL-31 y sus reglas | `formato.rs` (celdas, cursos, tablas, `Distribucion`), `calculo.rs` (cuadro K = C+D+F−G−H+J, detalle, consolidados), `validacion.rs` (V05–V22), `conciliacion.rs` (V27–V32, soportes), `mensajes.rs` |
| `xlsx/` | Lectura de .xlsx (reemplaza a openpyxl): valores, fórmulas compartidas, estilos resueltos, combinadas, dimensiones, comentarios, imágenes | `mod.rs`, `dom.rs`, `estilos.rs`, `formula.rs`, `coord.rs` |
| `excel/` | Lo que escribe o verifica archivos Excel | `com.rs` (puente con el motor), `plantilla.rs`, `generador.rs` (trabajo + verificaciones V01–V33), `soportes.rs`, `fidelidad.rs`, `listado.rs` |
| `servicios/` | Casos de uso | `periodos.rs`, `novedades.rs`, `versiones.rs`, `importacion.rs`, `syscolegios.rs`, `consultas.rs` |
| `web/` | Servidor HTTP local, rutas de la API, interfaz incrustada | `servidor.rs`, `api.rs`, `estaticos.rs`, `sistema.rs` (abrir archivos y navegador) |
| `actualizacion/` | Actualizaciones desde GitHub Releases (ADR-005): `version` (SemVer), `manifiesto` (firma Ed25519), `descarga` (HTTPS, reanudable, SHA-256), `aplicar` (actualizador separado con rollback) y el estado que ve la interfaz | |
| `main.rs`, `ventana.rs` | Arranque (`--puerto`, `--sin-navegador`, `--sin-actualizar`), ventana propia con WebView2, actualización al abrir, una sola instancia por puerto | |

### Interfaz (`web/`)
Los mismos archivos de antes (movidos de `app/web/static/` con `git mv`, sin cambiar un byte). `build.rs` los incrusta en el ejecutable; `css/tokens.css` sigue siendo la única fuente de colores y tipografía (DM Sans y Bricolage Grotesque).

## 3. Detalle

### Modelo de datos (SQLite, `datos/estadisticos.db`)
Sin cambios (mismo esquema y mismas migraciones). Una base creada por la versión anterior se abre tal cual y viceversa.
```
config(clave, valor)
periodo(id, anio, mes, fecha_corte, estado[borrador|enviado|cerrado|importado], version, origen)
 ├─ matricula · conteo_importado · novedad · generacion · version_cerrada
 └─ listado ─ listado_estudiante
auditoria(fecha, periodo_id, accion, detalle)
```
La «huella de datos» de cada generación se calcula con el mismo texto JSON que la versión anterior (`json_py.rs`), de modo que las generaciones ya guardadas siguen apareciendo como vigentes.

### Concurrencia y recursos
- Un hilo por petición (`tiny_http`); cada petición abre su conexión SQLite (espera de 30 s si la base está ocupada) y los bloques de varias escrituras van en una transacción.
- Excel: un candado de proceso garantiza una sola instancia a la vez; el trabajo se escribe a un directorio temporal junto con el motor incrustado.
- Caché de los catálogos de Hoja1 (se invalida si cambia la fecha o el tamaño de la plantilla) y de los cuadros de meses anteriores dentro de una misma consulta de solo lectura (listado de períodos y serie).

### API local (JSON)
Las mismas rutas, cuerpos, respuestas y códigos de estado que la versión anterior (verificado con `tests/paridad.py`).

| Método | Ruta | Caso de uso |
|---|---|---|
| GET | `/api/estado` | configuración, catálogos y períodos |
| POST | `/api/config` · `/api/periodos` · `/api/periodos/{id}/fecha` · `/matriculas` | configuración, crear período, fecha de corte, matriculados |
| POST / PUT / DELETE | `/api/periodos/{id}/novedades[/{nid}]` · `/pegar` | novedades |
| GET | `/api/periodos/{id}` · `/validar` · `/detalle` · `/syscolegios` | detalle, validación y conciliación |
| POST | `/api/periodos/{id}/listado` · `/sugerencias` · `/matriculas-desde-listado` | Syscolegios |
| POST | `/api/periodos/{id}/generar` · `/enviar` · `/ajustes` · `/aprobar` | versiones |
| POST | `/api/importar` · `/api/abrir` | cuadro ya reportado; abrir archivo o carpeta |
| GET | `/api/comparar` · `/api/serie` · `/api/estudiante` · `/api/versiones/{id}` · `/descargar` | histórico y archivos |

### Errores (`nucleo/errores.rs`)
- `Error::Negocio` (regla de uso, dato inválido, registro inexistente) → HTTP 400 con el mismo mensaje de antes.
- `Error::Excel` (Excel no respondió) → HTTP 500 con el detalle.
- `Error::Interno` (archivo, base de datos…) → HTTP 500 «Error inesperado: …».

No hay `unwrap`, `expect` ni `panic!` en el código de la aplicación (lo impide la configuración de lints), y el único bloque `unsafe` es la llamada a `ShellExecuteW` para abrir archivos, aislada en `web/sistema.rs`.

### Instalación, datos y actualizaciones
- **Ventana propia** (`ventana.rs`): tao + wry (WebView2) muestran la misma interfaz servida en 127.0.0.1; mientras arranca o se actualiza muestra una pantalla de espera, y cerrar la ventana cierra el programa. Sin WebView2 se usa el navegador, como antes. `--sin-navegador` levanta solo el servidor (pruebas).
- **Archivos del formato**: el formato oficial en blanco, la plantilla limpia y los logos van dentro del ejecutable y se escriben en la carpeta de datos si faltan (`excel/plantilla.rs::asegurar_archivos`).
- **Instalado** (marca `instalado.txt` junto al .exe): programa en `%LOCALAPPDATA%\Programs\InformeEstadistico`, datos en `Documentos\Informe Estadistico` (`nucleo/rutas.rs`, `nucleo/sistema.rs`); el `.exe` suelto sin datos a su lado también usa esa carpeta. `actualizacion/` busca en segundo plano (al abrir y cada 6 h) el manifiesto firmado de la última Release, descarga el instalador a `%LOCALAPPDATA%\InformeEstadistico\actualizaciones` (reanudable, verificado) y, cuando la usuaria lo pide, un actualizador separado lo instala con el programa cerrado, comprueba que la versión nueva arranca y, si no, restaura la anterior. Detalle en [ADR-005](ADR-005-instalacion-y-actualizaciones-firmadas.md) e [INSTALACION_Y_ACTUALIZACIONES.md](INSTALACION_Y_ACTUALIZACIONES.md).
- **Portátil o desarrollo**: datos junto al ejecutable (o en `FCOL31_BASE`); nunca se actualiza. Las compilaciones locales llevan versión `-dev`.
- **Publicación**: `.github/workflows/publicar.yml` en cada push a `main` (salvo cambios solo de documentación).

## 4. Escala y confiabilidad
- **Carga:** de 1 a 20 generaciones al mes; cada una tarda lo que tarda Excel. La verificación posterior lee cada archivo una sola vez.
- **Integridad:** las versiones enviadas son inmutables (snapshot JSON, SHA-256 y archivos en solo lectura). Hay auditoría de cada acción. La generación escribe en un temporal y solo lo mueve a `reportes/` si supera todas las verificaciones.
- **Respaldo:** copiar las carpetas `datos/` y `reportes/` (Instructivo de uso, sección 8).

## 5. Compromisos y qué revisar
| Decisión | A favor | En contra | Revisar si… |
|---|---|---|---|
| Rust con dependencias mínimas (`rusqlite`, `tiny_http`, `zip`, `quick-xml`, `serde_json`) | Un .exe de pocos MB, arranque inmediato, poca memoria | Compilar requiere Rust y un compilador de C (SQLite) | — |
| Excel COM vía PowerShell (sin cambios) | Fidelidad total al formato | Requiere Excel; 30-60 s por generación | se necesita generar sin Excel (escritura directa del XML) |
| Lector .xlsx propio en lugar de una biblioteca | Replica exactamente lo que comparaba openpyxl (estilos, combinadas, listas, encabezado/pie) | Más código propio que mantener | aparece un formato de archivo que no lee |
| Servidor síncrono con un hilo por petición | Simple; sin runtime asíncrono | No escala a miles de conexiones | varias personas deben trabajar a la vez |
| Interfaz sin compilador, incrustada | Aspecto idéntico garantizado | Cambiar el CSS/JS exige recompilar | la interfaz crece mucho |
