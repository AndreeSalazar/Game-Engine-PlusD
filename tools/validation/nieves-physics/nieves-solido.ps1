[CmdletBinding()]
param([switch]$SkipBenchmark)
$ErrorActionPreference='Stop'
$repo=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$project=Join-Path $repo 'projects/Test 3D World/Labs/Nieves'
$exe=Join-Path $repo 'target/release/plusd-vulkan.exe'
$out=Join-Path $repo ('target/nieves-solido/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$null=New-Item -ItemType Directory -Path $out
$oldValidation=$env:PLUSD_VK_VALIDATION
$oldSync=$env:VK_LAYER_VALIDATE_SYNC

function Fixture([string]$Name,[string[]]$Flags) {
    $png=Join-Path $out "$Name.png"
    $base=@('--nieves',$project,'--solid-lab','--solid-frame','72','--mute','--capture',$png)
    $rows=@(& $exe @base @Flags 2>&1)
    $code=$LASTEXITCODE
    $rows|Set-Content -LiteralPath (Join-Path $out "$Name.log") -Encoding utf8
    if($code -or !(Test-Path -LiteralPath $png) -or $rows -match 'Validation Error|VUID-|SYNC-HAZARD'){
        throw "Falló la captura nativa de $Name : $out"
    }
    $json=@($rows|Where-Object {[string]$_ -match '"type":"nieves_solid"'})
    if($json.Count -ne 1){throw "Falta la telemetría de $Name"}
    $r=$json[0]|ConvertFrom-Json
    if($r.ticks -ne 144 -or !$r.converged -or $r.min_jacobian -le 0.9 -or
        $r.residual_n -gt 0.03 -or $r.net_internal_n -gt 0.0001 -or
        [math]::Abs($r.reaction_n-$r.opposite_reaction_n) -gt 0.03){
        throw "Equilibrio, timeline o volumen inválido para $Name"
    }
    return $r
}
Push-Location $repo
try {
    cargo build --offline --locked --release --no-default-features --features vulkan-preview --bin plusd-vulkan
    if($LASTEXITCODE){throw 'Falló la compilación nativa'}
    $env:PLUSD_VK_VALIDATION='1'
    $env:VK_LAYER_VALIDATE_SYNC='1'
    $doc=Join-Path $out 'entalla.solid.json'
    $t=Fixture 'traccion' @('--solid-stress')
    $c=Fixture 'compresion' @('--solid-mode','compression','--solid-mises')
    $s=Fixture 'giro-rigido' @('--solid-mode','spin','--solid-stress')
    $r=Fixture 'traccion-girada' @('--solid-mode','rotated-tension','--solid-stress')
    $n=Fixture 'entalla' @('--solid-notch','--solid-cutaway','--solid-stress','--solid-export',$doc)
    $coarse=Fixture 'entalla-gruesa' @('--solid-notch','--solid-cutaway','--solid-stress','--solid-mesh','coarse')
    $mirror=Fixture 'entalla-espejo' @('--solid-notch','--solid-cutaway','--solid-stress','--solid-mesh','mirrored')
    $nc=Fixture 'entalla-comprimida' @('--solid-notch','--solid-cutaway','--solid-mises','--solid-mode','compression')

    foreach($bare in @($t,$c,$r)){
        if([math]::Abs($bare.reaction_n-$bare.reference_reaction_n) -gt 0.02 -or
           [math]::Abs($bare.height_m-$bare.reference_height_m) -gt 0.0000001){
            throw 'El bloque liso no reproduce el equilibrio y la deformación transversal analíticos.'
        }
    }
    if($t.reaction_n -lt 250000 -or $c.reaction_n -gt -250000 -or $s.rotation_deg -ne 137 -or
       [math]::Abs($s.reaction_n) -gt 0.00001 -or $s.peak_mises_pa -gt 0.00001 -or
       $s.energy_j -gt 0.00000001 -or $null -ne $s.opening_face -or $null -ne $c.opening_face -or
       $r.rotation_deg -ne 137 -or
       [math]::Abs($r.energy_j-$t.energy_j) -gt 0.00001 -or
       [math]::Abs($r.hotspot.max_tensile_pa-$t.hotspot.max_tensile_pa) -gt 0.01 -or
       [math]::Abs($r.opening_face.opening_pa-$t.opening_face.opening_pa) -gt 0.01 -or
       [math]::Abs($r.hotspot.tensile_axis_world[0]) -gt 0.85){
        throw 'La prueba de objetividad o el contraste de tracción y compresión no pasó.'
    }
    foreach($other in @($n,$coarse,$mirror)){
        if(!$other.cutaway -or !$other.opening_face -or $other.opening_face.opening_pa -le 1.35*$t.opening_face.opening_pa -or
           $other.hotspot.max_tensile_pa -le 1.55*$t.hotspot.max_tensile_pa -or
           [math]::Abs($other.hotspot.center_world_m[0]-$n.hotspot.center_world_m[0]) -gt 0.20 -or
           [math]::Abs($other.volume_m3-$n.volume_m3) -gt 0.000001){
            throw 'La entalla no mostró un punto crítico reproducible al cambiar la malla.'
        }
    }
    if($coarse.tetrahedra -ge $n.tetrahedra -or
       [math]::Abs($mirror.reaction_n-$n.reaction_n) -gt 0.03 -or
       $nc.reaction_n -ge 0){
        throw 'No se recuperó la comparación de mallas y sentido de la carga.'
    }
    $snap=Get-Content -LiteralPath $doc -Raw|ConvertFrom-Json
    if($snap.schema -ne 'plusd.tet-snapshot.v1' -or $snap.nodes.Count -ne $n.nodes -or
       $snap.tetrahedra.Count -ne $n.tetrahedra -or $snap.central_section.Count -eq 0 -or
       $snap.tetrahedra[0].cauchy_pa.Count -ne 3){
        throw 'Exportación incompleta para análisis externo.'
    }
    $python=Get-Command python -ErrorAction SilentlyContinue
    if($python) {
        $reader=Join-Path $repo 'Construcción para blender/Python/Utilidades/Houdini/plusd_tetra_sop.py'
        & $python.Source $reader $doc
        if($LASTEXITCODE){throw 'El lector del snapshot rechazó el JSON'}
    }
    $bench=$null
    if(!$SkipBenchmark){
        $env:PLUSD_VK_VALIDATION=$null
        $env:VK_LAYER_VALIDATE_SYNC=$null
        $rows=@(& (Join-Path $repo 'tools/launchers/nieves/NievesSolido.cmd') --solid-notch --solid-cutaway --solid-stress --solid-check --mute 2>&1)
        $code=$LASTEXITCODE
        $rows|Set-Content -LiteralPath (Join-Path $out 'cuadros.log') -Encoding utf8
        if($code){throw 'Falló el launcher nativo para la prueba de rendimiento'}
        $bench=$rows|Where-Object {[string]$_ -match '"type":"nieves_solid_check"'}|Select-Object -Last 1|ConvertFrom-Json
        if(!$bench -or $bench.frames -ne 300 -or !$bench.result.converged){throw 'Benchmark incompleto'}
    }
    [ordered]@{
        rotation_deg=$s.rotation_deg
        spin_peak_mises_pa=$s.peak_mises_pa
        axial_tension_reaction_n=$t.reaction_n
        axial_compression_reaction_n=$c.reaction_n
        max_tension_plain_pa=$t.hotspot.max_tensile_pa
        max_tension_notch_pa=$n.hotspot.max_tensile_pa
        max_tension_coarse_pa=$coarse.hotspot.max_tensile_pa
        max_tension_mirrored_pa=$mirror.hotspot.max_tensile_pa
        face_opening_notch_pa=$n.opening_face.opening_pa
        face_opening_notch_area_m2=$n.opening_face.area_m2
        render_p95_ms=$bench.p95_ms
        render_worst_ms=$bench.worst_ms
        max_solver_cpu_us=$bench.result.peak_cpu_step_us
    } | ConvertTo-Json | Tee-Object -FilePath (Join-Path $out 'summary.json')
    Write-Output $out
}
finally {
    $env:PLUSD_VK_VALIDATION=$oldValidation
    $env:VK_LAYER_VALIDATE_SYNC=$oldSync
    Pop-Location
}
