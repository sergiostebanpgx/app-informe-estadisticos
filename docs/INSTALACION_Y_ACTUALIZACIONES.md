# Informe Estadístico: instalación y actualizaciones automáticas

Decisión y alternativas: [ADR-005](ADR-005-instalacion-y-actualizaciones-firmadas.md). Cómo publicar una versión: [PUBLICAR_VERSIONES.md](PUBLICAR_VERSIONES.md).

## Instalar (una sola vez)
1. Abra <https://github.com/sergiostebanpgx/app-informe-estadisticos/releases/latest> y descargue **`InformeEstadistico-instalador.exe`**.
2. Ábralo. No pide permisos de administrador. Si Windows muestra «Windows protegió su PC», pulse **Más información → Ejecutar de todas formas**. Aparece porque el instalador aún no tiene firma de código comercial (ver «Firma digital» en PUBLICAR_VERSIONES.md).
3. Si ya usaba la herramienta en una carpeta, el instalador le pide (opcional) su `datos\estadisticos.db` y copia datos y reportes a Documentos. La carpeta anterior no se modifica.

Queda como cualquier programa de Windows:

| Qué | Dónde |
|---|---|
| Programa | `%LOCALAPPDATA%\Programs\InformeEstadistico\` (por usuario, sin administrador: así se actualiza sin pedir permisos) |
| Accesos | Menú Inicio: «Informe Estadístico» y «Carpeta de datos de Informe Estadístico». Escritorio: «Informe Estadístico» |
| Ficha en Windows | Configuración ▸ Aplicaciones ▸ Aplicaciones instaladas ▸ **Informe Estadístico**, con icono, versión y editor. También en Panel de control ▸ Programas |
| Datos, reportes, plantilla | `Documentos\Informe Estadistico\`. **Ni las actualizaciones ni la desinstalación los tocan.** |
| Caché del actualizador | `%LOCALAPPDATA%\InformeEstadistico\actualizaciones\` (descargas, estado, respaldo y bitácoras). La desinstalación la borra |

- **Reparar:** vuelva a ejecutar el instalador de la misma versión. Repone los archivos del programa sin tocar los datos.
- **Actualizar a mano:** ejecute el instalador de una versión más nueva. Nunca crea una segunda instalación.
- **Versión más vieja:** el instalador pregunta antes de instalarla encima de una más nueva. En modo silencioso, se niega.

## Desinstalar
Configuración de Windows ▸ Aplicaciones ▸ Aplicaciones instaladas ▸ Informe Estadístico ▸ **Desinstalar** (o Panel de control ▸ Programas ▸ Desinstalar un programa). Se quitan el programa, los accesos y la caché. **`Documentos\Informe Estadistico` se conserva.** Si se reinstala, el programa encuentra los datos como estaban.

## Cómo llega una versión nueva
```
quien mantiene: scripts\publicar.ps1 -Version 1.1.1   (commit + etiqueta v1.1.1)
      │
GitHub Actions (publicar.yml): pruebas → .exe y instalador → prueba del instalador → manifiesto firmado → Release
      │  instalador · actualizacion.json · actualizacion.json.sig · SHA256SUMS.txt (+ .exe y .sha256 para las 1.0.x)
      ▼
equipo instalado, en segundo plano (4 s después de abrir y cada 6 h):
  https://github.com/…/releases/latest/download/actualizacion.json (+ .sig)
  firma Ed25519 válida, versión estable mayor y compatible → descarga el instalador (se reanuda si se corta)
  tamaño y SHA-256 correctos → «Versión 1.1.1 lista para instalar» (aviso, barra lateral, Configuración)
      │  la usuaria pulsa «Actualizar y reiniciar» (o «Actualizar ahora» al abrir)
  actualizador (copia del programa en la caché): espera el cierre → verifica de nuevo → respalda el .exe
  → instalador /SILENT → abre la versión nueva → si no arranca, restaura la anterior
  → al abrir: «Informe Estadístico se actualizó a la versión 1.1.1» (o por qué no se pudo)
```

| Situación | Qué pasa |
|---|---|
| Sin internet o GitHub caído | El programa funciona igual. Configuración muestra «Sin conexión…» o el código del servidor. Se reintenta en 6 h o con «Buscar actualizaciones». Una versión ya descargada sigue lista para instalar. |
| Descarga cortada | Lo descargado se conserva (`.parcial`). El siguiente intento pide solo lo que falta. |
| Archivo dañado o reemplazado | No coincide con el SHA-256 firmado: se borra y no se ejecuta. Un manifiesto sin firma válida se descarta sin descargar nada. |
| Falla el instalador | Inno Setup deshace sus cambios. El actualizador abre la versión anterior y lo informa. |
| La versión nueva no abre | El actualizador restaura el `.exe` anterior, lo abre y lo informa. «Aplicaciones» vuelve a mostrar la versión anterior. |
| Dos actualizaciones a la vez | Un candado y el `SetupMutex` del instalador lo impiden. Ninguna espera es indefinida: cierre 60 s, instalador 10 min, arranque 90 s. |
| Versión preliminar (`v1.2.0-beta.1`) | Se publica como *prerelease* y no llega a los equipos. |

Las versiones 1.0.x se actualizan con su mecanismo propio: reemplazan su `.exe` por el de la Release, que sigue publicándose. Desde la 1.1.0 todo pasa por el instalador verificado. Al abrir, la 1.1.0 corrige la versión que muestra Windows. El desinstalador de esos equipos sigue siendo el de la 1.0.x hasta la siguiente actualización por instalador (1.1.1 en adelante): mientras tanto, desinstalar no borra la caché de `%LOCALAPPDATA%\InformeEstadistico` (los datos se conservan siempre).

La consulta no envía datos del colegio: solo pide archivos públicos de la página de versiones.

## Copias que no se actualizan solas
- **Compilación de desarrollo** (`cargo build`, `scripts\compilar.bat`): versión `x.y.z-dev`.
- **Copia portátil** o `.exe` suelto (sin `instalado.txt`).

En ambas, Acerca de ▸ Actualizaciones explica por qué y ofrece el enlace al instalador. **Para recibir versiones nuevas sin descargar nada a mano, instale con el instalador.** Así se acaba el ciclo de volver a bajar el repositorio.

## Opciones
- `--sin-actualizar` (o `FCOL31_SIN_ACTUALIZAR=1`): no busca sola al abrir. «Buscar actualizaciones» sigue funcionando.
- `FCOL31_CANAL_ACTUALIZACIONES`: otro canal con la misma estructura que GitHub Releases. Solo para pruebas (`tests/e2e`). Lo descargado igual debe venir firmado con la clave del proyecto.

## Pruebas
- `cargo test`: versiones, firma, descarga reanudable, archivos dañados, sin conexión y solo HTTPS (`tests/actualizacion.rs`, con un servidor local).
- `tests\e2e\prueba_actualizacion.ps1`: instalaciones reales en el equipo (instalar, abrir desde Inicio y escritorio, actualizar, conservar datos, sin conexión, servidor caído, descarga cortada, archivo dañado, rollback, desinstalar, reinstalar y reparar). Informe en [evidencias/PRUEBAS_ACTUALIZACION.md](evidencias/PRUEBAS_ACTUALIZACION.md).
- **La prueba integral con Excel no corre en GitHub** (sus servidores no tienen Excel): antes de publicar cambios en la generación, corra `cargo test --release --test integral -- --ignored` en un equipo con Excel.
