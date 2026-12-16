# ADR-001: Importar el listado de Syscolegios cada mes y generar las hojas de soporte

**Estado:** Aceptada
**Fecha:** 15-12-2026
**Decisores:** Secretaría Académica, Colegio Las Margaritas IED (pidió las mejoras 1 y 3 y que toda diferencia quede como advertencia para corregirla)

## Contexto

Cada mes la secretaría hace tres cosas a mano:

1. Digita las novedades (ingresos, retiros, cambios, repitentes) mirando el sistema académico. De ahí salieron errores reales como «Noveno A» en lugar de 901.
2. Arma las hojas de soporte que pide el Instructivo (A108-A109): «Syscolegios conteo por curso», «género agrupado por grado» y «edad agrupado por grado». Hoy:
   - **Conteo** son fórmulas que copian el TOTAL del cuadro (`=Estadístico!K6`…). **No compara nada contra Syscolegios**: si el cuadro está mal, el soporte también.
   - **Género** y **Edad** se digitan a mano desde Syscolegios.
   - El encabezado es una **captura de pantalla pegada como imagen**, que se rehace cada mes con el mes nuevo.
3. Verifica a ojo que todo coincida con Syscolegios y SIMAT.

Syscolegios exporta el «LISTADO GENERAL DE ESTUDIANTES» con las columnas Curso, Doc, Apellidos, Nombres, Código, Edad y Género (así viene en la hoja «Reporte Syscolegios» del reporte de diciembre 2025). Esa sola fuente alcanza para:

- contar los estudiantes por curso, por género y por edad;
- detectar, comparando dos meses, quién ingresó, quién salió, quién cambió de curso y, en enero, quién repite el grado.

Restricciones:

- Sin conexión directa a Syscolegios (no hay API y la exportación «Formato Estadístico Matrículas» no funciona; decisión 1 de la sección 10 del diagnóstico).
- Los datos de menores no deben salir del equipo.
- El formato oficial F-COL-31 no se altera fuera de lo ya pedido.
- Toda diferencia se reporta como advertencia para corregirla (pedido expreso), nunca se «arregla» sola.

## Decisión

1. **Importar cada mes el archivo del listado de Syscolegios** (.xlsx o .xls; también se reconoce dentro de un F-COL-31 que traiga la hoja «Reporte Syscolegios»). Se guarda por período junto con una copia del archivo original para la trazabilidad.
2. **Conciliar automáticamente** el listado con el cuadro y con las novedades, y con el listado del mes anterior. Cada diferencia es una **advertencia** con hoja, celda, valor y corrección (reglas V27 a V31):
   - TOTAL por curso del cuadro ≠ estudiantes del curso en Syscolegios.
   - Estudiantes nuevos en Syscolegios sin ingreso registrado, o un ingreso registrado que no aparece en Syscolegios.
   - Estudiantes que ya no están en Syscolegios sin retiro o deserción registrados, o un retiro registrado de alguien que sigue en Syscolegios.
   - Cambios de curso detectados y no registrados, o registrados con otro destino.
   - En enero: repitentes detectados (mismo grado que en diciembre) no registrados.
   - Curso, nombre o código de una novedad distintos a los de Syscolegios.
3. **Sugerencias con un clic:** las novedades detectadas se muestran listas para registrar, con documento, código, curso y nombre ya llenos. La persona solo completa la fecha y el motivo. En enero, un botón calcula los matriculados iniciales a partir del listado.
4. **Generar las hojas de soporte desde el listado** dentro del mismo Excel, después de «Detalle novedades», como ya lo hace el colegio:
   - hojas «Conteo», «Genero» y «Edad»;
   - encabezado F-COL-31 **construido con celdas reales** (mismo texto, versión, código, logos y firmas), no una imagen;
   - en blanco y negro y en una página vertical cada una;
   - incluidas en el PDF definitivo en el orden del Instructivo: Estadístico, Detalle, Conteo, Género, Edad.

   Las cinco hojas oficiales del formato no cambian.

## Opciones consideradas

### Opción A: Importar el listado mensual y conciliar (elegida)
| Dimensión | Evaluación |
|---|---|
| Complejidad | Media: lectura del archivo, comparación por documento, tres hojas nuevas |
| Costo | Ninguno adicional; usa Excel y el equipo actual |
| Escalabilidad | Un colegio, unos 520 estudiantes al mes: holgado |
| Familiaridad | La secretaría ya descarga ese listado |

**Ventajas:** fuente única para cuadro, novedades y soportes; detecta los errores humanos antes de enviar; quita la digitación de Género y Edad y la captura de pantalla del encabezado.
**Desventajas:** depende de que el listado se descargue el día del corte. Si se descarga otro día, aparecen diferencias «legítimas», que se muestran como advertencias con la fecha de generación del listado.

### Opción B: Conexión directa a Syscolegios (API o automatizar el navegador)
| Dimensión | Evaluación |
|---|---|
| Complejidad | Alta |
| Costo | Credenciales en la herramienta, mantenimiento ante cambios de la plataforma |
| Escalabilidad | Frágil |
| Familiaridad | Ninguna |

**Ventajas:** cero pasos manuales.
**Desventajas:** no hay API, guardar credenciales es un riesgo, se rompe con cualquier cambio de pantalla y puede violar los términos de uso. Descartada.

### Opción C: Soportes con fórmulas hacia el cuadro (como hoy)
**Ventajas:** trivial.
**Desventajas:** no es un soporte independiente: si el cuadro tiene un error, el soporte lo repite y nadie lo nota. Descartada.

### Sub-decisión: encabezado de las hojas de soporte
- *Imagen pegada (como hoy):* hay que regenerarla cada mes y quedaría pegada al portapapeles del usuario. Descartada.
- *Copiar la hoja Estadístico:* la hoja Edad necesita unas 19 columnas y el encabezado del Estadístico está pensado para 10. Descartada.
- **Construir el encabezado con celdas** (mismas fuentes, bordes y textos del Estadístico) **e insertar los logos del propio formato**: elegida.

## Análisis de compromisos

Lo central es la **confiabilidad frente al esfuerzo**. Al conciliar contra el listado, la herramienta pasa de «hacer lo que se le digita» a «avisar cuando lo digitado no coincide con la fuente». A cambio, el usuario debe cargar un archivo más por mes.

Las diferencias se tratan como **advertencias** y no como errores, porque hay casos legítimos: listado descargado antes del corte, matrícula aún no reflejada en Syscolegios o en SIMAT. Así se respeta el pedido del colegio de que nada se corrija solo y de que todo quede visible. Al enviar, si hay diferencias, la herramienta pide confirmación explícita.

## Consecuencias

- **Más fácil:**
  - Registrar las novedades del mes (vienen sugeridas).
  - Armar los soportes: cero digitación y cero capturas de pantalla.
  - Detectar errores de curso, documento o nombre antes de enviar.
- **Más difícil:**
  - El reporte depende de descargar el listado en la fecha de corte.
  - Hay tres hojas más que mantener en el formato del Excel generado.
- **A revisar:**
  - Si Syscolegios cambia los nombres de las columnas, se ajusta el lector, que hoy reconoce las columnas por su nombre.
  - Una conciliación análoga con el reporte de SIMAT (mejora 4).

## Acciones
1. [x] Tablas `listado` y `listado_estudiante` y lector del archivo (.xlsx, .xls y la hoja dentro de un F-COL-31).
2. [x] Conciliación V27–V31 y sugerencias, con el botón de matriculados de enero.
3. [x] Hojas Conteo, Género y Edad con encabezado F-COL-31 en celdas, logos, firmas e impresión en una página; incluidas en el PDF de cierre.
4. [x] Pestaña «Syscolegios» en cada período.
5. [x] Pruebas automáticas con el listado real de diciembre 2025.
6. [ ] Cargar el listado de enero 2026 descargado de Syscolegios (lo hace la secretaría).
