[CmdletBinding()]
param([switch]$SkipBuild)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$envNames = 'PLUSD_VK_VALIDATION','VK_LAYER_VALIDATE_SYNC','PLUSD_COMPARAR_PASEO','PLUSD_VK_FRAMES'
$saved = @{}
foreach($name in $envNames){ $saved[$name] = [Environment]::GetEnvironmentVariable($name,'Process') }
Push-Location $root
try {
    if (!$SkipBuild) {
        cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if ($LASTEXITCODE) { throw 'No compila Vulkan nativo' }
    }
    $env:PLUSD_VK_VALIDATION = '1'
    $env:VK_LAYER_VALIDATE_SYNC = '1'
    $env:PLUSD_COMPARAR_PASEO = '1'
    $env:PLUSD_VK_FRAMES = $null
    $out = Join-Path $root ('target/nieves-fab-fracture/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null = New-Item -Path $out -ItemType Directory
    $reports = @{}
    foreach ($label in 'intacta','impacto-17','impacto-83','repetir-17') {
        $seed = if ($label -eq 'intacta') {'intact'} else {($label -split '-')[1]}
        $file = Join-Path $out "$label.png"
        $lines = @(& target/release/plusd-vulkan.exe --nieves 'projects/Test 3D World/Labs/Nieves' --refuge-interior --mute --snow-off --weather-at 0 --fab-fracture-shot $seed --capture $file 2>&1)
        $code = $LASTEXITCODE
        $lines | Set-Content -LiteralPath (Join-Path $out "$label.log") -Encoding UTF8
        if ($code -or $lines -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $file)) {
            $lines | Out-Host
            throw "Fallo en $label"
        }
        if ($seed -ne 'intact') {
            $report = $lines | Where-Object {[string]$_ -match '^\{'} | ConvertFrom-Json | Where-Object type -eq nieves_fab_fracture
            if (!$report -or $report.rock_moving -lt 1 -or $report.snow_moving -lt 1 -or $report.triangles -gt 32000) {
                $lines | Out-Host
                throw "Faltan roca o costra dinamicas, o se supero el presupuesto: $label"
            }
            $reports[$label]=$report
        }
    }
    if ($reports['impacto-17'].shape -ne $reports['repetir-17'].shape -or
        $reports['impacto-17'].shape -eq $reports['impacto-83'].shape) {
        throw 'La semilla no vario la geometria de forma reproducible'
    }
    $reports | ConvertTo-Json -Depth 4 | Tee-Object -FilePath (Join-Path $out 'resumen.json')
    $out
} finally {
    Pop-Location
    foreach($name in $envNames){ [Environment]::SetEnvironmentVariable($name,$saved[$name],'Process') }
}
