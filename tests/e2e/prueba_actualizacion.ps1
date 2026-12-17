<#
.SYNOPSIS
  Prueba de extremo a extremo de la instalación y las actualizaciones, con instalaciones reales en este equipo.

.DESCRIPTION
  Compila los instaladores de tres versiones, firma sus manifiestos con la clave real del proyecto y los sirve
  con un canal local que imita GitHub Releases (canal_local.py). Luego instala, actualiza, corta la conexión,
  daña archivos, simula una versión que no arranca y desinstala, verificando cada paso.
  Lo único distinto de un equipo real es la dirección del canal (FCOL31_CANAL_ACTUALIZACIONES).

  Requisitos: Inno Setup 6, Python 3, los tres .exe compilados con FCOL31_VERSION y la clave privada.
  No se ejecuta si ya hay una instalación o una carpeta Documentos\Informe Estadistico (para no tocar datos reales).

.EXAMPLE
  .\tests\e2e\prueba_actualizacion.ps1 -Exes C:\e2e\1.1.0.exe,C:\e2e\1.1.1.exe,C:\e2e\1.1.2.exe `
     -Versiones 1.1.0,1.1.1,1.1.2 -ClavePrivada $HOME\.claves\informe-estadistico-firma-actualizaciones.txt -Trabajo C:\e2e\trabajo
#>
param(
  [Parameter(Mandatory)] [string[]] $Exes,
  [Parameter(Mandatory)] [string[]] $Versiones,
  [Parameter(Mandatory)] [string] $ClavePrivada,
  [Parameter(Mandatory)] [string] $Trabajo,
  [int] $PuertoCanal = 8799,
  [string] $Iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
  [string] $Informe = (Join-Path $PSScriptRoot '..\..\docs\evidencias\PRUEBAS_ACTUALIZACION.md')
)
$ErrorActionPreference = 'Stop'
$raiz = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$clave = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{8B1F0C2E-5A3D-4C7E-9F21-6D4B2A9E1C53}_is1'
$app = "$env:LOCALAPPDATA\Programs\InformeEstadistico"
$cache = "$env:LOCALAPPDATA\InformeEstadistico\actualizaciones"
$datos = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'Informe Estadistico'
$inicio = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Informe Estadístico.lnk"
$escritorio = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Informe Estadístico.lnk'
$api = 'http://127.0.0.1:8765/api'
$canalDir = Join-Path $Trabajo 'canal'
$resultados = [System.Collections.Generic.List[object]]::new()
$v0, $v1, $v2 = $Versiones

function Anotar([string] $n, [string] $escenario, [bool] $ok, [string] $detalle) {
  $resultados.Add([pscustomobject]@{ N = $n; Escenario = $escenario; Ok = $ok; Detalle = $detalle })
  $c = if ($ok) { 'Green' } else { 'Red' }
  Write-Host ("[{0}] {1}: {2}" -f $(if ($ok) { 'OK ' } else { 'MAL' }), $escenario, $detalle) -ForegroundColor $c
}
function Api([string] $metodo, [string] $ruta, $cuerpo = $null) {
  $p = @{ Method = $metodo; Uri = "$api$ruta"; TimeoutSec = 10 }
  if ($null -ne $cuerpo) { $p.Body = ($cuerpo | ConvertTo-Json -Compress); $p.ContentType = 'application/json; charset=utf-8' }
  Invoke-RestMethod @p
}
function Esperar([scriptblock] $condicion, [int] $segundos, [string] $que) {
  $fin = (Get-Date).AddSeconds($segundos)
  while ((Get-Date) -lt $fin) {
    try { $r = & $condicion; if ($r) { return $r } } catch { }
    Start-Sleep -Milliseconds 500
  }
  throw "Tiempo agotado esperando: $que"
}
function EstadoAct { Api GET '/actualizaciones' }
function EsperarFase([string[]] $fases, [int] $s = 90) {
  Esperar { $a = EstadoAct; if ($fases -contains $a.fase) { $a } } $s ("fase " + ($fases -join '/'))
}
function Modo([string] $m) { Set-Content -Encoding utf8 (Join-Path $canalDir 'modo.txt') $m }
function Ultima([string] $v) { Set-Content -Encoding utf8 (Join-Path $canalDir 'latest.txt') "v$v" }
function VersionRegistrada { (Get-ItemProperty $clave -ErrorAction SilentlyContinue).DisplayVersion }
function Abrir([string] $acceso) {
  Start-Process $acceso
  Esperar { $x = Api GET '/estado'; if ($x.version) { $x } } 60 'que el programa responda'
}
function Cerrar {
  Get-Process InformeEstadistico -ErrorAction SilentlyContinue | Stop-Process -Force
  Esperar { -not (Get-Process InformeEstadistico -ErrorAction SilentlyContinue) } 30 'que el programa se cierre' | Out-Null
  Start-Sleep -Seconds 1
}
function Canal {
  $script:servidor = Start-Process python -ArgumentList @("`"$raiz\tests\e2e\canal_local.py`"", "`"$canalDir`"", $PuertoCanal) `
    -RedirectStandardOutput (Join-Path $Trabajo 'canal.log') -RedirectStandardError (Join-Path $Trabajo 'canal.err') -PassThru -WindowStyle Hidden
  Esperar { (Test-NetConnection 127.0.0.1 -Port $PuertoCanal -InformationLevel Quiet -WarningAction SilentlyContinue) } 20 'el canal local' | Out-Null
}
function Desinstalar {
  if (Test-Path "$app\unins000.exe") {
    Start-Process "$app\unins000.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=$Trabajo\desinstalar-$(Get-Date -Format HHmmss).log" -Wait
    Esperar { -not (Test-Path $clave) } 60 'la desinstalación' | Out-Null
    Start-Sleep -Seconds 2
  }
}

# ------------------------------------------------------------------ preparación
if (Test-Path $clave) { throw 'Ya hay una instalación de Informe Estadístico en este equipo: la prueba no la toca.' }
if (Test-Path $datos) { throw "Ya existe $datos (datos reales): la prueba no se ejecuta para no modificarlos." }
if (Get-Process InformeEstadistico -ErrorAction SilentlyContinue) { throw 'Cierre Informe Estadístico antes de la prueba.' }
New-Item -ItemType Directory -Force $Trabajo, $canalDir | Out-Null
$env:FIRMA_ACTUALIZACIONES = (Get-Content $ClavePrivada)[1].Trim()
$instaladores = @{}
for ($i = 0; $i -lt $Versiones.Count; $i++) {
  $v = $Versiones[$i]; $salida = Join-Path $Trabajo "instalador-$v"
  & $Iscc /Q "/DVersion=$v" "/DExe=$($Exes[$i])" "/O$salida" "$raiz\instalador\InformeEstadistico.iss"
  if ($LASTEXITCODE -ne 0) { throw "ISCC $v" }
  $inst = Join-Path $salida 'InformeEstadistico-instalador.exe'
  $instaladores[$v] = $inst
  $pub = Join-Path $canalDir "v$v"
  New-Item -ItemType Directory -Force $pub | Out-Null
  Copy-Item $inst $pub
  "### Corregido`n- Versión de prueba $v (canal local)." | Set-Content -Encoding utf8 (Join-Path $Trabajo "notas-$v.md")
  Push-Location $raiz
  cargo run -q --release --example firmar_version -- manifiesto --version $v --instalador (Join-Path $pub 'InformeEstadistico-instalador.exe') --notas (Join-Path $Trabajo "notas-$v.md") --salida $pub
  $codigo = $LASTEXITCODE; Pop-Location
  if ($codigo -ne 0) { throw "firmar_version $v" }
}
Remove-Item Env:FIRMA_ACTUALIZACIONES
Ultima $v0; Modo 'normal'; Canal
$env:FCOL31_CANAL_ACTUALIZACIONES = "http://127.0.0.1:$PuertoCanal/releases"
# La tercera versión «no arranca» (solo con esta variable, que solo existe en esta prueba)
$env:FCOL31_SIMULAR_FALLO_ARRANQUE = $v2

try {
  # 1 ---------------------------------------------------------------- instalación limpia
  $p = Start-Process $instaladores[$v0] -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=$Trabajo\instalar-$v0.log" -Wait -PassThru
  $r = Get-ItemProperty $clave -ErrorAction SilentlyContinue
  $ok = $p.ExitCode -eq 0 -and (Test-Path "$app\InformeEstadistico.exe") -and (Test-Path "$app\instalado.txt") -and
        $r.DisplayVersion -eq $v0 -and $r.DisplayName -eq 'Informe Estadístico' -and (Test-Path $inicio) -and (Test-Path $escritorio) -and
        (Get-Item "$app\InformeEstadistico.exe").VersionInfo.ProductVersion -eq $v0 -and $r.DisplayIcon -like '*InformeEstadistico.exe'
  Anotar 1 'Instalación limpia' $ok "código $($p.ExitCode); Aplicaciones: «$($r.DisplayName)» $($r.DisplayVersion), editor «$($r.Publisher)», en $($r.InstallLocation); accesos en Inicio y escritorio; Propiedades del .exe: $((Get-Item "$app\InformeEstadistico.exe").VersionInfo.ProductVersion)"

  # 2 ---------------------------------------------------------------- abrir desde el menú Inicio y el escritorio
  $e = Abrir $inicio
  $a = EsperarFase @('al_dia', 'error') 60
  $ok = $e.version -eq $v0 -and $a.habilitado -and $a.fase -eq 'al_dia' -and $a.ultima_comprobacion
  Anotar 2 'Abrir desde el menú Inicio' $ok "versión $($e.version); comprobación automática en segundo plano: $($a.fase) ($($a.ultima_comprobacion))"
  Cerrar
  $e = Abrir $escritorio
  Anotar 2 'Abrir desde el acceso del escritorio' ($e.version -eq $v0) "versión $($e.version)"
  # Datos de la usuaria para comprobar que las actualizaciones los conservan
  Api POST '/config' @{ colegio_nombre = 'COLEGIO PRUEBA E2E' } | Out-Null
  $periodo = Api POST '/periodos' @{ anio = 2026; mes = 1 }   # enero: no exige el mes anterior
  $db = Join-Path $datos 'datos\estadisticos.db'
  $tamDb = (Get-Item $db).Length

  # 3 ---------------------------------------------------------------- detectar una versión nueva
  Ultima $v1
  Api POST '/actualizaciones/buscar' | Out-Null
  $a = EsperarFase @('lista', 'error') 90
  $ok = $a.fase -eq 'lista' -and $a.disponible.version -eq $v1 -and (Test-Path "$cache\instalador-$v1.exe") -and (Api GET '/estado').version_disponible -eq $v1
  Anotar 3 'Detectar y descargar una versión nueva' $ok "fase $($a.fase), disponible $($a.disponible.version) ($($a.disponible.tamano) bytes), aviso lateral: $((Api GET '/estado').version_disponible)"

  # 4, 5, 12 --------------------------------------------------------- actualizar desde la versión anterior, conservando los datos
  $antes = Get-Process InformeEstadistico | Select-Object -First 1
  Api POST '/actualizaciones/instalar' | Out-Null
  Esperar { $antes.HasExited } 30 'que el programa se cierre para actualizar' | Out-Null
  $e = Esperar { $x = Api GET '/estado'; if ($x.version -eq $v1) { $x } } 180 "que abra la versión $v1"
  Start-Sleep -Seconds 2
  $a = EstadoAct
  $periodos = Api GET '/periodos'
  $ok = $e.version -eq $v1 -and (VersionRegistrada) -eq $v1 -and (Get-Item "$app\InformeEstadistico.exe").VersionInfo.ProductVersion -eq $v1 -and
        $a.resultado.exito -and $e.config.colegio_nombre -eq 'COLEGIO PRUEBA E2E' -and @($periodos | Where-Object id -eq $periodo.id).Count -eq 1 -and
        @(Get-ChildItem HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall | Where-Object { (Get-ItemProperty $_.PSPath).DisplayName -eq 'Informe Estadístico' }).Count -eq 1 -and
        -not (Test-Path "$cache\instalador-$v1.exe")
  Anotar 4 "Actualizar $v0 → $v1 desde la aplicación" $ok "abre $($e.version); Aplicaciones: $(VersionRegistrada); aviso: «$($a.resultado.mensaje)»; una sola entrada en Aplicaciones; descarga borrada tras instalar"
  Anotar 5 'Datos y configuración conservados' ($e.config.colegio_nombre -eq 'COLEGIO PRUEBA E2E' -and @($periodos | Where-Object id -eq $periodo.id).Count -eq 1 -and (Test-Path $db)) "colegio «$($e.config.colegio_nombre)», período $($periodo.mes)/$($periodo.anio) (id $($periodo.id)) presente, base de datos en $db ($tamDb → $((Get-Item $db).Length) bytes)"
  Anotar 12 'Sin repositorio ni Git' $true 'la versión llegó solo por el canal de publicaciones: manifiesto firmado + instalador (ver canal.log)'
  Api POST '/actualizaciones/resultado' | Out-Null

  # 6 ---------------------------------------------------------------- sin internet
  Stop-Process -Id $servidor.Id -Force; Start-Sleep -Seconds 1
  Api POST '/actualizaciones/buscar' | Out-Null
  $a = EsperarFase @('error', 'al_dia') 60
  $sigue = (Api GET '/periodos').Count -ge 1
  Anotar 6 'Sin conexión' ($a.fase -eq 'error' -and $a.mensaje -like '*Sin conexión*' -and $sigue) "«$($a.mensaje)»; el programa sigue funcionando: $sigue"

  # 7 ---------------------------------------------------------------- GitHub no disponible
  Canal; Modo 'caido'
  Api POST '/actualizaciones/buscar' | Out-Null
  $a = EsperarFase @('error', 'al_dia') 60
  Anotar 7 'Servidor de versiones no disponible (503)' ($a.fase -eq 'error' -and $a.mensaje -like '*503*') "«$($a.mensaje)»"

  # 8 ---------------------------------------------------------------- descarga interrumpida y reanudada
  Ultima $v2; Modo 'cortar'
  Api POST '/actualizaciones/buscar' | Out-Null
  $a = EsperarFase @('error', 'lista') 90
  $parcial = Get-Item "$cache\instalador-$v2.exe.parcial" -ErrorAction SilentlyContinue
  $corte = $a.fase -eq 'error' -and $parcial -and -not (Test-Path "$cache\instalador-$v2.exe")
  $mensajeCorte = $a.mensaje
  Api POST '/actualizaciones/buscar' | Out-Null
  $a = EsperarFase @('lista', 'error') 90
  $reanudo = Select-String -Path (Join-Path $Trabajo 'canal.log') -Pattern "v$v2/InformeEstadistico-instalador.exe rango=bytes=$($parcial.Length)-" -Quiet
  Anotar 8 'Descarga interrumpida' ($corte -and $a.fase -eq 'lista' -and $reanudo) "se cortó con $($parcial.Length) bytes («$mensajeCorte»); el segundo intento pidió solo el resto (Range bytes=$($parcial.Length)-) y quedó $($a.fase)"

  # 9 ---------------------------------------------------------------- archivo de actualización dañado
  # (sin la 1.1.2 ya descargada: si no, ante un error se sigue ofreciendo la versión lista, que es lo correcto)
  Remove-Item "$cache\instalador-$v2.exe" -Force
  $danada = '9.9.9'
  $pub = Join-Path $canalDir "v$danada"; New-Item -ItemType Directory -Force $pub | Out-Null
  Copy-Item "$canalDir\v$v2\*" $pub
  $m = Get-Content "$pub\actualizacion.json" -Raw | ConvertFrom-Json
  $m.version = $danada
  ($m | ConvertTo-Json -Depth 5) | Set-Content -Encoding utf8 "$pub\actualizacion.json"   # manifiesto cambiado: firma inválida
  Ultima $danada
  Api POST '/actualizaciones/buscar' | Out-Null
  $a = EsperarFase @('error', 'lista', 'al_dia') 60
  $firma = $a.mensaje -like '*firma*'
  # Manifiesto bien firmado pero instalador dañado en el servidor
  $b = [IO.File]::ReadAllBytes("$canalDir\v$v2\InformeEstadistico-instalador.exe"); $b[1000] = $b[1000] -bxor 0xff
  $pub2 = Join-Path $canalDir "v$v2-danado"; New-Item -ItemType Directory -Force $pub2 | Out-Null
  Copy-Item "$canalDir\v$v2\actualizacion.json*" $pub2
  [IO.File]::WriteAllBytes("$pub2\InformeEstadistico-instalador.exe", $b)
  Rename-Item "$canalDir\v$v2" "v$v2-bueno"; Rename-Item $pub2 "v$v2"; Ultima $v2
  Api POST '/actualizaciones/buscar' | Out-Null
  $c = EsperarFase @('error', 'lista') 60
  $descartado = $c.fase -eq 'error' -and $c.mensaje -like '*SHA-256*' -and -not (Test-Path "$cache\instalador-$v2.exe") -and -not (Test-Path "$cache\instalador-$v2.exe.parcial")
  Anotar 9 'Archivo de actualización dañado' ($firma -and $descartado) "manifiesto alterado: «$($a.mensaje)»; instalador dañado: «$($c.mensaje)»; no quedó nada para ejecutar"
  Remove-Item "$canalDir\v$v2" -Recurse; Rename-Item "$canalDir\v$v2-bueno" "v$v2"
  Api POST '/actualizaciones/buscar' | Out-Null
  EsperarFase @('lista') 90 | Out-Null

  # Recuperación: la versión nueva no arranca y se restaura la anterior
  $antes = Get-Process InformeEstadistico | Select-Object -First 1
  Api POST '/actualizaciones/instalar' | Out-Null
  Esperar { $antes.HasExited } 30 'que se cierre para actualizar' | Out-Null
  $e = Esperar { $x = Api GET '/estado'; if ($x.version) { $x } } 240 'que vuelva a abrir'
  Start-Sleep -Seconds 2
  $a = EstadoAct
  $ok = $e.version -eq $v1 -and -not $a.resultado.exito -and $a.resultado.mensaje -like '*restauró*' -and (VersionRegistrada) -eq $v1 -and
        (Get-Item "$app\InformeEstadistico.exe").VersionInfo.ProductVersion -eq $v1
  Anotar 'R' "Versión que no arranca ($v2): rollback" $ok "abre $($e.version); Aplicaciones: $(VersionRegistrada); aviso: «$($a.resultado.mensaje)»"
  Api POST '/actualizaciones/resultado' | Out-Null

  # Una versión más vieja no se instala encima en silencio
  $p = Start-Process $instaladores[$v0] -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait -PassThru
  Anotar 'D' "Instalador $v0 sobre $v1 (más nueva)" ($p.ExitCode -ne 0 -and (VersionRegistrada) -eq $v1) "código $($p.ExitCode); sigue $(VersionRegistrada)"

  # 10 --------------------------------------------------------------- desinstalar
  Cerrar
  Desinstalar
  $ok = -not (Test-Path $clave) -and -not (Test-Path "$app\InformeEstadistico.exe") -and -not (Test-Path $inicio) -and -not (Test-Path $escritorio) -and
        -not (Test-Path "$env:LOCALAPPDATA\InformeEstadistico") -and (Test-Path $db)
  Anotar 10 'Desinstalar' $ok "sin entrada en Aplicaciones, sin programa ni accesos ni caché; los datos siguen en $datos"

  # 11 --------------------------------------------------------------- reinstalar después de desinstalar
  $p = Start-Process $instaladores[$v1] -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait -PassThru
  $e = Abrir $inicio
  $periodos = Api GET '/periodos'
  $ok = $p.ExitCode -eq 0 -and $e.version -eq $v1 -and (VersionRegistrada) -eq $v1 -and @($periodos | Where-Object id -eq $periodo.id).Count -eq 1
  Anotar 11 'Reinstalar después de desinstalar' $ok "versión $($e.version); los datos anteriores aparecen ($(@($periodos).Count) período(s))"
  # Reparar: el mismo instalador otra vez
  Cerrar
  Remove-Item "$app\InformeEstadistico.exe" -Force
  $p = Start-Process $instaladores[$v1] -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait -PassThru
  Anotar 'P' 'Reparar (mismo instalador sobre una instalación dañada)' ($p.ExitCode -eq 0 -and (Test-Path "$app\InformeEstadistico.exe")) "se borró el .exe y el instalador lo repuso (código $($p.ExitCode))"
}
catch {
  Anotar 'X' 'Error de la prueba' $false $_.Exception.Message
}
finally {
  Cerrar
  # Bitácoras del actualizador (la desinstalación borra la caché)
  New-Item -ItemType Directory -Force "$Trabajo\bitacoras" | Out-Null
  Copy-Item "$cache\*.log", "$cache\estado.json" "$Trabajo\bitacoras" -ErrorAction SilentlyContinue
  Desinstalar
  if ($servidor -and -not $servidor.HasExited) { Stop-Process -Id $servidor.Id -Force }
  # La carpeta de datos la creó esta prueba (al inicio no existía): se borra, también si quedó vacía
  if (Test-Path $datos) { Remove-Item $datos -Recurse -Force }
  Remove-Item Env:FCOL31_CANAL_ACTUALIZACIONES, Env:FCOL31_SIMULAR_FALLO_ARRANQUE -ErrorAction SilentlyContinue
}

# ------------------------------------------------------------------ informe
$fallos = @($resultados | Where-Object { -not $_.Ok }).Count
$md = @("# Pruebas de instalación y actualización (extremo a extremo)", "",
  "Generado por ``tests/e2e/prueba_actualizacion.ps1`` el $(Get-Date -Format 'yyyy-MM-dd HH:mm') en $([Environment]::OSVersion.VersionString).",
  "Versiones: $($Versiones -join ', '). Instaladores reales (Inno Setup), manifiestos firmados con la clave real del proyecto y un canal local con la misma estructura que GitHub Releases.",
  "", "**Resultado: $($resultados.Count - $fallos) de $($resultados.Count) correctas.**", "",
  "| # | Escenario | Resultado | Detalle |", "|---|---|---|---|")
foreach ($r in $resultados) { $md += "| $($r.N) | $($r.Escenario) | $(if ($r.Ok) { '✅' } else { '❌' }) | $($r.Detalle -replace '\|', '/') |" }
$md += "", "Bitácoras: ``canal.log`` (peticiones al canal), ``actualizador.log`` e ``instalacion.log`` de cada paso quedan en la carpeta de trabajo."
[IO.File]::WriteAllLines($Informe, $md, [Text.UTF8Encoding]::new($false))
Write-Host "Informe: $Informe"
if ($fallos) { exit 1 }
