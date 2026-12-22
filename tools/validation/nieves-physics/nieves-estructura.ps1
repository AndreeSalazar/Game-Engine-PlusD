[CmdletBinding()]
param([switch]$SkipWalk)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$out = Join-Path $repo ('target/nieves-estructura/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$project = Join-Path $repo 'projects/Test 3D World/Labs/Nieves'
$exe = Join-Path $repo 'target/release/plusd-vulkan.exe'
$null = New-Item -ItemType Directory -Path $out
$oldValidation = $env:PLUSD_VK_VALIDATION
$oldSync = $env:VK_LAYER_VALIDATE_SYNC

function Invoke-Sample([string]$Name, [int]$Frame, [string[]]$Flags) {
    $base = @('--nieves',$project,'--collapse-demo','--fracture-volume','--structural-load',
        '--fracture-seed','21','--fracture-hit','left','--weather-at','0','--snow-off','--no-fracture-fx','--mute')
    $png = Join-Path $out "$Name.png"
    $rows = @(& $exe @base @Flags --fracture-frame $Frame --capture $png 2>&1)
    $code = $LASTEXITCODE
    $rows | Set-Content -LiteralPath (Join-Path $out "$Name.log") -Encoding utf8
    if ($code -or !(Test-Path -LiteralPath $png) -or $rows -match 'Validation Error|VUID-|SYNC-HAZARD') {
        throw "Native capture $Name failed; see $out"
    }
    $frameJson = @($rows | Where-Object {[string]$_ -match '"type":"nieves_impact_frame"'})
    if ($frameJson.Count -ne 1) { throw "Missing frame JSON: $Name" }
    $row = $frameJson[0] | ConvertFrom-Json
    $s = $row.structure_load
    if ($null -eq $s -or $row.physics_ticks -ne 2*$Frame -or
        [math]::Abs($s.reaction_n - 9.81*$s.attached_mass_kg - $s.applied_load_n) -gt 0.005 -or
        @($s.links | Where-Object {$_.area_m2 -le 0 -or $_.capacity_n -le 0}).Count) {
        throw "Invalid load or joint telemetry: $Name"
    }
    return $row
}
Push-Location $repo
try {
    cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
    if ($LASTEXITCODE) { throw 'Native Vulkan build failed' }
    $env:PLUSD_VK_VALIDATION = '1'
    $env:VK_LAYER_VALIDATE_SYNC = '1'
    $control = Invoke-Sample 'intacto' 180 @('--structural-control','--structural-overlay')
    $before = Invoke-Sample 'extraccion' 1 @()
    $early = Invoke-Sample 'sobrecarga' 8 @('--structural-overlay')
    $fall = Invoke-Sample 'liberacion' 30 @()
    $rest = Invoke-Sample 'reposo' 300 @('--structural-overlay')
    $repeat = Invoke-Sample 'repeticion' 300 @()
    $stone = Invoke-Sample 'piedra' 300 @('--fracture-material','stone')
    $wood = Invoke-Sample 'madera' 300 @('--fracture-material','wood')
    $pressureSmall = Invoke-Sample 'presion-ligera' 300 @('--structural-pressure','1000')
    $pressureEarly = Invoke-Sample 'presion-activa' 1 @('--structural-pressure','7500','--structural-overlay')
    $pressureLate = Invoke-Sample 'presion-fallo' 300 @('--structural-pressure','7500','--structural-overlay')
    $ps = $pressureSmall.structure_load
    $pe = $pressureEarly.structure_load
    $pl = $pressureLate.structure_load
    if ($ps.overload_breaks -or $ps.peak_ratio -ge 1 -or [math]::Abs($ps.applied_load_n-2160) -gt 0.01 -or
        $pe.overload_breaks -or $pe.peak_ratio -le 1 -or [math]::Abs($pe.applied_load_n-16200) -gt 0.01 -or
        $pl.input_breaks -or $null -ne $pl.withdrawn_support -or $pl.overload_breaks -ne 6 -or
        $pl.released_bodies -ne 6 -or $pl.peak_ratio -ge 1) {
        throw 'Pressure did not produce the expected gradual failure without altering supports'
    }
    $cs = $control.structure_load
    $es = $early.structure_load
    $rs = $rest.structure_load
    if ($cs.peak_ratio -gt 0.901 -or $cs.input_breaks -or $cs.overload_breaks -or $control.contacts_accumulated) {
        throw 'Intact fixture started failing without an intervention'
    }
    if ($before.structure_load.input_breaks -ne 1 -or $before.structure_load.overload_breaks -ne 0 -or
        @($before.pieces | Where-Object detached).Count -ne 1 -or $es.peak_ratio -le 1 -or $es.overload_breaks -lt 1 -or
        $es.released_bodies -ne 0 -or $early.pieces[$es.withdrawn_support].offset_m[2] -gt -0.25) {
        throw 'Did not reproduce extraction followed by delayed overload'
    }
    if ($rs.overload_breaks -ne 5 -or $rs.released_bodies -ne 6 -or $rs.peak_ratio -ge 1 -or $rest.sleeping -ne 7 -or
        $fall.contacts_accumulated -eq 0 -or
        @($rest.pieces | Where-Object {$_.detached -and $_.offset_m[1] -lt -0.2}).Count -eq 0 -or
        $rest.moving -ne 0 -or $rest.contacts_accumulated -eq 0) {
        throw 'No real fall and stable rubble after the load cascade'
    }
    if (($rest.structure_load | ConvertTo-Json -Depth 12 -Compress) -cne ($repeat.structure_load | ConvertTo-Json -Depth 12 -Compress) -or
        ($rest.pieces | ConvertTo-Json -Depth 12 -Compress) -cne ($repeat.pieces | ConvertTo-Json -Depth 12 -Compress)) {
        throw 'Fixed seed and load history did not replay'
    }
    if ($stone.structure_load.overload_breaks -le $rs.overload_breaks -or
        $wood.structure_load.overload_breaks -ne 0 -or $wood.structure_load.released_bodies -ne 0) {
        throw 'Expected contrast between stone, brick and wood was not reproduced'
    }

    $walk = $null
    if (!$SkipWalk) {
        $run = @(& (Join-Path $repo 'tools/launchers/nieves/NievesEstructura.cmd') --fracture-seed 21 --fracture-hit left --fracture-check --mute 2>&1)
        $code = $LASTEXITCODE
        $run | Set-Content -LiteralPath (Join-Path $out 'recorrido-validado.log') -Encoding utf8
        if ($code -or $run -match 'Validation Error|VUID-|SYNC-HAZARD') { throw 'Vulkan walking validation failed' }
        $env:PLUSD_VK_VALIDATION = $null
        $env:VK_LAYER_VALIDATE_SYNC = $null
        $run = @(& (Join-Path $repo 'tools/launchers/nieves/NievesEstructura.cmd') --fracture-seed 21 --fracture-hit left --fracture-check --mute 2>&1)
        $code = $LASTEXITCODE
        $run | Set-Content -LiteralPath (Join-Path $out 'recorrido.log') -Encoding utf8
        if ($code) { throw 'Native walking benchmark failed' }
        $walk = $run | Where-Object {[string]$_ -match '"type":"nieves_fracture_check"'} | Select-Object -Last 1 | ConvertFrom-Json
        if (!$walk -or $walk.structure_load.released_bodies -ne 6 -or !$walk.walk_route) {
            throw 'No completed player route after collapse'
        }
    }

    [ordered]@{
        intact_joints=$cs.intact_bonds; reaction_n=$cs.reaction_n
        brick_failures=$rs.failures; brick_rubble=$rest.sleeping
        stone_failures=$stone.structure_load.overload_breaks; wood_failures=$wood.structure_load.overload_breaks
        initial_roof_load_n=$pe.applied_load_n; loaded_wall_failures=$pl.overload_breaks
        walk_p95_ms=$walk.p95_ms; worst_ms=$walk.worst_frame_ms
        structural_active_tick_max_ms=$walk.structural_active_tick_max_ms; route=$walk.walk_route
    } | ConvertTo-Json -Depth 10 | Tee-Object -FilePath (Join-Path $out 'summary.json')
    Write-Output $out
}
finally {
    $env:PLUSD_VK_VALIDATION = $oldValidation
    $env:VK_LAYER_VALIDATE_SYNC = $oldSync
    Pop-Location
}
