[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$export = Join-Path $repo 'tools/capture/NievesImpacto.ps1'
# The same entry point the user runs. Sample early, middle and late frames.
$series = & $export -First 0 -Last 150 -Step 6 -Baked -ValidateVulkan
if ($LASTEXITCODE) { throw 'Export failed' }
$series = @($series)[-1]
$noFx = & $export -First 12 -Last 12 -NoParticles -Baked -ValidateVulkan
$noFx = @($noFx)[-1]
$flat = & $export -First 12 -Last 12 -NoParticles -Flat -Baked -ValidateVulkan
$flat = @($flat)[-1]
$repeat = & $export -First 12 -Last 12 -Baked -ValidateVulkan
$repeat = @($repeat)[-1]
$rows = @(Get-Content -LiteralPath "$series/timeline.jsonl" | ForEach-Object {$_ | ConvertFrom-Json})
if ($rows.Count -ne 26 -or $rows[0].contacts_accumulated -ne 0 -or
    $rows[-1].contacts_accumulated -le $rows[2].contacts_accumulated -or
    $rows[-1].particle_candidates -ne 0 -or $rows[2].particle_candidates -ne 224) {
    throw 'The impact does not progress or expire at the expected simulation ticks'
}
$same = Get-Content -LiteralPath "$repeat/timeline.jsonl" | ConvertFrom-Json
if (($same|ConvertTo-Json -Depth 10 -Compress) -ne ($rows[2]|ConvertTo-Json -Depth 10 -Compress)) {
    throw 'Replaying the same frame did not reproduce its simulation'
}
foreach ($dir in $noFx,$flat) {
    $row = Get-Content -LiteralPath "$dir/timeline.jsonl" | ConvertFrom-Json
    $row.particle_candidates = $same.particle_candidates
    if (($row|ConvertTo-Json -Depth 10 -Compress) -ne ($same|ConvertTo-Json -Depth 10 -Compress)) {
        throw 'Disabling a visual layer modified simulated bodies or contacts'
    }
}
function Compare-Region([string]$left,[string]$right) {
    $a = [Drawing.Bitmap]::new($left)
    $b = $null
    try {
        $b = [Drawing.Bitmap]::new($right)
        if ($a.Width -ne $b.Width -or $a.Height -ne $b.Height) { throw 'Different sizes' }
        $n=0
        for ($y=[int]($a.Height*0.30); $y -lt [int]($a.Height*0.76); $y+=3) {
            for ($x=[int]($a.Width*0.18); $x -lt [int]($a.Width*0.77); $x+=3) {
                $p=$a.GetPixel($x,$y); $q=$b.GetPixel($x,$y)
                if ([math]::Abs($p.R-$q.R)+[math]::Abs($p.G-$q.G)+[math]::Abs($p.B-$q.B) -gt 26) { $n++ }
            }
        }
        $n
    }
    finally {
        $a.Dispose()
        if ($b) {$b.Dispose()}
    }
}
$effects = Compare-Region "$series/impacto-012.png" "$noFx/impacto-012.png"
$geometry = Compare-Region "$noFx/impacto-012.png" "$flat/impacto-012.png"
# Camera, fracture and shader-event ages are fixed; the rest of the live scene is not cached.
$replayNoise = Compare-Region "$series/impacto-012.png" "$repeat/impacto-012.png"
if ($effects -lt 30 -or $geometry -lt 350 -or $replayNoise -gt [math]::Min(48, $geometry / 12)) {
    throw "Weak layered effect or inconsistent replay: FX $effects, geometry $geometry, control $replayNoise"
}
[pscustomobject]@{
    exported_frames=$rows.Count
    effect_sample_changes=$effects
    geometric_sample_changes=$geometry
    repeated_sample_changes=$replayNoise
    contacts_frame_12=$rows[2].contacts_accumulated
    contacts_frame_150=$rows[-1].contacts_accumulated
    evidence=$series
} | ConvertTo-Json | Tee-Object -FilePath "$series/verification.json"
