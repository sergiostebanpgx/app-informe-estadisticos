# Informe Estadístico: instalación y actualizaciones automáticas

## Cómo funciona
```
push a main ──► GitHub Actions (.github/workflows/publicar.yml)
                 cargo fmt --check · clippy -D warnings · cargo test
                 calcula la versión: mayor.menor de Cargo.toml (1.0) y el parche siguiente al último publicado
                 compila InformeEstadistico.exe con esa versión (1.0.0, 1.0.1, …)
                 calcula su SHA-256 y compila el instalador (Inno Setup)
                 crea la Release v1.0.N con: InformeEstadistico-instalador.exe, el .exe y su .sha256
                                   │
equipo del colegio: al abrir el programa instalado
  └► GET api.github.com/repos/sergiostebanpgx/app-informe-estadisticos/releases/latest
       ¿versión mayor que la propia? ─no─► abre normalmente
                 │ sí
       «Hay una versión nueva» (cambios de la publicación) ─ Ahora no ─► abre; aviso en la barra lateral
                 │ Actualizar ahora
       descarga .exe y .sha256 → verifica SHA-256 → reemplaza el .exe → reabre la versión nueva
```
- Solo los cambios que tocan algo distinto de `docs/` y archivos `.md` publican versión.
- Si una publicación falla en la revisión o en las pruebas, no se crea la Release y nadie recibe esa versión.
- La pregunta ocurre **solo al abrir** el programa, antes de levantar el servidor: nunca interrumpe una generación ni un formulario (ADR-003).
- Las notas de cada publicación listan los cambios desde la anterior (los mensajes de los commits) en la sección «Cambios», que es lo que muestra la pregunta. GitHub conserva todas las publicaciones, la última primero.
- Sin internet, o si GitHub no responde en unos segundos, el programa abre con la versión instalada.
- El ejecutable anterior queda como `InformeEstadistico.exe.anterior` hasta el siguiente inicio.
- La consulta no envía datos del colegio: es la página pública de versiones del repositorio.

## Dónde queda cada cosa
| Qué | Dónde |
|---|---|
| Programa | `%LOCALAPPDATA%\Programs\InformeEstadistico\` (con `instalado.txt`, que lo marca como instalación). Abre en su propia ventana (WebView2, el motor de Edge incluido en Windows 10 y 11) |
| Datos, reportes y plantilla | `Documentos\Informe Estadistico\` (`datos\`, `reportes\`, `plantilla\` y el formato oficial, que el programa trae dentro y escribe si falta). Si existe la carpeta del nombre anterior `Documentos\Estadistico F-COL-31\` y no la nueva, se sigue usando esa |
| Accesos | Menú Inicio: «Informe Estadístico» y «Carpeta de datos de Informe Estadístico»; escritorio: «Informe Estadístico» (siempre; las instalaciones 1.0.0 lo crean al actualizarse) |

Desinstalar (Configuración → Aplicaciones) quita el programa y deja los datos.

## Pasar de una copia anterior a la instalación
El instalador pide (opcional) el archivo `datos\estadisticos.db` de la carpeta anterior y copia `datos\`, `reportes\` y `plantilla\` a Documentos, solo si ahí no hay datos todavía. La carpeta anterior queda igual, como respaldo.

## Desarrollo
- `cargo build` produce versiones `x.y.z-dev`, que nunca se actualizan solas. Una copia sin `instalado.txt` tampoco.
- `--sin-actualizar` o la variable `FCOL31_SIN_ACTUALIZAR=1` desactivan la revisión en una instalación.
- `cargo test --lib consulta_github -- --ignored` consulta la API real de GitHub.

## Limitaciones
- **La prueba integral con Excel no corre en GitHub** (no hay Excel en sus servidores): antes de hacer push de cambios en la generación, corra `cargo test --release --test integral -- --ignored` en un equipo con Excel.
- **Para subir la versión mayor o menor** (1.1.0, 2.0.0) cambie `version` en `Cargo.toml`; el parche vuelve a empezar en 0.
- **Las instalaciones de la versión 2.0.2** (numeración anterior) no reciben las 1.0.x, porque 2.0.2 es mayor; se actualizan instalando de nuevo con el instalador (los datos se conservan).
- **Compilar en un equipo con el toolchain GNU**: la ventana necesita `WebView2Loader.dll` junto al `.exe` (`scripts\compilar.bat` la copia). La publicación de GitHub usa MSVC y la lleva dentro del ejecutable.
- **Sin firma de código**, Windows SmartScreen avisa al ejecutar el instalador la primera vez («Más información → Ejecutar de todas formas»). Las actualizaciones posteriores no pasan por el instalador.
- **El repositorio es público y no contiene datos de estudiantes**: `datos/`, `reportes/`, el F-COL-31 real y los archivos de prueba generados están en `.gitignore`. El instalador y las Releases solo llevan el programa, el formato oficial en blanco, la plantilla y los logos; cada equipo guarda sus propios datos en Documentos.
