[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$repo=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$project=Join-Path $repo 'projects/Test 3D World/Labs/Nieves'
$target=Join-Path $repo 'target'
$out=Join-Path $target ('nieves-weather/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$null=New-Item -ItemType Directory -Path $out
$exe=Join-Path $target 'release/plusd-vulkan.exe'
$previous=$env:PLUSD_VK_VALIDATION
Push-Location $repo
try {
    & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan --target-dir $target
    if ($LASTEXITCODE -ne 0) { throw 'Build Vulkan fallido' }
    $env:PLUSD_VK_VALIDATION='1'
    $weather = foreach ($t in 0,22,49) {
        $png=Join-Path $out ("nieves-{0:D2}s.png" -f $t)
        $log=@(& $exe --nieves $project --weather-at $t --capture $png 2>&1 | Tee-Object "$png.log")
        if ($LASTEXITCODE -ne 0 -or ($log -match 'Validation Error|VUID-') -or !(Test-Path -LiteralPath $png)) {
            throw "Captura inválida a $t s"
        }
        $log | Where-Object { [string]$_ -match '^\{"fresh_snow_mm"' } | ConvertFrom-Json
    }
    if ($weather.Count -ne 3 -or $weather[0].fresh_snow_mm -ne 0 -or $weather[1].snowfall -lt 0.65 -or
        $weather[1].fresh_snow_mm -lt 8 -or $weather[2].wetness -lt 0.4 -or
        $weather[2].fresh_snow_mm -ge $weather[1].fresh_snow_mm) { throw 'Traza meteorológica incorrecta' }
    $hashes=@(Get-ChildItem -LiteralPath $out -Filter '*.png' | Get-FileHash | Select-Object -ExpandProperty Hash -Unique)
    if ($hashes.Count -ne 3) { throw 'El cuadro no cambia entre estados' }
    $weather | Format-Table seconds,snowfall,fresh_snow_mm,wetness
    Remove-Item Env:PLUSD_VK_VALIDATION
    foreach ($t in 0,22) {
        & $exe --nieves $project --weather-at $t --walk-check --mute 2>&1 | Tee-Object (Join-Path $out "paseo-$t.log")
        if ($LASTEXITCODE -ne 0) { throw "Paseo fallido ($t s)" }
    }
    $env:PLUSD_VK_VALIDATION='1'
    $tour = @(& $exe --nieves $project --weather-demo --tour-check --mute 2>&1 | Tee-Object (Join-Path $out 'frente-en-movimiento.log'))
    if ($LASTEXITCODE -ne 0 -or ($tour -match 'Validation Error|VUID-')) {
        throw 'El recorrido con frente dinámico falló'
    }
    $result=$tour | Where-Object { [string]$_ -match '^\{"api"' } | ConvertFrom-Json
    if ($result.checkpoints -ne 14 -or $result.weather.seconds -lt 9 -or
        $result.weather.fresh_snow_mm -le 0) {
        throw 'El frente no avanzó durante el recorrido completo'
    }
    $result | ConvertTo-Json -Depth 4 | Write-Host
    Write-Host "Evidencia: $out"
}
finally {
    $env:PLUSD_VK_VALIDATION=$previous
    Pop-Location
}
