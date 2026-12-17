# Pruebas de instalación y actualización (extremo a extremo)

Generado por `tests/e2e/prueba_actualizacion.ps1` el 2026-12-17 08:35 en Microsoft Windows NT 10.0.26320.0.
Versiones: 1.1.0, 1.1.1, 1.1.2. Instaladores reales (Inno Setup), manifiestos firmados con la clave real del proyecto y un canal local con la misma estructura que GitHub Releases.

**Resultado: 16 de 16 correctas.**

| # | Escenario | Resultado | Detalle |
|---|---|---|---|
| 1 | Instalación limpia | ✅ | código 0; Aplicaciones: «Informe Estadístico» 1.1.0, editor «Sergio Steban Parra Guarnizo», en C:\Users\PC\AppData\Local\Programs\InformeEstadistico\; accesos en Inicio y escritorio; Propiedades del .exe: 1.1.0 |
| 2 | Abrir desde el menú Inicio | ✅ | versión 1.1.0; comprobación automática en segundo plano: al_dia (2026-12-17 08:34) |
| 2 | Abrir desde el acceso del escritorio | ✅ | versión 1.1.0 |
| 3 | Detectar y descargar una versión nueva | ✅ | fase lista, disponible 1.1.1 (4517173 bytes), aviso lateral: 1.1.1 |
| 4 | Actualizar 1.1.0 → 1.1.1 desde la aplicación | ✅ | abre 1.1.1; Aplicaciones: 1.1.1; aviso: «Informe Estadístico se actualizó a la versión 1.1.1.»; una sola entrada en Aplicaciones; descarga borrada tras instalar |
| 5 | Datos y configuración conservados | ✅ | colegio «COLEGIO PRUEBA E2E», período 1/2026 (id 1) presente, base de datos en C:\Users\PC\OneDrive\Documentos\Informe Estadistico\datos\estadisticos.db (86016 → 86016 bytes) |
| 12 | Sin repositorio ni Git | ✅ | la versión llegó solo por el canal de publicaciones: manifiesto firmado + instalador (ver canal.log) |
| 6 | Sin conexión | ✅ | «Sin conexión con el servidor de actualizaciones (GitHub). Revise el internet; se intentará de nuevo más tarde. Detalle: Connection Failed»; el programa sigue funcionando: True |
| 7 | Servidor de versiones no disponible (503) | ✅ | «El servidor de actualizaciones respondió con el código 503» |
| 8 | Descarga interrumpida | ✅ | se cortó con 2258593 bytes («La descarga se interrumpió (response body closed before all bytes were read). Lo descargado se conserva y se continuará en el próximo intento»); el segundo intento pidió solo el resto (Range bytes=2258593-) y quedó lista |
| 9 | Archivo de actualización dañado | ✅ | manifiesto alterado: «La firma de la actualización no es válida: no la publicó este proyecto y se descartó»; instalador dañado: «El archivo descargado no coincide con su suma SHA-256 publicada: está dañado y se descartó»; no quedó nada para ejecutar |
| R | Versión que no arranca (1.1.2): rollback | ✅ | abre 1.1.1; Aplicaciones: 1.1.1; aviso: «La versión 1.1.2 se instaló pero no pudo abrirse; se restauró la versión 1.1.1.» |
| D | Instalador 1.1.0 sobre 1.1.1 (más nueva) | ✅ | código 1; sigue 1.1.1 |
| 10 | Desinstalar | ✅ | sin entrada en Aplicaciones, sin programa ni accesos ni caché; los datos siguen en C:\Users\PC\OneDrive\Documentos\Informe Estadistico |
| 11 | Reinstalar después de desinstalar | ✅ | versión 1.1.1; los datos anteriores aparecen (1 período(s)) |
| P | Reparar (mismo instalador sobre una instalación dañada) | ✅ | se borró el .exe y el instalador lo repuso (código 0) |

Bitácoras: `canal.log` (peticiones al canal), `actualizador.log` e `instalacion.log` de cada paso quedan en la carpeta de trabajo.
