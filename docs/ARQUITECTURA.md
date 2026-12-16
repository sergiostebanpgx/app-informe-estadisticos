# Arquitectura – Estadístico de matrículas F-COL-31

Documento de diseño del sistema (15-12-2026). Describe cómo está organizado el proyecto, por qué y qué revisar si crece.
La reorganización **no cambia el comportamiento ni el aspecto**: colores, tipografía y diseño de la interfaz son los mismos (sistema visual de ReserGo).

## 1. Requisitos

**Funcionales**
- Registrar por período (mes) los matriculados y las novedades por estudiante; calcular el cuadro F-COL-31.
- Validar las reglas del formato y conciliar con el listado de Syscolegios (todas las diferencias como advertencias).
- Generar el Excel oficial y sus hojas de soporte, verificar que conserve el formato y generar el PDF al cerrar.
- Manejar versiones: enviar a revisión, abrir ajustes (V1, V2…) y aprobar y cerrar. Conservar el histórico y comparar meses.

**No funcionales**
- Un equipo Windows con Microsoft Excel y una sola usuaria a la vez. Unos 520 estudiantes y unas 12 generaciones al año: la carga es mínima.
- Sin internet, salvo las fuentes tipográficas, que son opcionales. Los datos de menores no salen del equipo.
- Fidelidad absoluta al formato oficial y trazabilidad: se conservan todas las versiones enviadas.
- Mantenible por una persona: Python estándar, `openpyxl` y SQLite, sin frameworks.

**Restricciones:** Excel es la única forma confiable de escribir el formato sin perder listas desplegables ni encabezados (ver diagnóstico, hallazgo 1.7-19).

## 2. Diseño general (capas)

```
            Navegador (127.0.0.1)                          Microsoft Excel (COM)
  ┌──────────────────────────────────┐                  ┌──────────────────────────┐
  │ web/static  (HTML + CSS + JS)    │                  │ excel/motor.ps1          │
  │  css/: tokens · base · …         │                  │  escribe, inserta filas, │
  │  js/: nucleo · controles · vistas│                  │  hojas de soporte, PDF   │
  └───────────────┬──────────────────┘                  └────────────▲─────────────┘
                  │ JSON (fetch)                                     │ trabajo JSON
  ┌───────────────▼──────────────────┐   ┌──────────────────────────┴─────────────┐
  │ web/servidor.py  (rutas /api/…)  │   │ excel/  com · plantilla · generador ·   │
  └───────────────┬──────────────────┘   │         soportes · fidelidad · listado  │
                  │ casos de uso         └──────────────▲──────────────────────────┘
  ┌───────────────▼──────────────────────────────────────┴─┐
  │ servicios/  periodos · novedades · versiones ·          │
  │             importacion · syscolegios · consultas       │
  └───────────────┬─────────────────────────────────────────┘
                  │ reglas puras + consultas
  ┌───────────────▼─────────────────────────────────────────┐
  │ dominio/  formato · calculo · validacion · conciliacion │
  └───────────────┬─────────────────────────────────────────┘
  ┌───────────────▼─────────────────────────────────────────┐
  │ nucleo/  rutas · db (SQLite) · errores                  │
  └─────────────────────────────────────────────────────────┘
```

**Regla de dependencias:** cada capa usa solo las de abajo. La única excepción es `excel/`, que usa `dominio/` para saber qué escribir.

- `web → servicios → (dominio, excel) → nucleo`
- `excel → dominio → nucleo`
- `dominio` no importa nada de `excel`, `servicios` ni `web`.

| Paquete | Responsabilidad | Módulos |
|---|---|---|
| `nucleo/` | Configuración, rutas de carpetas, base de datos y errores comunes | `rutas.py`, `db.py`, `errores.py` |
| `dominio/` | El formato F-COL-31 y sus reglas, sin Excel ni HTTP | `formato.py` (celdas, cursos, tablas, distribución del detalle), `calculo.py` (cuadro K = C+D+F−G−H+J, detalle, consolidados), `validacion.py` (V01–V22), `conciliacion.py` (Syscolegios V27–V32, datos de soporte) |
| `excel/` | Todo lo que lee o escribe archivos Excel | `motor.ps1` (Excel COM), `com.py` (puente), `plantilla.py` (plantilla limpia, listas), `generador.py` (reporte + verificaciones V01–V33), `soportes.py` (hojas Conteo/Género/Edad), `fidelidad.py` (comparación con el formato oficial), `listado.py` (lectura del listado de Syscolegios) |
| `servicios/` | Casos de uso: lo que la persona hace en la herramienta | `periodos.py`, `novedades.py`, `versiones.py` (enviar, ajustes, aprobar y cerrar), `importacion.py` (cuadro anterior), `syscolegios.py` (cargar listado, sugerencias, matriculados), `consultas.py` (comparar, serie) |
| `web/` | Servidor HTTP local y la interfaz | `servidor.py`, `static/` |

### Interfaz (`web/static/`)
Scripts clásicos que se cargan en orden y comparten el estado global `E`, sin compilador ni dependencias:

| Archivo | Contenido |
|---|---|
| `css/tokens.css` | **Colores, tipografía, radios y movimiento** (única fuente de verdad, igual a ReserGo) |
| `css/base.css` · `css/estructura.css` | Documento, panel lateral, barra flotante y pie |
| `css/componentes.css` | Botones, tarjetas, KPI, avisos, etiquetas, pestañas, formularios y tablas |
| `css/controles.css` | Selector, calendario, zona de archivo, casillas y sugerencias |
| `css/vistas.css` | Piezas propias de pantallas: registros, flujo de versiones, Syscolegios, cuadro |
| `css/responsive.css` | Cortes de 1100, 960, 820, 700 y 560 px, y movimiento reducido |
| `js/nucleo.js` | Estado, utilidades, llamada a la API, avisos y navegación |
| `js/controles.js` | Controles personalizados (selector, calendario, archivo) |
| `js/vistas/*.js` | Una pantalla o pestaña por archivo: `periodos`, `periodo`, `cuadro`, `syscolegios`, `novedades`, `validacion`, `generar`, `comparar`, `config` |
| `js/app.js` | Arranque |

## 3. Detalle

### Modelo de datos (SQLite, `datos/estadisticos.db`)
```
config(clave, valor)
periodo(id, anio, mes, fecha_corte, estado[borrador|enviado|cerrado|importado], version, origen)
 ├─ matricula(periodo_id, curso, valor, justificacion, auto, simat, syscolegios)
 ├─ conteo_importado(periodo_id, curso, c…j)                  -- cuadros ya reportados
 ├─ novedad(id, periodo_id, tipo, fecha, codigo, curso, curso_destino, nombres, di, obs_lista, obs_detalle, alianza_colegio, nacionalidad)
 ├─ generacion(periodo_id, version, archivo, pdf, sha256, huella_datos, resultado)
 ├─ version_cerrada(periodo_id, version, fecha_cierre, archivo, pdf, sha256, snapshot)   -- versiones enviadas (inmutables)
 └─ listado(periodo_id, archivo, fecha_generacion, total, errores) ─ listado_estudiante(curso, doc, apellidos, nombres, codigo, edad, genero)
auditoria(fecha, periodo_id, accion, detalle)
```
Estados del período: `borrador → enviado → (ajustes → borrador V+1) | cerrado`. Solo `borrador` es editable.

### Flujo «generar y enviar»
```
validacion.validar ─(sin errores)─► generador.construir_trabajo ─► motor.ps1 (copia de la plantilla limpia)
        ▲                                                         │
        │ conciliacion.advertencias                               ▼
        │                                  generador.verificar_archivo (V01 V03 V07 V12 V13 V24 V25 V26 V33)
        │                                                         │ ok
  servicios.versiones.enviar_version ◄─────────────── generacion (sha256 + huella de datos)
  servicios.versiones.aprobar_y_cerrar ─► generador.exportar_pdf ─► período cerrado
```

### API local (JSON)
| Método | Ruta | Caso de uso |
|---|---|---|
| GET | `/api/estado` | configuración, catálogos y períodos |
| POST | `/api/periodos` · `/api/periodos/{id}/fecha` · `/matriculas` | crear período, fecha de corte, matriculados |
| POST / PUT / DELETE | `/api/periodos/{id}/novedades[/{nid}]` · `/pegar` | novedades |
| GET | `/api/periodos/{id}` · `/validar` · `/syscolegios` | detalle, validación y conciliación |
| POST | `/api/periodos/{id}/listado` · `/sugerencias` · `/matriculas-desde-listado` | Syscolegios |
| POST | `/api/periodos/{id}/generar` · `/enviar` · `/ajustes` · `/aprobar` | versiones |
| POST | `/api/importar` | cuadro de un F-COL-31 ya reportado |
| GET | `/api/comparar` · `/api/serie` | histórico |

### Errores
- `ErrorNegocio` (regla de uso, por ejemplo «la versión ya fue enviada») → HTTP 400 con un mensaje para la persona.
- `ErrorListado` (archivo de Syscolegios ilegible) → HTTP 400.
- `ErrorExcel` (Excel no respondió) → HTTP 500 con el detalle.

La generación escribe en un archivo temporal y solo lo mueve a `reportes/` si supera todas las verificaciones: nunca queda un archivo a medias.

## 4. Escala y confiabilidad
- **Carga:** de 1 a 20 generaciones al mes, unos 30 a 60 s cada una por el uso de Excel. No hace falta caché ni colas. Un candado (`excel/com.py`) garantiza una sola instancia de Excel a la vez.
- **Integridad:** las versiones enviadas son inmutables (snapshot JSON, SHA-256 y archivos en solo lectura). Hay auditoría de cada acción.
- **Respaldo:** copiar las carpetas `datos/` y `reportes/` (Instructivo de uso, sección 8).
- **Monitoreo:** no aplica. Las pruebas `tests/` validan el flujo completo con Excel real.

## 5. Compromisos y qué revisar
| Decisión | A favor | En contra | Revisar si… |
|---|---|---|---|
| Servidor `http.server` y JS sin compilador | Cero dependencias; fácil de empaquetar | Sin componentes reutilizables declarativos | la interfaz crece mucho (pasar a un framework ligero) |
| Excel COM vía PowerShell | Fidelidad total al formato | Requiere Excel en el equipo; 30-60 s por generación | se necesita generar sin Excel (escritura directa del XML) |
| SQLite en un archivo | Respaldo trivial | Una sola usuaria a la vez | varias personas deben trabajar a la vez (servidor compartido) |
| Scripts JS globales por archivo | Separación clara sin compilador | Comparten estado global `E` | aparecen conflictos de nombres (pasar a módulos ES) |
| Dominio con consultas SQL directas | Simple | El dominio depende de `nucleo.db` | se quiera probar el dominio sin base (extraer repositorios) |

## 6. Verificación de la reorganización (15-12-2026)
- **Comportamiento:** `tests/prueba_integral.py` pasó 11 de 11 con la nueva estructura (año completo con Excel real, versiones, Syscolegios y hojas de soporte), y `tests/test_dominio.py` pasó 7 de 7. Esta última encontró y permitió corregir la lectura de listados `.csv` cuyo título no lleva separadores.
- **Referencias:** un análisis estático no encontró nombres sin definir ni accesos `alias.función` a funciones inexistentes en ningún módulo.
- **Aspecto idéntico:** la «huella» de estilos calculados de todos los elementos (color, fondo, tipografía, tamaños, espaciados, radios, sombras, rejillas) es la misma antes y después en 8 pantallas, a 1366 px y a 595 px. El CSS y el JS divididos son idénticos, byte a byte, al original concatenado.
- **Revisión de diseño en todas las pantallas:** un detector de elementos encimados, elementos que se salen de su contenedor y desbordes horizontales recorrió 10 pantallas y los 8 formularios de novedades en 5 anchos (1366, 1024, 820, 595 y 375 px). Encontró y se corrigieron:
  1. en el Cuadro, el botón «Copiar TOTAL…» encimado sobre la casilla de conciliación (nueva barra `.herramientas` que baja de renglón);
  2. en Histórico, la tabla de evolución desbordaba la página en celular;
  3. en Validación, las columnas eran estrechas y las palabras se partían por la mitad (la regla de corte de palabras quedó solo para nombres de archivo);
  4. en Comparación, encabezados demasiado largos (ahora en dos filas);
  5. en Períodos, el nombre del archivo partido (ahora «Excel V0», con el nombre completo al pasar el puntero).

  Resultado final: 0 problemas en los 5 anchos.
