[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$repo=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$project=Join-Path $repo 'projects/Test 3D World/Labs/Nieves'
$exe=Join-Path $repo 'target/release/plusd-vulkan.exe'
$export=Join-Path $repo 'tools/capture/NievesImpacto.ps1'
$out=Join-Path $repo ('target/nieves-ruinas-validation/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$null=New-Item -ItemType Directory $out
$prior=$env:PLUSD_VK_VALIDATION;$sync=$env:VK_LAYER_VALIDATE_SYNC
Push-Location $repo
try {
    & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
    if($LASTEXITCODE){throw 'Failed building Nieves'}
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $looks=@()
    foreach($g in 0,1,2) {
        $png=Join-Path $out "generation-$g.png"
        $log=@(& $exe --nieves $project --collapse-demo --collapse-varied --fracture-seed 2026 --collapse-generation $g --fracture-preview intact --weather-at 0 --snow-off --capture $png 2>&1)
        if($LASTEXITCODE -or ($log -match 'Validation Error|VUID-|SYNC-HAZARD') -or !(Test-Path -LiteralPath $png)){
            $log|Out-Host;throw "Invalid generation $g"
        }
        $wall=$log|Where-Object {$_ -match 'nieves_glb_wall'}|ConvertFrom-Json
        if($wall.look.generation -ne $g){throw 'Wrong generation'}
        $looks+=$wall
    }
    if(@($looks|ForEach-Object {$_.look.family}|Select-Object -Unique).Count -ne 3 -or
       @($looks|ForEach-Object {$_.pattern}|Select-Object -Unique).Count -ne 3 -or
       @($looks|ForEach-Object {$_.look.size_m -join '/'}|Select-Object -Unique).Count -ne 3){
        throw 'Reset candidates did not change the actual hull shapes'
    }
    $opts=@{Collapse=$true;Seed=7;Hit='left';ValidateVulkan=$true;NoParticles=$true}
    $earlyDir=@(& $export @opts -First 45 -Last 45)[-1]
    $midDir=@(& $export @opts -First 420 -Last 420)[-1]
    $lastDir=@(& $export @opts -First 600 -Last 600)[-1]
    $wakeDir=@(& $export @opts -First 600 -Last 600 -Wake)[-1]
    $early=Get-Content -LiteralPath "$earlyDir/timeline.jsonl"|ConvertFrom-Json
    $mid=Get-Content -LiteralPath "$midDir/timeline.jsonl"|ConvertFrom-Json
    $late=Get-Content -LiteralPath "$lastDir/timeline.jsonl"|ConvertFrom-Json
    $wake=Get-Content -LiteralPath "$wakeDir/timeline.jsonl"|ConvertFrom-Json
    $rest=$wake.wake_probe
    if($early.moving -lt 1 -or $late.sleeping -ne $early.moving -or $late.moving -ne 0 -or !$rest.woke -or $rest.sleeping_after){
        throw 'Detached rubble did not pass active, rest, then active again'
    }
    $stable=0
    foreach($item in @($mid.pieces|Where-Object {$_.motion -eq 'resting'})){
        $atEnd=$late.pieces|Where-Object {$_.id -eq $item.id}
        if($atEnd.motion -eq 'resting' -and ($item.offset_m -join ',') -eq ($atEnd.offset_m -join ',') -and
            $item.roll_deg -eq $atEnd.roll_deg){$stable++}
    }
    if($stable -ne $late.sleeping){throw 'Resting geometry did not remain at the same pose'}
    if(($rest.offset_before -join ',') -eq ($rest.offset_after -join ',')){
        throw 'Wake probe did not move the body after the impulse'
    }
    $walkLog=@(& $exe --nieves $project --collapse-demo --collapse-varied --fracture-seed 2026 --fracture-check --mute 2>&1)
    $walkLog | Set-Content -LiteralPath "$out/rebuild.log"
    if($LASTEXITCODE -or ($walkLog -match 'Validation Error|VUID-|SYNC-HAZARD')) {
        $walkLog|Out-Host;throw 'Varied wall walk and rebuild failed'
    }
    $rebuilt=$walkLog|Where-Object {$_ -match 'nieves_wall_rebuilt'}|ConvertFrom-Json
    if($rebuilt.look.generation -ne 1 -or $rebuilt.pattern -ne $looks[1].pattern){
        throw 'The real rebuild operation did not select generation 1'
    }
    Copy-Item -LiteralPath "$earlyDir/impacto-045.png" -Destination "$out/active.png"
    Copy-Item -LiteralPath "$lastDir/impacto-600.png" -Destination "$out/resting.png"
    [PSCustomObject]@{
        wall_families=@($looks|ForEach-Object {$_.look.family})
        active_frame_45=$early.moving
        sleeping_frame_600=$late.sleeping
        active_frame_600=$late.moving
        unchanged_resting_poses=$stable
        wake=$rest
        rebuilt_live=$rebuilt
        evidence=$out
    }|ConvertTo-Json -Depth 6|Tee-Object -FilePath "$out/summary.json"
}
finally{
    $env:PLUSD_VK_VALIDATION=$prior;$env:VK_LAYER_VALIDATE_SYNC=$sync
    Pop-Location
}
