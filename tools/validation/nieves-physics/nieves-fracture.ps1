[CmdletBinding()]
param([ValidateRange(1,4)][int] $StressLoad=4)
$ErrorActionPreference='Stop'
$repo=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$project=Join-Path $repo 'projects/Test 3D World/Labs/Nieves'
$out=Join-Path $repo ('target/nieves-fractura/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$null=New-Item -Type Directory $out
$exe=Join-Path $repo 'target/release/plusd-vulkan.exe'
$v=$env:PLUSD_VK_VALIDATION; $timing=$env:PLUSD_GPU_TIMINGS
Push-Location $repo
try {
    & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
    if ($LASTEXITCODE) { throw 'Falló el build de Nieves Vulkan.' }
    $env:PLUSD_VK_VALIDATION='1'
    foreach ($mode in 'intact','broken') {
        $path=Join-Path $out "$mode.png"
        $log=@(& $exe --nieves $project --fracture-preview $mode --weather-at 22 --capture $path 2>&1 | Tee-Object "$path.log")
        if ($LASTEXITCODE -or ($log -match 'Validation Error|VUID-') -or !(Test-Path -LiteralPath $path)) {
            throw "Falló la captura $mode"
        }
    }
    if ((Get-FileHash (Join-Path $out 'intact.png')).Hash -eq (Get-FileHash (Join-Path $out 'broken.png')).Hash){
        throw 'La estructura intacta y la fracturada se ven idénticas.'
    }
    $env:PLUSD_GPU_TIMINGS='1'
    foreach ($load in (@(1,$StressLoad) | Select-Object -Unique)) {
        $log=@(& $exe --nieves $project --fracture-check --weather-at 22 --snow-load $load --mute 2>&1 |
            Tee-Object (Join-Path $out "gpu-x$load.log"))
        if ($LASTEXITCODE -or ($log -match 'Validation Error|VUID-')) {
            $log | Out-Host
            throw "Falló el recorrido con carga GPU x$load"
        }
        $result=$log | Where-Object {[string]$_ -match '^\{"blocked_m"'} | ConvertFrom-Json
        if ($result.generated -ne 1 -or $result.dynamic -lt 1 -or $result.contacts -lt 1 -or
            $result.broken_bonds -lt 1 -or ($result.blocked_m[1]-$result.end_m[1]) -lt 1.7 -or $result.end_m[1] -gt 6.0) {
            throw "No se verificó el cruce después de la fractura x$load"
        }
        $result | ConvertTo-Json -Depth 5 | Write-Host
    }
    Write-Host "Evidencia: $out"
}
finally {
    $env:PLUSD_VK_VALIDATION=$v
    $env:PLUSD_GPU_TIMINGS=$timing
    Pop-Location
}
