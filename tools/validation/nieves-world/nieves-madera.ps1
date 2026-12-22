[CmdletBinding()]
param([switch]$SkipBuild)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$validation=$env:PLUSD_VK_VALIDATION
$sync=$env:VK_LAYER_VALIDATE_SYNC
$replay=$env:PLUSD_COMPARAR_PASEO
$shots=@{}
Push-Location $root
try {
    if(!$SkipBuild){
        & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'No compiló PlusD Vulkan'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1';$env:PLUSD_COMPARAR_PASEO='1'
    $dir=Join-Path $root ('target/nieves-madera/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves','--weather-at','0','--snow-off','--mute','--snow-banks-shot','near')
    foreach($style in 'antes','alerce'){
        $flags=@()
        if($style -eq 'antes'){$flags+='--refuge-wood-classic'}
        $png=Join-Path $dir "$style.png"
        $lines=@(& target/release/plusd-vulkan.exe @base @flags --capture $png 2>&1)
        $code=$LASTEXITCODE
        $lines|Set-Content -LiteralPath (Join-Path $dir "$style.log") -Encoding utf8
        if($code -or $lines -match 'VUID-|Validation Error|SYNC-HAZARD'){
            $lines|Out-Host;throw "Falló $style"
        }
        $shots[$style]=[Drawing.Bitmap]::new($png)
    }
    function Sample-Pixels($a,$b,[int[]]$box){
        if($a.Size -ne $b.Size){throw 'Tamaños distintos'}
        $n=0;$changed=0;$total=0;$max=0;$warmBefore=0;$warmAfter=0
        for($y=[int]($box[1]*$a.Height/900);$y -lt $box[3]*$a.Height/900;$y+=2){
            for($x=[int]($box[0]*$a.Width/1600);$x -lt $box[2]*$a.Width/1600;$x+=2){
                $u=$a.GetPixel($x,$y);$v=$b.GetPixel($x,$y)
                $diff=[math]::Max([math]::Abs($u.R-$v.R),[math]::Max([math]::Abs($u.G-$v.G),[math]::Abs($u.B-$v.B)))
                if($diff -gt 4){$changed++}
                $total+=$diff;$n++;$max=[math]::Max($max,$diff)
                $warmBefore+=[int]$u.R-[int]$u.B
                $warmAfter+=[int]$v.R-[int]$v.B
            }
        }
        [ordered]@{samples=$n;changed=$changed;mean_rgb_delta=$total/$n;max_rgb_delta=$max;
                   mean_warmth_before=$warmBefore/$n;mean_warmth_after=$warmAfter/$n}
    }
    $a=$shots['antes'];$b=$shots['alerce']
    $stats=[ordered]@{
        boards=(Sample-Pixels $a $b @(261,128,365,296))
        recess=(Sample-Pixels $a $b @(783,87,852,255))
        glass=(Sample-Pixels $a $b @(579,131,602,186))
        sky=(Sample-Pixels $a $b @(935,20,1170,102))
    }
    $stats|ConvertTo-Json -Depth 6|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
    if($stats.boards.changed -lt 350 -or $stats.recess.changed -lt 200 -or
       $stats.sky.max_rgb_delta -gt 1 -or $stats.glass.mean_rgb_delta -gt 7 -or
       $stats.glass.mean_warmth_after -lt 0.9*$stats.glass.mean_warmth_before){
        throw 'No pasó el control de madera frente a materiales intactos'
    }
    Write-Output $dir
} finally {
    foreach($shot in $shots.Values){$shot.Dispose()}
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$validation;$env:VK_LAYER_VALIDATE_SYNC=$sync;$env:PLUSD_COMPARAR_PASEO=$replay
}
