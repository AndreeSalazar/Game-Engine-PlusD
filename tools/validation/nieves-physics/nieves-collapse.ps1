[CmdletBinding()]
param([ValidateRange(1,5)][int]$Runs=2)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$repo=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$export=Join-Path $repo 'tools/capture/NievesImpacto.ps1'
$project=Join-Path $repo 'projects/Test 3D World/Labs/Nieves'
$exe=Join-Path $repo 'target/release/plusd-vulkan.exe'
$out=Join-Path $repo ('target/nieves-collapse-validation/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$null=New-Item -ItemType Directory $out
function Compare-Ground([string]$a,[string]$b) {
    $left=[Drawing.Bitmap]::new($a)
    $right=$null
    try {
        $right=[Drawing.Bitmap]::new($b)
        if ($left.Width -ne $right.Width -or $left.Height -ne $right.Height) {throw 'Different image sizes'}
        $changed=0
        for ($y=[int]($left.Height*.455);$y -lt $left.Height*.81;$y+=3) {
            for ($x=[int]($left.Width*.18);$x -lt $left.Width*.64;$x+=3) {
                $p=$left.GetPixel($x,$y);$q=$right.GetPixel($x,$y)
                if ([Math]::Abs($p.R-$q.R)+[Math]::Abs($p.G-$q.G)+[Math]::Abs($p.B-$q.B) -gt 22){$changed++}
            }
        }
        $changed
    }
    finally {$left.Dispose();if($right){$right.Dispose()}}
}
$materialRows=@()
foreach($m in 'brick','stone','wood') {
    $dir=@(& $export -Collapse -Material $m -Seed 21 -Hit center -Power 5.5 -First 24 -Last 24 -ValidateVulkan)[-1]
    $row=Get-Content -LiteralPath "$dir/timeline.jsonl"|ConvertFrom-Json
    $minRoll=if($m -eq 'stone'){0.02}else{5.0}
    if ($row.detached -lt 1 -or $row.peak_roll_deg -lt $minRoll -or $row.angular_contacts -lt 1 -or $row.snow_marks -lt 1) {
        throw "Degenerate material collapse $m"
    }
    $materialRows+= [PSCustomObject]@{material=$m;data=$row}
    Copy-Item -LiteralPath "$dir/impacto-024.png" -Destination "$out/$m.png"
    Copy-Item -LiteralPath "$dir/timeline.jsonl" -Destination "$out/$m.jsonl"
}
if (@($materialRows|ForEach-Object {$_.data.wall.pattern}|Select-Object -Unique).Count -ne 3) {
    throw 'Material changes did not generate three distinct shapes'
}
if ($materialRows[0].data.detached -le $materialRows[1].data.detached -or
    @($materialRows[0].data.pieces|Where-Object {$_.detached -and !$_.chipped}).Count -lt 1) {
    throw 'Brick should release some whole units, and stone should keep more attached under the same hit'
}
$opts=@{Collapse=$true;Material='brick';Seed=7;Hit='left';First=72;Last=72;NoParticles=$true;ValidateVulkan=$true}
$wet=@(& $export @opts)[-1]
$off=@(& $export @opts -NoSnow)[-1]
$a=Get-Content -LiteralPath "$wet/timeline.jsonl"|ConvertFrom-Json
$b=Get-Content -LiteralPath "$off/timeline.jsonl"|ConvertFrom-Json
if ($a.snow_marks -lt 1 -or $b.snow_marks -ne 0) {throw 'No genuine snow contact marks'}
$marks=$a.snow_marks
$a.snow_marks=0
if (($a|ConvertTo-Json -Depth 10 -Compress) -ne ($b|ConvertTo-Json -Depth 10 -Compress)) {
    throw 'Snow shading changed the rigid-body simulation'
}
$pixels=Compare-Ground "$wet/impacto-072.png" "$off/impacto-072.png"
if($pixels -lt 35){throw "Missing snow shading changes under the debris: $pixels"}
Copy-Item -LiteralPath "$wet/impacto-072.png" -Destination "$out/nieve-reactiva.png"
Copy-Item -LiteralPath "$off/impacto-072.png" -Destination "$out/nieve-control.png"
$checks=@()
$prior=$env:PLUSD_VK_VALIDATION;$sync=$env:VK_LAYER_VALIDATE_SYNC
try {
    foreach($i in 0..$Runs) {
        $env:PLUSD_VK_VALIDATION=if($i -eq 0){'1'}else{$null}
        $env:VK_LAYER_VALIDATE_SYNC=if($i -eq 0){'1'}else{$null}
        $log=@(& $exe --nieves $project --collapse-demo --fracture-seed 7 --fracture-check --mute 2>&1|
            Tee-Object -FilePath "$out/walk-$i.log")
        if($LASTEXITCODE -or ($log -match 'Validation Error|SYNC-HAZARD|VUID-')){
            $log|Out-Host;throw "Walk $i failed"
        }
        $row=$log|Where-Object {$_ -match 'nieves_fracture_check'}|ConvertFrom-Json
        if($row.rolled_deg -lt 25 -or $row.rubble_transfers -lt 1 -or $row.snow_marks -lt 1 -or
            $row.blocked_m[1]-$row.end_m[1] -lt 1.4 -or $row.impact_frame_ms -le 0){
            throw 'No contact, impulse transfer, physical traversal or frame timing'
        }
        if($i -gt 0){$checks+=$row}
    }
}
finally {$env:PLUSD_VK_VALIDATION=$prior;$env:VK_LAYER_VALIDATE_SYNC=$sync}
[PSCustomObject]@{
    snow_marks=$marks
    snow_samples_changed=$pixels
    material_detached=@($materialRows|ForEach-Object {$_.data.detached})
    measurements=$checks
    evidence=$out
}|ConvertTo-Json -Depth 6|Tee-Object -FilePath "$out/summary.json"
