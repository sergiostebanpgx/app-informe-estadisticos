# ADR-002: Cómo incorporar enero 2026, enviado a revisión fuera de la aplicación

**Estado:** Aceptado e implementado (Informe Estadístico 1.0.1)
**Fecha:** 16-12-2026
**Decide:** Secretaría Académica (dueña del dato) y quien mantiene la herramienta

## Contexto

En la instalación nueva se importaron dos cuadros ya reportados:

- **Diciembre 2025**: aprobado. TOTAL 513, igual al archivo enviado; trae el listado de Syscolegios (hoja «Reporte Syscolegios»).
- **Enero 2026**: un **V1 hecho a mano** antes de existir la aplicación, **enviado y todavía sin aprobar**. TOTAL **523**.

Antes, en la versión anterior de la herramienta, enero 2026 se había trabajado en borrador y no llegó a enviarse:

| Fuente | TOTAL (K47) | Detalle |
|---|---|---|
| Borrador de la herramienta (V0 generado, no enviado) | **521** | C = 481, D = 0, F = 42 ingresos, G = 2 retiros, H = 0, J = 0; E = 7 repitentes (51 novedades) |
| Listado de Syscolegios de enero cargado en ese borrador | **520** vigentes | activos + no legalizados |
| V1 manual, en revisión (importado) | **523** | solo el cuadro |

Las tres cifras difieren en 2 a 3 estudiantes. Sin el archivo V1 no se puede saber en qué cursos.

### Por qué la importación actual no sirve para enero

«Importar un cuadro ya reportado» está pensado para meses **aprobados** que sirven de punto de partida (como diciembre 2025). Un período importado:
1. **Es de solo lectura y no tiene versiones**: «Registrar ajustes solicitados» solo funciona sobre períodos enviados o cerrados por la herramienta. Si la revisión del V1 pide cambios, no hay cómo registrar el V2, generar su Excel ni cerrarlo con PDF.
2. **Cuenta como cerrado**: ya permite crear febrero, que tomaría como matriculados (C) el 523 sin aprobar. Si el V2 cambia algún curso, febrero quedaría mal.
3. **No guarda las novedades** de «Detalle novedades»: los consolidados de diciembre 2026 (retiros, desertores, reprobados, Alianza y extranjeros) quedarían sin los movimientos de enero, sin aviso.
4. **No responde si el V1 cuadra**: solo avisa si el TOTAL escrito difiere de la fórmula; no compara el detalle con el cuadro ni con Syscolegios.

## Decisión (propuesta)

**Opción B: «Importar una versión enviada»**, que convierte el F-COL-31 enviado en un período normal de la herramienta, en estado **enviado** y con su número de versión:

1. Lee del archivo el cuadro (matriculados C por curso) y **las novedades de «Detalle novedades»**, y crea el período como si se hubiera trabajado en la herramienta.
2. Lo deja **enviado en la versión del archivo (V1)**, con ese mismo archivo como el Excel enviado (inmutable, en solo lectura).
3. Muestra un **informe de coherencia**: detalle frente a cuadro (como V07), cuadro frente a Syscolegios si se carga el listado de enero (V27) y las reglas del formato (V05–V22).
4. Desde ahí sigue el flujo normal:
   - **Aprobado** → «Aprobar y cerrar» genera el PDF y cierra enero.
   - **Piden ajustes** → «Registrar ajustes solicitados» abre el **V2 en borrador** con las novedades ya cargadas, se corrige, se genera con la herramienta y se envía.

La herramienta permite crear febrero cuando enero está enviado (regla de siempre: solo exige que no esté en borrador), pero conviene esperar a que enero esté aprobado: febrero toma como matriculados los totales de enero.

## Opciones consideradas

### Opción A: dejar enero importado (solo el cuadro)
| Dimensión | Evaluación |
|---|---|
| Complejidad | Ninguna |
| Si la revisión pide ajustes | **No hay cómo hacer el V2** en la herramienta |
| Febrero | Se puede crear ya, sobre cifras sin aprobar |
| Diciembre 2026 | Consolidados sin las novedades de enero |

**A favor:** cero cambios. **En contra:** trata como definitivo algo que no lo es; bloquea el flujo de ajustes.

### Opción B: importar como versión enviada, con su detalle (recomendada)
| Dimensión | Evaluación |
|---|---|
| Complejidad | Media: leer las tablas de «Detalle novedades» tolerando filas insertadas o tablas eliminadas, y crear el período en estado enviado con su versión |
| Si la revisión pide ajustes | V2 en borrador con las novedades del V1, por el flujo normal |
| Febrero | Se crea cuando enero esté aprobado (regla actual) |
| Diciembre 2026 | Consolidados completos |
| ¿Cuadra el V1? | Informe de coherencia curso por curso |

**A favor:** respeta lo enviado (el Excel del V1 queda tal cual), habilita aprobar, ajustar y cerrar, completa el histórico y responde la duda. Sirve para cualquier mes trabajado a mano.
**En contra:** funcionalidad nueva; un detalle hecho a mano con formato inconsistente (cursos o fechas escritos distinto) puede dejar filas para revisar, que el informe señalará.

### Opción C: retomar el borrador anterior de la herramienta (521, 51 novedades)
| Dimensión | Evaluación |
|---|---|
| Complejidad | Baja (los datos ya existen en la base anterior) |
| Fidelidad a lo enviado | **Baja**: la herramienta mostraría 521 y un V0, mientras lo enviado es el V1 con 523 |
| Si la revisión pide ajustes | Funciona, pero sobre otra base distinta de la enviada |

**A favor:** reutiliza trabajo hecho. **En contra:** rompe la trazabilidad: lo que está en revisión es el V1 manual.

## Análisis de compromisos

Lo que debe cumplirse es que la herramienta refleje lo que se envió y pueda seguir el proceso de revisión (aprobar, o ajustar y reenviar). A no permite ajustar; C reemplaza lo enviado por otro cálculo. B es la única que conserva el V1 tal como se envió y deja abierto el ciclo. Además, su informe de coherencia sirve para revisar el V1 **antes** de que la SED responda, y así anticipar ajustes. Reutilizar las 51 novedades del borrador anterior (C) sigue siendo útil para comparar: el informe puede mostrar qué ingresos o retiros están en uno y no en el otro.

## Consecuencias

- **Más fácil:** seguir la revisión de enero dentro de la herramienta; incorporar cualquier mes enviado a mano; cerrar diciembre 2026 con consolidados completos.
- **Más difícil:** la importación gana un segundo modo (aprobado o enviado) que hay que explicar con claridad en la pantalla.
- **Mientras tanto:** **no crear febrero 2026** en la instalación del colegio hasta que enero esté resuelto, porque tomaría como base el 523 sin aprobar.

## Acciones

1. [x] En «Importar un cuadro ya reportado», elegir si el archivo está **aprobado** (como hoy) o **enviado, en revisión**, y la versión (V1, tomada del nombre del archivo).
2. [x] Leer «Detalle novedades» (tablas del formato V3 por su título, tolerando filas insertadas o eliminadas) y crear las novedades del período.
3. [x] Crear el período en estado enviado con el archivo como versión enviada (snapshot, SHA-256, solo lectura), para que funcionen «Aprobar y cerrar» y «Registrar ajustes solicitados».
4. [x] Informe de coherencia al importar: detalle frente a cuadro, cuadro frente a Syscolegios (si se adjunta el listado) y reglas del formato. (La comparación con el borrador de la versión anterior no se incluyó: esa base no está en el equipo del colegio.)
5. [x] Permitir quitar un período importado sin movimientos posteriores (hoy solo se eliminan borradores), para reemplazar el enero importado.
6. [ ] En el equipo del colegio: quitar el enero importado, importarlo como «enviado V1», cargar el listado de Syscolegios de enero y revisar el informe.
