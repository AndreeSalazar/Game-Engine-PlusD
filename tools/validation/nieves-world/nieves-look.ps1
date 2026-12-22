[CmdletBinding()]
param([ValidateRange(1,10)][int] $Repeats = 2, [switch] $Audio)
$ErrorActionPreference='Stop'
$repo=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$project=Join-Path $repo 'projects/Test 3D World/Labs/Nieves'
$target=Join-Path $repo 'target'
$out=Join-Path $target ('nieves-look/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$null=New-Item -ItemType Directory -Path $out
$exe=Join-Path $target 'release/plusd-vulkan.exe'
$priorValidation=$env:PLUSD_VK_VALIDATION
$priorFrames=$env:PLUSD_VK_FRAMES

function Measure-Nieves([string] $label, [string[]] $options) {
    $json=@(& $exe --nieves $project @options 2>&1 | Tee-Object (Join-Path $out "$label.log"))
    if ($LASTEXITCODE -ne 0 -or ($json -match 'Validation Error|VUID-')) {
        throw "Nieves failed: $label"
    }
    foreach($line in $json) {
        if ([string]$line -like '{*') { [string]$line | ConvertFrom-Json }
        else { Write-Host $line }
    }
}
Push-Location $repo
try {
    & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan --target-dir $target
    if ($LASTEXITCODE -ne 0) { throw 'Nieves Vulkan build failed.' }
    Remove-Item Env:PLUSD_VK_FRAMES -ErrorAction SilentlyContinue
    $env:PLUSD_VK_VALIDATION='1'
    foreach ($look in 'original','polished') {
        $null=Measure-Nieves "$look-capture" @('--look',$look,'--capture',(Join-Path $out "$look.png"))
        if (!(Test-Path -LiteralPath (Join-Path $out "$look.png"))) { throw 'Missing capture' }
    }
    $sound=if ($Audio) {'--sound-check'} else {'--mute'}
    $tour=Measure-Nieves 'tour' @('--tour-check',$sound)
    if ($tour.checkpoints -ne 14 -or $tour.steps -lt 100) { throw 'Tour did not reach the tower' }
    if ($Audio -and ($tour.sound.completed_voices -lt 100 -or $tour.sound.dropped_voices -ne 0 -or $tour.sound.stream_errors -ne 0)) {
        throw 'Tour audio did not complete cleanly'
    }
    $tour
    Remove-Item Env:PLUSD_VK_VALIDATION
    for ($i=1;$i -le $Repeats;$i++) {
        $order=if ($i%2) {@('original','polished')} else {@('polished','original')}
        $results=foreach ($look in $order) { Measure-Nieves "$look-walk-$i" @('--look',$look,'--walk-check','--mute') }
        if (@($results).Count -ne 2 -or ($results | Where-Object {$_.checkpoints -ne 3}) -or
            (($results[0].resolution -join 'x') -ne ($results[1].resolution -join 'x'))) {
            throw "Incomparable walks in run $i"
        }
        $results | Format-Table look,frames_presented,frame_gap_p95_ms,frame_gap_p99_ms,frame_gap_max_ms
    }
    Write-Host "Nieves evidence: $out"
}
finally {
    $env:PLUSD_VK_VALIDATION=$priorValidation
    $env:PLUSD_VK_FRAMES=$priorFrames
    Pop-Location
}
