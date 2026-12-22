[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$repo=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$export=Join-Path $repo 'tools/capture/NievesImpacto.ps1'
$out=Join-Path $repo ('target/nieves-cells-validation/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$null=New-Item -ItemType Directory -Path $out
function Capture([string]$material,[bool]$cells) {
    $opts=@{Collapse=$true;Cells=$cells;Material=$material;Seed=21;Hit='left';First=12;Last=12;NoParticles=$true;ValidateVulkan=$true}
    $dir=@(& $export @opts)[-1]
    [pscustomobject]@{
        png = Join-Path $dir 'impacto-012.png'
        row = Get-Content -LiteralPath "$dir/timeline.jsonl" | ConvertFrom-Json
    }
}
$control=Capture 'brick' $false
$brick=Capture 'brick' $true
$again=Capture 'brick' $true
$stone=Capture 'stone' $true
$wood=Capture 'wood' $true
$expected=4
foreach($trial in @($brick,$stone,$wood)){
    $row=$trial.row
    if($row.mesh_cut.mode -ne 'voronoi_xy' -or $row.convex_prisms -ne $expected -or
        $row.mesh_cut.oblique_cap_faces -lt 2 -or $row.mesh_cut.overlapping_envelopes -lt 1 -or
        $row.contacts_accumulated -lt 1){
        throw "No closed oblique cells with real contacts for $expected fragments"
    }
    $sum=($row.mesh_cut.child_volumes_m3|Measure-Object -Sum).Sum
    if([Math]::Abs($sum-$row.mesh_cut.source_volume_m3) -gt $row.mesh_cut.source_volume_m3*.001){
        throw 'Cell volumes do not match their parent'
    }
    $expected=if($expected -eq 4){5}else{3}
}
if($control.row.mesh_cut.mode -or $control.row.wall.pattern -ne $brick.row.wall.pattern -or
    $brick.row.pieces.Count -ne $control.row.pieces.Count+2){
    throw 'Control and cells did not branch from the same wall into two and four pieces'
}
if(($brick.row|ConvertTo-Json -Depth 12 -Compress) -ne ($again.row|ConvertTo-Json -Depth 12 -Compress)){
    throw 'Repeated fracture did not reproduce the same bodies'
}
$a=[Drawing.Bitmap]::new($control.png);$b=$null;$changed=0
try{
    $b=[Drawing.Bitmap]::new($brick.png)
    if($a.Width -ne $b.Width -or $a.Height -ne $b.Height){throw 'Different camera sizes'}
    for($y=[int]($a.Height*.40);$y -lt $a.Height*.71;$y+=2){
        for($x=[int]($a.Width*.17);$x -lt $a.Width*.58;$x+=2){
            $p=$a.GetPixel($x,$y);$q=$b.GetPixel($x,$y)
            if([Math]::Abs($p.R-$q.R)+[Math]::Abs($p.G-$q.G)+[Math]::Abs($p.B-$q.B) -gt 34){$changed++}
        }
    }
}
finally{$a.Dispose();if($b){$b.Dispose()}}
if($changed -lt 100){throw "Shape did not visibly change in the fragment area: $changed"}
Copy-Item -LiteralPath $control.png -Destination "$out/corte-en-dos.png"
Copy-Item -LiteralPath $brick.png -Destination "$out/cuatro-celdas.png"
Copy-Item -LiteralPath $stone.png -Destination "$out/piedra.png"
Copy-Item -LiteralPath $wood.png -Destination "$out/madera.png"
$prior=$env:PLUSD_VK_VALIDATION
$sync=$env:VK_LAYER_VALIDATE_SYNC
try{
    $env:PLUSD_VK_VALIDATION='1'
    $env:VK_LAYER_VALIDATE_SYNC='1'
    $launcher=Join-Path $repo 'tools/launchers/nieves/NievesCeldas.cmd'
    $log=@(& $launcher --fracture-seed 7 --fracture-check --mute 2>&1)
    $log | Set-Content -LiteralPath "$out/walk.log"
    $walk=$log|Where-Object {$_ -match 'nieves_fracture_check'}|ConvertFrom-Json
    if($LASTEXITCODE -or ($log -match 'Validation Error|VUID-|SYNC-HAZARD') -or $walk.convex_prisms -ne 4 -or
        $walk.mesh_cuts -ne 1 -or $walk.contacts -lt 1 -or $walk.blocked_m[1]-$walk.end_m[1] -lt 1.4){
        $log|Out-Host
        throw 'Nieves did not preserve the walkable breach with the four real prism bodies'
    }
}
finally{
    $env:PLUSD_VK_VALIDATION=$prior
    $env:VK_LAYER_VALIDATE_SYNC=$sync
}
[pscustomobject]@{
    brick=$brick.row.mesh_cut
    stone=$stone.row.mesh_cut
    wood=$wood.row.mesh_cut
    visual_samples_changed=$changed
    walk=$walk
    evidence=$out
} | ConvertTo-Json -Depth 9 | Tee-Object -FilePath "$out/summary.json"
