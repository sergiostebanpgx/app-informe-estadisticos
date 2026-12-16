# Formato F-COL-31 – Informe estadístico de matrículas
## Colegio Las Margaritas IED · Diagnóstico (Fase 1), mapeo (Fase 2), propuesta tecnológica (Fase 3) y diseño funcional (Fase 4)

Archivo analizado: `F-COL-31_FORMATO_ESTADISTICO_MATRICULAS_COLEGIOS_V3_REVISADO.xlsx` (versión V.3 – 30/06/2025).
El archivo original **no se modificó**: el análisis se hizo leyendo las celdas, los comentarios y el XML interno (OOXML) de una copia.

Convención usada en este documento:
- **[Dato del archivo]**: está escrito en una instrucción, comentario o fórmula del libro.
- **[Inferido – confirmar]**: se deduce de la estructura, pero el archivo no lo dice expresamente. Se lista en la sección 9 para que lo confirme la oficina central o la secretaría.

---

## FASE 1. DIAGNÓSTICO

### 1.1 Hojas del libro

| # | Hoja | Estado | Función |
|---|------|--------|---------|
| 1 | **Estadístico** | Visible | Cuadro principal: 41 cursos × 9 columnas de movimiento y una columna TOTAL calculada. Encabezado con logos, código F-COL-31, versión, firmas de Rector(a) y Secretaría Académica. Paneles inmovilizados en C6 (filas 1-5 y columnas A-B fijas). |
| 2 | **Detalle novedades** | Visible | Relación estudiante por estudiante que respalda las cifras del cuadro. 11 tablas (5 de novedades del mes, 5 consolidados anuales y 1 de antiguos pendientes). Tiene listas desplegables en la columna Observación. |
| 3 | **Hoja1** | **Oculta** | Catálogos de las listas desplegables: A1:A13 motivos de retiro, A15:A20 motivos de ingreso. |
| 4 | **Instructivo** | Visible | Instrucciones oficiales campo por campo y "Observaciones generales" (soportes, PDF, envío, nombres de archivo). |
| 5 | **Control de cambios** | Visible | Historial de versiones del formato (V0 2019 → V3 2025) y firmas de elaboración, revisión y aprobación. |

### 1.2 Hoja «Estadístico»

**Encabezado**
- `D1` (combinada D1:H3), tres líneas: `COLEGIO XXXXX IED` / `INFORME ESTADÍSTICO MES DE XXXXX` / `FECHA (DD-MM-AAAA)`.
- `J1` = `V.3 -  30/06/2025`, `J2` = `Código: F-COL-31`, `J3` = `Página 1 de 1`.
- `B4`: nota que indica que el reporte **se genera desde Syscolegios** (Listados y Estudiantes / Listados en Excel / Formato Estadístico Matrículas) y que solo se debe revisar que coincida con el reporte del colegio.
- Dos imágenes: logo (B1) y "Escudo SED color" (I1).

**Cursos (B6:B46): 41 filas fijas.** Jd01–Jd04, Tr01–Tr04, 101–103, 201–203, … 1101–1103.
Instrucción: si el colegio no tiene un curso, **no se elimina la fila** y en Matriculados se escribe **0** (Instructivo A6, D10 y A108).

**Columnas de captura (C:J) y su significado según los comentarios e instrucciones:**

| Col | Encabezado | Significado (fuente) | ¿Entra al TOTAL? |
|---|---|---|---|
| C | Matriculados | "Iniciales o corte mes anterior" (comentario C5). Estudiantes que iniciaron el período (Instructivo D10). | Sí (+) |
| D | Antiguos pendientes por formalizar matrícula | Solo se reporta en **diciembre y enero** (Instructivo D11). | Sí (+) |
| E | Repitentes | Se reporta en enero o cuando ingresa un repitente nuevo. **No suma**: ya están en Matriculados o en Ingresos (comentario E5, Instructivo D12). | **No** |
| F | Ingresos | Estudiantes nuevos matriculados durante el mes. En enero incluye Jardín, Transición y Primero matriculados al final del año anterior (comentario F5, Instructivo D13). | Sí (+) |
| G | Retiros | Retirados durante el mes (comentario G5). | Sí (−) |
| H | Desertores | Deserción identificada durante el mes, después del debido proceso (comentario H5). | Sí (−) |
| I | Reprobados | **No suma** (ya están en matriculados o retirados). Mes de reporte: **conflicto** (ver 1.7). | **No** |
| J | Cambio grado / curso | Salida del curso en negativo (−1), entrada en positivo (+1). Ej.: de 101 a 102 → −1 en 101 y +1 en 102 (comentario J5, Instructivo D17). | Sí (±) |
| K | TOTAL | Fórmula. "No modificar esta fila" (Instructivo D18). | — |

**Fórmulas existentes**
- `K6:K46` → `=IFERROR(Cn+Dn+Fn-Gn-Hn+Jn,0)` (una por curso).
- `C47:J47` → `=SUM(C6:C46)` … `=SUM(J6:J46)` (totales por columna).
- `K47` → `=IFERROR(C47+D47+F47-G47-H47+J47,0)`.
- Formato numérico de C6:K47: entero sin decimales, centrado.

**Firmas:** `B53/H53` "Esta línea es para la firma", `B54/H54` "Escribir nombre en esta fila", `B55` "Rector(a)" (comentario: dejar rector o rectora), `H55` "Secretaria(o) Académica(o)" (comentario: dejar la forma que corresponda).

### 1.3 Hoja «Detalle novedades»

**Encabezado:** `E2` (combinada E2:F4) con el mismo texto de tres líneas de Estadístico!D1, pero **escrito a mano, no vinculado** por fórmula. `H2` = `=Estadístico!J1` (versión). `H3` código, `H4` "Página 1 de 1". Comentario en `G2` sobre el logo de Barbacoas (no aplica a Las Margaritas).

**Columnas de todas las tablas:** A Consecutivo · B Fecha (DD-MM-AAAA) · C Código · D Curso ("organizar por este campo") · E Apellidos y nombres ("primero apellidos, luego nombres") · F No. DI · G Observación · H Observación (segunda columna, texto libre con mayúscula inicial).

Reglas generales del detalle (comentario A6, comentarios "Adicionar el número de filas…", Instructivo A21 y A108):
- Se usa solo el cuadro de la novedad que corresponda.
- Se agregan las filas necesarias.
- **El detalle debe coincidir con las cantidades del cuadro estadístico.**
- Orden: por curso (Jd01, Jd02 … 1101) y, dentro de cada curso, alfabético por apellidos, sin importar la fecha.
- Si no hubo novedades en el mes, solo se envía el cuadro estadístico.

| # | Tabla (título en col. A) | Fila de título / encabezado / filas de datos | Observación (G/H) | Se relaciona con |
|---|---|---|---|---|
| 1 | Novedades ingresos | 8 / 10 / 11-13 | **Lista**: Hoja1!A15:A20 (Asignación SED, Derecho de Petición, Gestión del colegio. Aprobado por SED, Reintegro, Tutela, Unificación hermanos). H: detalle; si es unificación, nombre del hermano matriculado. Tutela/derecho de petición → adjuntar soporte. | Estadístico col. F |
| 2 | Novedades retiros | 15 / 17 / 18-20 | **Lista**: Hoja1!A1:A13 (13 motivos). H: nombre del colegio, ciudad, localidad o país. Motivos deben coincidir con F-COL-79; "Otro" debe coincidir con SIMPADE. | Estadístico col. G |
| 3 | Novedades desertores | 22 / 24 / 25-27 | "Aclarar motivo". Adjuntar acta de deserción firmada. | Estadístico col. H |
| 4 | Novedades cambio grado / curso | 29 / 31 / 32-34 | "Aclarar de cuál curso sale y a cuál ingresa". Promoción anticipada: "Promoción anticipada aprobada por Consejo xxxx" + soportes. | Estadístico col. J |
| 5 | Novedades estudiantes repitentes | 37 / 39 / 40-42 | "Aclarar si es nuevo". | Estadístico col. E |
| 6 | Consolidado desertores año **XXX** | 44 / 46 / 47-49 | — | Acumulado anual de col. H |
| 7 | Consolidado reprobados año **XXX** | 51 / 53 / 54-56 | Doble repitencia, extraedad, etc. Si se retiró entre nov. y dic., fecha de retiro. | Col. I (noviembre) |
| 8 | Consolidado retiros año **XXX** | 59 / 61 / 62-64 | **Lista**: Hoja1!A1:A13. Motivo según formato de retiro. | Acumulado anual de col. G |
| 9 | Consolidado traslados colegios Alianza año **XXX** | 66 / 68 / 69-71 | Colegio de Alianza de origen o destino. | Subconjunto de ingresos y retiros del año |
| 10 | Consolidado estudiantes extranjeros durante el año **XXXX** | 73 / 75 / 76-78 | Nacionalidad y estado "Activo" o "Retirado". | Matriculados, ingresos y retiros |
| 11 | Novedades estudiantes antiguos pendientes por formalizar matrícula | 80 / 82 / **83 (una sola fila)** | Observación libre. Fecha = corte de enero (31-01-202X). Solo dic. y ene. | Estadístico col. D |

Firmas: `B87/F87`, `B88/F88` "Escribir nombre en esta fila", `B89` "Rector (a)", `F89` "Secretaria Académica".
Pie de página de impresión: `Página &P de` (incompleto, ver 1.7).

### 1.4 Hoja «Hoja1» (oculta)
- `A1:A13` motivos de retiro: Cambio de establecimiento educativo, Cambio de ciudad, Cambio de localidad, Cambio de país, Problemas de convivencia escolar, Bajo desempeño académico, Extra edad, Problemas de salud, Presenta necesidades educativas especiales, Falta de apoyo con movilidad escolar, Establecimiento educativo ubicado en zonas inseguras, Fallecimiento, Otro.
- `A15:A20` motivos de ingreso: Asignación SED, Derecho de Petición, Gestión del colegio. Aprobado por SED, Reintegro, Tutela, Unficación hermanos (sic).
- `B1`, `B15` contienen fórmulas `__xludf.DUMMYFUNCTION(...)` (restos de Google Sheets) que solo concatenan los textos; `B3` y `B19` son copias en texto. No afectan el reporte.

### 1.5 Hoja «Instructivo»
Describe cada campo de Estadístico (filas 6-20) y de Detalle novedades (filas 21-105), y en `A107:A110` las **observaciones generales**, de las cuales se derivan reglas operativas:
- Soportes obligatorios del paquete mensual: SIMAT (conteo por cursos, con fecha de generación), Syscolegios módulo #10 (conteo por curso), #14 (edad y género por grado). Mismo encabezado F-COL-31.
- Si SIMAT ≠ Syscolegios ≠ Excel, se soporta con correos a la SED.
- **Oferta (colegios Bogotá):** si el total del mes queda por debajo de la oferta, adjuntar correos a Cobertura. Mantener **5 o 10 estudiantes por encima de la oferta**, según el colegio (excepto noviembre y diciembre).
- Todo se firma y se presenta en **orientación vertical**; PDF único en este orden: Estadístico, Detalle, Syscolegios conteo por cursos, Syscolegios género, Syscolegios edad, SIMAT.
- Envío por correo **dentro de los 5 primeros días de cada mes**.
- Correcciones: se reenvía todo el paquete con nueva versión.
- **Nombre de archivo:** mayúscula sostenida, sin espacios, tildes ni caracteres especiales: `AAAAMMDD_ESTADISTICO_MES_MARGARITAS_V0`; cada corrección incrementa la versión (V1, V2…).
- Al final del año se envía el Excel con los estadísticos de todo el año y el avance de matrículas del año siguiente.

### 1.6 Hoja «Control de cambios»
- `B2` = `=Estadístico!J2` (código) y **`E2` = `=Estadístico!D1`** (nombre del documento).
- Versiones: V0 31-07-2019, V1 27-03-2020, V2 11-04-2024, V3 30-06-2025 (con instrucción de generar desde la plataforma, nombres de cursos SED, columna de antiguos pendientes, formato de fecha y firmas).
- Firmas de elaboró, revisó y aprobó. **No se diligencia mensualmente.**

### 1.7 Inconsistencias, duplicidades y riesgos encontrados

**A. Datos de ejemplo que quedaron en la plantilla (riesgo alto)**
1. `Estadístico!C39 = 20` y `G39 = 3` (curso 902): el TOTAL del libro "vacío" ya da 17.
2. `Detalle novedades!G11 = "Asignación SED"`, `G18:G20` con motivos de retiro: observaciones sin estudiante.
   → La herramienta debe partir de una plantilla con estas celdas limpias (sin tocar formato) y la validación debe alertar si aparecen valores sin estudiante asociado.

**B. Contradicciones entre instrucciones**
3. **Reprobados:** el comentario de `Estadístico!I5` dice "Solo se reporta en **diciembre**"; el Instructivo `D16` dice que se presenta en **noviembre**, y `D82` confirma "quedó registrada en noviembre".
4. Detalle `G31`: el ejemplo "Sale de **0A** e ingresa a **0B**" usa la nomenclatura antigua; desde V3 los cursos se llaman Jd01, Tr01, 101….
5. Firmas con textos diferentes: Estadístico "Rector(a)" y "Secretaria(o) Académica(o)"; Detalle "Rector (a)" y "Secretaria Académica".
6. Ejemplo de nombre de archivo `20250331_ESTADISTICO_ENERO_…`: la fecha (31 de marzo) no corresponde al mes (enero).
7. Lista de ingresos (Hoja1!A15:A20) incluye **"Reintegro"**, pero el Instructivo `D31` no la menciona.

**C. Instructivo dañado (no afecta el cálculo, sí la lectura)**
8. La numeración de la columna A usa `__xludf.DUMMYFUNCTION` (el archivo pasó por Google Sheets): saltos y referencias cruzadas.
9. La sección "Novedades estudiantes repitentes" aparece **dos veces** (filas 53 y 67), sobran "No. DI / Observación" en filas 74-75 y **no hay** instrucción para "Consolidado desertores".

**D. Riesgos de cálculo y relación**
10. `IFERROR(…,0)` en la columna K **oculta errores**: si alguien escribe texto en una celda numérica, el total del curso aparece en 0 sin aviso.
11. El encabezado de Detalle (`E2`) **no está vinculado** a Estadístico (`D1`). Se puede reportar un mes en una hoja y otro mes en la otra.
12. `Control de cambios!E2 = Estadístico!D1`: al diligenciar el encabezado, el "Nombre del documento" del control de cambios muestra el colegio y el mes. Es comportamiento del formato oficial. Se conserva, pero se debe saber.
13. Las listas desplegables solo cubren 3 filas de ingresos (G11:G13), retiros (G18:G20) y consolidado de retiros (G62:G64). Si se agregan filas, la lista debe extenderse a las nuevas filas.
14. La tabla de antiguos pendientes tiene **una sola fila** de datos.
15. `Detalle novedades` tiene pie "Página &P de" **sin el total de páginas** (&N), y `H4` dice "Página 1 de 1" fijo aunque el detalle tenga varias páginas (el Instructivo fila 24 pide poner el número real de páginas).
16. **Fechas:** `B11` y `B18` usan el formato de fecha corta de Windows (numFmt 14), que en un equipo en español de Colombia muestra `dd/mm/aaaa` (con barras), no `DD-MM-AAAA`. Las demás celdas Fecha están en formato General.
17. **No. DI** (`F`) tiene formato numérico con separador de miles: un documento 1023456789 se vería `1.023.456.789`, y los documentos alfanuméricos (PEP, pasaporte de extranjeros) son texto.
18. `workbook.xml` tiene `fileRecoveryPr repairLoad="1"`: en algún momento Excel reparó el archivo. Además, el libro contiene partes de Google Sheets (`metadata`, `commentsmeta`).

**E. Hallazgo técnico decisivo para la solución**
19. Al abrir el archivo con la librería más común de Python para Excel (openpyxl), esta advierte: *"Data Validation extension is not supported and will be removed"* y *"Cannot parse header or footer so it will be ignored"*. Es decir, **si la herramienta guardara el archivo con esa librería, se perderían las listas desplegables de Detalle novedades y los encabezados/pies de impresión.** Por eso la generación del Excel no puede hacerse con ella; ver la Fase 3.

### 1.8 Cómo se relacionan los datos entre hojas

```
                 Detalle novedades (estudiante por estudiante)
  Ingresos ───────────── cuenta por curso ──────────► Estadístico F
  Retiros  ───────────── cuenta por curso ──────────► Estadístico G
  Desertores ─────────── cuenta por curso ──────────► Estadístico H
  Cambio grado/curso ─── −1 origen / +1 destino ────► Estadístico J   (Σ J = 0)
  Repitentes ─────────── cuenta por curso ──────────► Estadístico E   (no suma)
  Antiguos pendientes ── cuenta por curso ──────────► Estadístico D   (dic. y ene.)
  Consolidado reprobados ─ cuenta por curso ────────► Estadístico I   (noviembre)

  Estadístico K (mes anterior) ─────────────────────► Estadístico C (mes actual)   "corte mes anterior"
  Σ G de los meses del año ─────────────────────────► Consolidado retiros año
  Σ H de los meses del año ─────────────────────────► Consolidado desertores año
  Estadístico J1 ── fórmula ──► Detalle H2
  Estadístico J2, D1 ── fórmula ──► Control de cambios B2, E2
  Estadístico D1 ══ debe ser igual (manual) ══ Detalle E2
  Hoja1 A1:A13 / A15:A20 ── listas ──► Detalle G (retiros / ingresos)
```

### 1.9 Qué cambia cada mes y qué se mantiene

| Frecuencia | Información |
|---|---|
| **Nunca (formato oficial)** | Estructura, estilos, logos, cursos B6:B46, fórmulas, J1/J2, Instructivo, Control de cambios, Hoja1. |
| **Una vez (configuración del colegio)** | Nombre "COLEGIO LAS MARGARITAS IED", nombre y cargo del Rector(a), nombre y cargo de Secretaría Académica, oferta y margen (5 o 10). |
| **Una vez al año** | Año de los títulos de consolidados (XXX / XXXX). |
| **Cada mes** | Mes y fecha de corte del encabezado (en las dos hojas), columnas C a J, tablas de novedades, número de páginas, versión del archivo. |
| **Acumulativo en el año** | Consolidados de desertores, retiros, traslados Alianza, extranjeros y reprobados. |

---

## FASE 2. MATRIZ DE CAMPOS

Leyenda de diligenciamiento: **M** manual · **A** automático (lo calcula la herramienta) · **C** configuración (una vez) · **F** fórmula del formato (no se escribe, solo se verifica) · **N** no se toca.

### 2.1 Estadístico

| Hoja | Celda / rango | Campo | Información requerida | Tipo | Origen | Regla de validación | Dependencias | Dilig. |
|---|---|---|---|---|---|---|---|---|
| Estadístico | D1 línea 1 | Colegio | Reemplazar `XXXXX` → `LAS MARGARITAS` | Texto | Configuración | Sin `XXX` | Control de cambios!E2; igual a Detalle!E2 | C |
| Estadístico | D1 línea 2 | Mes | Reemplazar `XXXXX` por el mes del corte (ENERO…DICIEMBRE) | Texto | Período | Sin `XXX`; mes = período | Detalle!E2 | A |
| Estadístico | D1 línea 3 | Fecha | Fecha de corte de fin de mes en `DD-MM-AAAA` | Fecha como texto | Período (último día del mes) | Formato DD-MM-AAAA; pertenece al mes | Detalle!E2 | A (editable) |
| Estadístico | J1, J2 | Versión, código | Se conservan | Texto | Formato | Sin cambios | Detalle!H2, Control!B2 | N |
| Estadístico | J3 | Página | "Página 1 de 1" | Texto | Formato | Sin cambios | — | N |
| Estadístico | B6:B46 | Curso | 41 cursos fijos | Texto | Formato | No eliminar ni reordenar | Detalle col. D | N |
| Estadístico | C6:C46 | Matriculados | Iniciales o corte del mes anterior | Entero ≥ 0 | K del mes anterior en el histórico; primer mes: manual | Obligatorio (0 si no existe el curso); = K(mes ant.) [Inferido] | K | A (editable con justificación) |
| Estadístico | D6:D46 | Antiguos pendientes | Pendientes por formalizar | Entero ≥ 0 | Tabla 11 del Detalle | Solo dic./ene. (alerta otros meses); = conteo tabla 11 | K, Detalle tabla 11 | A |
| Estadístico | E6:E46 | Repitentes | Repitentes del curso | Entero ≥ 0 | Tabla 5 | ≤ C + F; = conteo tabla 5; no suma | Detalle tabla 5 | A |
| Estadístico | F6:F46 | Ingresos | Nuevos del mes | Entero ≥ 0 | Tabla 1 | = conteo tabla 1 por curso | K, tabla 1 | A |
| Estadístico | G6:G46 | Retiros | Retirados del mes | Entero ≥ 0 | Tabla 2 | = conteo tabla 2 | K, tabla 2, tabla 8 | A |
| Estadístico | H6:H46 | Desertores | Deserción del mes | Entero ≥ 0 | Tabla 3 | = conteo tabla 3 | K, tabla 3, tabla 6 | A |
| Estadístico | I6:I46 | Reprobados | Reprobaron el año | Entero ≥ 0 | Tabla 7 | Solo en el mes definido (nov./dic., ver 9); ≤ matriculados; no suma | Tabla 7 | A |
| Estadístico | J6:J46 | Cambio grado/curso | +n entradas, −n salidas | Entero con signo | Tabla 4 (origen −1, destino +1) | Σ J6:J46 = 0 [Inferido] | K, tabla 4 | A |
| Estadístico | K6:K46 | TOTAL curso | `IFERROR(C+D+F−G−H+J,0)` | Fórmula | Formato | Fórmula intacta; resultado ≥ 0 | C, D, F, G, H, J | F |
| Estadístico | C47:J47 | Totales | `SUM(col6:col46)` | Fórmula | Formato | Fórmula intacta | Columnas | F |
| Estadístico | K47 | TOTAL general | `IFERROR(C47+D47+F47−G47−H47+J47,0)` | Fórmula | Formato | = Σ K6:K46; ≥ oferta + margen (excepto nov./dic.) | Fila 47 | F |
| Estadístico | B54 / H54 | Nombres de firmantes | Reemplazar "Escribir nombre en esta fila" | Texto | Configuración | No debe quedar el texto guía | — | C |
| Estadístico | B55 / H55 | Cargo | "Rector" o "Rectora"; "Secretaria Académica" o "Secretario Académico" | Texto | Configuración | No debe quedar "(a)" / "(o)" | — | C |

### 2.2 Detalle novedades

| Hoja | Celda / rango | Campo | Información requerida | Tipo | Origen | Regla de validación | Dependencias | Dilig. |
|---|---|---|---|---|---|---|---|---|
| Detalle | E2 | Encabezado | Mismas 3 líneas que Estadístico!D1 | Texto | Se copia de D1 | Idéntico a Estadístico!D1 | Estadístico!D1 | A |
| Detalle | H2 | Versión | `=Estadístico!J1` | Fórmula | Formato | Fórmula intacta | Estadístico!J1 | F |
| Detalle | H4 | Página | "Página 1 de N" con N real | Texto | Conteo de páginas de impresión | N = páginas reales del detalle | Filas agregadas | A |
| Detalle | A44, A51, A59, A66 | Año en títulos | Reemplazar `XXX` por el año | Texto | Período | Sin `XXX` | — | A |
| Detalle | A73 | Año extranjeros | Reemplazar `XXXX` por el año | Texto | Período | Sin `XXXX` | — | A |
| Detalle | Tablas 1-11, col. A | Consecutivo | 1, 2, 3… | Entero | Generado | Continuo, sin saltos | Nº de filas | A |
| Detalle | col. B | Fecha | Fecha de la novedad (ver 9) en `DD-MM-AAAA` | Fecha | Captura | Dentro del mes (tablas 1-5); dentro del año (consolidados); tabla 11 = corte de enero | — | M |
| Detalle | col. C | Código | Código del estudiante | Texto | Captura / Syscolegios | Obligatorio | — | M |
| Detalle | col. D | Curso | Curso SED (ej. 101) | Texto | Captura (lista de 41) | Debe existir en B6:B46; orden por curso | Estadístico fila del curso | M |
| Detalle | col. E | Apellidos y nombres | "APELLIDOS NOMBRES" | Texto | Captura | Obligatorio; orden alfabético dentro del curso | — | M |
| Detalle | col. F | No. DI | Documento de identidad | Texto | Captura | Obligatorio; sin duplicados en la misma tabla | — | M |
| Detalle | Tabla 1 G | Observación ingreso | Valor de Hoja1!A15:A20 | Lista | Captura | Debe pertenecer a la lista | Hoja1 | M |
| Detalle | Tabla 2 y 8 G | Motivo retiro | Valor de Hoja1!A1:A13 | Lista | Captura | Debe pertenecer a la lista; coherente con F-COL-79 | Hoja1 | M |
| Detalle | Tabla 3 G | Motivo deserción | Texto | Texto | Captura | Obligatorio | — | M |
| Detalle | Tabla 4 G | Cambio | "Sale de X e ingresa a Y" | Texto | Generado de origen/destino | Origen y destino válidos y distintos | Estadístico J | A |
| Detalle | Tabla 5 G | Repitente | Si es nuevo u otra novedad | Texto | Captura | — | Estadístico E | M |
| Detalle | Tabla 6 | Consolidado desertores | Todos los desertores del año | Filas | Histórico (tabla 3 de cada mes) | = Σ H del año | Histórico | A |
| Detalle | Tabla 7 | Consolidado reprobados | Reprobados del año; fecha de retiro si se retiró en nov.-dic. | Filas | Captura (noviembre) | Conteo por curso = I | Estadístico I | M/A |
| Detalle | Tabla 8 | Consolidado retiros | Todos los retiros del año | Filas | Histórico (tabla 2) | = Σ G del año | Histórico | A |
| Detalle | Tabla 9 | Traslados Alianza | Ingresos/retiros desde o hacia colegios Alianza | Filas | Marcar en ingreso/retiro | Cada fila existe como ingreso o retiro del año | Tablas 1 y 2 | A |
| Detalle | Tabla 10 | Extranjeros | Nacionalidad y Activo/Retirado | Filas | Marcar nacionalidad en el estudiante | Estado coherente con retiros | Tablas 1, 2 | A |
| Detalle | Tabla 11 | Antiguos pendientes | Estudiantes antiguos sin formalizar | Filas | Captura / Syscolegios | Conteo por curso = D | Estadístico D | M |
| Detalle | B88 / F88, B89 / F89 | Firmas | Nombre y cargo | Texto | Configuración | Sin texto guía | — | C |

### 2.3 Otras hojas

| Hoja | Celda | Campo | Dilig. |
|---|---|---|---|
| Hoja1 | A1:A20 | Catálogos de listas | N (la herramienta las lee para sus propias listas) |
| Instructivo | Todo | Instrucciones | N |
| Control de cambios | B2, E2 | Fórmulas hacia Estadístico | F |
| Control de cambios | Resto | Historial del formato | N |

### 2.4 Inventario completo de `XXX` y textos guía

| Hoja | Celda | Texto | Reemplazo |
|---|---|---|---|
| Estadístico | D1 | `COLEGIO XXXXX IED` | `COLEGIO LAS MARGARITAS IED` |
| Estadístico | D1 | `MES DE XXXXX` | `MES DE ENERO` (según período) |
| Estadístico | D1 | `FECHA (DD-MM-AAAA)` | `FECHA 31-01-2026` (ver 9) |
| Detalle | E2 | (los mismos tres) | Igual que D1 |
| Detalle | A44 | `Consolidado desertores año XXX:` | Año |
| Detalle | A51 | `Consolidado reprobados año XXX:` | Año |
| Detalle | A59 | `Consolidado retiros año XXX:` | Año |
| Detalle | A66 | `Consolidado traslados colegios Alianza año XXX:` | Año |
| Detalle | A73 | `Consolidado estudiantes extranjeros durante el año XXXX` | Año |
| Estadístico | B54, H54 | `Escribir nombre en esta fila` | Nombres de firmantes |
| Detalle | B88, F88 | `Escribir nombre en esta fila` | Nombres de firmantes |
| Estadístico / Detalle | B55, H55, B89, F89 | `Rector(a)`, `Secretaria(o) Académica(o)` | Cargo exacto |
| Detalle | H4 | `Página 1 de 1` | Número real de páginas |
| Instructivo | D52 | `Consejo xxxx` | Es una guía del instructivo, **no se reemplaza** |

### 2.5 Reglas de validación (catálogo)

| Código | Regla | Fuente | Severidad |
|---|---|---|---|
| V01 | K de cada curso = C + D + F − G − H + J | Fórmula K6:K46 | Error |
| V02 | Totales de fila 47 = suma de su columna; K47 = Σ K6:K46 | Fórmulas fila 47 | Error |
| V03 | Fórmulas de K6:K47, C47:J47, Detalle!H2 y Control!B2/E2 presentes y sin alterar | Instructivo D18 | Error |
| V04 | C6:J46 numéricos enteros (sin texto, que IFERROR ocultaría) | Riesgo 1.7-10 | Error |
| V05 | C, D, E, F, G, H, I ≥ 0; K ≥ 0 | Naturaleza de conteos | Error |
| V06 | Matriculados (C) diligenciado en los 41 cursos (0 si no existe) | Instructivo A108 | Error |
| V07 | Conteo de cada tabla del Detalle por curso = columna del Estadístico (F, G, H, E, D, I, J) | Instructivo A21, D32, D39, D46 | Error |
| V08 | Σ J6:J46 = 0 | Instructivo D17 [Inferido] | Error |
| V09 | E ≤ C + F por curso | Instructivo D12 | Error |
| V10 | C(mes) = K(mes anterior) por curso | Comentario C5 [Inferido] | Advertencia (pide justificación) |
| V11 | D solo en diciembre y enero; I solo en el mes de reprobados | Instructivo D11, D16 | Advertencia |
| V12 | Sin `XXX`, "Escribir nombre…", "(a)", "(o)" pendientes | Instructivo D8, D19, D20, D76 | Error |
| V13 | Detalle!E2 = Estadístico!D1 | Riesgo 1.7-11 | Error |
| V14 | Fecha de corte = último día del mes del período, formato DD-MM-AAAA | Instructivo D9 | Error |
| V15 | Fechas del detalle dentro del mes (tablas 1-5) | Instructivo D26 | Advertencia |
| V16 | Curso del detalle existe en los 41 cursos | Instructivo D28 | Error |
| V17 | Código, nombre, DI y observación obligatorios en cada fila del detalle | Instructivo D27-D31 | Error |
| V18 | Observación de ingresos/retiros pertenece a la lista de Hoja1 | Listas desplegables | Error |
| V19 | Detalle ordenado por curso y apellidos | Instructivo A108, D28 | Automático (la herramienta ordena) |
| V20 | DI no repetido dentro de una misma tabla del mes | Integridad | Error |
| V21 | Consolidados anuales = acumulado del histórico | Instructivo D83, D90 | Error |
| V22 | K47 ≥ oferta + margen (excepto nov./dic.) | Instructivo A108 | Advertencia (adjuntar correos) |
| V23 | Total por curso = SIMAT y Syscolegios (si se registran) | Instructivo A108 | Advertencia |
| V24 | Formato visual idéntico al original (estilos, combinadas, anchos, altos, listas, comentarios, impresión, imágenes) | Requisito 5 | Error bloqueante de generación |

---

## FASE 3. PROPUESTA TECNOLÓGICA

### 3.1 Alternativas

| Criterio | A. Aplicación de escritorio Windows (.exe) | B. Aplicación web local (navegador + servidor en el PC) | C. Aplicación web alojada (internet) |
|---|---|---|---|
| **Cómo funcionaría** | Programa instalado que muestra formularios, guarda en una base local (SQLite) y genera el Excel controlando Microsoft Excel. | Un servicio local abre la interfaz en el navegador (`http://localhost`); datos en SQLite; genera el Excel en el mismo PC. | Servidor en la nube con usuarios y contraseña; la base de datos y la generación del Excel ocurren en el servidor. |
| **Ventajas** | Sin internet; datos en el colegio; puede usar Excel instalado para máxima fidelidad y para exportar PDF. | Interfaz moderna y fácil (tablas, filtros, gráficas); sin internet; mismo motor de Excel que A. | Acceso desde cualquier equipo; respaldo centralizado; varios colegios. |
| **Desventajas** | Interfaces de escritorio nativas son más rígidas y costosas de hacer agradables. | Hay que iniciar un servicio (se resuelve con un acceso directo/ejecutable). | Costo mensual, dominio, seguridad, autenticación; datos personales de menores fuera del colegio (Ley 1581/2012); el servidor no tiene Excel → la generación debe hacerse manipulando el XML. |
| **Dificultad** | Media | Media | Alta |
| **Requisitos** | Windows 10/11 + Microsoft Excel (ya instalado: Excel 16). | Igual que A + navegador. | Hosting, base de datos, certificado SSL, gestión de usuarios y copias. |
| **Mantenimiento** | Bajo | Bajo | Alto (actualizaciones, seguridad, costos). |
| **Conservar formato original** | Excelente (Excel abre la plantilla, escribe y guarda). | Excelente (mismo motor). | Buena, con más riesgo: sin Excel hay que editar el XML a mano (insertar filas, mover combinadas, listas y comentarios). |
| **Históricos** | Sí (SQLite + archivos versionados). | Sí (igual). | Sí (centralizado). |
| **Riesgos** | Depende de Excel instalado; copias de seguridad del PC. | Igual que A; puerto local. | Fugas de datos, caídas de servicio, costo recurrente, dependencia de internet. |

**Motor de generación del Excel (decisión clave, válida para A y B):**
- **Descartado: openpyxl** u otras librerías que reescriben el archivo: comprobado que eliminan las listas desplegables y el encabezado/pie (hallazgo 1.7-19).
- **Elegido: automatización de Microsoft Excel (COM)** sobre una copia de la plantilla: Excel inserta filas igual que una persona (hereda bordes, estilos y extiende listas desplegables), recalcula las fórmulas oficiales, calcula el número real de páginas para "Página 1 de N" y puede exportar el PDF en vertical que exige el Instructivo.
- **Control de fidelidad automático:** después de generar, la herramienta compara el archivo resultante con la plantilla (estilos por celda, combinadas, anchos, altos, fórmulas, listas desplegables, comentarios, imágenes, configuración de impresión) y **bloquea la entrega** si encuentra cualquier diferencia que no sea un dato permitido.

### 3.2 Recomendación

**Alternativa A+B combinada: aplicación de escritorio para Windows con interfaz web local.**

- Se instala o copia una carpeta y se abre con un **acceso directo "Estadístico Margaritas"**; se abre una ventana del navegador con la aplicación. No requiere internet ni servidor.
- **Python** (backend y motor de Excel vía COM) + **SQLite** (histórico en un solo archivo, fácil de respaldar) + interfaz **HTML/JS** local.
- Empaquetable como `.exe` (PyInstaller) para que el personal no tenga que instalar Python.

Justificación:
1. **Fidelidad del formato:** usa el propio Excel para escribir sobre la plantilla oficial; es la única vía que garantiza el mismo resultado visual y las listas desplegables al agregar filas.
2. **Confiabilidad de los datos:** el usuario registra **novedades por estudiante** y la herramienta **calcula** las columnas D-J del cuadro. Así, el Detalle y el Estadístico coinciden por construcción, no por revisión manual.
3. **Bajo costo y mantenimiento:** sin hosting, sin licencias adicionales (Excel ya está), base de datos en un archivo.
4. **Privacidad:** los datos de menores (nombres, documentos) no salen del equipo del colegio.
5. **Funciona en los equipos Windows** de la secretaría.

---

## FASE 4. DISEÑO FUNCIONAL

### 4.1 Flujo del usuario

1. **Configuración inicial (una vez):** nombre del colegio, Rector/Rectora y nombre, Secretario/Secretaria Académica y nombre, oferta y margen, carpeta de salida. Se carga la plantilla oficial V3 (la herramienta guarda una copia protegida con su huella digital).
2. **Crear período** (ej. "Enero 2026"): la herramienta propone la fecha de corte (31-01-2026), **trae Matriculados = TOTAL del mes anterior cerrado** y deja el período en estado *Borrador*. No permite crear dos veces el mismo período.
3. **Registrar novedades** en pestañas: Ingresos · Retiros · Desertores · Cambios de curso · Repitentes · Antiguos pendientes · Reprobados. Formularios con listas (cursos, motivos de Hoja1), búsqueda del estudiante por DI en los registros anteriores, marcas "viene/va a colegio Alianza" y "extranjero (nacionalidad)".
4. **Cuadro estadístico en vivo:** réplica del cuadro con los 41 cursos; las columnas D-J se calculan solas; Matriculados es editable solo con justificación.
5. **Validar:** lista de errores y advertencias con *hoja · celda · valor encontrado · regla incumplida · qué corregir*, y un clic lleva al campo. Los errores bloquean la generación; las advertencias exigen confirmación con justificación.
6. **Generar:** copia la plantilla, escribe encabezados, cifras, tablas (insertando filas si hacen falta), consolidados anuales, firmas y años; recalcula; verifica fidelidad y fórmulas; guarda como `20260131_ESTADISTICO_ENERO_MARGARITAS_V0.xlsx` y, opcionalmente, el PDF vertical.
7. **Cerrar período:** queda inmutable. Si luego hay una corrección, se abre una **nueva versión (V1, V2…)**; la versión anterior y su archivo se conservan.
8. **Histórico y comparación:** lista de períodos, descarga de cualquier archivo generado, comparación mes contra mes por curso con variaciones, y vista anual (consolidados).

### 4.2 Modelo de datos (resumen)
- `periodo` (año, mes, fecha_corte, estado: borrador/validado/generado/cerrado, versión)
- `conteo_curso` (período, curso, matriculados, justificación_override, simat, syscolegios)
- `novedad` (período, tipo, fecha, código, curso, curso_destino, apellidos_nombres, DI, observación_lista, observación_detalle, alianza, nacionalidad)
- `reporte_generado` (período, versión, ruta, huella SHA-256, fecha, resultado de validaciones)
- `configuracion`, `auditoria` (quién cambió qué y cuándo)

### 4.3 Pruebas previstas (Fase 6)
Pruebas automáticas de cálculo y de cada regla V01-V24, prueba de fidelidad (plantilla vs. generado), apertura del resultado en Excel sin mensajes de reparación, y un caso completo de varios meses (enero-diciembre) con ingresos, retiros, cambios de curso, deserciones y consolidados.

---

## 9. Puntos que necesitan confirmación antes del desarrollo

1. **Origen de los datos:** la nota B4 dice que el reporte **se genera desde Syscolegios**. ¿El colegio descarga este Excel desde Syscolegios? Si es así, conviene que la herramienta **importe ese archivo** y lo valide/complete, en lugar de digitar todo. Se necesitaría un archivo de ejemplo exportado.
2. **Reprobados:** ¿se reportan en noviembre (Instructivo) o en diciembre (comentario de I5)?
3. **Cambio de curso:** en la columna "Curso" del detalle, ¿va el curso de origen o el de destino?
4. **Fecha del detalle:** ¿fecha de la novedad o fecha de corte? (el Instructivo dice "fecha del ingreso" en ingresos y "fecha de corte" en las demás tablas).
5. **Consolidados anuales:** ¿se incluyen en todos los meses (acumulado a la fecha) o solo en diciembre?
6. **Fechas:** ¿se escriben como texto `DD-MM-AAAA` (se ve igual en cualquier equipo) o como fecha de Excel con el formato actual de la celda (depende de la configuración regional)?
7. **Datos de ejemplo** de la plantilla (C39 = 20, G39 = 3, observaciones G11 y G18:G20): ¿se confirma que se limpian?
8. **Oferta** del colegio y margen (5 o 10 estudiantes).
9. ¿Se tiene el **cuadro del último mes reportado** para cargarlo como punto de partida del histórico?

---

## 10. Decisiones confirmadas por el colegio (14-12-2026)

| # | Pregunta | Decisión | Cómo se aplicó en la herramienta |
|---|---|---|---|
| 1 | ¿Se descarga el reporte desde Syscolegios? | **No**: esa opción no funciona y no se usa. | Captura de novedades en formularios, más la opción «Pegar filas desde Excel». |
| 2 | ¿Mes de los reprobados? | **Noviembre**. | Columna I solo en noviembre (regla V11, error en otros meses). En diciembre aparecen en el consolidado. |
| 3 | Curso en los cambios de curso | **Curso = origen**; el destino va en Observación. | Columna D = origen; G = «Sale de X e ingresa a Y»; J: −1 origen / +1 destino. |
| 4 | Fecha de las tablas del detalle | **Fecha de la novedad**. | Campo Fecha de cada registro, escrito como DD-MM-AAAA. |
| 5 | ¿Cuándo van los consolidados? | **Solo en diciembre**. | Las tablas 6 a 10 se llenan solo en el período de diciembre, con todo el año. |
| 6 | Datos de ejemplo de la plantilla | **Se limpian**. | Plantilla de trabajo sin C39, G39, G11 ni G18:G20, verificada contra el original (0 diferencias de formato). |
| 7 | Oferta | **520**, colchón **5**, máximo **525**. | V22: advertencia si el total es < 520 o < 525 (excepto noviembre y diciembre), o si es > 525. Configurable. |
| 8 | Punto de partida | Cuadro de **diciembre 2025** (`docs/202151219_ESTADISTICO_DICIEMBRE_MARGARITAS_V1.xlsx`). | Importado como período de solo lectura (C = 522, retiros = 9, TOTAL = 513). |

Decisión técnica pendiente de la sección 9, punto 6 (formato de las fechas): las fechas se escriben como **texto `DD-MM-AAAA`**, para que se vean igual en cualquier equipo, sin cambiar el formato de la celda.

## 11. Hallazgos en el reporte real de diciembre 2025

Se analizó el archivo enviado (sin modificarlo). Sirve de referencia de cómo se diligencia en la práctica:

**Prácticas del colegio que se adoptaron**
- El encabezado conserva los paréntesis: `FECHA (19-12-2025)`. La herramienta escribe `FECHA (DD-MM-AAAA)` con la fecha real.
- La fecha de corte de diciembre fue el 19-12 (fin del año escolar), no el 31. La herramienta permite cambiar la fecha de corte; si no es fin de mes, muestra una advertencia (V14), no un error.
- Nombres de firmantes y cargos: «Rectora» y «Secretario Académico».

**Errores que la herramienta habría detectado o evitado**
1. Retiro n.º 9: curso escrito como **«Noveno A»** (nomenclatura antigua) en lugar de **901** → regla V16.
2. Consolidado de extranjeros: **Código y Curso intercambiados** (Código 201, Curso 870) y **Observación vacía**, cuando el comentario G75 y el Instructivo piden nacionalidad y estado Activo/Retirado → la herramienta arma esta tabla automáticamente.
3. La estudiante reprobada en 901 que se retiró el 19-12-2025 no tiene la **fecha de retiro** en el consolidado de reprobados (Instructivo D82) → la herramienta la agrega sola.
4. Consolidado de reprobados sin observación (doble repitencia, extraedad…) → campo disponible en el formulario.
5. Nombre de archivo `202151219_…`: le falta un dígito a la fecha (debería ser `20251219`) → la herramienta arma el nombre automáticamente.
6. Nombres con espacios sobrantes al final → la herramienta los normaliza.

**Diferencias con el formato oficial**
- Se **eliminaron** las tablas del detalle sin novedades, la nota B4 y las hojas *Instructivo* y *Control de cambios*. Se **agregaron** hojas de soporte (Edad, Género, Conteo, Reporte Syscolegios).
- Por el requisito de conservar el formato, la herramienta **mantiene todas las hojas y tablas oficiales**: las tablas sin novedades quedan vacías, como en el formato. Los soportes de Syscolegios y SIMAT se adjuntan aparte, en el paquete PDF que define el Instructivo. Si la oficina central confirma que se deben quitar las tablas vacías o agregar las hojas de soporte, se puede habilitar como opción.

## 12. Hallazgos técnicos del desarrollo

- **Impresión del formato oficial:** sin área de impresión, Excel imprime la hoja Estadístico en 4 páginas y el Detalle en 8, y separa las columnas G-H del detalle en otra página. Para no modificar la configuración del .xlsx, la herramienta solo aplica **en memoria**, para el PDF y para contar páginas, el área del formato (A1:K55; detalle A:H hasta las firmas) ajustada al ancho vertical. El .xlsx se guarda con su configuración original (verificado por XML).
- **Inserción de filas:** al insertar debajo de una tabla de una sola fila (antiguos pendientes), Excel copia el formato de la fila inferior. La herramienta copia explícitamente la fila modelo (bordes, formato y lista desplegable). El verificador detectó este caso antes de corregirlo.
- **Redondeo de Excel:** al guardar, Excel ajusta los anchos de columna y los altos de fila a su cuadrícula de píxeles (por ejemplo, 1,27 → 1,22 caracteres). El verificador tolera hasta un píxel y no compara los altos automáticos (filas sin `customHeight`), que Excel recalcula al abrir el archivo.

## 13. Ajustes solicitados por el colegio al reporte generado (14-12-2026)

| Pedido | Cómo quedó |
|---|---|
| La nota amarilla del encabezado («*Este reporte se genera directamente desde Syscolegios…») no debe ir | Se borran el texto y el relleno de Estadístico B4:K4 y Detalle B5:G5, como en los reportes enviados por el colegio. |
| El formato no tiene colores | La plantilla traía colores: B4 y B5 en amarillo con letra magenta, D47 y los títulos A22, A29 y A37 del detalle en verde, y el texto de las firmas en gris azulado. El reporte se genera en blanco y negro; la verificación V25 bloquea la entrega si queda algún color. |
| La primera hoja debe quedar en una sola página con las firmas | Impresión guardada en el Excel: área A1:K55, vertical, ajustada a 1 × 1 página. La verificación V26 lo comprueba. |
| En el detalle no se ve la información completa | Las filas con datos ajustan el texto (columnas B a H) y su alto al contenido; el detalle se imprime ajustado al ancho de la hoja. |
| Si no hay novedades de un tipo, esa sección no debe ir | Solo se incluyen las tablas con información (comentario A6 del formato: «se utiliza solamente el cuadro correspondiente»). También se quitan las filas vacías sobrantes. Si no hubo ninguna novedad, el PDF lleva solo el cuadro estadístico (Instructivo A21). |
| El PDF solo se genera al cerrar; la revisión puede pedir ajustes | Flujo: **Borrador → Enviar a revisión (Excel congelado, sin PDF) → Ajustes = nueva versión V1, V2… → Aprobar y cerrar (se genera el PDF definitivo)**. Las versiones anteriores se conservan sin cambios. |

Estos cambios modifican, por pedido expreso del colegio, la configuración de impresión, los colores, el alto de las filas con datos y la presencia de las tablas vacías. El verificador de fidelidad sigue exigiendo todo lo demás idéntico al formato oficial: fuentes, bordes, celdas combinadas, anchos, fórmulas, comentarios, listas desplegables, logos y encabezado/pie.
