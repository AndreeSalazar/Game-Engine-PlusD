[CmdletBinding()]
param([switch]$SkipBuild)
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$validation=$env:PLUSD_VK_VALIDATION
$sync=$env:VK_LAYER_VALIDATE_SYNC
$replay=$env:PLUSD_COMPARAR_PASEO
$frames=$env:PLUSD_VK_FRAMES
Push-Location $root
try {
    if(!$SkipBuild){
        & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'No compiló Vulkan nativo'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1';$env:PLUSD_COMPARAR_PASEO='1';$env:PLUSD_VK_FRAMES=$null
    $dir=Join-Path $root ('target/nieves-interior/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $png=Join-Path $dir 'Nieves-Refugio-interior.png'
    $lines=@(& target/release/plusd-vulkan.exe --nieves 'projects/Test 3D World/Labs/Nieves' --refuge-interior-check --mute --snow-off --weather-at 0 --capture $png 2>&1)
    $code=$LASTEXITCODE
    $lines|Set-Content -LiteralPath (Join-Path $dir 'recorrido.log') -Encoding utf8
    $rows=$lines|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json
    $report=$rows|Where-Object type -eq nieves_refugio_interior
    if($code -or $lines -match 'Validation Error|SYNC-HAZARD|VUID-' -or !$report.door_blocked -or
       !$report.walked_inside -or !$report.chest_open -or !$report.lantern_off_on -or
       !(Test-Path -LiteralPath $png)) {
        $lines|Out-Host;throw 'El recorrido no verificó puerta, baúl y farol'
    }
    $report|ConvertTo-Json -Depth 5|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
    Write-Output $dir
} finally {
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$validation;$env:VK_LAYER_VALIDATE_SYNC=$sync
    $env:PLUSD_COMPARAR_PASEO=$replay;$env:PLUSD_VK_FRAMES=$frames
}
