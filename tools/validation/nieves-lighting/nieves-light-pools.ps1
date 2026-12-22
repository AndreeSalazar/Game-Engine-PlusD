[CmdletBinding()]
param([switch]$SkipBuild,[string]$Binary='target/release/plusd-vulkan.exe')
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$keys='PLUSD_VK_VALIDATION','VK_LAYER_VALIDATE_SYNC','PLUSD_COMPARAR_PASEO','PLUSD_VK_FRAMES'
$saved=@{}
foreach($key in $keys){$saved[$key]=[Environment]::GetEnvironmentVariable($key,'Process')}
Push-Location $root
try{
    if(!$SkipBuild){
        cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'Vulkan no compila'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $env:PLUSD_COMPARAR_PASEO='1';$env:PLUSD_VK_FRAMES=$null
    $dir=Join-Path $root ('target/nieves-light-pools/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves','--night-shot','--night-plain-art','--solar-hour','22.2',
        '--deep-snow','--fab-local','--weather-dynamic','--ground-snow','--snow-drifts','--snow-banks',
        '--snow-load','3','--forecast','17','--weather-at','86','--wind-scale','2.4','--mute')
    $reports=[ordered]@{}
    foreach($name in 'antes','despues'){
        $png=Join-Path $dir "$name.png"
        $launch=@($base)+'--capture',$png
        if($name -eq 'antes'){$launch+=@('--night-legacy-lights')}
        $log=@(& $Binary @launch 2>&1);$code=$LASTEXITCODE
        $log|Set-Content -LiteralPath (Join-Path $dir "$name.log")
        if($code -or $log -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $png)){
            $log|Out-Host;throw "Fallo $name"
        }
        $j=$log|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json
        $state=$j|Where-Object type -eq nieves_night
        $run=$j|Where-Object type -eq nieves_service
        if(!$state.door_open -or $state.bloom -or !$state.valley_fog -or $state.practical_pools -ne ($name -eq 'despues') -or $run.crossings -ne 2){
            throw "Estado inesperado en $name"
        }
        $reports[$name]=@{state=$state;frame_gap_p95_ms=$run.frame_gap_p95_ms}
    }
    Add-Type -AssemblyName System.Drawing
    $a=[Drawing.Bitmap]::new((Join-Path $dir 'antes.png'))
    $b=[Drawing.Bitmap]::new((Join-Path $dir 'despues.png'))
    try{
        if($a.Size -ne $b.Size -or $a.Width -ne 1600 -or $a.Height -ne 900){throw 'Se requieren dos capturas de 1600x900'}
        $amber=0; $teal=0; $far=0; $peakAmber=0; $peakTeal=0
        # Snow only: don't count the lamp lens, window, or the inside of the refuge.
        for($y=565;$y -lt 880;$y+=3){
            for($x=710;$x -lt 1480;$x+=3){
                if($x -ge 852 -and $x -le 1030){continue}
                $p=$a.GetPixel($x,$y);$q=$b.GetPixel($x,$y)
                $r=[int]$q.R-[int]$p.R;$g=[int]$q.G-[int]$p.G
                if($r -ge 9 -and $r-$g -ge 4){$amber++;$peakAmber=[math]::Max($r,$peakAmber)}
                if($g -ge 9 -and $g-$r -ge 4){$teal++;$peakTeal=[math]::Max($g,$peakTeal)}
            }
        }
        for($y=170;$y -lt 405;$y+=4){
            for($x=1080;$x -lt 1500;$x+=4){
                $p=$a.GetPixel($x,$y);$q=$b.GetPixel($x,$y)
                $far=[math]::Max($far,[math]::Abs([int]$q.G-[int]$p.G))
            }
        }
        if($amber -lt 90 -or $teal -lt 80 -or $far -gt 3){throw "Luz insuficiente o valle alterado: ámbar $amber turquesa $teal fondo $far"}
    }finally{$a.Dispose();$b.Dispose()}
    [ordered]@{states=$reports;amber_snow_samples=$amber;teal_snow_samples=$teal;peak_amber=$peakAmber;peak_teal=$peakTeal;valley_max_delta=$far;path=$dir}|
        ConvertTo-Json -Depth 7|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
}finally{
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$saved[$key],'Process')}
}
