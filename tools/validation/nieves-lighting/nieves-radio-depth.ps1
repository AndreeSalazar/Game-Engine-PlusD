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
    $out=Join-Path $root ('target/nieves-radio-depth/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $out
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves','--deep-snow','--fab-local',
        '--weather-dynamic','--ground-snow','--snow-drifts','--snow-banks','--snow-load','3',
        '--forecast','17','--wind-scale','2.4','--solar-hour','22.2','--weather-at','0','--mute')
    function Run-Studio([string]$Name,[bool]$Legacy,[bool]$Bloom,[bool]$Walk){
        $shot=if($Bloom){'--art-studio-bloom-shot'}else{'--art-studio-shot'}
        $png=Join-Path $out "$Name.png"
        $launch=@($base)+@($shot,'--focus-flat','--practical-flat','--capture',$png)
        if($Legacy){$launch+='--studio-legacy'}
        if($Walk){$launch+='--studio-walk'}
        $log=@(& $Binary @launch 2>&1);$code=$LASTEXITCODE
        $log | Set-Content -LiteralPath (Join-Path $out "$Name.log")
        if($code -or $log -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $png)){
            $log | Out-Host;throw "Fallo $Name"
        }
        $lines=$log|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json
        $state=$lines|Where-Object type -eq nieves_night
        $run=$lines|Where-Object type -eq nieves_service
        if(!$state -or $state.bloom -ne $Bloom -or $state.studio_detail -eq $Legacy -or
           $state.studio_walk -ne $Walk -or ($Walk -and $state.studio_walk_displacement_m -lt 1.0) -or
           $state.door_open -or $run.crossings -ne 2 -or !$run.online){
            throw "Estado inesperado: $Name"
        }
        @{state=$state;run=$run}
    }
    $results=[ordered]@{}
    $results['base']=Run-Studio base $true $false $false
    $results['luz']=Run-Studio luz $false $false $false
    $results['bloom']=Run-Studio bloom $false $true $false
    foreach($name in 'paseo-base-a','paseo-nuevo-a','paseo-nuevo-b','paseo-base-b'){
        $results[$name]=Run-Studio $name ($name -like '*base*') $true $true
    }
    foreach($name in 'luz','bloom'){
        if([Math]::Abs($results[$name].state.eye_ev-$results['base'].state.eye_ev) -gt 0.003){
            throw 'Las capturas no comparten exposición'
        }
    }
    Add-Type -AssemblyName System.Drawing
    $before=[Drawing.Bitmap]::new((Join-Path $out 'base.png'))
    $after=[Drawing.Bitmap]::new((Join-Path $out 'luz.png'))
    $halo=[Drawing.Bitmap]::new((Join-Path $out 'bloom.png'))
    function Count-Pixels($A,$B,[int[]]$Rect,[string]$Effect){
        $count=0
        for($y=$Rect[1];$y -lt $Rect[1]+$Rect[3];$y++){
            for($x=$Rect[0];$x -lt $Rect[0]+$Rect[2];$x++){
                $p=$A.GetPixel($x,$y);$q=$B.GetPixel($x,$y)
                $r=[int]$q.R-[int]$p.R
                $g=[int]$q.G-[int]$p.G
                $blue=[int]$q.B-[int]$p.B
                if(($Effect -eq 'cool' -and $g -ge 3 -and $blue -ge 3) -or
                   ($Effect -eq 'shadow' -and $g -le -2) -or
                   ($Effect -eq 'halo' -and ($g -ge 2 -or $r -ge 2)) -or
                   ($Effect -eq 'shift' -and [Math]::Max([Math]::Abs($g),[Math]::Max([Math]::Abs($r),[Math]::Abs($blue))) -ge 3)){
                    $count++
                }
            }
        }
        $count
    }
    try {
        $pixels=[ordered]@{
            radio_cyan=Count-Pixels $before $after @(700,490,60,18) 'cool'
            desk_cyan=Count-Pixels $before $after @(790,527,80,17) 'cool'
            foot_contact=Count-Pixels $before $after @(780,686,22,15) 'shadow'
            tube_halo=Count-Pixels $after $halo @(700,188,251,90) 'halo'
            led_halo=Count-Pixels $after $halo @(748,485,27,23) 'halo'
            far_wall_light_shifts=Count-Pixels $before $after @(1040,380,220,95) 'shift'
            far_wall_halo_shifts=Count-Pixels $after $halo @(1040,380,220,95) 'shift'
        }
        if($pixels.radio_cyan -lt 115 -or $pixels.desk_cyan -lt 115 -or $pixels.foot_contact -lt 45 -or
           $pixels.tube_halo -lt 350 -or $pixels.led_halo -lt 2 -or
           $pixels.far_wall_light_shifts -gt 35 -or $pixels.far_wall_halo_shifts -gt 35){
            throw ("Contraste del refugio fuera de tolerancia: "+($pixels|ConvertTo-Json -Compress))
        }
    }finally{$before.Dispose();$after.Dispose();$halo.Dispose()}
    [ordered]@{path=$out;pixels=$pixels;results=$results}|ConvertTo-Json -Depth 8|
        Tee-Object -FilePath (Join-Path $out 'resumen.json')
} finally {
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$prior[$key],'Process')}
}
