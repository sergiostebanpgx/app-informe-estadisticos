# Motor de escritura sobre el formato oficial F-COL-31 usando Microsoft Excel (COM).
# Recibe un "trabajo" en JSON preparado por generador.py y devuelve un JSON de resultado.
# Este archivo se mantiene en ASCII: los nombres de hojas con tildes llegan dentro del JSON (UTF-8).
#
# Operaciones del trabajo (en este orden):
#   archivo     : ruta del .xlsx sobre el que se trabaja (una COPIA de la plantilla)
#   limpiar     : [{hoja, rango}]                      -> ClearContents (conserva formato)
#   eliminar    : [{hoja, desde, hasta}]               -> elimina filas (llegan de abajo hacia arriba)
#   insertar    : [{hoja, fila, cantidad}]             -> inserta filas copiando la fila superior (de abajo hacia arriba)
#   escribir    : [{hoja, celda, valor, texto}]        -> texto=true fuerza texto literal (fechas, documentos)
#   sin_color   : [{hoja, rango}]                      -> quita rellenos y deja la letra en color automatico
#   ajustar     : [{hoja, rango, filas:[...]}]         -> ajusta texto en el rango y el alto de las filas al contenido
#   hojas_nuevas: [{nombre, despues_de, anchos, altos, celdas, logos, area}] -> hojas de soporte
#   impresion   : [{hoja, area, ancho, alto}]          -> area de impresion y ajuste a paginas (se guarda)
#   guardar_como: ruta .xlsx                           -> guarda una copia convertida (listados .xls)
#   paginas     : {hoja, celda, plantilla}             -> escribe el numero real de paginas ({N})
#   leer        : [{clave, hoja, rango}]               -> devuelve valores calculados por Excel
#   guardar     : true/false
#   pdf         : {ruta, hojas:[...]}                  -> exporta las hojas indicadas a un PDF (despues de guardar)

param(
    [Parameter(Mandatory = $true)][string]$Trabajo,
    [Parameter(Mandatory = $true)][string]$Resultado
)

$ErrorActionPreference = 'Stop'
$job = Get-Content -Raw -Encoding UTF8 -Path $Trabajo | ConvertFrom-Json
$res = [ordered]@{ ok = $false; error = $null; paginas = $null; paginas_por_hoja = @{}; lecturas = @{}; avisos = @() }
$excel = $null
$wb = $null

# Asigna Value2 por reflexion: el adaptador COM de PowerShell fija el tipo de la propiedad
# segun la primera asignacion (texto) y luego falla con numeros.
function Asignar-Valor($rng, $v) {
    [void]$rng.GetType().InvokeMember('Value2', [Reflection.BindingFlags]::SetProperty, $null, $rng, [object[]]@(, $v))
}

function Convertir-Valor($v) {
    if ($null -eq $v) { return $null }
    if ($v -is [string]) { return $v }
    if ($v -is [bool]) { return $v }
    return [double]$v
}

# Crea una hoja nueva (hoja de soporte) a partir de una especificacion: anchos, altos, celdas
# (con combinacion, valor o formula, negrita, tamano, alineacion, bordes), logos e impresion.
function Crear-Hoja($wb, $s) {
    $despues = $wb.Worksheets.Item([string]$s.despues_de)
    $ws = $wb.Worksheets.Add([Type]::Missing, $despues)
    $ws.Name = [string]$s.nombre
    $ws.Cells.Font.Name = 'Arial'
    $ws.Cells.Font.Size = 10
    foreach ($a in @($s.anchos)) { $ws.Columns([string]$a[0]).ColumnWidth = [double]$a[1] }
    foreach ($h in @($s.altos)) { $ws.Rows([int]$h[0]).RowHeight = [double]$h[1] }
    foreach ($c in @($s.celdas)) {
        if ($null -eq $c) { continue }
        $r = $ws.Range([string]$c.rango)
        if ($c.combinar) { [void]$r.Merge() }
        if ($null -ne $c.valor) {
            $v = Convertir-Valor $c.valor
            if ($v -is [string] -and $v.StartsWith('=')) { $r.Cells.Item(1, 1).Formula = $v }
            elseif ($c.texto -and ($v -is [string])) { Asignar-Valor $r.Cells.Item(1, 1) ("'" + $v) }
            else { Asignar-Valor $r.Cells.Item(1, 1) $v }
        }
        $r.VerticalAlignment = -4108                                   # xlCenter
        if ($c.alinear -eq 'izquierda') { $r.HorizontalAlignment = -4131 }
        elseif ($c.alinear -eq 'derecha') { $r.HorizontalAlignment = -4152 }
        else { $r.HorizontalAlignment = -4108 }
        if ($c.ajustar) { $r.WrapText = $true }
        if ($c.negrita) { $r.Font.Bold = $true }
        if ($c.cursiva) { $r.Font.Italic = $true }
        if ($c.tam) { $r.Font.Size = [double]$c.tam }
        if ($c.borde) { $r.Borders.LineStyle = 1; $r.Borders.Weight = 2 }   # xlContinuous, xlThin
        if ($c.linea_abajo) { $b = $r.Borders.Item(9); $b.LineStyle = 1; $b.Weight = 2 }   # xlEdgeBottom
    }
    foreach ($l in @($s.logos)) {
        if ($null -eq $l -or -not (Test-Path ([string]$l.archivo))) { continue }
        $rg = $ws.Range([string]$l.rango)
        $w = [double]$l.ancho; $h = [double]$l.alto
        $escala = [Math]::Min(1.0, [Math]::Min(($rg.Width - 6) / $w, ($rg.Height - 6) / $h))
        $w = $w * $escala; $h = $h * $escala
        [void]$ws.Shapes.AddPicture([string]$l.archivo, 0, -1, $rg.Left + ($rg.Width - $w) / 2, $rg.Top + ($rg.Height - $h) / 2, $w, $h)
    }
    $ps = $ws.PageSetup
    $ps.PrintArea = [string]$s.area
    $ps.Orientation = 1
    $ps.Zoom = $false
    $ps.FitToPagesWide = 1
    $ps.FitToPagesTall = 1
    $ps.CenterHorizontally = $true
    $ps.LeftMargin = $excel.InchesToPoints(0.236); $ps.RightMargin = $excel.InchesToPoints(0.236)
    $ps.TopMargin = $excel.InchesToPoints(0.748); $ps.BottomMargin = $excel.InchesToPoints(0.748)
    $ps.PaperSize = 9                                                  # A4, como el formato
    return $ws
}

function Contar-Paginas($ws) {
    $n = $null
    try { $n = [int]$ws.PageSetup.Pages.Count } catch { $n = $null }
    if ($null -eq $n -or $n -lt 1) {
        try { $n = [int]$ws.HPageBreaks.Count + 1 } catch { $n = 1 }
    }
    return $n
}

try {
    $excel = New-Object -ComObject Excel.Application
    $excel.Visible = $false
    $excel.DisplayAlerts = $false
    $excel.ScreenUpdating = $false
    $excel.EnableEvents = $false
    $excel.AskToUpdateLinks = $false

    # Open(Filename, UpdateLinks=0, ReadOnly = no se va a guardar)
    $soloLectura = -not [bool]$job.guardar
    $wb = $excel.Workbooks.Open([string]$job.archivo, 0, $soloLectura)

    foreach ($c in @($job.limpiar)) {
        if ($null -eq $c) { continue }
        [void]$wb.Worksheets.Item([string]$c.hoja).Range([string]$c.rango).ClearContents()
    }

    foreach ($d in @($job.eliminar)) {
        if ($null -eq $d) { continue }
        $ws = $wb.Worksheets.Item([string]$d.hoja)
        [void]$ws.Range("$([int]$d.desde):$([int]$d.hasta)").EntireRow.Delete(-4162)   # xlShiftUp
    }

    foreach ($i in @($job.insertar)) {
        if ($null -eq $i) { continue }
        $ws = $wb.Worksheets.Item([string]$i.hoja)
        $f = [int]$i.fila
        $n = [int]$i.cantidad
        $alto = $ws.Rows($f - 1).RowHeight
        # Shift = xlShiftDown (-4121), CopyOrigin = xlFormatFromLeftOrAbove (0)
        [void]$ws.Range("$($f):$($f + $n - 1)").EntireRow.Insert(-4121, 0)
        # Se copia explicitamente la fila modelo (formato, bordes y listas desplegables) sobre las
        # filas nuevas: Excel no siempre toma el formato de la fila superior. Copy con destino no usa
        # el portapapeles. Los valores copiados se sobrescriben despues con los datos reales.
        [void]$ws.Rows($f - 1).Copy($ws.Range("$($f):$($f + $n - 1)"))
        for ($k = 0; $k -lt $n; $k++) { $ws.Rows($f + $k).RowHeight = $alto }
    }

    foreach ($e in @($job.escribir)) {
        if ($null -eq $e) { continue }
        $rng = $wb.Worksheets.Item([string]$e.hoja).Range([string]$e.celda)
        $v = Convertir-Valor $e.valor
        if ($null -eq $v -or ($v -is [string] -and $v -eq '')) {
            [void]$rng.ClearContents()
        }
        elseif ($e.texto -and ($v -is [string])) {
            # El apostrofo inicial obliga a Excel a guardar texto literal sin cambiar el formato de la celda.
            Asignar-Valor $rng ("'" + $v)
        }
        else {
            Asignar-Valor $rng $v
        }
    }

    # Blanco y negro: sin rellenos de color y letra en color automatico (bordes intactos)
    foreach ($s in @($job.sin_color)) {
        if ($null -eq $s) { continue }
        $rng = $wb.Worksheets.Item([string]$s.hoja).Range([string]$s.rango)
        $rng.Interior.Pattern = -4142          # xlNone
        $rng.Font.ColorIndex = -4105           # xlAutomatic
    }

    # Ajuste de texto y alto de fila al contenido (nunca menor que el alto original)
    foreach ($a in @($job.ajustar)) {
        if ($null -eq $a) { continue }
        $ws = $wb.Worksheets.Item([string]$a.hoja)
        $ws.Range([string]$a.rango).WrapText = $true
        foreach ($f in @($a.filas)) {
            $fila = $ws.Rows([int]$f)
            $original = $fila.RowHeight
            [void]$fila.AutoFit()
            if ($fila.RowHeight -lt $original) { $fila.RowHeight = $original }
        }
    }

    # Hojas de soporte (Conteo, Genero, Edad) despues de las hojas oficiales indicadas
    foreach ($s in @($job.hojas_nuevas)) {
        if ($null -eq $s) { continue }
        $nueva = Crear-Hoja $wb $s
        $res.paginas_por_hoja[[string]$s.nombre] = Contar-Paginas $nueva
    }
    if ($null -ne $job.hojas_nuevas) { [void]$wb.Worksheets.Item(1).Activate() }

    $excel.CalculateFull()

    # Configuracion de impresion que se guarda en el archivo
    foreach ($p in @($job.impresion)) {
        if ($null -eq $p) { continue }
        $ws = $wb.Worksheets.Item([string]$p.hoja)
        $ps = $ws.PageSetup
        $ps.PrintArea = [string]$p.area
        $ps.Orientation = 1                    # xlPortrait (Instructivo: orientacion vertical)
        $ps.Zoom = $false
        $ps.FitToPagesWide = [int]$p.ancho
        if ([int]$p.alto -gt 0) { $ps.FitToPagesTall = [int]$p.alto } else { $ps.FitToPagesTall = $false }
        $res.paginas_por_hoja[[string]$p.hoja] = Contar-Paginas $ws
    }

    if ($null -ne $job.paginas) {
        $ws = $wb.Worksheets.Item([string]$job.paginas.hoja)
        $n = Contar-Paginas $ws
        $res.paginas = $n
        Asignar-Valor $ws.Range([string]$job.paginas.celda) ([string]$job.paginas.plantilla).Replace('{N}', [string]$n)
    }

    foreach ($l in @($job.leer)) {
        if ($null -eq $l) { continue }
        $val = $wb.Worksheets.Item([string]$l.hoja).Range([string]$l.rango).Value2
        $filas = @()
        if ($val -is [System.Array]) {
            for ($r = 1; $r -le $val.GetLength(0); $r++) {
                $fila = @()
                for ($c = 1; $c -le $val.GetLength(1); $c++) { $fila += , $val[$r, $c] }
                $filas += , $fila
            }
        }
        else { $filas = @(, @($val)) }
        $res.lecturas[[string]$l.clave] = $filas
    }

    if ($job.guardar) { $wb.Save() }

    # Conversion de formato (por ejemplo, listado .xls de Syscolegios a .xlsx)
    if ($job.guardar_como) { $wb.SaveAs([string]$job.guardar_como, 51) }   # xlOpenXMLWorkbook

    if ($null -ne $job.pdf) {
        $nombres = [object[]]@($job.pdf.hojas | ForEach-Object { [string]$_ })
        $wb.Worksheets.Item($nombres).Select()
        # Type = xlTypePDF (0), Quality = xlQualityStandard (0), IncludeDocProperties, IgnorePrintAreas=false
        $excel.ActiveSheet.ExportAsFixedFormat(0, [string]$job.pdf.ruta, 0, $true, $false)
    }

    $res.ok = $true
}
catch {
    $res.error = $_.Exception.Message + ' (linea ' + $_.InvocationInfo.ScriptLineNumber + ': ' + $_.InvocationInfo.Line.Trim() + ')'
}
finally {
    if ($null -ne $wb) { try { $wb.Close($false) } catch {} ; [void][Runtime.InteropServices.Marshal]::ReleaseComObject($wb) }
    if ($null -ne $excel) { try { $excel.Quit() } catch {} ; [void][Runtime.InteropServices.Marshal]::ReleaseComObject($excel) }
    [GC]::Collect()
    [GC]::WaitForPendingFinalizers()
}

$res | ConvertTo-Json -Depth 8 | Set-Content -Encoding UTF8 -Path $Resultado
