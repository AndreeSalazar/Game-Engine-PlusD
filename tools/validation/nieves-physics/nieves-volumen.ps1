[CmdletBinding()]
param([switch]$SkipBuild,[switch]$Perf)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$validation=$env:PLUSD_VK_VALIDATION
$sync=$env:VK_LAYER_VALIDATE_SYNC
$timings=$env:PLUSD_GPU_TIMINGS
$frames=$env:PLUSD_VK_FRAMES
$replay=$env:PLUSD_COMPARAR_PASEO
$shots=@{}
Push-Location $root
try {
    if (!$SkipBuild) {
        & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if ($LASTEXITCODE) {throw 'No compiló PlusD Vulkan'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $env:PLUSD_GPU_TIMINGS=$null;$env:PLUSD_VK_FRAMES=$null
    # Freeze animated trees as well as weather and camera for an exact A/B.
    $env:PLUSD_COMPARAR_PASEO='1'
    $dir=Join-Path $root ('target/nieves-volumen/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves','--deep-snow','--snow-drifts',
            '--weather-dynamic','--weather-at','86','--forecast','17','--snow-off','--mute')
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
                if ([string]$line -match 'sombras ([0-9.]+) ms.*escena ([0-9.]+) ms') {
                    [double]::Parse($Matches[1],[cultureinfo]::InvariantCulture)+
                        [double]::Parse($Matches[2],[cultureinfo]::InvariantCulture)
                }
            })
        }
    }
    function Compare-Pixels($a,$b) {
        if ($a.Size -ne $b.Size) {throw 'Resolución distinta'}
        $n=0;$changed=0;$max=0
        for($y=0;$y -lt $a.Height;$y+=3){
            for($x=0;$x -lt $a.Width;$x+=3){
                $u=$a.GetPixel($x,$y);$v=$b.GetPixel($x,$y)
                $d=[math]::Max([math]::Abs($u.R-$v.R),[math]::Max([math]::Abs($u.G-$v.G),[math]::Abs($u.B-$v.B)))
                $n++
                if($d -gt 4){$changed++}
                $max=[math]::Max($max,$d)
            }
        }
        [ordered]@{samples=$n;changed=$changed;max_rgb_delta=$max}
    }
    $records=@{}
    foreach($distance in 'near','far') {
        foreach($mode in 'off','on') {
            $name="$distance-$mode"
            $png=Join-Path $dir "$name.png"
            $flag=if($mode -eq 'on'){'--snow-banks'}else{'--snow-banks-off'}
            $run=Run-Nieves $name @('--snow-banks-shot',$distance,$flag,'--capture',$png)
            $records[$name]=$run.rows
            $shots[$name]=[Drawing.Bitmap]::new($png)
        }
    }
    $classicPath=Join-Path $dir 'near-classic.png'
    $classic=Run-Nieves 'near-classic' @('--snow-banks','--snow-banks-classic','--snow-banks-shot','near','--capture',$classicPath)
    $shots['near-classic']=[Drawing.Bitmap]::new($classicPath)
    $stats=[ordered]@{
        finish_delta=(Compare-Pixels $shots['near-classic'] $shots['near-on'])
        classic_mesh=($classic.rows|Where-Object type -eq nieves_snow_banks_mesh)
        near_delta=(Compare-Pixels $shots['near-off'] $shots['near-on'])
        far_delta=(Compare-Pixels $shots['far-off'] $shots['far-on'])
        mesh=($records['near-on']|Where-Object type -eq nieves_snow_banks_mesh)
        drawn_near=($records['near-on']|Where-Object type -eq nieves_snow_banks_draw).drawn_triangles
        drawn_far=($records['far-on']|Where-Object type -eq nieves_snow_banks_draw).drawn_triangles
    }
    if ($stats.mesh.finish -ne 'powder' -or $stats.classic_mesh.finish -ne 'classic' -or
        $stats.finish_delta.changed -lt 250 -or $stats.classic_mesh.geometry_bytes -ne $stats.mesh.geometry_bytes -or
        $stats.mesh.texture_bytes -ne 0 -or $stats.mesh.geometry_bytes -gt 163840 -or
        $stats.mesh.max_relief_m -lt 0.20 -or $stats.drawn_near -ne 3168 -or $stats.drawn_far -ne 0 -or
        $stats.near_delta.changed -lt 300 -or $stats.far_delta.max_rgb_delta -gt 1) {
        throw "No pasaron el presupuesto, la forma o el descarte: $($stats|ConvertTo-Json -Depth 5)"
    }
    if ($Perf) {
        $env:PLUSD_VK_VALIDATION=$null;$env:VK_LAYER_VALIDATE_SYNC=$null
        $env:PLUSD_GPU_TIMINGS='1';$env:PLUSD_VK_FRAMES='240'
        $ordinal=0
        $stats['perf']=@(foreach($mode in 'classic','powder','powder','classic') {
            $ordinal++
            $flags=@('--snow-banks')
            if($mode -eq 'classic'){$flags+='--snow-banks-classic'}
            $run=Run-Nieves "perf-$ordinal-$mode" $flags
            if($run.scene.Count -lt 3){throw "No hay suficientes muestras GPU para $mode"}
            $sample=$run.scene|Select-Object -Skip 1|Measure-Object -Average
            [ordered]@{mode=$mode;scene_shadow_gpu_mean_ms=$sample.Average;windows_after_warmup=$sample.Count}
        })
    }
    $stats|ConvertTo-Json -Depth 8|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
    Write-Output $dir
} finally {
    foreach($shot in $shots.Values){$shot.Dispose()}
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$validation;$env:VK_LAYER_VALIDATE_SYNC=$sync
    $env:PLUSD_GPU_TIMINGS=$timings;$env:PLUSD_VK_FRAMES=$frames
    $env:PLUSD_COMPARAR_PASEO=$replay
}
