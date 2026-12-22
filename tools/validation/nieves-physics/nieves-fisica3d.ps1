[CmdletBinding()]
param([switch]$SkipWalk)
$ErrorActionPreference='Stop'
$repo=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$export=Join-Path $repo 'tools/capture/NievesImpacto.ps1'
$out=Join-Path $repo ('target/nieves-fisica3d-validation/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$null=New-Item -ItemType Directory -Path $out
function Capture([string]$material,[bool]$volume,[int]$frame) {
    $opts=@{Collapse=$true;Volume=$volume;Cells=(!$volume);Material=$material;Seed=21;Hit='left';
        First=$frame;Last=$frame;NoParticles=$true;ValidateVulkan=$true}
    $dir=@(& $export @opts)[-1]
    return [pscustomobject]@{png=(Join-Path $dir ('impacto-{0:D3}.png' -f $frame));
        row=(Get-Content -LiteralPath "$dir/timeline.jsonl" | ConvertFrom-Json)}
}
$control=Capture 'brick' $false 24
$brick=Capture 'brick' $true 24
$again=Capture 'brick' $true 24
$stone=Capture 'stone' $true 24
$wood=Capture 'wood' $true 24
$late=Capture 'brick' $true 600
$checks=@(
    @{case=$brick;count=5},
    @{case=$stone;count=6},
    @{case=$wood;count=4}
)
foreach($test in $checks) {
    $r=$test.case.row
    $cut=$r.mesh_cut
    if($cut.mode -ne 'voronoi_xyz' -or $cut.children.Count -ne $test.count -or
        $r.volumetric_fragments -ne $test.count -or $cut.depth_cells -lt 2 -or
        $cut.depth_cap_pairs -lt 2 -or $cut.oblique_cap_faces -lt 4 -or $r.contacts_accumulated -lt 1) {
        throw "Volume/depth/contact validation failed for $($test.count) fragments"
    }
    $sum=($cut.child_volumes_m3|Measure-Object -Sum).Sum
    if([math]::Abs($sum-$cut.source_volume_m3) -gt $cut.source_volume_m3*.001) {
        throw 'The cells did not preserve volume'
    }
    $swing=0.0
    foreach($id in $cut.children){
        $body=$r.pieces | Where-Object {$_.id -eq $id}
        $q=@($body.orientation_xyzw)
        if($q.Count -ne 4){throw 'Missing orientation'}
        $norm=[math]::Sqrt($q[0]*$q[0]+$q[1]*$q[1]+$q[2]*$q[2]+$q[3]*$q[3])
        if([math]::Abs($norm-1) -gt .001){throw 'Quaternion drift'}
        $swing=[math]::Max($swing,[math]::Sqrt($q[0]*$q[0]+$q[1]*$q[1]))
    }
    if($swing -lt .045){throw 'New fragments did not rotate out of the wall plane'}
}
if($control.row.wall.pattern -ne $brick.row.wall.pattern -or $control.row.mesh_cut.mode -ne 'voronoi_xy' -or
    $brick.row.pieces.Count -ne $control.row.pieces.Count+1){
    throw 'Control and volume did not start with the same wall and distinct split counts'
}
if(($brick.row|ConvertTo-Json -Depth 12 -Compress) -ne ($again.row|ConvertTo-Json -Depth 12 -Compress)){
    throw 'The same 3D hit does not replay to the same fragment poses'
}
if($late.row.sleeping -lt 1){throw 'The rigid rubble never entered sleep'}
Copy-Item -LiteralPath $control.png -Destination "$out/celdas-plano.png"
Copy-Item -LiteralPath $brick.png -Destination "$out/ladrillo-volumen.png"
Copy-Item -LiteralPath $stone.png -Destination "$out/piedra-volumen.png"
Copy-Item -LiteralPath $wood.png -Destination "$out/madera-volumen.png"
Copy-Item -LiteralPath $late.png -Destination "$out/reposo-volumen.png"
$walk=$null
if(!$SkipWalk){
    $old=$env:PLUSD_VK_VALIDATION;$sync=$env:VK_LAYER_VALIDATE_SYNC
    try{
        $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
        $launcher=Join-Path $repo 'tools/launchers/nieves/NievesFisica3D.cmd'
        $log=@(& $launcher --fracture-seed 7 --fracture-check --mute 2>&1)
        $log|Set-Content -LiteralPath "$out/recorrido.log"
        if($LASTEXITCODE -or ($log -match 'Validation Error|VUID-|SYNC-HAZARD')){
            $log|Out-Host;throw 'The 3D walk or Vulkan validation failed'
        }
        $walk=$log|Where-Object {$_ -match 'nieves_fracture_check'}|ConvertFrom-Json
        if($walk.volumetric_fragments -lt 4 -or $walk.contacts -lt 1 -or $walk.blocked_m[1]-$walk.end_m[1] -lt 1.4) {
            throw 'The camera did not traverse the scene with real 3D fragments'
        }
    }finally{$env:PLUSD_VK_VALIDATION=$old;$env:VK_LAYER_VALIDATE_SYNC=$sync}
}
[pscustomobject]@{
    bricks=$brick.row.mesh_cut
    stone=$stone.row.mesh_cut
    wood=$wood.row.mesh_cut
    peak_out_of_plane_deg=$brick.row.peak_out_of_plane_deg
    sleeping_at_frame_600=$late.row.sleeping
    walk=$walk
    evidence=$out
} | ConvertTo-Json -Depth 9 | Tee-Object -FilePath "$out/summary.json"
