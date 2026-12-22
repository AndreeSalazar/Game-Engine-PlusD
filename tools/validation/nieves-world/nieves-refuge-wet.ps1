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
    $dir=Join-Path $root ('target/nieves-refuge-wet/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $reports=[ordered]@{}
    foreach($tag in 'dry','fresh','thaw','gone'){
        $png=Join-Path $dir "$tag.png"
        $log=@(& target/release/plusd-vulkan.exe --nieves 'projects/Test 3D World/Labs/Nieves' --refuge-wet-shot $tag --mute --snow-off --weather-at 0 --capture $png 2>&1)
        $code=$LASTEXITCODE
        $log|Set-Content -LiteralPath (Join-Path $dir "$tag.log")
        if($code -or $log -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $png)){$log|Out-Host;throw "Fallo $tag"}
        $reports[$tag]=$log|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json|Where-Object type -eq nieves_wet_run
        if(!$reports[$tag]){throw "Falta la prueba $tag"}
    }
    if($reports['dry'].visible -ne 0 -or $reports['dry'].transfers -ne 0 -or
       $reports['fresh'].visible -lt 3 -or $reports['fresh'].max_slush -le 0.05 -or
       $reports['thaw'].visible -lt 3 -or $reports['thaw'].max_slush -ne 0 -or
       $reports['gone'].visible -ne 0){$reports|ConvertTo-Json -Depth 4|Out-Host;throw 'Fallo de transferencia o secado'}
    if((Get-FileHash (Join-Path $dir 'dry.png')).Hash -ne (Get-FileHash (Join-Path $dir 'gone.png')).Hash){
        throw 'El piso seco tras 34 s debe coincidir con botas limpias'
    }
    $a=[Drawing.Bitmap]::new((Join-Path $dir 'dry.png'))
    $b=[Drawing.Bitmap]::new((Join-Path $dir 'fresh.png'))
    try{
        $changed=0
        for($y=[int]($a.Height*0.4);$y -lt $a.Height;$y+=2){
            for($x=0;$x -lt $a.Width;$x+=2){
                $p=$a.GetPixel($x,$y);$q=$b.GetPixel($x,$y)
                if([math]::Max([math]::Abs($p.R-$q.R),[math]::Max([math]::Abs($p.G-$q.G),[math]::Abs($p.B-$q.B))) -gt 5){$changed++}
            }
        }
        if($changed -lt 100){throw "Las huellas apenas se distinguen ($changed)"}
    }finally{$a.Dispose();$b.Dispose()}
    [ordered]@{states=$reports;floor_samples_changed=$changed}|ConvertTo-Json -Depth 7|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
    $dir
}finally{
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$saved[$key],'Process')}
}
