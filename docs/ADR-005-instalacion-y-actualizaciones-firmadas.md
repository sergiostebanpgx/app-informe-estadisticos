# ADR-005: Instalación nativa y actualizaciones firmadas desde GitHub Releases

**Estado:** Aceptado e implementado (Informe Estadístico 1.1.0). Reemplaza en parte a [ADR-003](ADR-003-actualizaciones-con-confirmacion.md): se mantiene que **instalar** siempre lo decide la usuaria, pero la descarga ya no espera su permiso.
**Fecha:** 17-12-2026
**Decide:** quien mantiene la herramienta (Sergio Steban Parra Guarnizo)

## 1. Auditoría: cuál era el problema real

| Pregunta | Hallazgo (versión 1.0.2) |
|---|---|
| Cómo se ejecuta | Un solo `InformeEstadistico.exe` (Rust, 7 MB) con la interfaz web incrustada, un servidor local en `127.0.0.1:8765` y una ventana WebView2 (`wry`/`tao`). Excel se maneja por COM con `excel/motor.ps1`, también incrustado. |
| Tecnología | Rust 2024. SQLite incluido (`rusqlite` *bundled*), `tiny_http`, `ureq` + `native-tls`. No usa Tauri ni Electron, así que no hay un actualizador del framework que aprovechar. |
| Compilación | `cargo build --release`. `build.rs` incrusta `web/`, el motor, el formato y el icono, y fija la versión con `FCOL31_VERSION`. Sin esa variable la compilación es `x.y.z-dev`. |
| Instalador | **Sí existía.** Inno Setup, por usuario y sin administrador, en `%LOCALAPPDATA%\Programs\InformeEstadistico`, con accesos y desinstalación en Configuración. Datos en `Documentos\Informe Estadistico`. |
| GitHub | Código y distribución. Cada **push a `main`** publicaba la Release `v1.0.N`, con el instalador, el `.exe` y su `.sha256`. Ya existen v1.0.0, v1.0.1 y v1.0.2. |
| Actualizador | **Sí existía** (`src/actualizacion.rs`): al abrir, si hay una versión mayor, pregunta, descarga el `.exe`, compara el SHA-256 y renombra el ejecutable en uso. |

El sistema de distribución existía, así que el problema no era la falta de uno. **Varios huecos hacían que las versiones nuevas no llegaran o no se vieran instaladas.**

1. **Las copias que no salen del instalador nunca se actualizan, por diseño.** Una compilación local (`scripts\compilar.bat`, `cargo build`) se marca `-dev`. El `.exe` suelto de una Release y la copia portátil (`Iniciar_Estadistico.bat`) no tienen `instalado.txt`. En todos esos casos el actualizador está apagado. Quien trabaja desde el repositorio o descargó el `.exe` suelto **solo puede actualizar descargando de nuevo.** Esta es la causa directa de la queja. En este equipo no hay ninguna instalación, ni registro en Windows ni carpeta de datos en Documentos: se usaba la copia del repositorio.
2. **Las instalaciones 2.0.x quedaron huérfanas.** Su actualizador busca un archivo `EstadisticoF-COL-31.exe` que las Releases 1.0.x no publican. Además 2.0.N es mayor que 1.0.x. Según quien mantiene la herramienta no queda ningún equipo con 2.0.x, así que no se rescatan (ver «Consecuencias»).
3. **Windows no se entera de la actualización.** El actualizador cambia el `.exe` sin pasar por el instalador. En «Aplicaciones instaladas» sigue apareciendo la versión con la que se instaló, y el `.exe` no lleva versión en sus Propiedades. Por eso no se comporta como un programa convencional.
4. **Solo hay una oportunidad para actualizar.** La consulta se hace al abrir y **bloquea el arranque** hasta 10 s esperando a GitHub. Si se responde «Ahora no», el programa no ofrece cómo actualizar hasta cerrarlo y volver a abrirlo. No hay sección de actualizaciones, ni botón, ni fecha de la última comprobación, ni progreso.
5. **La integridad no garantiza el origen.** El `.sha256` viene de la misma Release que el `.exe`: detecta un archivo corrupto, pero no uno reemplazado por quien obtenga acceso a la cuenta o a la Release. No hay firma.
6. **No hay recuperación.** Si la versión nueva no arranca, el `.exe` anterior se borra en el siguiente inicio y no hay vuelta atrás automática.
7. **Se publica sin querer.** Cada push a `main` crea una versión, también los cambios a medio terminar. Las versiones no se deciden con una etiqueta ni hay registro de cambios en el repositorio.

## 2. Decisión

Se mantiene la tecnología: Rust, Inno Setup y GitHub Releases. Se cambia **cómo se actualiza** y **cuándo se publica**:

```
git tag v1.1.0 ─► GitHub Actions (publicar.yml)
                   fmt · clippy · pruebas · la etiqueta debe coincidir con Cargo.toml
                   compila el .exe (versión y datos de archivo incrustados) y el instalador
                   prueba el instalador: instala en silencio, revisa el registro, desinstala
                   actualizacion.json (versión, notas, compatibilidad, tamaño y SHA-256 del instalador)
                   actualizacion.json.sig  ◄── firma Ed25519 con el secreto FIRMA_ACTUALIZACIONES
                   Release v1.1.0: instalador, manifiesto, firma, SHA256SUMS.txt y CHANGELOG
                   (+ InformeEstadistico.exe y .sha256 para que las 1.0.x se actualicen con su mecanismo)

Programa instalado (en segundo plano, a los pocos segundos de abrir y cada 6 horas)
  GET github.com/…/releases/latest/download/actualizacion.json (+ .sig)     solo HTTPS
  verifica la firma con la clave pública incrustada ─ no válida ─► descarta
  ¿versión estable mayor y compatible? ─ no ─► «Está al día» (y la fecha)
  descarga el instalador a %LOCALAPPDATA%\InformeEstadistico\actualizaciones (reanuda si se corta)
  verifica tamaño y SHA-256 ─ no coincide ─► lo borra y avisa
  «Versión X lista para instalar»: aviso lateral + Acerca de ▸ Actualizaciones
        │ la usuaria pulsa «Actualizar y reiniciar» (o «Actualizar ahora» al abrir)
  copia de sí mismo como actualizador fuera de la carpeta del programa ─► el programa se cierra
  actualizador: espera el cierre → vuelve a verificar firma y SHA-256 → respalda el .exe
              → instalador /SILENT (progreso propio de Windows; Inno deshace todo si falla)
              → abre la versión nueva y espera a que arranque
              → si no arranca: restaura el .exe respaldado y abre la versión anterior
  al abrir: «Informe Estadístico se actualizó a la versión X» (o por qué no se pudo)
```

### 2.1 Instalación nativa

**Inno Setup, por usuario** (`%LOCALAPPDATA%\Programs\InformeEstadistico`). Se mantiene, y se completa:
- Versión en el `.exe` (VERSIONINFO: Propiedades → Detalles) y en el instalador.
- Mismo `AppId` de siempre: nunca hay dos instalaciones. Volver a ejecutar el instalador de la misma versión **repara**, uno más nuevo **actualiza** y uno más viejo **pide confirmación** (y en modo silencioso se niega).
- `SetupMutex` impide ejecutar dos instaladores a la vez, y `CloseApplications` cierra el programa si está abierto.
- La desinstalación quita el programa, los accesos, la caché de actualizaciones y la de WebView2. **Nunca toca `Documentos\Informe Estadistico`.**
- El programa corrige al abrir la versión que muestra Windows (`DisplayVersion`) si llegó por el actualizador antiguo de las 1.0.x o por una recuperación.

### 2.2 Actualizador

El código vive en `src/actualizacion/`, separado de la lógica de negocio. El mismo ejecutable tiene un **modo actualizador** (`--aplicar-actualizacion`) que corre desde una **copia fuera de la carpeta del programa**. Así nunca se sobrescribe un archivo en uso y el instalador puede reemplazar todo.

| Requisito | Cómo se cumple |
|---|---|
| Canal oficial, última estable | `releases/latest/download/…` (GitHub excluye borradores y *prereleases*). Sin API, así que no hay límite de consultas. |
| Comparación de versiones | SemVer: mayor.menor.parche, y una versión preliminar vale menos que la final. Las `-dev` no se actualizan. |
| Autenticidad | Firma **Ed25519** del manifiesto. La clave pública va incrustada en el programa y la privada solo existe en el secreto de GitHub y en el respaldo de quien mantiene la herramienta. Un manifiesto sin firma válida se descarta. |
| Integridad | Tamaño y SHA-256 del instalador, verificados **al descargar y otra vez justo antes de ejecutarlo**. |
| HTTPS | Se rechaza cualquier URL o redirección que no sea `https://`. La única excepción es `127.0.0.1`, para las pruebas. |
| Descarga interrumpida | Archivo `.parcial` que se **reanuda** con `Range`. Lo ya verificado no se vuelve a descargar. |
| Corrupto | No coincide → se borra, se avisa y no se ejecuta. |
| Sin internet o GitHub caído | La comprobación en segundo plano falla en silencio. El programa sigue y Configuración muestra «No se pudo comprobar». No se bloquea nunca el arranque. |
| Fallo al instalar | Inno Setup deshace sus cambios. El actualizador abre la versión anterior y lo informa. |
| La versión nueva no arranca | Se restaura el `.exe` respaldado y se abre la versión anterior (*rollback*). |
| Procesos colgados | Esperas con límite: cierre del programa 60 s, instalador 10 min, arranque 90 s. Un candado evita dos actualizadores a la vez y se ignora si tiene más de 15 min. |
| Datos y configuración | Viven en `Documentos\Informe Estadistico`; el estado del actualizador, en `%LOCALAPPDATA%\InformeEstadistico`. **Ninguno en la carpeta del programa.** |

### 2.3 Publicación

- **Versión = etiqueta.** `Cargo.toml` manda: el flujo falla si `vX.Y.Z` no coincide. Las etiquetas con guion (`v1.2.0-beta.1`) se publican como *prerelease* y no llegan a los equipos.
- **CHANGELOG.md** (formato *Keep a Changelog*). Las notas de cada Release salen de su sección.
- `scripts/publicar.ps1 -Version 1.1.1` cambia la versión, revisa el changelog, hace el commit, la etiqueta y el push.
- `ci.yml` revisa formato, lints y pruebas en cada push y PR, sin publicar.

## 3. Opciones consideradas

### Empaquetado

| | Inno Setup (elegida) | MSI (WiX) | MSIX | Instalador propio del framework |
|---|---|---|---|---|
| Complejidad | Baja: ya existe y funciona | Alta: WiX, tablas y *upgrade codes* | Media | No aplica: no es Tauri ni Electron |
| Sin administrador | Sí (`PrivilegesRequired=lowest`) | Por usuario, con limitaciones | Sí | — |
| Autoactualización | Ejecutar el instalador en silencio | `msiexec` en silencio | App Installer (requiere firma) | — |
| Firma de código | Opcional | Opcional | **Obligatoria** (certificado de pago) | — |
| Repara y desinstala | Sí | Sí | Sí | — |

**MSIX** se descarta: exige un certificado de firma de pago para instalarse fuera de la Tienda y aísla el sistema de archivos, que choca con Excel COM y PowerShell. **MSI** no aporta nada aquí (una sola máquina, sin GPO) y multiplica la complejidad. Inno Setup ya está probado con estos datos.

### Ubicación: Program Files o por usuario

Se elige **`%LOCALAPPDATA%\Programs`**, que es la ubicación que Windows recomienda para programas por usuario (la usan VS Code, Teams y Slack). En `C:\Program Files` cada actualización pediría permisos de administrador (UAC). En un equipo del colegio sin esos permisos, eso impide actualizar. La desinstalación, los accesos y la ficha en Configuración son idénticos.

### Mecanismo de actualización

| | A. Reemplazar el `.exe` (1.0.x) | **B. Instalador verificado + actualizador separado (elegida)** | C. `self_update` o Velopack |
|---|---|---|---|
| Registro de Windows | Queda desactualizado | Lo actualiza el instalador | Depende |
| Archivos además del `.exe` | No los cubre | Sí | Sí |
| Rollback | Manual | Inno deshace el fallo de instalación y el actualizador el fallo de arranque | Parcial |
| Firma | Habría que añadirla | Ed25519 | `self_update` no verifica firma. Velopack exige su propio formato de paquete, sustituye a Inno y sus herramientas en CI |
| Tamaño por actualización | ~7 MB | ~3 MB (comprimido) | Deltas (Velopack) |

C se descarta por la misma razón que el ADR de la migración: añade dependencias y un formato de paquete nuevo a cambio de deltas que, con 3 MB, no ahorran nada que se note.

### Firma digital

- **Ed25519 del manifiesto: sí, ahora.** No cuesta nada y garantiza que solo quien tiene la clave puede publicar una actualización que los equipos acepten.
- **Firma de código Authenticode: recomendada, pendiente.** Quita el aviso de SmartScreen en la **primera** instalación. Las actualizaciones no lo muestran, porque el archivo descargado por el programa no lleva la marca «de Internet». Requiere un certificado: Azure Trusted Signing (unos 10 USD/mes) o un OV/EV de una CA. El flujo deja el paso preparado (ver `docs/PUBLICAR_VERSIONES.md`).

## 4. Consecuencias

- **Más fácil:** publicar (una etiqueta), saber qué versión hay en cada equipo, que la usuaria actualice sin perder lo que está haciendo y confiar en que lo descargado es auténtico.
- **Más difícil:** **hay que custodiar la clave privada.** Si se pierde, las instalaciones existentes no aceptarán versiones nuevas y habrá que reinstalar con el instalador. Los datos se conservan. Está respaldada fuera del repositorio y en el secreto de GitHub.
- **Transición:** las 1.0.x reciben la 1.1.0 con su mecanismo antiguo (la Release sigue publicando el `.exe` y el `.sha256`). Desde la 1.1.0 todo pasa por el instalador verificado. Las 2.0.x, que según quien mantiene la herramienta no existen, solo se actualizan instalando a mano.
- **Por revisar:** firma Authenticode cuando haya presupuesto, y marcar una versión como obligatoria si alguna vez hay una corrección urgente de cálculo.

## 5. Acciones

1. [x] `src/actualizacion/`: manifiesto firmado, descarga reanudable y verificada, estado, actualizador separado y rollback.
2. [x] Apartado «Acerca de» (versión, desarrollador y actualizaciones) y aviso lateral, con los mismos estilos.
3. [x] Instalador: versión, reparación, bloqueo de versiones viejas, `SetupMutex` y limpieza de cachés al desinstalar.
4. [x] `publicar.yml` por etiqueta, con prueba del instalador y manifiesto firmado. `ci.yml` para cada push.
5. [x] `CHANGELOG.md`, `scripts/publicar.ps1` y `docs/PUBLICAR_VERSIONES.md`.
6. [x] Pruebas: unitarias en `cargo test` y de extremo a extremo con instalaciones reales (`docs/evidencias/PRUEBAS_ACTUALIZACION.md`).
7. [ ] Firma Authenticode (cuando haya certificado).
