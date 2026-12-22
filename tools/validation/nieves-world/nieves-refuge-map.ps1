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
    $dir=Join-Path $root ('target/nieves-refuge-map/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    foreach($tag in 'open','closed'){
        $png=Join-Path $dir "$tag.png"
        $log=@(& $Binary --nieves 'projects/Test 3D World/Labs/Nieves' --refuge-map-shot $tag --mute --snow-off --weather-at 0 --capture $png 2>&1)
        $code=$LASTEXITCODE
        $log|Set-Content -LiteralPath (Join-Path $dir "$tag.log")
        if($code -or $log -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $png)){
            $log|Out-Host;throw "Fallo $tag"
        }
        $route=$log|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json|Where-Object type -eq nieves_route
        if(!$route -or $route.visible -ne ($tag -eq 'open') -or
           $route.portal[0] -ne 0 -or $route.portal[1] -ne 14 -or
           $route.arrival[0] -ne 1024 -or $route.arrival[1] -ne 6 -or
           $route.relay[0] -ne 1033 -or $route.relay[1] -ne -53){
            throw "La carta no concuerda con el cruce de Nieves ($tag)"
        }
    }
    Add-Type -AssemblyName System.Drawing
    $a=[Drawing.Bitmap]::new((Join-Path $dir 'open.png'))
    $b=[Drawing.Bitmap]::new((Join-Path $dir 'closed.png'))
    try{
        if($a.Size -ne $b.Size){throw 'Tamaños distintos'}
        $paper=0; $ink=0; $delta=0
        for($y=[int]($a.Height*0.18);$y -lt $a.Height*0.26;$y+=2){
            for($x=[int]($a.Width*0.12);$x -lt $a.Width*0.60;$x+=2){
                $p=$a.GetPixel($x,$y);$q=$b.GetPixel($x,$y)
                if($p.R -gt 180 -and $p.G -gt 135){$paper++}
                if($p.G -lt 110 -and $p.R -lt 110){$ink++}
                if([math]::Abs([int]$p.R-[int]$q.R) -gt 20){$delta++}
            }
        }
        if($paper -lt 300 -or $ink -lt 200 -or $delta -lt 1000){throw 'La carta o sus letras apenas se ven'}
    }finally{$a.Dispose();$b.Dispose()}
    [ordered]@{paper=$paper;ink=$ink;changed=$delta;path=$dir}|ConvertTo-Json
}finally{
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$saved[$key],'Process')}
}
