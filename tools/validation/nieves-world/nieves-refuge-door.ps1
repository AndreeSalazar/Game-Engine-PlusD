[CmdletBinding()]
param([switch]$SkipBuild)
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
    Add-Type -AssemblyName System.Drawing
    $dir=Join-Path $root ('target/nieves-refuge-door/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves')
    $reports=[ordered]@{}
    foreach($tag in 'closed','open','open-dry'){
        $png=Join-Path $dir "$tag.png"
        $log=@(& target/release/plusd-vulkan.exe @base --refuge-draft-shot $tag --forecast 17 --weather-dynamic --weather-at 86 --wind-scale 2.4 --mute --capture $png 2>&1)
        $code=$LASTEXITCODE
        $log|Set-Content -LiteralPath (Join-Path $dir "$tag.log")
        if($code -or $log -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $png)){
            $log|Out-Host;throw "Fallo $tag"
        }
        $reports[$tag]=$log|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json|Where-Object type -eq nieves_refuge_draft
        if(!$reports[$tag] -or $reports[$tag].force -lt 0.1){$log|Out-Host;throw 'La prueba necesita viento activo'}
    }
    if(($reports['closed'].eye -join ',') -ne ($reports['open'].eye -join ',') -or
        $reports['closed'].opening -gt 0.001 -or $reports['open'].opening -lt 0.98 -or
        $reports['open'].wind_gain -lt 3*$reports['closed'].wind_gain){
        throw 'La misma camara no quedo detras de la hoja abierta y cerrada'
    }
    $a=[Drawing.Bitmap]::new((Join-Path $dir 'open-dry.png'))
    $b=[Drawing.Bitmap]::new((Join-Path $dir 'open.png'))
    try{
        $changed=0
        $bright=0
        for($y=[int]($a.Height*0.49);$y -lt $a.Height;$y+=3){
            for($x=[int]($a.Width*0.22);$x -lt [int]($a.Width*0.78);$x+=3){
                $p=$a.GetPixel($x,$y);$q=$b.GetPixel($x,$y)
                if($q.B-$p.B -gt 6){$bright++}
                if([math]::Max([math]::Abs($p.R-$q.R),[math]::Max([math]::Abs($p.G-$q.G),[math]::Abs($p.B-$q.B))) -gt 6){$changed++}
            }
        }
        if($changed -lt 180 -or $bright -lt 120){throw "La nieve no se distingue de puerta abierta sin corriente: $changed/$bright"}
    }finally{$a.Dispose();$b.Dispose()}
    $wav=Join-Path $dir 'cerrada-abierta-cerrada.wav'
    $log=@(& target/release/plusd-vulkan.exe @base --refuge-door-wav $wav 2>&1)
    if($LASTEXITCODE -or !(Test-Path -LiteralPath $wav)){ $log|Out-Host;throw 'Fallo el audio' }
    $audio=$log|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json|Where-Object type -eq nieves_refuge_door_audio
    if(!$audio -or $audio.cues -ne 2 -or $audio.open_wind -lt 3*$audio.closed_wind){throw 'No se abrio y cerro con pestillo desde el mismo punto'}
    [ordered]@{states=$reports;interior_pixels_changed=$changed;interior_pixels_brightened=$bright;audio=$audio}|ConvertTo-Json -Depth 6|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
    $dir
}finally{
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$saved[$key],'Process')}
}
