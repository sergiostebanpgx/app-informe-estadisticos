# ADR-003: Actualizaciones con confirmación de la usuaria

**Estado:** Aceptado e implementado (Informe Estadístico 1.0.1). Reemplazado en parte por [ADR-005](ADR-005-instalacion-y-actualizaciones-firmadas.md) (1.1.0): la descarga ocurre en segundo plano y la instalación sigue requiriendo la confirmación de la usuaria.
**Fecha:** 16-12-2026
**Decide:** Secretaría Académica y quien mantiene la herramienta

## Contexto

Hoy (versión 1.0.0), una instalación consulta la última publicación de GitHub al abrirse y, si hay una más nueva, **la descarga e instala sin preguntar** (ver [INSTALACION_Y_ACTUALIZACIONES.md](INSTALACION_Y_ACTUALIZACIONES.md)). Se pide lo contrario: que el programa **avise que hay una versión nueva y pregunte** antes de descargarla e instalarla.

Restricciones:
- Nunca interrumpir una generación ni un formulario a medio llenar.
- Sin internet, el programa debe abrir normalmente.
- La usuaria no es técnica: la decisión debe ser un «sí / ahora no» claro, con qué cambia en palabras simples.
- En GitHub debe quedar el historial de versiones, con la última primero. GitHub ya ordena las publicaciones de la más reciente a la más antigua y marca la última como «Latest»; hay que conservar todas y escribir notas útiles en cada una.

## Decisión (propuesta)

**Opción B: preguntar al abrir**, en la propia ventana del programa, antes de levantar el servidor:

> **Hay una versión nueva de Informe Estadístico (1.0.3).** Usted tiene la 1.0.2.
> Cambios: …(notas de la publicación)…
> [Actualizar ahora] [Ahora no]

- **Actualizar ahora:** descarga, verifica el SHA-256, reemplaza el ejecutable y vuelve a abrir. Es el mismo mecanismo de hoy.
- **Ahora no:** abre la versión instalada y vuelve a preguntar la próxima vez que se abra el programa.
- Sin internet o sin respuesta de GitHub en pocos segundos: no pregunta y abre normalmente.

Además, cada publicación llevará en sus notas los cambios desde la anterior (generados a partir de los commits). Ninguna se borra, así GitHub muestra el historial completo con la última primero.

## Opciones consideradas

### Opción A: silenciosa (como hoy)
| Dimensión | Evaluación |
|---|---|
| Complejidad | Ya implementada |
| Control de la usuaria | Ninguno |
| Riesgo | Una versión con un error llega sin que ella lo decida |

**A favor:** siempre al día. **En contra:** no cumple lo pedido; cambios inesperados en época de cierre.

### Opción B: preguntar al abrir (recomendada)
| Dimensión | Evaluación |
|---|---|
| Complejidad | Baja: una pantalla con dos botones en la ventana existente, que se comunica con el programa (IPC de WebView2) |
| Control de la usuaria | Total, en el momento en que todavía no está trabajando |
| Riesgo | Bajo: si siempre responde «Ahora no», se queda en una versión vieja |

**A favor:** decide ella, nunca interrumpe trabajo y muestra qué cambia. **En contra:** puede posponer indefinidamente; se mitiga mostrando en la barra lateral «Hay una versión nueva».

### Opción C: avisar mientras se trabaja (comprobación periódica)
| Dimensión | Evaluación |
|---|---|
| Complejidad | Media: reiniciar el programa con la ventana abierta |
| Control de la usuaria | Total |
| Riesgo | Medio: reiniciar mientras hay un formulario sin guardar o Excel generando |

**A favor:** se entera antes. **En contra:** el reinicio en caliente puede perder lo que está escribiendo; el beneficio frente a B es mínimo, porque el programa se abre a diario.

## Análisis de compromisos

B da control sin añadir riesgo. La pregunta ocurre cuando aún no hay nada abierto, la instalación reutiliza el mecanismo probado de la 1.0.0 (descarga, SHA-256 y reemplazo) y la usuaria ve en sus palabras qué cambia. C solo adelanta el aviso unas horas a cambio del riesgo de reiniciar en medio del trabajo.

## Consecuencias

- **Más fácil:** que la usuaria confíe en las actualizaciones (sabe qué cambia y cuándo).
- **Más difícil:** asegurar que todos los equipos estén al día; hay que escribir notas de versión entendibles.
- **Por revisar:** si una corrección urgente (por ejemplo, de cálculo) necesita instalarse sí o sí, se puede marcar esa publicación como obligatoria más adelante.

## Acciones

1. [x] Pantalla «Hay una versión nueva» en la ventana, con las notas de la publicación y los botones Actualizar ahora / Ahora no.
2. [x] Aviso discreto en la barra lateral mientras haya una versión pendiente.
3. [x] Notas de cada publicación generadas desde los commits; nunca borrar publicaciones.
4. [x] Instalador: crear siempre el acceso en el escritorio (hoy era una casilla opcional).
5. [x] Créditos: nombre del autor y enlaces a portafolio y página principal (en la barra lateral, la Configuración, el instalador y la ficha de «Aplicaciones» de Windows).
