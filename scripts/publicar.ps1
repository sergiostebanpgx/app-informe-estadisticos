<#
.SYNOPSIS
  Publica una versión nueva de Informe Estadístico.

.DESCRIPTION
  1. Revisa que la rama sea main, que no haya cambios sin guardar y que esté al día con GitHub.
  2. Pone la versión en Cargo.toml (y Cargo.lock).
  3. Revisa que CHANGELOG.md tenga la sección "## [X.Y.Z]" (si no, mueve lo de "## [Sin publicar]" a ella).
  4. Corre formato, lints y pruebas.
  5. Hace el commit "Versión X.Y.Z", la etiqueta vX.Y.Z y, tras confirmar, sube ambos a GitHub.
  GitHub Actions (publicar.yml) compila, prueba, firma y publica la Release. Los equipos instalados la reciben solos.

.EXAMPLE
  .\scripts\publicar.ps1 -Version 1.1.1
#>
param(
  [Parameter(Mandatory)] [string] $Version,
  # Sube sin preguntar (para usarlo desde otra herramienta)
  [switch] $SinConfirmar
)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

function Fallar($m) { Write-Host "✗ $m" -ForegroundColor Red; exit 1 }
function Paso($m) { Write-Host "→ $m" -ForegroundColor Cyan }

if ($Version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') { Fallar "«$Version» no es MAYOR.MENOR.PARCHE (por ejemplo 1.1.1 o 1.2.0-beta.1)" }
$etiqueta = "v$Version"

Paso "Revisando el repositorio"
if ((git rev-parse --abbrev-ref HEAD) -ne 'main') { Fallar 'Publique desde la rama main' }
if (git status --porcelain) { Fallar 'Hay cambios sin guardar (git status). Haga commit o descártelos primero.' }
git fetch --quiet origin main --tags
if ((git rev-parse HEAD) -ne (git rev-parse origin/main)) { Fallar 'La rama main no está igual que en GitHub (haga git pull o git push primero)' }
if (git tag --list $etiqueta) { Fallar "La etiqueta $etiqueta ya existe" }

$cargo = Get-Content Cargo.toml -Raw -Encoding utf8
if ($cargo -notmatch '(?m)^version = "([^"]+)"') { Fallar 'No se encontró la versión en Cargo.toml' }
$anterior = $Matches[1]
Paso "Versión: $anterior → $Version"

# CHANGELOG: la sección de la versión, o lo que haya en «Sin publicar»
$log = Get-Content CHANGELOG.md -Raw -Encoding utf8
if ($log -notmatch "(?m)^## \[$([regex]::Escape($Version))\]") {
  $m = [regex]::Match($log, '(?ms)^## \[Sin publicar\]\s*\r?\n(.*?)(?=^## \[)')
  if (-not $m.Success -or -not $m.Groups[1].Value.Trim()) {
    Fallar "CHANGELOG.md no tiene la sección ## [$Version] ni cambios en ## [Sin publicar]. Escriba qué cambia y vuelva a intentarlo."
  }
  $fecha = Get-Date -Format 'yyyy-MM-dd'
  $log = $log.Remove($m.Index, $m.Length).Insert($m.Index, "## [Sin publicar]`n`n## [$Version] - $fecha`n`n$($m.Groups[1].Value.Trim())`n`n")
  [IO.File]::WriteAllText((Resolve-Path CHANGELOG.md), $log, [Text.UTF8Encoding]::new($false))
  Paso "CHANGELOG.md: «Sin publicar» pasa a ## [$Version] - $fecha"
}

if ($anterior -ne $Version) {
  $cargo = [regex]::Replace($cargo, '(?m)^version = "[^"]+"', "version = `"$Version`"", 1)
  [IO.File]::WriteAllText((Resolve-Path Cargo.toml), $cargo, [Text.UTF8Encoding]::new($false))
}
cargo update --workspace --offline --quiet
if ($LASTEXITCODE -ne 0) { Fallar 'No se pudo actualizar Cargo.lock' }

Paso 'Formato, lints y pruebas'
cargo fmt --check;                          if ($LASTEXITCODE -ne 0) { Fallar 'cargo fmt --check (corra cargo fmt)' }
cargo clippy --all-targets -- -D warnings;  if ($LASTEXITCODE -ne 0) { Fallar 'cargo clippy' }
cargo test --quiet;                         if ($LASTEXITCODE -ne 0) { Fallar 'cargo test' }

git add Cargo.toml Cargo.lock CHANGELOG.md
git diff --cached --quiet
$hayCambios = $LASTEXITCODE -ne 0
if ($hayCambios) { git commit --quiet -m "Versión $Version" }   # si ya estaban al día, se etiqueta el commit actual
git tag -a $etiqueta -m "Informe Estadístico $Version"
Paso "Etiqueta $etiqueta creada$(if ($hayCambios) { ' (con el commit «Versión ' + $Version + '»)' })"

if (-not $SinConfirmar) {
  $r = Read-Host "¿Subir a GitHub y publicar $etiqueta? (s/n)"
  if ($r -notmatch '^[sS]') {
    $deshacer = if ($hayCambios) { "git tag -d $etiqueta; git reset --soft HEAD~1" } else { "git tag -d $etiqueta" }
    Write-Host "No se subió nada. Para deshacer: $deshacer"
    exit 0
  }
}
git push --quiet origin main
git push --quiet origin $etiqueta
Write-Host "✓ Publicando $etiqueta. Siga el avance en: https://github.com/sergiostebanpgx/app-informe-estadisticos/actions" -ForegroundColor Green
