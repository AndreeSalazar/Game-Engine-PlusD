[CmdletBinding()]
param([switch]$SkipBuild,[switch]$Perf)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$validation=$env:PLUSD_VK_VALIDATION
$sync=$env:VK_LAYER_VALIDATE_SYNC
$timings=$env:PLUSD_GPU_TIMINGS
$limit=$env:PLUSD_VK_FRAMES
$shots=@{}
Push-Location $root
try {
    if(!$SkipBuild){
        & cargo build --offline --locked --release --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'No compiló PlusD Vulkan'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $dir=Join-Path $root ('target/nieves-ventisca/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves','--deep-snow','--weather-at','22','--mute')
    function Run-Storm($name,[string[]]$argsList) {
        $lines=@(& target/release/plusd-vulkan.exe @base @argsList 2>&1)
        $code=$LASTEXITCODE
        $lines|Set-Content -LiteralPath (Join-Path $dir "$name.log") -Encoding utf8
        if($code -or $lines -match 'VUID-|Validation Error|SYNC-HAZARD'){
            $lines|Out-Host;throw "Falló $name"
        }
        $lines
    }
    $weather=@{}
    foreach($mode in 'calma','rafaga','ventisca','control'){
        $wind=if($mode -eq 'calma'){'0.5'}else{'2'}
        $load=if($mode -eq 'ventisca'){'3'}else{'1'}
        $png=Join-Path $dir "$mode.png"
        $flags=@('--wind-scale',$wind,'--snow-load',$load,'--capture',$png)
        if($mode -eq 'control'){$flags+='--snow-off'}
        $rows=Run-Storm $mode $flags|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json
        $weather[$mode]=$rows|Where-Object type -eq nieves_weather
        $shots[$mode]=[Drawing.Bitmap]::new($png)
    }
    $calm=$weather.calma;$fast=$weather.rafaga;$dense=$weather.ventisca
    if(!$calm -or !$fast -or !$dense -or $calm.candidate_flakes -ne $fast.candidate_flakes -or
        [Math]::Abs($fast.wind_mps/$calm.wind_mps-4) -gt 0.001 -or $fast.snowfall -ne $calm.snowfall -or
        $fast.fresh_snow_mm -ne $calm.fresh_snow_mm -or $fast.deposition_mm -le $calm.deposition_mm -or
        $dense.wind_mps -ne $fast.wind_mps -or $dense.deposition_mm -ne $fast.deposition_mm -or
        $dense.candidate_flakes -le $fast.candidate_flakes -or $dense.candidate_flakes -gt 46656){
        throw 'Velocidad, copos y depósito no se separaron correctamente'
    }
    function Count-FlakeSamples([Drawing.Bitmap]$a,[Drawing.Bitmap]$b) {
        if($a.Size -ne $b.Size){throw 'Ventanas con tamaños distintos'}
        $count=0
        for($y=[int]($b.Height*0.025);$y -lt $b.Height*0.19;$y++){
            for($x=[int]($b.Width*0.18);$x -lt $b.Width*0.58;$x++){
                if(([int]$b.GetPixel($x,$y).R-[int]$a.GetPixel($x,$y).R) -ge 8){$count++}
            }
        }
        $count
    }
    $light=Count-FlakeSamples $shots.control $shots.rafaga
    $heavy=Count-FlakeSamples $shots.control $shots.ventisca
    if($light -lt 40 -or $heavy -lt 1.4*$light){throw "No aumentaron suficientemente los copos visibles: $light / $heavy"}
    $summary=[ordered]@{calm=$calm;gust=$fast;storm=$dense;gust_sky_samples=$light;storm_sky_samples=$heavy}
    if($Perf){
        $env:PLUSD_VK_VALIDATION=$null;$env:VK_LAYER_VALIDATE_SYNC=$null
        $env:PLUSD_GPU_TIMINGS='1';$env:PLUSD_VK_FRAMES='240'
        $ordinal=0
        $summary['perf']=@(foreach($load in '1','3','3','1'){
            $ordinal++
            $lines=Run-Storm "perf-$ordinal" @('--wind-scale','2','--snow-load',$load)
            $gpu=@(foreach($line in $lines){
                if([string]$line -match 'historial ([0-9.]+) ms'){
                    [double]::Parse($Matches[1],[cultureinfo]::InvariantCulture)
                }
            })
            if($gpu.Count -eq 0){throw 'No se registró el tiempo GPU del pase de composición'}
            [ordered]@{load=[int]$load;windows_60f=$gpu.Count;gpu_compose_ms_avg=($gpu|Measure-Object -Average).Average}
        })
    }
    $summary|ConvertTo-Json -Depth 8|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
    Write-Output $dir
}finally{
    foreach($s in $shots.Values){$s.Dispose()}
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$validation;$env:VK_LAYER_VALIDATE_SYNC=$sync;$env:PLUSD_GPU_TIMINGS=$timings;$env:PLUSD_VK_FRAMES=$limit
}
