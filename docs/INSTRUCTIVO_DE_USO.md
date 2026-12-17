# Instructivo de uso – Estadístico de matrículas F-COL-31
### Colegio Las Margaritas IED · Secretaría Académica

Esta herramienta diligencia cada mes el formato oficial **F-COL-31 V3** sin cambiar su diseño. Usted registra las novedades de los estudiantes. La herramienta:

- calcula el cuadro;
- revisa que todo cuadre;
- genera el Excel (y el PDF) listo para firmar y enviar.

---

## 1. Requisitos e inicio

- Equipo con Windows 10 u 11 y **Microsoft Excel** instalado.
- **Instalación (una sola vez):** descargue `InformeEstadistico-instalador.exe` de la última versión en <https://github.com/sergiostebanpgx/app-informe-estadisticos/releases/latest> y ábralo. No pide permisos de administrador. Si Windows muestra «Windows protegió su PC», pulse **Más información → Ejecutar de todas formas** (el programa no tiene firma digital comercial).
  Si ya usaba la herramienta en una carpeta, el instalador le pide el archivo `datos\estadisticos.db` de esa carpeta para copiar sus datos y reportes. La carpeta anterior no se modifica.
- Para abrir la herramienta use el acceso **Informe Estadístico** del menú Inicio o del escritorio. Se abre en su propia ventana, como cualquier programa.
- **Versiones nuevas:** el programa revisa solo, en segundo plano, si hay una versión nueva: unos segundos después de abrirlo y cada 6 horas. Si la hay, la descarga sin interrumpirla. Cuando está lista aparecen un aviso y, en la barra lateral, **«Versión X lista para instalar»**. La instalación ocurre solo cuando usted la pide:
  - en **Acerca de ▸ Actualizaciones**, con **Actualizar y reiniciar**: el programa se cierra, se instala la versión nueva y se vuelve a abrir solo en unos segundos;
  - o la próxima vez que abra el programa, en la pregunta **«Hay una versión nueva»**: **Actualizar ahora** o **Ahora no**.

  En **Acerca de ▸ Actualizaciones** también puede ver la versión instalada, la más reciente, la fecha de la última comprobación y el progreso de la descarga, y buscar versiones con **Buscar actualizaciones**. Sus datos no cambian al actualizar. Sin internet el programa funciona igual y lo intenta más tarde. Si una versión nueva no llegara a abrir, el programa vuelve solo a la anterior y se lo informa.
- Para salir, cierre la ventana. Si genera un Excel, espere a que termine antes de cerrarla.
- Sus datos no salen del equipo: la revisión de actualizaciones solo consulta la página pública de versiones. Lo que se descarga se comprueba (firma digital y suma SHA-256) antes de instalarse.
- **Desinstalar:** Configuración de Windows ▸ Aplicaciones ▸ Aplicaciones instaladas ▸ Informe Estadístico ▸ Desinstalar (o Panel de control ▸ Programas). Se quitan el programa y sus accesos; **sus datos en `Documentos\Informe Estadistico` se conservan**. Si vuelve a instalarlo, los encuentra como los dejó.

Carpetas importantes (en **Documentos\Informe Estadistico**; hay un acceso «Carpeta de datos de Informe Estadístico» en el menú Inicio. En una copia sin instalar, dentro de la carpeta de la herramienta):

| Carpeta | Contenido |
|---|---|
| `reportes\AAAA\MM_MES\` | Los Excel y PDF generados, con el nombre oficial: `20260131_ESTADISTICO_ENERO_MARGARITAS_V0.xlsx` |
| `datos\estadisticos.db` | El histórico (todos los períodos y novedades). **Haga copia de seguridad de esta carpeta cada mes.** |
| `plantilla\` | Copia de trabajo del formato oficial. No la modifique. |

El formato oficial `F-COL-31_FORMATO_ESTADISTICO_MATRICULAS_COLEGIOS_V3_REVISADO.xlsx` nunca se modifica.

## 2. Configuración (una sola vez)

En **Configuración** escriba:

- nombre del colegio (`LAS MARGARITAS`) y nombre corto para el archivo (`MARGARITAS`);
- nombre y cargo del Rector(a): **Rector** o **Rectora**;
- nombre y cargo de Secretaría Académica: **Secretaria Académica** o **Secretario Académico**;
- oferta contractual (520), colchón (5) y máximo (525).

## 3. Punto de partida (una sola vez)

En **Períodos → Importar un reporte ya enviado**, seleccione el Excel de **diciembre 2025** ya enviado, *El reporte está: Aprobado*, mes *Diciembre* y año *2025*, y pulse *Importar reporte*. Queda de solo lectura y **pendiente de aprobar** («importado · por aprobar»). Revise el cuadro y, si es el cierre aprobado, pulse **Aprobar** (en la lista de períodos o dentro del mes): queda **cerrado y congelado** (ya no se puede eliminar ni cambiar) y su TOTAL son los matriculados del mes siguiente.

**Un mes que se envió sin la herramienta y todavía está en revisión** (por ejemplo, el V1 de enero 2026 hecho a mano): impórtelo con *El reporte está: Enviado, en revisión* y la versión enviada (V1). Si tiene el listado de Syscolegios de ese mes, adjúntelo en la misma pantalla. La herramienta:
- lee el cuadro y las novedades del «Detalle novedades» y deja el mes **enviado en esa versión**, con su Excel tal como se envió;
- muestra un **informe**: si el detalle cuadra con el cuadro curso por curso, si el cuadro coincide con Syscolegios y los errores o advertencias del formato (pestaña *Validación*);
- desde ahí sigue el proceso normal: **Aprobar** (en la lista de períodos o en *Generar y enviar*; genera el PDF y cierra el mes) o **Registrar ajustes solicitados** (abre el V2 con las novedades ya cargadas). El botón **Validar** de la lista abre directamente la pestaña *Validación*.

Si ya lo había importado como aprobado, quítelo con **Eliminar** en la lista de períodos y vuelva a importarlo como enviado. El mes siguiente no se puede crear hasta que este quede aprobado: sus totales aprobados son los matriculados del nuevo mes.

## 4. El trabajo de cada mes

### Paso 1 · Crear el período
En **Períodos → Nuevo período** elija el mes y pulse *Crear período*. La fecha de corte se propone como el último día del mes; se puede cambiar (por ejemplo, el 19-12 en diciembre).

> Para crear un mes, el mes anterior debe estar **cerrado**, porque sus totales son los matriculados del nuevo mes.

### Paso 2 · Matriculados (pestaña *Cuadro estadístico*)
- **Enero:** digite los matriculados iniciales del año por curso. Escriba **0** si el curso no existe; nunca deje casillas vacías. La columna de diciembre es solo referencia. El botón *Copiar TOTAL de diciembre* sirve como ayuda.
- **Febrero a diciembre:** los matriculados se toman solos del TOTAL del mes anterior. Si debe cambiar alguno, escriba el valor y **la justificación**.
- Pulse **Guardar matriculados**.

### Paso 2b · Listado de Syscolegios (pestaña *Syscolegios*)
En la fecha de corte, descargue de Syscolegios el **listado general de estudiantes** (columnas Curso, Doc, Apellidos, Nombres, Código, Edad y Género) y cárguelo en la pestaña **Syscolegios**. Se aceptan .xlsx, .xls y .csv. La herramienta:

- **Compara** el TOTAL de cada curso del cuadro con los estudiantes de Syscolegios y muestra la diferencia.
- **Sugiere las novedades del mes** comparando con el listado del mes anterior:
  - *ingresos:* estudiantes nuevos;
  - *salidas:* ya no aparecen;
  - *cambios de curso;*
  - *repitentes de enero:* siguen en el mismo grado.

  Los graduados de 11° no se cuentan como retiros. Marque los estudiantes y pulse **Registrar seleccionados**: quedan creados con documento, código, curso y nombre. Solo falta completar la fecha y el motivo en *Novedades*.
- **En enero**, el botón **Calcular matriculados desde Syscolegios** llena los matriculados iniciales para que cada curso coincida con el listado. Registre primero las novedades del mes.
- **Advierte cualquier diferencia:**
  - un ingreso registrado que no está en Syscolegios;
  - un retiro de alguien que sigue activo;
  - un curso, nombre o código distinto;
  - estudiantes sin género o sin edad.

  Corríjalas hasta que la pestaña muestre «todo coincide». Al enviar, si quedan diferencias, la herramienta pide confirmación.
- **Genera las hojas de soporte** «Conteo» (por curso), «Genero» y «Edad» (por grado) dentro del mismo Excel, con el encabezado del F-COL-31 y las firmas. Van en el PDF en el orden del Instructivo. Ya no hay que digitarlas ni pegar la captura del encabezado.

> Descargue el listado el mismo día del corte. Si lo descarga otro día, pueden aparecer diferencias que no son errores; la fecha de generación del listado se muestra en la pestaña.

### Paso 3 · Novedades (pestaña *Novedades*)
Elija el tipo y agregue un registro por estudiante. Las columnas del cuadro se calculan solas.

| Tipo | Columna del cuadro | Cuándo |
|---|---|---|
| Ingresos | F (suma) | Estudiantes nuevos del mes. En enero, incluya Jardín, Transición y Primero matriculados a fin del año anterior. |
| Retiros | G (resta) | Retirados del mes. Motivo según la lista oficial (igual al F-COL-79). |
| Desertores | H (resta) | Después del debido proceso. Adjuntar el acta. |
| Cambio grado / curso | J (−1 origen / +1 destino) | En *Curso* va el curso de origen y en *Curso de destino* adonde pasa. |
| Repitentes | E (no suma) | Enero, o cuando ingresa un repitente nuevo (regístrelo también en Ingresos). |
| Antiguos pendientes | D (suma) | Solo diciembre y enero. |
| Reprobados | I (no suma) | Solo noviembre. |
| Estudiantes extranjeros | (no cambia el cuadro) | Regístrelos una vez en el año. Los ingresos con nacionalidad se agregan solos. |

Consejos:

- **Fecha** es la fecha de la novedad. **Apellidos y nombres**: primero los apellidos.
- Al escribir el **No. DI**, si el estudiante ya tuvo una novedad antes, la herramienta llena sus datos.
- Si un ingreso viene de un colegio de **Alianza**, o un retiro va hacia uno, escriba cuál: así se arma el consolidado de traslados.
- **Pegar varias filas desde Excel:** copie las filas de una tabla en Excel y péguelas en el recuadro, en el orden indicado.
- El orden del detalle (por curso y por apellidos) lo hace la herramienta.

### Paso 4 · Validar (pestaña *Validación*)
Revise la lista. Cada línea indica la **hoja**, la **celda**, el **valor encontrado**, la **regla** que no se cumple y **qué corregir**. El botón *Ir* lleva al dato.

- **Errores** (rojo): impiden generar. Corríjalos.
- **Advertencias** (amarillo): revíselas. Por ejemplo, el total por debajo de la oferta: adjunte los correos a Cobertura.

### Paso 5 · Generar el Excel (pestaña *Generar y enviar*)
Pulse **Generar Excel**. Tarda unos 20 a 40 segundos, porque usa Excel en segundo plano; no abra ni cierre Excel mientras tanto. El Excel sale así:

- **Solo las tablas del detalle que tienen información.** Si no hubo retiros, la tabla de retiros no aparece. Si no hubo ninguna novedad, el PDF lleva solo el cuadro estadístico.
- **Sin colores ni nota amarilla de Syscolegios**, en blanco y negro.
- **Hoja Estadístico en una sola página con las firmas**, y el Detalle ajustado al ancho de la hoja, en vertical.
- **Textos completos:** las celdas largas ajustan el texto y el alto de la fila.

Antes de entregar el archivo, la herramienta comprueba que:

1. las fórmulas oficiales están intactas y Excel las recalculó;
2. los totales de Excel son iguales a los de la herramienta;
3. el detalle del archivo cuadra con el cuadro;
4. no quedan `XXX` ni textos guía;
5. no hay colores;
6. la impresión es la correcta;
7. el resto del formato oficial se conserva: fuentes, bordes, celdas combinadas, anchos, listas desplegables, comentarios y logos.

Si algo no cumple, el archivo **no se entrega** y se muestra el motivo.

### Paso 6 · Enviar a revisión
Pulse **Enviar V0 a revisión** y envíe ese Excel a la oficina central. Si hubo cambios después de generar, el botón vuelve a generar el Excel automáticamente. La versión queda **congelada**: el archivo enviado no se puede modificar.

### Paso 7 · Respuesta de la revisión
- **Piden ajustes:** escriba qué pidieron y pulse **Registrar ajustes y abrir V1**. Se abre la versión **V1** para corregir. Luego genere y envíe la V1 (el archivo sale con `_V1` en el nombre). La V0 y su archivo quedan guardados sin cambios en el *Historial de versiones*. Si vuelven a pedir ajustes, se repite con V2, V3…
- **La aprueban:** pulse **Aprobar, generar PDF y cerrar**. Recién en ese momento se genera el **PDF definitivo** de la versión aprobada, para firmar y archivar. El mes queda cerrado y el siguiente ya puede crearse.

## 5. Correcciones después del cierre
Si después de cerrar el mes piden una corrección, ábralo y, en *Generar y enviar*, despliegue «¿Piden una corrección después del cierre?». Se abre la versión siguiente y las versiones anteriores se conservan.

## 6. Histórico y comparación
En **Histórico y comparación** puede:

- ver la evolución del total mes a mes;
- comparar dos meses curso por curso (variación del TOTAL, ingresos, retiros, desertores y cambios).

En cada período, *Generar y enviar* muestra el historial de versiones (V0, V1…), con su estado (con ajustes, en revisión o aprobada), y permite abrir o descargar cualquier archivo anterior.

## 7. Diciembre: consolidados del año
Solo en diciembre la herramienta llena automáticamente las tablas consolidadas del año:

- **Desertores** y **retiros** del año.
- **Reprobados** (de noviembre). Si un reprobado se retiró en noviembre o diciembre, se agrega su fecha de retiro.
- **Traslados con colegios de Alianza.**
- **Estudiantes extranjeros**, con su estado Activo o Retirado.

## 8. Preguntas frecuentes
- **«Excel no respondió»:** cierre los Excel abiertos con archivos del estadístico y vuelva a generar.
- **«Apruebe primero el período…»:** el mes anterior debe estar **aprobado** (cerrado) antes de crear el siguiente, porque sus totales aprobados son los matriculados del nuevo mes. Un cuadro importado también se aprueba (botón **Aprobar**).
- **¿Puedo editar el Excel generado a mano?** Se puede, pero se pierde la garantía de las verificaciones. Lo correcto es corregir en la herramienta y generar de nuevo.
- **Copia de seguridad:** copie las carpetas `datos` y `reportes` a la unidad compartida al cerrar cada mes.
