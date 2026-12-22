[CmdletBinding()]
param([switch]$SkipBuild)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$prior=$env:PLUSD_VK_VALIDATION
$sync=$env:VK_LAYER_VALIDATE_SYNC
$shots=@{}
Push-Location $root
try{
    if(!$SkipBuild){
        & cargo build --offline --locked --release --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'No compiló PlusD Vulkan'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $dir=Join-Path $root ('target/nieves-frentes/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves','--weather-dynamic','--wind-scale','2','--snow-load','3','--sky-shot','--mute')
    $met=@{}
    foreach($mode in 'frente-17','sin-desplazamiento','frente-91','frente-17-repetido','segundo-86','con-copos'){
        $seed=if($mode -eq 'frente-91'){'91'}else{'17'}
        $t=if($mode -eq 'segundo-86'){'86'}else{'18'}
        $png=Join-Path $dir "$mode.png"
        $flags=@('--weather-at',$t,'--forecast',$seed,'--capture',$png)
        if($mode -eq 'sin-desplazamiento'){$flags+='--cloud-motion-off'}
        if($mode -ne 'con-copos'){$flags+='--snow-off'}
        $r=@(& target/release/plusd-vulkan.exe @base @flags 2>&1)
        $code=$LASTEXITCODE
        $r|Set-Content -LiteralPath (Join-Path $dir "$mode.log") -Encoding UTF8
        if($code -or $r -match 'VUID-|SYNC-HAZARD|Validation Error'){$r|Out-Host;throw "Falló $mode"}
        $met[$mode]=$r|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json|Where-Object type -eq nieves_weather
        $shots[$mode]=[Drawing.Bitmap]::new($png)
    }
    $start=$met['frente-17'];$repeat=$met['frente-17-repetido'];$still=$met['sin-desplazamiento']
    $alt=$met['frente-91'];$late=$met['segundo-86']
    if(!$start -or !$alt -or !$late -or !$start.dynamic -or
        ($still|ConvertTo-Json -Compress) -ne ($start|ConvertTo-Json -Compress) -or
        ($repeat|ConvertTo-Json -Compress) -ne ($start|ConvertTo-Json -Compress) -or
        [math]::Abs($alt.snowfall-$start.snowfall) -lt 0.02 -or
        $late.seconds -ne 86 -or $late.snowfall -lt 0.46 -or $late.high_cloud_travel_m -le $start.high_cloud_travel_m){
        throw 'No se verificó repetición por semilla, variación o continuidad después de 64 s'
    }
    function Compare-Sky([Drawing.Bitmap]$a,[Drawing.Bitmap]$b){
        if($a.Size -ne $b.Size){throw 'Capturas de tamaños distintos'}
        $n=0;$delta=0
        for($y=[int]($a.Height*.07);$y -lt $a.Height*.31;$y+=3){
            for($x=[int]($a.Width*.21);$x -lt $a.Width*.66;$x+=3){
                $u=$a.GetPixel($x,$y);$v=$b.GetPixel($x,$y)
                $dr=[math]::Abs([int]$u.R-$v.R)
                if($dr -gt 4){$delta++}
                $n++
            }
        }
        [ordered]@{tested=$n;changed=$delta}
    }
    $a=$shots['frente-17']
    $summary=[ordered]@{
        advection=(Compare-Sky $a $shots['sin-desplazamiento'])
        replay=(Compare-Sky $a $shots['frente-17-repetido'])
        other_seed=(Compare-Sky $a $shots['frente-91'])
        second_86=(Compare-Sky $a $shots['segundo-86'])
        weather=$met
    }
    $summary|ConvertTo-Json -Depth 7|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
    if($summary.advection.changed -lt 450 -or $summary.replay.changed -gt 15 -or
        $summary.other_seed.changed -lt 450 -or $summary.second_86.changed -lt 450){
        throw 'Las nubes no cambiaron visiblemente o la semilla no repitió el cielo'
    }
    Write-Output $dir
}finally{
    foreach($img in $shots.Values){$img.Dispose()}
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$prior;$env:VK_LAYER_VALIDATE_SYNC=$sync
}
