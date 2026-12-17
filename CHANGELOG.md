# Registro de cambios

Todas las versiones publicadas de Informe Estadístico. Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/); las versiones siguen [SemVer](https://semver.org/lang/es/):

- **Parche** (1.1.**1**): correcciones que no cambian cómo se usa.
- **Menor** (1.**2**.0): funciones nuevas compatibles con los datos existentes.
- **Mayor** (**2**.0.0): cambios que exigen algo de la usuaria (por ejemplo, reinstalar o migrar datos).

Cada sección `## [X.Y.Z]` es lo que publica GitHub Actions como notas de la versión y lo que el programa muestra al ofrecer la actualización. Para publicar, vea [docs/PUBLICAR_VERSIONES.md](docs/PUBLICAR_VERSIONES.md).

## [Sin publicar]

## [1.1.0] - 2026-12-17

### Añadido
- Apartado **Acerca de** en el menú, con la versión instalada, el desarrollador (portafolio, nemeziz.dev e historial de versiones) y las actualizaciones. Los créditos salen de la barra lateral y de Configuración.
- Sección **Acerca de ▸ Actualizaciones**: versión instalada, versión disponible, fecha de la última comprobación, botón «Buscar actualizaciones», progreso de la descarga y «Actualizar y reiniciar».
- Las versiones nuevas se buscan y se descargan **en segundo plano** (al abrir y cada 6 horas) sin retrasar el arranque. Cuando hay una lista, aparece un aviso y el programa la instala solo cuando usted lo pide.
- Cada actualización está **firmada digitalmente** (Ed25519) y su instalador se comprueba con SHA-256 antes de ejecutarse; solo se usan conexiones HTTPS.
- Si una descarga se corta, se **reanuda** desde donde quedó.
- Si la versión nueva no arranca, se **restaura automáticamente** la anterior.
- El ejecutable y el instalador muestran nombre, versión y autor en Propiedades → Detalles.
- Registro de cambios (`CHANGELOG.md`) con las novedades de cada versión.

### Cambiado
- La actualización la hace el instalador, a través de un actualizador independiente: Windows muestra la versión correcta en «Aplicaciones instaladas».
- Las versiones se publican al crear una etiqueta `vX.Y.Z`, ya no en cada cambio del repositorio.
- El instalador no instala en silencio una versión más antigua encima de una más nueva, y no permite dos instalaciones a la vez.
- Desinstalar también borra la caché del programa (descargas y WebView2). Sus datos en Documentos se conservan.

## [1.0.2] - 2026-12-16

### Añadido
- Aprobar y congelar cada mes antes de crear el siguiente (ADR-004).

### Cambiado
- Los diálogos de confirmación usan el estilo de la aplicación.

## [1.0.1] - 2026-12-16

### Añadido
- Importar un mes enviado y en revisión, con su «Detalle novedades» y el listado de Syscolegios (ADR-002).
- Al abrir, si hay una versión nueva, se pregunta «Actualizar ahora / Ahora no» (ADR-003).
- Créditos del autor en la barra lateral, la Configuración y el instalador.

### Cambiado
- El instalador crea siempre el acceso directo en el escritorio.

## [1.0.0] - 2026-12-16

### Añadido
- El programa se llama **Informe Estadístico** y abre en su propia ventana (WebView2).
- Icono propio, formato oficial en blanco, plantilla y logos incluidos en el ejecutable.
- Instalador para Windows y actualización automática desde GitHub.

### Cambiado
- Los datos se guardan en `Documentos\Informe Estadistico`.
