[CmdletBinding()]
param([switch]$SkipBuild,[switch]$Perf)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$validation=$env:PLUSD_VK_VALIDATION
$sync=$env:VK_LAYER_VALIDATE_SYNC
$timings=$env:PLUSD_GPU_TIMINGS
$frames=$env:PLUSD_VK_FRAMES
$shots=@{}
Push-Location $root
try {
    if (!$SkipBuild) {
        & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if ($LASTEXITCODE) {throw 'No compiló PlusD Vulkan'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $env:PLUSD_GPU_TIMINGS=$null;$env:PLUSD_VK_FRAMES=$null
    $dir=Join-Path $root ('target/nieves-ventisqueros/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves','--deep-snow','--weather-dynamic',
            '--forecast','17','--wind-scale','2.4','--snow-off','--ground-snow-off','--mute')
    function Run-Nieves($Name,[string[]]$Flags) {
        $lines=@(& target/release/plusd-vulkan.exe @base @Flags 2>&1)
        $code=$LASTEXITCODE
        $lines|Set-Content -LiteralPath (Join-Path $dir "$Name.log") -Encoding utf8
        if ($code -or $lines -match 'VUID-|Validation Error|SYNC-HAZARD') {
            $lines|Out-Host;throw "Falló $Name"
        }
        @{
            rows=@($lines|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json)
            scene=@(foreach($line in $lines) {
                if ([string]$line -match 'sombras [0-9.]+ ms.*escena ([0-9.]+) ms') {
                    [double]::Parse($Matches[1],[cultureinfo]::InvariantCulture)
                }
            })
        }
    }
    function Compare-Pixels($a,$b,[int[]]$r) {
        if ($a.Size -ne $b.Size) {throw 'Resolución distinta'}
        $sum=0;$n=0;$changed=0
        for($y=[int]($r[1]*$a.Height/900);$y -lt $r[3]*$a.Height/900;$y+=3){
            for($x=[int]($r[0]*$a.Width/1600);$x -lt $r[2]*$a.Width/1600;$x+=3){
                $u=$a.GetPixel($x,$y);$v=$b.GetPixel($x,$y)
                $d=[math]::Max([math]::Abs($u.R-$v.R),[math]::Max([math]::Abs($u.G-$v.G),[math]::Abs($u.B-$v.B)))
                $sum+=$d;$n++
                if($d -gt 4){$changed++}
            }
        }
        [ordered]@{samples=$n;changed=$changed;mean_rgb_delta=$sum/$n}
    }
    $records=@{}
    foreach($site in 'valley','refuge') {
        foreach($mode in 'off','on') {
            $name="$site-$mode"
            $png=Join-Path $dir "$name.png"
            $flag=if($mode -eq 'on'){'--snow-drifts'}else{'--snow-drifts-off'}
            $run=Run-Nieves $name @('--snow-drifts-shot',$site,'--weather-at','86',$flag,'--capture',$png)
            $records[$name]=$run.rows
            $shots[$name]=[Drawing.Bitmap]::new($png)
        }
    }
    $stats=[ordered]@{
        valley_snow=(Compare-Pixels $shots['valley-off'] $shots['valley-on'] @(1030,380,1550,865))
        refuge_snow=(Compare-Pixels $shots['refuge-off'] $shots['refuge-on'] @(560,563,1350,845))
        sky_control=(Compare-Pixels $shots['valley-off'] $shots['valley-on'] @(20,15,260,105))
        field=($records['valley-on']|Where-Object type -eq nieves_snow_drifts)
    }
    if ($stats.field.cells -lt 1000 -or $stats.field.additional_gpu_bytes -ne 0 -or
        $stats.valley_snow.changed -lt 300 -or $stats.refuge_snow.changed -lt 50 -or
        $stats.sky_control.changed -gt 2) {throw "El control de acumulación no pasó: $($stats|ConvertTo-Json -Depth 5)"}
    if ($Perf) {
        $env:PLUSD_VK_VALIDATION=$null;$env:VK_LAYER_VALIDATE_SYNC=$null
        $env:PLUSD_GPU_TIMINGS='1';$env:PLUSD_VK_FRAMES='240'
        $ordinal=0
        $stats['perf']=@(foreach($mode in 'off','on','on','off') {
            $ordinal++
            $flag=if($mode -eq 'on'){'--snow-drifts'}else{'--snow-drifts-off'}
            $run=Run-Nieves "perf-$ordinal-$mode" @('--weather-at','86',$flag)
            if($run.scene.Count -lt 3){throw "No hay suficientes muestras GPU para $mode"}
            $sample=$run.scene|Select-Object -Skip 1|Measure-Object -Average
            [ordered]@{mode=$mode;scene_gpu_mean_ms=$sample.Average;windows_after_warmup=$sample.Count}
        })
    }
    $stats|ConvertTo-Json -Depth 8|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
    Write-Output $dir
} finally {
    foreach($shot in $shots.Values){$shot.Dispose()}
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$validation;$env:VK_LAYER_VALIDATE_SYNC=$sync
    $env:PLUSD_GPU_TIMINGS=$timings;$env:PLUSD_VK_FRAMES=$frames
}
