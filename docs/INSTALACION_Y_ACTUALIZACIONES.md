# Instalación y actualizaciones automáticas

## Cómo funciona
```
push a main ──► GitHub Actions (.github/workflows/publicar.yml)
                 cargo fmt --check · clippy -D warnings · cargo test
                 compila EstadisticoF-COL-31.exe con la versión 2.0.<n.º de ejecución>
                 calcula su SHA-256 y compila el instalador (Inno Setup)
                 crea la Release v2.0.N con: instalador, .exe y .exe.sha256
                                   │
equipo del colegio: al abrir el programa instalado
  └► GET api.github.com/repos/sergiostebanpgx/app-informe-estadisticos/releases/latest
       ¿versión mayor que la propia? ─no─► abre normalmente
                 │ sí
       descarga .exe y .sha256 → verifica SHA-256 → reemplaza el .exe → reabre la versión nueva
```
- Solo los cambios que tocan algo distinto de `docs/` y archivos `.md` publican versión.
- Si una publicación falla en la revisión o en las pruebas, no se crea la Release y nadie recibe esa versión.
- La actualización ocurre **solo al abrir** el programa, antes de levantar el servidor: nunca interrumpe una generación ni un formulario.
- Sin internet, o si GitHub no responde en unos segundos, el programa abre con la versión instalada.
- El ejecutable anterior queda como `EstadisticoF-COL-31.exe.anterior` hasta el siguiente inicio.
- La consulta no envía datos del colegio: es la página pública de versiones del repositorio.

## Dónde queda cada cosa
| Qué | Dónde |
|---|---|
| Programa | `%LOCALAPPDATA%\Programs\EstadisticoF-COL-31\` (con `instalado.txt`, que lo marca como instalación) |
| Datos, reportes y plantilla | `Documentos\Estadistico F-COL-31\` (`datos\`, `reportes\`, `plantilla\` y el formato oficial) |
| Accesos | Menú Inicio: «Estadístico F-COL-31» y «Carpeta de datos…»; escritorio (opcional) |

Desinstalar (Configuración → Aplicaciones) quita el programa y deja los datos.

## Pasar de una copia anterior a la instalación
El instalador pide (opcional) el archivo `datos\estadisticos.db` de la carpeta anterior y copia `datos\`, `reportes\` y `plantilla\` a Documentos, solo si ahí no hay datos todavía. La carpeta anterior queda igual, como respaldo.

## Desarrollo
- `cargo build` produce versiones `x.y.z-dev`, que nunca se actualizan solas. Una copia sin `instalado.txt` tampoco.
- `--sin-actualizar` o la variable `FCOL31_SIN_ACTUALIZAR=1` desactivan la revisión en una instalación.
- `cargo test --lib consulta_github -- --ignored` consulta la API real de GitHub.

## Limitaciones
- **La prueba integral con Excel no corre en GitHub** (no hay Excel en sus servidores): antes de hacer push de cambios en la generación, corra `cargo test --release --test integral -- --ignored` en un equipo con Excel.
- **Sin firma de código**, Windows SmartScreen avisa al ejecutar el instalador la primera vez («Más información → Ejecutar de todas formas»). Las actualizaciones posteriores no pasan por el instalador.
- **El repositorio es público y no contiene datos de estudiantes**: `datos/`, `reportes/`, el F-COL-31 real y los archivos de prueba generados están en `.gitignore`. El instalador y las Releases solo llevan el programa, el formato oficial en blanco, la plantilla y los logos; cada equipo guarda sus propios datos en Documentos.
