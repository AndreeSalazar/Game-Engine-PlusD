[CmdletBinding()]
param([switch]$SkipBuild,[string]$Binary='target/release/plusd-vulkan.exe')
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$keys='PLUSD_VK_VALIDATION','VK_LAYER_VALIDATE_SYNC','PLUSD_COMPARAR_PASEO','PLUSD_VK_FRAMES'
$prior=@{}
foreach($key in $keys){$prior[$key]=[Environment]::GetEnvironmentVariable($key,'Process')}
Push-Location $root
try{
    if(!$SkipBuild){
        cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'Vulkan no compila'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1';$env:PLUSD_COMPARAR_PASEO='1';$env:PLUSD_VK_FRAMES=$null
    $dir=Join-Path $root ('target/nieves-night/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves','--night-shot','--night-plain-art','--deep-snow',
        '--fab-local','--weather-dynamic','--ground-snow','--snow-drifts','--snow-banks',
        '--snow-load','3','--forecast','17','--wind-scale','2.4','--mute')
    $reports=[ordered]@{}
    foreach($name in 'atardecer','noche','ventisca','cerrada','sin-capa'){
        $hour=if($name -eq 'atardecer'){'17.55'}else{'22.2'}
        $weather=if($name -in 'ventisca','sin-capa'){'86'}else{'0'}
        $png=Join-Path $dir "$name.png"
        $launch=@($base)+'--solar-hour',$hour,'--weather-at',$weather,'--capture',$png
        if($name -eq 'cerrada'){$launch+=@('--night-door-closed')}
        if($name -eq 'sin-capa'){$launch+=@('--night-fog-off')}
        $log=@(& $Binary @launch 2>&1)
        $code=$LASTEXITCODE
        $log|Set-Content -LiteralPath (Join-Path $dir "$name.log")
        if($code -or $log -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $png)){
            $log|Out-Host;throw "Fallo $name"
        }
        $json=$log|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json
        $status=$json|Where-Object type -eq nieves_night
        $walk=$json|Where-Object type -eq nieves_service
        if(!$status -or !$walk.online -or $walk.crossings -ne 2 -or $status.bloom -or
           $status.door_open -ne ($name -ne 'cerrada') -or $walk.samples -lt 100 -or
           ($name -eq 'atardecer' -and $status.night -gt 0.25) -or
           ($name -ne 'atardecer' -and $status.night -lt 0.85) -or
           ($name -eq 'ventisca' -and $status.storm -lt 0.4)){
            throw "Estado inesperado en $name"
        }
        $reports[$name]=@{state=$status;frame_gap_p95_ms=$walk.frame_gap_p95_ms}
    }
    Add-Type -AssemblyName System.Drawing
    $a=[Drawing.Bitmap]::new((Join-Path $dir 'atardecer.png'))
    $b=[Drawing.Bitmap]::new((Join-Path $dir 'noche.png'))
    $c=[Drawing.Bitmap]::new((Join-Path $dir 'ventisca.png'))
    $clearLayer=[Drawing.Bitmap]::new((Join-Path $dir 'sin-capa.png'))
    function Beacon([Drawing.Bitmap]$im,[int]$x0,[int]$y0,[int]$w,[int]$h){
        $chroma=0.0
        for($y=$y0;$y -lt $y0+$h;$y++){
            for($x=$x0;$x -lt $x0+$w;$x++){
                $p=$im.GetPixel($x,$y)
                $chroma+=[int]$p.G-[int]$p.R
            }
        }
        return ($chroma/($w*$h))
    }
    try{
        # World fog should attenuate distant emitters without erasing the next marker.
        $near=Beacon $c 906 680 36 22
        $far=Beacon $c 750 445 19 5
        $farClear=Beacon $clearLayer 750 445 19 5
        if($near -lt 65 -or $farClear-$far -lt 2){throw "Balizas no separadas por profundidad: cerca $near, lejos $far / $farClear"}
        $skyDrifts=0;$warm=0
        $sumDay=0.0;$sumNight=0.0
        for($y=150;$y -lt 580;$y+=3){
            for($x=430;$x -lt 875;$x+=3){
                $p=$a.GetPixel($x,$y);$q=$b.GetPixel($x,$y);$r=$c.GetPixel($x,$y)
                $sumDay+=$p.GetBrightness();$sumNight+=$q.GetBrightness()
                if([math]::Abs([int]$q.B-[int]$r.B) -gt 9){$skyDrifts++}
            }
        }
        for($y=540;$y -lt 870;$y+=3){
            for($x=370;$x -lt 1170;$x+=3){
                $q=$b.GetPixel($x,$y)
                if([int]$q.R-[int]$q.B -gt 22 -and $q.R -gt 63){$warm++}
            }
        }
        if($sumNight -gt $sumDay*0.83 -or $skyDrifts -lt 250 -or $warm -lt 100){
            throw "Separacion visual insuficiente (dia $sumDay noche $sumNight clima $skyDrifts calidez $warm)"
        }
    }finally{$a.Dispose();$b.Dispose();$c.Dispose();$clearLayer.Dispose()}
    [ordered]@{states=$reports;relative_night=$sumNight/$sumDay;changed_storm=$skyDrifts;warm_foreground=$warm;near_beacon=$near;far_beacon=$far;far_without_fog=$farClear;path=$dir}|
        ConvertTo-Json -Depth 8|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
}finally{
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$prior[$key],'Process')}
}
