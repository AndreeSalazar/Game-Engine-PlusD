[CmdletBinding()]
param([switch]$SkipBuild,[string]$Binary='target/release/plusd-vulkan.exe')
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$keys='PLUSD_VK_VALIDATION','VK_LAYER_VALIDATE_SYNC','PLUSD_COMPARAR_PASEO','PLUSD_VK_FRAMES'
$prior=@{}
foreach($key in $keys){$prior[$key]=[Environment]::GetEnvironmentVariable($key,'Process')}
Push-Location $root
try {
    if(!$SkipBuild){
        cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'Vulkan no compila'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $env:PLUSD_COMPARAR_PASEO='1';$env:PLUSD_VK_FRAMES=$null
    $out=Join-Path $root ('target/nieves-storm-contrast/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $out
    Write-Host $out
    $reports=[ordered]@{}
    foreach($name in 'approach','porch','floor','approach-flat','porch-flat','floor-flat','calm','calm-flat'){
        $view=$name -replace '-flat$',''
        $severe=$view -ne 'calm'
        if(!$severe){$view='approach'}
        $enhanced=$name -notlike '*-flat'
        $time=if($severe){'86'}else{'38'}
        $argsBase=@('--nieves','projects/Test 3D World/Labs/Nieves','--practical-shot',$view,
            '--solar-hour','21.7','--forecast','17','--weather-dynamic','--weather-at',$time,'--mute')
        if(!$enhanced){$argsBase+='--storm-art-flat'}
        $png=Join-Path $out "$name.png"
        $log=@(& $Binary @argsBase --capture $png 2>&1)
        $code=$LASTEXITCODE
        $log | Set-Content -LiteralPath (Join-Path $out "$name.log")
        if($code -or $log -match 'Validation Error|SYNC-HAZARD|VUID-' -or !($log -match 'Nieves captured 1600x900:') -or !(Test-Path -LiteralPath $png)){
            $log|Out-Host;throw "Fallo $name"
        }
        $lines=$log|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json
        $p=$lines|Where-Object type -eq nieves_practical
        $state=$lines|Where-Object type -eq nieves_night
        $run=$lines|Where-Object type -eq nieves_service
        if(!$p -or $p.view -ne $view -or !$p.shaped -or $p.storm_art -ne $enhanced -or
           $p.sector -ne 0 -or $state.bloom -or ($state.storm -gt 0.8) -ne $severe -or
           [Math]::Abs($state.eye_ev+0.32) -gt 0.00001 -or !$run.online -or $run.crossings -ne 2){
            throw "Estado inesperado: $name"
        }
        $reports[$name]=@{practical=$p;state=$state;frame_gap_p95_ms=$run.frame_gap_p95_ms}
    }
    Add-Type -AssemblyName System.Drawing
    $images=[ordered]@{}
    $metrics=[ordered]@{}
    function Mean([string]$name,[string]$channel,[int[]]$rect) {
        $total=0.0;$n=0
        for($y=$rect[1];$y -lt $rect[1]+$rect[3];$y+=2){
            for($x=$rect[0];$x -lt $rect[0]+$rect[2];$x+=2){
                $total+=$images[$name].GetPixel($x,$y).$channel;$n++
            }
        }
        $total/$n
    }
    try {
        foreach($name in $reports.Keys){$images[$name]=[Drawing.Bitmap]::new((Join-Path $out "$name.png"))}
        $door=@(726,456,67,41)
        $farSnow=@(248,586,123,63)
        $beam=@(776,180,76,45)
        $outsideBeam=@(520,240,66,58)
        $metrics['door_red_gain']=(Mean approach R $door)-(Mean approach-flat R $door)
        $metrics['far_snow_red_delta']=[Math]::Abs((Mean approach R $farSnow)-(Mean approach-flat R $farSnow))
        $metrics['far_snow_blue_over_red']=(Mean approach B $farSnow)-(Mean approach R $farSnow)
        $metrics['beam_blue_gain']=(Mean floor B $beam)-(Mean floor-flat B $beam)
        $metrics['sidewall_blue_reduction']=(Mean floor-flat B $outsideBeam)-(Mean floor B $outsideBeam)
        $metrics['calm_door_delta']=[Math]::Abs((Mean calm R $door)-(Mean calm-flat R $door))
        $edge=foreach($x in 730,765,800,835,870){
            $peak=0
            for($y=810;$y -lt 835;$y++){
                $p=$images.floor.GetPixel($x,$y);$q=$images.floor.GetPixel($x,$y+1)
                $peak=[Math]::Max($peak,[int]$p.B-[int]$q.B)
            }
            $peak
        }
        $metrics['floor_edge_step']=($edge|Sort-Object)[2]
        if($metrics.door_red_gain -lt 28 -or $metrics.far_snow_red_delta -gt 5 -or
           $metrics.far_snow_blue_over_red -lt 12 -or $metrics.beam_blue_gain -lt 8 -or
           $metrics.sidewall_blue_reduction -lt 2 -or $metrics.calm_door_delta -gt 1.2 -or
           $metrics.floor_edge_step -gt 8){
            throw ("El contraste no queda localizado: "+($metrics|ConvertTo-Json -Compress))
        }
    } finally {foreach($bitmap in $images.Values){$bitmap.Dispose()}}
    [ordered]@{path=$out;results=$reports;contrast_checks=$metrics}|ConvertTo-Json -Depth 8|
        Tee-Object -FilePath (Join-Path $out 'resumen.json')
} finally {
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$prior[$key],'Process')}
}
