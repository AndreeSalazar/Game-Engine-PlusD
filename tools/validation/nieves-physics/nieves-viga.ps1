[CmdletBinding()]
param([switch]$SkipBenchmark)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$project = Join-Path $repo 'projects/Test 3D World/Labs/Nieves'
$exe = Join-Path $repo 'target/release/plusd-vulkan.exe'
$out = Join-Path $repo ('target/nieves-viga/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$null = New-Item -ItemType Directory -Path $out
$oldLayer = $env:PLUSD_VK_VALIDATION
$oldSync = $env:VK_LAYER_VALIDATE_SYNC

function Sample([string]$Name,[int]$Frame,[string[]]$Extra) {
    $png = Join-Path $out "$Name.png"
    $flags = @('--nieves',$project,'--beam-lab','--beam-stress','--mute','--beam-frame',[string]$Frame,'--capture',$png)
    $lines = @(& $exe @flags @Extra 2>&1)
    $code = $LASTEXITCODE
    $lines | Set-Content -LiteralPath (Join-Path $out "$Name.log") -Encoding utf8
    if($code -or !(Test-Path -LiteralPath $png) -or $lines -match 'Validation Error|VUID-|SYNC-HAZARD'){
        throw "Falló la captura $Name. Ver $out"
    }
    $json = @($lines | Where-Object {[string]$_ -match '"type":"nieves_beam"'})
    if($json.Count -ne 1){throw "Falta el resultado de $Name"}
    $r = $json[0] | ConvertFrom-Json
    if($r.ticks -ne $Frame*2 -or $r.sections.Count -ne 13){throw "Timeline inválida: $Name"}
    if(!$r.dynamic -and (
        $null -eq $r.absolute_error_m -or $r.absolute_error_m -gt 1.0e-7 -or
        [math]::Abs($r.root_reaction_n-$r.point_n-4.8*$r.line_n_m) -gt 0.005 -or
        [math]::Abs($r.root_moment_nm-$r.point_n*$r.point_m-4.8*4.8*0.5*$r.line_n_m) -gt 0.005)){
        throw "No coincide con el equilibrio y la flecha de referencia: $Name"
    }
    return $r
}

Push-Location $repo
try {
    cargo build --offline --locked --release --no-default-features --features vulkan-preview --bin plusd-vulkan
    if($LASTEXITCODE){throw 'Falló la compilación nativa'}
    $env:PLUSD_VK_VALIDATION='1'
    $env:VK_LAYER_VALIDATE_SYNC='1'
    $own = Sample 'peso-propio' 0 @()
    $elastic = Sample 'flexion' 80 @()
    $offNode = Sample 'carga-interior' 80 @('--beam-point','0.55')
    $spread = Sample 'carga-distribuida' 80 @('--beam-force','0','--beam-spread','680')
    $damage = Sample 'dano' 30 @('--beam-force','3600')
    $fall = Sample 'separacion' 55 @('--beam-force','3600')
    $rest = Sample 'reposo' 220 @('--beam-force','3600')
    $again = Sample 'repeticion' 220 @('--beam-force','3600')
    $up = Sample 'rebote' 90 @('--beam-pulse')
    $ring = Sample 'oscilacion' 270 @('--beam-pulse')

    if($elastic.failure -or $spread.failure -or $offNode.failure -or $own.failure -or
       $elastic.full_span_tip_down_m -le $own.full_span_tip_down_m -or
       $offNode.full_span_tip_down_m -ge $elastic.full_span_tip_down_m -or
       $spread.full_span_tip_down_m -ge $elastic.full_span_tip_down_m) {
        throw 'Los controles elásticos no se comportaron como un voladizo'
    }
    if($damage.failure -or $damage.sections[2].damage -le 0 -or $damage.sections[2].damage -ge 1 -or
       $fall.failure.node -ne 2 -or $fall.failure.tick -le $damage.ticks -or $fall.debris_contacts -ne 0 -or
       $rest.fragment.offset_m[1] -ge -0.85 -or !$rest.fragment.sleeping -or $rest.debris_contacts -le 0){
        throw 'No se verificó el tránsito de daño a fractura y reposo'
    }
    if(($rest.fragment | ConvertTo-Json -Depth 8 -Compress) -cne ($again.fragment | ConvertTo-Json -Depth 8 -Compress) -or
       ($rest.failure | ConvertTo-Json -Compress) -cne ($again.failure | ConvertTo-Json -Compress)){
        throw 'La simulación fija no se repitió'
    }
    if(!$ring.dynamic -or $ring.release_tick -ne 160 -or $ring.failure -or $ring.point_n -ne 0 -or
        $up.full_span_tip_down_m -ge 0 -or $ring.same_direction_crossings -lt 8 -or
        [math]::Abs($ring.measured_ring_hz/$ring.fundamental_hz-1.0) -gt 0.015) {
        throw 'La descarga no recuperó la frecuencia fundamental'
    }

    $bench=$null
    if(!$SkipBenchmark){
        $env:PLUSD_VK_VALIDATION=$null
        $env:VK_LAYER_VALIDATE_SYNC=$null
        $lines=@(& (Join-Path $repo 'tools/launchers/nieves/NievesViga.cmd') --beam-pulse --beam-check --mute 2>&1)
        $code=$LASTEXITCODE
        $lines|Set-Content -LiteralPath (Join-Path $out 'cuadros.log') -Encoding utf8
        if($code){throw 'Falló la prueba de 300 cuadros del launcher'}
        $bench=$lines|Where-Object {[string]$_ -match '"type":"nieves_beam_check"'}|Select-Object -Last 1|ConvertFrom-Json
        if(!$bench -or $bench.frames -ne 300 -or $bench.result.same_direction_crossings -lt 8){
            throw 'Benchmark incompleto'
        }
    }
    [ordered]@{
        self_weight_tip_mm=$own.full_span_tip_down_m*1000
        loaded_tip_mm=$elastic.full_span_tip_down_m*1000
        analytic_tip_mm=$elastic.exact_tip_down_m*1000
        elastic_root_reaction_n=$elastic.root_reaction_n
        interior_tip_mm=$offNode.full_span_tip_down_m*1000
        uniform_tip_mm=$spread.full_span_tip_down_m*1000
        first_failure_tick=$rest.failure.tick
        failure_station_m=$rest.failure.station_m
        fragment_fall_m=-$rest.fragment.offset_m[1]
        fragment_contacts=$rest.debris_contacts
        predicted_hz=$ring.fundamental_hz
        measured_hz=$ring.measured_ring_hz
        render_p95_ms=$bench.p95_ms
        worst_render_ms=$bench.worst_ms
        beam_cpu_tick_max_us=$bench.result.peak_cpu_solve_us
    } | ConvertTo-Json | Tee-Object -FilePath (Join-Path $out 'summary.json')
    Write-Output $out
}
finally {
    $env:PLUSD_VK_VALIDATION=$oldLayer
    $env:VK_LAYER_VALIDATE_SYNC=$oldSync
    Pop-Location
}
