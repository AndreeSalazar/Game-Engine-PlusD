[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$export = Join-Path $repo 'tools/capture/NievesImpacto.ps1'
$opts = @{First=12;Last=12;Seed=21;Hit='left';NoParticles=$true;ValidateVulkan=$true}
$dir = @(& $export @opts)[-1]
$controlDir = @(& $export @opts -NoLiveCut)[-1]
$againDir = @(& $export @opts)[-1]
$fx = Get-Content -LiteralPath "$dir/timeline.jsonl" | ConvertFrom-Json
$ctrl = Get-Content -LiteralPath "$controlDir/timeline.jsonl" | ConvertFrom-Json
$again = Get-Content -LiteralPath "$againDir/timeline.jsonl" | ConvertFrom-Json
if ($fx.mesh_cuts -ne 1 -or !$fx.mesh_cut -or $ctrl.mesh_cut -or $ctrl.mesh_cuts -ne 0 -or
    $fx.wall.pattern -ne $ctrl.wall.pattern -or $fx.pieces.Count -ne $ctrl.pieces.Count+1) {
    throw 'Cut did not change the actual body topology'
}
$cut = $fx.mesh_cut
$sum = $cut.child_volumes_m3[0] + $cut.child_volumes_m3[1]
if ([Math]::Abs($sum - $cut.source_volume_m3) -gt $cut.source_volume_m3*0.001) {
    throw 'Runtime cut did not conserve solid volume'
}
$lo = $fx.pieces | Where-Object {$_.id -eq $cut.parent}
$hi = $fx.pieces | Where-Object {$_.id -eq $cut.created}
if (!$lo.detached -or !$hi.detached -or ($lo.offset_m -join ',') -eq ($hi.offset_m -join ',') -or
    $fx.contacts_accumulated -lt 1 -or
    (Get-FileHash "$dir/impacto-012.png").Hash -eq (Get-FileHash "$controlDir/impacto-012.png").Hash) {
    throw 'The new child bodies did not move or render independently'
}
if (($fx|ConvertTo-Json -Depth 10 -Compress) -ne ($again|ConvertTo-Json -Depth 10 -Compress)) {
    throw 'Runtime cut is not reproducible for the same seed and impact'
}
# Compare the wall below the left cluster, not the live trees outside it.
Add-Type -AssemblyName System.Drawing
$on = [Drawing.Bitmap]::new("$dir/impacto-012.png")
$off = $null
$changed = 0
try {
    $off = [Drawing.Bitmap]::new("$controlDir/impacto-012.png")
    if ($on.Width -ne $off.Width -or $on.Height -ne $off.Height) { throw 'Different image sizes' }
    for ($y=[int]($on.Height*0.48); $y -lt [int]($on.Height*0.63); $y+=2) {
        for ($x=[int]($on.Width*0.245); $x -lt [int]($on.Width*0.37); $x+=2) {
            $p=$on.GetPixel($x,$y); $q=$off.GetPixel($x,$y)
            if ([math]::Abs($p.R-$q.R)+[math]::Abs($p.G-$q.G)+[math]::Abs($p.B-$q.B) -gt 34) { $changed++ }
        }
    }
}
finally {
    $on.Dispose()
    if ($off) { $off.Dispose() }
}
if ($changed -lt 30) { throw "No visible mesh split in the lower left of the wall: $changed samples" }
$project = Join-Path $repo 'projects/Test 3D World/Labs/Nieves'
$exe = Join-Path $repo 'target/release/plusd-vulkan.exe'
$prior = $env:PLUSD_VK_VALIDATION
$sync = $env:VK_LAYER_VALIDATE_SYNC
try {
    $env:PLUSD_VK_VALIDATION='1'
    $env:VK_LAYER_VALIDATE_SYNC='1'
    $log = @(& $exe --nieves $project --fracture-wall --fracture-check --mute 2>&1)
    $log | Set-Content -LiteralPath (Join-Path $dir 'walk.log')
    if ($LASTEXITCODE -or ($log -match 'Validation Error|VUID-|SYNC-HAZARD')) {
        $log | Out-Host
        throw 'Vulkan walk failed'
    }
    $walk = $log | Where-Object {[string]$_ -match 'nieves_fracture_check'} | ConvertFrom-Json
    if ($walk.mesh_cuts -ne 1 -or $walk.contacts -lt 1 -or
        $walk.blocked_m[1]-$walk.end_m[1] -lt 1.4) {
        throw 'Live cutting did not preserve the walkable breach and collisions'
    }
}
finally {
    $env:PLUSD_VK_VALIDATION=$prior
    $env:VK_LAYER_VALIDATE_SYNC=$sync
}
[pscustomobject]@{
    enabled=$dir
    control=$controlDir
    bodies_before=$ctrl.pieces.Count
    bodies_after=$fx.pieces.Count
    cut=$cut
    visual_samples_changed=$changed
    walk_contacts=$walk.contacts
} | ConvertTo-Json -Depth 6 | Tee-Object -FilePath "$dir/verification.json"
