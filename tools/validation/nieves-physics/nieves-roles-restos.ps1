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
    $folder = Join-Path $root ('target/nieves-roles/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null = New-Item -ItemType Directory -Path $folder
    $slot = Join-Path $folder 'ruina.json'
    $base = @('--nieves','projects/Test 3D World/Labs/Nieves','--fracture-proximity','--fracture-seed','21')
    function Invoke-Route($Name, $Flags) {
        $run = @(& target/release/plusd-vulkan.exe @base @Flags 2>&1)
        $code = $LASTEXITCODE
        $run | Set-Content -LiteralPath (Join-Path $folder "$Name.log") -Encoding utf8
        if ($code -or $run -match 'Validation Error|VUID-|SYNC-HAZARD') {
            $run | Out-Host
            throw "Falló el proceso $Name"
        }
        $run | Where-Object { [string]$_ -match '^\{' } | ConvertFrom-Json
    }
    $control = Invoke-Route control @('--fracture-check') | Where-Object type -eq nieves_fracture_check
    $rows = @(Invoke-Route roles @('--rubble-roles','--fracture-save',$slot,'--fracture-check'))
    $result = $rows | Where-Object type -eq nieves_fracture_check
    $wake = $rows | Where-Object type -eq nieves_role_wake
    $write = $rows | Where-Object type -eq nieves_ruins_written
    $load = Invoke-Route restaurar @('--rubble-roles','--fracture-save',$slot,'--fracture-restore-check') |
        Where-Object type -eq nieves_ruins_restored
    $roles = $result.rubble_roles
    $plain = $control.rubble_roles
    if (!$control -or !$result -or !$wake -or !$write -or !$load -or
        $roles.fixed -lt 1 -or $roles.visual -lt 1 -or $roles.sleeping -lt 1 -or $roles.active -ne 0 -or
        $roles.colliders -ge $plain.colliders -or $plain.colliders - $roles.colliders -ne $roles.visual -or
        $control.pieces -ne $result.pieces -or $control.walk_route -ne $result.walk_route -or
        ($control.blocked_m -join ',') -ne ($result.blocked_m -join ',') -or
        ($control.end_m -join ',') -ne ($result.end_m -join ',') -or
        $write.sector0.digest -ne $load.sector0.digest -or $load.sector0.impact_pending) {
        throw 'No coincide el recorrido, los roles o el guardado. Ver los logs.'
    }
    [ordered]@{control=$control; roles=$result; wake=$wake; saved=$write; restored=$load} |
        ConvertTo-Json -Depth 12 | Set-Content -LiteralPath (Join-Path $folder 'resumen.json') -Encoding utf8
    Write-Host ("Mismo recorrido: {0} -> {1} colliders, {2} fijos, {3} dormidos, {4} visuales." -f $plain.colliders,$roles.colliders,$roles.fixed,$roles.sleeping,$roles.visual)
    Write-Output $folder
} finally {
    Pop-Location
    $env:PLUSD_VK_VALIDATION = $prior
    $env:VK_LAYER_VALIDATE_SYNC = $sync
}
