[CmdletBinding()]
param([switch]$SkipBuild)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$prior = $env:PLUSD_VK_VALIDATION
$sync = $env:VK_LAYER_VALIDATE_SYNC
Push-Location $root
try {
    if (!$SkipBuild) {
        & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if ($LASTEXITCODE) { throw 'No compiló PlusD Vulkan' }
    }
    $env:PLUSD_VK_VALIDATION = '1'
    $env:VK_LAYER_VALIDATE_SYNC = '1'
    $folder = Join-Path $root ('target/nieves-variacion/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null = New-Item -ItemType Directory -Path $folder
    $flags = @('--nieves','projects/Test 3D World/Labs/Nieves','--collapse-demo','--fracture-volume','--fracture-seed','21','--fracture-frame','27')
    $samples = @()
    foreach ($name in 'patron-0','patron-1','patron-1-repetido') {
        $v = [string][int]($name -ne 'patron-0')
        $shot = Join-Path $folder "$name.png"
        $run = @(& target/release/plusd-vulkan.exe @flags --fracture-variation $v --capture $shot 2>&1)
        $code = $LASTEXITCODE
        $run | Set-Content -LiteralPath (Join-Path $folder "$name.log") -Encoding utf8
        $rows = @($run | Where-Object { [string]$_ -match 'nieves_impact_frame' })
        if ($code -or $run -match 'Validation Error|VUID-|SYNC-HAZARD' -or $rows.Count -ne 1 -or !(Test-Path -LiteralPath $shot)) {
            $run | Out-Host
            throw "Falló la captura $name"
        }
        $row = $rows[0] | ConvertFrom-Json
        $cut = $row.mesh_cut
        $sum = ($cut.child_volumes_m3 | Measure-Object -Sum).Sum
        if (!$cut -or $cut.variation -ne [int]$v -or $cut.children.Count -ne 5 -or
            [Math]::Abs($sum - $cut.source_volume_m3) -gt $cut.source_volume_m3 * 0.001) {
            throw "Corte inválido en $name"
        }
        $samples += @{ evidence = [string]$rows[0]; cut = $cut; hash = (Get-FileHash -LiteralPath $shot).Hash }
    }
    if ($samples[0].cut.seed -eq $samples[1].cut.seed -or $samples[0].hash -eq $samples[1].hash -or
        $samples[1].evidence -cne $samples[2].evidence) {
        throw 'Los patrones no variaron o no se pudo repetir el segundo'
    }
    $samples.cut | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath (Join-Path $folder 'resumen.json') -Encoding utf8
    Write-Host ("Mismo impacto: semillas de corte {0} y {1}; variante 1 repetida con el mismo estado." -f $samples[0].cut.seed,$samples[1].cut.seed)
    Write-Output $folder
} finally {
    Pop-Location
    $env:PLUSD_VK_VALIDATION = $prior
    $env:VK_LAYER_VALIDATE_SYNC = $sync
}
