[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$export = Join-Path $repo 'tools/capture/NievesImpacto.ps1'
function Capture([uint32]$seed,[string]$hit,[double]$power) {
    $out = & $export -First 24 -Last 24 -Seed $seed -Hit $hit -Power $power -NoParticles -ValidateVulkan
    $dir = @($out)[-1]
    if ($LASTEXITCODE -or !$dir) { throw "Could not capture $seed / $hit" }
    [pscustomobject]@{
        path = $dir
        frame = Get-Content -LiteralPath "$dir/timeline.jsonl" | ConvertFrom-Json
    }
}
$a = Capture 21 left 5.5
$b = Capture 21 right 5.5
$c = Capture 44 left 5.5
$again = Capture 21 left 5.5
$gentle = Capture 21 left 2.0
if (!$a.frame.wall.procedural -or $a.frame.wall.pattern -ne $b.frame.wall.pattern -or
    $a.frame.wall.pattern -eq $c.frame.wall.pattern -or $a.frame.detached -lt 1 -or
    $b.frame.detached -lt 1 -or $gentle.frame.bonds_broken -ge $a.frame.bonds_broken) {
    throw 'Seeds, impact position or intensity did not change the actual fracture'
}
function Detached($result) {
    ($result.frame.pieces | Where-Object {$_.detached} | ForEach-Object {$_.id}) -join ','
}
if ((Detached $a) -eq (Detached $b)) { throw 'Left and right detached the same pieces' }
if (($a.frame|ConvertTo-Json -Depth 10 -Compress) -ne ($again.frame|ConvertTo-Json -Depth 10 -Compress)) {
    throw 'The same seed and impact did not reproduce'
}
$project = Join-Path $repo 'projects/Test 3D World/Labs/Nieves'
$exe = Join-Path $repo 'target/release/plusd-vulkan.exe'
$walklog = @(& $exe --nieves $project --fracture-wall --fracture-check --mute 2>&1)
if ($LASTEXITCODE) { $walklog | Out-Host; throw 'Generated wall walk failed' }
$walk = $walklog | Where-Object {[string]$_ -match 'nieves_fracture_check'} | ConvertFrom-Json
if (!$walk.imported_wall -or $walk.contacts -lt 1 -or $walk.broken_bonds -lt 1 -or
    ($walk.blocked_m[1]-$walk.end_m[1]) -lt 1.4) {
    throw 'The generated wall did not block the player and then allow a real breach'
}
[pscustomobject]@{
    seed21_left=$a.frame.detached
    seed21_right=$b.frame.detached
    seed44_left=$c.frame.detached
    seed21_gentle=$gentle.frame.detached
    seed21_pattern=$a.frame.wall.pattern
    seed44_pattern=$c.frame.wall.pattern
    walk_contacts=$walk.contacts
    paths=@($a.path,$b.path,$c.path,$again.path,$gentle.path)
} | ConvertTo-Json
