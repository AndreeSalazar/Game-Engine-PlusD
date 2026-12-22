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
    $env:PLUSD_VK_VALIDATION='1'; $env:VK_LAYER_VALIDATE_SYNC='1'; $env:PLUSD_COMPARAR_PASEO='1'; $env:PLUSD_VK_FRAMES=$null
    $dir=Join-Path $root ('target/nieves-lamp-comparison/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Force -Path $dir
    foreach($tag in 'on','off','side'){
      $png=Join-Path $dir "$tag.png"
      $log=@(& $Binary --nieves 'projects/Test 3D World/Labs/Nieves' --refuge-lamp-shot $tag --mute --snow-off --weather-at 0 --capture $png 2>&1)
      $code=$LASTEXITCODE
      $log|Set-Content -LiteralPath (Join-Path $dir "$tag.log")
      if($code -or $log -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $png)){$log|Out-Host;throw "Fallo $tag"}
      $png
    }
    Add-Type -AssemblyName System.Drawing
    $on=[Drawing.Bitmap]::new((Join-Path $dir 'on.png'))
    $off=[Drawing.Bitmap]::new((Join-Path $dir 'off.png'))
    function Response([int]$left,[int]$top,[int]$width,[int]$height){
        $sum=0.0
        for($y=$top;$y -lt $top+$height;$y++){
            for($x=$left;$x -lt $left+$width;$x++){
                $sum+=[int]$on.GetPixel($x,$y).R-[int]$off.GetPixel($x,$y).R
            }
        }
        $sum/($width*$height)
    }
    try{
        if($on.Width -ne 1600 -or $on.Height -ne 900 -or $off.Size -ne $on.Size){throw 'Capturas deben ser 1600x900'}
        # Same plank: compare the shadow of the first tin and the gap beside it.
        $wallShade=Response 727 117 26 20
        $wallLit=Response 788 117 15 20
        $floor=Response 676 632 34 24
        if($wallLit -lt 70 -or $wallShade -gt (0.60*$wallLit) -or $floor -gt (0.60*$wallLit)){
            throw "Sombras del farol mal resueltas: pared iluminada $wallLit, sombra $wallShade, bajo la mesa $floor"
        }
        @{wall_lit_delta=$wallLit;wall_shadow_delta=$wallShade;under_table_delta=$floor}|ConvertTo-Json
    }finally{$on.Dispose();$off.Dispose()}
}finally{
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$saved[$key],'Process')}
}
