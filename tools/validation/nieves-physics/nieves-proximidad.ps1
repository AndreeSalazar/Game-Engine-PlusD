[CmdletBinding()]
param([switch]$SkipBuild, [switch]$WithoutValidation)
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
    $env:PLUSD_VK_VALIDATION = if ($WithoutValidation) { $null } else { '1' }
    $env:VK_LAYER_VALIDATE_SYNC = if ($WithoutValidation) { $null } else { '1' }
    $folder = Join-Path $root ('target/nieves-proximidad/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null = New-Item -ItemType Directory -Path $folder
    $run = @(& target/release/plusd-vulkan.exe --nieves 'projects/Test 3D World/Labs/Nieves' --fracture-proximity --fracture-seed 21 --fracture-check 2>&1)
    $code = $LASTEXITCODE
    $run | Set-Content -LiteralPath (Join-Path $folder 'recorrido.log') -Encoding utf8
    if ($code -or $run -match 'Validation Error|VUID-|SYNC-HAZARD') {
        $run | Out-Host
        throw 'Falló el recorrido o la validación Vulkan'
    }
    $rows = @($run | Where-Object { [string]$_ -match '^\{' } | ConvertFrom-Json)
    $bands = @($rows | Where-Object type -eq nieves_proximity)
    $control = $rows | Where-Object type -eq nieves_proximity_control
    $result = $rows | Where-Object type -eq nieves_fracture_check
    $return = $rows | Where-Object type -eq nieves_proximity_return
    if (($bands.phase -join ',') -ne 'prepare,armed,active,distant,active' -or
        ($bands.collider -join ',') -ne 'shell,shell,pieces,none,pieces' -or
        !$control.armed_strong_rejected -or $control.dynamic_before -ne 0 -or $control.weak_detached -ne 0 -or
        !$result.blocked_m -or $result.sleeping -le 0 -or $result.moving -ne 0 -or
        !$return.same_poses -or $return.replayed_impact -or $return.colliders -le 0 -or
        !$return.render_resident_at_40m -or $return.distant_render_indices -le 0 -or $return.distant_colliders -ne 0) {
        $run | Out-Host
        throw 'Los estados no respetaron el contrato de proximidad'
    }
    [ordered]@{validation = !$WithoutValidation; bands = $bands; control = $control; result = $result; return = $return} |
        ConvertTo-Json -Depth 12 | Set-Content -LiteralPath (Join-Path $folder 'resumen.json') -Encoding utf8
    Write-Host ("Nieves: 3 fases, {0} dormidos, p95 {1:N2} ms, {2} colliders al volver" -f $result.sleeping,$result.p95_ms,$return.colliders)
    Write-Output $folder
} finally {
    Pop-Location
    $env:PLUSD_VK_VALIDATION = $prior
    $env:VK_LAYER_VALIDATE_SYNC = $sync
}
