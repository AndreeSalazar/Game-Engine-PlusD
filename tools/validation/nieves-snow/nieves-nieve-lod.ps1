[CmdletBinding()]
param([switch]$SkipBuild,[switch]$Perf)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$prior=$env:PLUSD_VK_VALIDATION
$sync=$env:VK_LAYER_VALIDATE_SYNC
$timings=$env:PLUSD_GPU_TIMINGS
$shots=@{}
Push-Location $root
try {
    if (!$SkipBuild) {
        & cargo build --offline --locked --release --no-default-features --features vulkan-preview --bin plusd-vulkan
        if ($LASTEXITCODE) { throw 'No compiló PlusD Vulkan' }
    }
    $dir=Join-Path $root ('target/nieves-lod/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves','--weather-at','0','--snow-off','--mute')

    function Run-Nieves($Name,[string[]]$Flags) {
        $lines=@(& target/release/plusd-vulkan.exe @base @Flags 2>&1)
        $code=$LASTEXITCODE
        $lines|Set-Content -LiteralPath (Join-Path $dir "$Name.log") -Encoding utf8
        if ($code -or $lines -match 'VUID-|Validation Error|SYNC-HAZARD') {
            $lines|Out-Host
            throw "Falló $Name"
        }
        return @{
            rows=@($lines|Where-Object{[string]$_ -match '^\{'}|ConvertFrom-Json)
            times=@(foreach($line in $lines) {
                if ([string]$line -match 'sombras ([0-9.]+) ms.*escena ([0-9.]+) ms') {
                    [double]::Parse($Matches[1],[cultureinfo]::InvariantCulture) +
                    [double]::Parse($Matches[2],[cultureinfo]::InvariantCulture)
                }
            })
        }
    }

    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1';$env:PLUSD_GPU_TIMINGS=$null
    $detail=@{}
    foreach ($mode in 'seam','mixed-seam') {
        $png=Join-Path $dir "$mode.png"
        $run=Run-Nieves $mode @("--deep-snow-$mode",'--capture',$png)
        $detail[$mode]=($run.rows|Where-Object type -eq nieves_snow_detail).lod
        $shots[$mode]=[Drawing.Bitmap]::new($png)
    }
    if ($detail['seam'].triangles -ne 184320 -or $detail['mixed-seam'].triangles -ne 118440 -or
        ($detail['mixed-seam'].coarse_tiles -join ',') -ne 'True,True,False') {
        throw 'No se dibujaron los dos niveles esperados'
    }
    $a=$shots['seam'];$b=$shots['mixed-seam']
    if ($a.Size -ne $b.Size){throw 'Capturas con resoluciones distintas'}
    $n=0;$changed=0;$max=0
    for($y=[int](230*$a.Height/900);$y -lt 330*$a.Height/900;$y++){
        for($x=[int](710*$a.Width/1600);$x -lt 845*$a.Width/1600;$x++){
            $u=$a.GetPixel($x,$y);$v=$b.GetPixel($x,$y);$n++
            $d=[math]::Max([math]::Abs($u.R-$v.R),[math]::Max([math]::Abs($u.G-$v.G),[math]::Abs($u.B-$v.B)))
            if($d -gt 3){$changed++}
            $max=[math]::Max($max,$d)
        }
    }
    $results=[ordered]@{fixed=$detail['seam'];mixed=$detail['mixed-seam'];
        checked_pixels=$n;pixels_over_3=$changed;max_rgb_delta=$max}
    if($changed -gt $n*0.01){throw "La huella cambió al cruzar niveles: $changed/$n muestras >3/255"}
    $results|ConvertTo-Json -Depth 8|Set-Content -LiteralPath (Join-Path $dir 'resumen.json') -Encoding utf8
    Write-Host ("Costura fina/gruesa: {0} de {1} píxeles difieren más de 3/255." -f $changed,$n)
    Write-Output $dir
    if ($Perf) {
        $env:PLUSD_VK_VALIDATION=$null;$env:VK_LAYER_VALIDATE_SYNC=$null;$env:PLUSD_GPU_TIMINGS='1'
        $ordinal=0
        $results['tours']=@(foreach ($mode in 'fixed','adaptive','adaptive','fixed') {
            $ordinal++
            $flags=@('--tour-check')
            $flags+=if($mode -eq 'adaptive'){'--deep-snow'}else{'--deep-snow-fixed'}
            $run=Run-Nieves "$ordinal-$mode" $flags
            $walk=$run.rows|Where-Object type -eq nieves_walk_check
            if (!$walk -or $walk.route -ne 'refuge_portal_tower' -or $walk.stored_prints[1] -le 0 -or
                ($mode -eq 'adaptive' -and ($walk.snow_lod.coarse_frames -le 0 -or $walk.snow_lod.mean_triangles -ge 184320)) -or
                ($mode -eq 'fixed' -and $walk.snow_lod.mean_triangles -ne 184320)) {
                throw "No se verificó la vuelta $ordinal ($mode)"
            }
            $gpu=$run.times|Measure-Object -Average
            Write-Host ("Vuelta {0} ({1}): {2:N0} triángulos de cubierta en promedio, p95 {3:N2} ms." -f $ordinal,$mode,$walk.snow_lod.mean_triangles,$walk.frame_gap_p95_ms)
            [ordered]@{mode=$mode;walk=$walk;gpu_shadow_scene_60f_windows=$gpu.Count;gpu_shadow_scene_mean_ms=$gpu.Average}
        })
        $results|ConvertTo-Json -Depth 8|Set-Content -LiteralPath (Join-Path $dir 'resumen.json') -Encoding utf8
    }
} finally {
    foreach ($shot in $shots.Values){$shot.Dispose()}
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$prior;$env:VK_LAYER_VALIDATE_SYNC=$sync;$env:PLUSD_GPU_TIMINGS=$timings
}
