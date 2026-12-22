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
    $dir=Join-Path $root ('target/nieves-service/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves','--deep-snow','--fab-local','--weather-dynamic','--ground-snow','--snow-drifts','--snow-banks','--snow-load','3','--forecast','17','--weather-at','86','--wind-scale','2.4','--mute')
    $reports=[ordered]@{}
    foreach($tag in 'dark','lit','tower','radio','no-bloom'){
        $shot=if($tag -eq 'no-bloom'){'lit'}else{$tag}
        $png=Join-Path $dir "$tag.png"
        $caseArgs=@($base)+'--service-shot',$shot,'--capture',$png
        if($tag -eq 'no-bloom'){$caseArgs+=@('--service-no-bloom')}
        $log=@(& $Binary @caseArgs 2>&1)
        $code=$LASTEXITCODE
        $log|Set-Content -LiteralPath (Join-Path $dir "$tag.log")
        if($code -or $log -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $png)){
            $log|Out-Host;throw "Fallo $tag"
        }
        $item=$log|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json|Where-Object type -eq nieves_service
        $crossings=if($tag -eq 'dark'){0}elseif($tag -eq 'tower'){1}else{2}
        if(!$item -or $item.crossings -ne $crossings -or $item.online -ne ($tag -ne 'dark') -or
           $item.radio_clear -ne ($tag -eq 'radio') -or $item.samples -lt 100){
            throw "Enlace inconsistente: $tag"
        }
        $reports[$tag]=$item
    }
    Add-Type -AssemblyName System.Drawing
    $a=[Drawing.Bitmap]::new((Join-Path $dir 'dark.png'))
    $b=[Drawing.Bitmap]::new((Join-Path $dir 'lit.png'))
    $c=[Drawing.Bitmap]::new((Join-Path $dir 'no-bloom.png'))
    try{
        $gain=0;$withoutBloom=0
        for($y=0;$y -lt $a.Height;$y+=2){
            for($x=0;$x -lt $a.Width;$x+=2){
                $dark=$a.GetPixel($x,$y);$lit=$b.GetPixel($x,$y);$plain=$c.GetPixel($x,$y)
                if([int]$lit.G-[int]$dark.G -gt 50 -and ([int]$lit.G-[int]$lit.R) -gt 38){$gain++}
                if([int]$plain.G-[int]$dark.G -gt 50 -and ([int]$plain.G-[int]$plain.R) -gt 38){$withoutBloom++}
            }
        }
        if($gain -lt 60 -or $withoutBloom -lt 40){throw "Balizas poco visibles: $gain / $withoutBloom"}
    }finally{$a.Dispose();$b.Dispose();$c.Dispose()}
    $wav=Join-Path $dir 'radio-comparison.wav'
    & $Binary --nieves 'projects/Test 3D World/Labs/Nieves' --service-wav $wav
    if($LASTEXITCODE -or (Get-Item -LiteralPath $wav).Length -lt 500000){throw 'No se produjo el audio del enlace'}
    [ordered]@{stages=$reports;lit_samples=$gain;no_bloom_samples=$withoutBloom;path=$dir}|
        ConvertTo-Json -Depth 8|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
}finally{
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$saved[$key],'Process')}
}
