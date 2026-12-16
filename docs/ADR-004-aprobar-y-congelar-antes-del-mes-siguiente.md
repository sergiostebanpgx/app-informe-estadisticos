# ADR-004: Aprobar y congelar cada mes antes de crear el siguiente

**Estado:** Aceptado e implementado (Informe Estadístico 1.0.2)
**Fecha:** 16-12-2026
**Decide:** Secretaría Académica y quien mantiene la herramienta

## Contexto

Hasta la 1.0.1:
- un cuadro **importado como aprobado** quedaba como base del mes siguiente en el mismo momento de importarlo, sin que nadie confirmara que de verdad era el cierre aprobado. Así entró el V1 de enero 2026, que aún está en revisión (ADR-002);
- el mes siguiente se podía crear con el anterior apenas **enviado**: tomaba como matriculados unos totales que todavía podían cambiar;
- en la lista de períodos solo había *Abrir* y *Eliminar*;
- las confirmaciones usaban las ventanas del navegador («127.0.0.1:8765 dice…»), ajenas a la identidad visual.

## Decisión

1. **Un cuadro importado queda pendiente** («importado · por aprobar») hasta pulsar **Aprobar**. Al aprobarlo pasa a **cerrado**: no se puede eliminar, no admite listado nuevo ni ajustes y su TOTAL es la base del mes siguiente. Mientras está pendiente se puede eliminar y volver a importar.
2. **El mes siguiente exige el anterior aprobado** (estado *cerrado*), venga de la herramienta o de un archivo importado. El mensaje dice qué falta: *Envíe y apruebe primero…*, *Apruebe primero…* o *Revise y apruebe primero el cuadro importado…*.
3. **Acciones según el estado** en la lista de períodos:
   - **Validar** abre la pestaña *Validación*, en borradores y versiones enviadas;
   - **Aprobar**, en versiones enviadas (genera el PDF y cierra) y en cuadros importados pendientes (los congela);
   - **Eliminar**, solo en lo que no está aprobado.
4. **Diálogos propios** con el estilo del sistema en lugar de `confirm()`/`alert()`. En las acciones de peligro el foco empieza en *Cancelar*, Esc cancela y el foco no sale del diálogo.

No hay cambio de esquema: *estado* ya era texto; *importado* ahora significa «sin aprobar». El endpoint `/api/periodos/{id}/aprobar` sirve para los dos casos.

## Consecuencias

- Una instalación que ya tenía cuadros importados los verá «por aprobar». Hay que pulsar **Aprobar** una vez en los que sí son el cierre aprobado (por ejemplo, diciembre 2025).
- Si la revisión de un mes tarda, el mes siguiente espera. Es lo que se busca: nunca partir de totales sin aprobar.
- Un cuadro importado aprobado por error no se puede quitar desde la herramienta. Por eso el diálogo de aprobación explica que queda congelado.
- Una corrección después del cierre de un mes hecho con la herramienta sigue el flujo de versiones de siempre: abrir la V siguiente.
