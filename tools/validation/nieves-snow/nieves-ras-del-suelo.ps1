[CmdletBinding()]
param([switch]$SkipBuild,[switch]$Sound)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$validation=$env:PLUSD_VK_VALIDATION
$sync=$env:VK_LAYER_VALIDATE_SYNC
$shots=@{}
Push-Location $root
try {
    if(!$SkipBuild){
        & cargo build --offline --locked --release --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'No compiló PlusD Vulkan'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $dir=Join-Path $root ('target/nieves-ras-del-suelo/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves','--weather-dynamic','--forecast','17','--weather-at','86','--wind-scale','2.4')
    function Run-Drift($name,[string[]]$flags) {
        $lines=@(& target/release/plusd-vulkan.exe @base @flags 2>&1)
        $code=$LASTEXITCODE
        $lines|Set-Content -LiteralPath (Join-Path $dir "$name.log") -Encoding utf8
        if($code -or $lines -match 'VUID-|Validation Error|SYNC-HAZARD'){
            $lines|Out-Host;throw "Falló $name"
        }
        $lines|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json
    }
    $cue=@{}
    foreach($site in 'open','sheltered') {
        foreach($mode in 'on','off'){
            $name="$site-$mode"
            $png=Join-Path $dir "$name.png"
            $flags=@('--spindrift-shot',$site,'--snow-off','--mute','--capture',$png)
            if($mode -eq 'on'){$flags+='--ground-snow'}
            $rows=Run-Drift $name $flags
            if($mode -eq 'on'){$cue[$site]=$rows|Where-Object type -eq nieves_spindrift}
            $shots[$name]=[Drawing.Bitmap]::new($png)
        }
    }
    function Measure-Delta([Drawing.Bitmap]$a,[Drawing.Bitmap]$b,[int[]]$r){
        if($a.Size -ne $b.Size){throw 'Tamaños distintos'}
        $n=0;$changed=0;$sum=0
        for($y=[int]($r[1]*$a.Height/900);$y -lt $r[3]*$a.Height/900;$y+=3){
            for($x=[int]($r[0]*$a.Width/1600);$x -lt $r[2]*$a.Width/1600;$x+=3){
                $u=$a.GetPixel($x,$y);$v=$b.GetPixel($x,$y)
                $d=[Math]::Max([Math]::Abs([int]$u.R-$v.R),[Math]::Max([Math]::Abs([int]$u.G-$v.G),[Math]::Abs([int]$u.B-$v.B)))
                if($d -gt 4){$changed++}
                $sum+=$d;$n++
            }
        }
        [ordered]@{samples=$n;changed=$changed;mean_rgb_delta=$sum/$n}
    }
    $stats=[ordered]@{
        open_near=(Measure-Delta $shots['open-off'] $shots['open-on'] @(550,600,1370,810))
        sheltered_near=(Measure-Delta $shots['sheltered-off'] $shots['sheltered-on'] @(550,600,1370,810))
        open_sky=(Measure-Delta $shots['open-off'] $shots['open-on'] @(855,25,1190,100))
        open_cue=$cue.open
        sheltered_cue=$cue.sheltered
    }
    $stats|ConvertTo-Json -Depth 7|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
    if(!$cue.open.enabled -or !$cue.sheltered.enabled -or
        $cue.open.wind_mps -ne $cue.sheltered.wind_mps -or $cue.sheltered.wind_gain -ge 0.3*$cue.open.wind_gain -or
        $stats.open_near.changed -lt 300 -or $stats.open_near.mean_rgb_delta -lt 1.6*$stats.sheltered_near.mean_rgb_delta -or
        $stats.open_sky.changed -gt 3){
        throw 'No se verificó la capa local junto al suelo o la protección del refugio'
    }
    if($Sound){
        $walk=Run-Drift sonido @('--ground-snow','--deep-snow','--walk-check','--sound-check')|Where-Object type -eq nieves_walk_check
        if(!$walk.sound -or $walk.sound.completed_voices -lt 5 -or $walk.sound.stream_errors -ne 0 -or $walk.sound.dropped_voices -ne 0){
            $walk|ConvertTo-Json -Depth 8|Out-Host
            throw 'No se comprobó el viento con audio en vivo'
        }
        $stats.sound=$walk.sound
        $stats|ConvertTo-Json -Depth 7|Set-Content -LiteralPath (Join-Path $dir 'resumen.json')
    }
    Write-Output $dir
}finally{
    foreach($img in $shots.Values){$img.Dispose()}
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$validation;$env:VK_LAYER_VALIDATE_SYNC=$sync
}
