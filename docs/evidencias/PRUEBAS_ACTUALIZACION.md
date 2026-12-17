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

## Prueba real con GitHub Releases (17-12-2026)

Después de publicar la Release [v1.1.0](https://github.com/sergiostebanpgx/app-informe-estadisticos/releases/tag/v1.1.0) (GitHub Actions: pruebas, compilación MSVC, prueba del instalador en Windows y manifiesto firmado):

| Paso | Resultado | Detalle |
|---|---|---|
| Firma de la Release | ✅ | `actualizacion.json.sig` válida con la clave pública incluida en el programa; `SHA256SUMS.txt` coincide con el instalador y el manifiesto. |
| 1.0.2 → 1.1.0 (transición) | ✅ | Se instaló el instalador real de la Release v1.0.2. Al abrirlo, preguntó «Hay una versión nueva: 1.1.0»; con «Actualizar ahora» descargó la 1.1.0 de GitHub, se reemplazó y se volvió a abrir como 1.1.0 (con el apartado «Acerca de»). |
| Windows tras la transición | ✅ | Aplicaciones pasó de 1.0.2 a **1.1.0** (lo corrige la 1.1.0 al abrir) y el `.exe` muestra 1.1.0 en Propiedades. La 1.0.2 no tenía versión en sus Propiedades. |
| 1.1.0 contra GitHub | ✅ | «Buscar actualizaciones» descargó el manifiesto por HTTPS, verificó la firma y respondió «Está al día». |
| Desinstalar tras la transición | ⚠️ | Quitó el programa, los accesos y la entrada de Aplicaciones, y conservó los datos. **No** borró la caché `%LOCALAPPDATA%\InformeEstadistico`, porque el desinstalador sigue siendo el de la 1.0.2 (el mecanismo antiguo solo reemplaza el `.exe`). Se corrige solo con la siguiente actualización por instalador (1.1.1 en adelante) o al reinstalar. |

