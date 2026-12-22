[CmdletBinding()]
param([switch]$SkipBuild)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$validation=$env:PLUSD_VK_VALIDATION
$sync=$env:VK_LAYER_VALIDATE_SYNC
$shots=@{}
Push-Location $root
try {
    if (!$SkipBuild) {
        & cargo build --offline --locked --release --no-default-features --features vulkan-preview --bin plusd-vulkan
        if ($LASTEXITCODE) { throw 'No compiló PlusD Vulkan' }
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $dir=Join-Path $root ('target/nieves-refugio/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves','--weather-at','0','--snow-off','--mute','--refuge-shot')
    foreach($mode in 'antes','refugio','sin-luz-de-ventanas'){
        $flags=@()
        if($mode -eq 'antes'){$flags+='--refuge-classic'}
        if($mode -eq 'sin-luz-de-ventanas'){$flags+='--refuge-no-window-light'}
        $png=Join-Path $dir "$mode.png"
        $run=@(& target/release/plusd-vulkan.exe @base @flags --capture $png 2>&1)
        $code=$LASTEXITCODE
        $run|Set-Content -LiteralPath (Join-Path $dir "$mode.log") -Encoding UTF8
        if($code -or $run -match 'Validation Error|VUID-|SYNC-HAZARD'){$run|Out-Host;throw "Falló $mode"}
        $shots[$mode]=[Drawing.Bitmap]::new($png)
    }
    function Sample([Drawing.Bitmap]$before,[Drawing.Bitmap]$after,[int[]]$box) {
        if($before.Size -ne $after.Size){throw 'Capturas de tamaños distintos'}
        $n=0;$changed=0;$warmer=0;$peak=0
        for($y=[int]($box[1]*$before.Height/900);$y -lt $box[3]*$before.Height/900;$y+=2){
            for($x=[int]($box[0]*$before.Width/1600);$x -lt $box[2]*$before.Width/1600;$x+=2){
                $a=$before.GetPixel($x,$y);$b=$after.GetPixel($x,$y)
                $dr=[int]$b.R-$a.R;$dg=[int]$b.G-$a.G;$db=[int]$b.B-$a.B
                $d=[Math]::Max([Math]::Abs($dr),[Math]::Max([Math]::Abs($dg),[Math]::Abs($db)))
                if($d -gt 5){$changed++}
                if($dr - $db -gt 3 -and $dr -gt 3){$warmer++}
                $peak=[Math]::Max($peak,$d)
                $n++
            }
        }
        [ordered]@{samples=$n;changed=$changed;warmer=$warmer;peak=$peak}
    }
    $a=$shots['antes'];$b=$shots['refugio'];$noSpill=$shots['sin-luz-de-ventanas']
    $stats=[ordered]@{
        pines=(Sample $a $b @(32,66,520,425))
        roof=(Sample $a $b @(558,300,1001,403))
        window_left=(Sample $a $b @(574,447,642,492))
        window_right=(Sample $a $b @(855,468,947,524))
        floor_spill=(Sample $noSpill $b @(553,618,1040,765))
        sky_control=(Sample $a $b @(1010,70,1370,155))
    }
    $stats|ConvertTo-Json -Depth 5|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
    if($stats.pines.changed -lt 180 -or $stats.roof.changed -lt 350 -or
        $stats.window_left.warmer -lt 60 -or $stats.window_right.warmer -lt 60 -or
        $stats.floor_spill.warmer -lt 300 -or $stats.sky_control.peak -gt 3) {
        throw 'La pasada no modificó las zonas previstas, o alteró el cielo'
    }
    Write-Output $dir
}finally {
    foreach($img in $shots.Values){$img.Dispose()}
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$validation;$env:VK_LAYER_VALIDATE_SYNC=$sync
}
