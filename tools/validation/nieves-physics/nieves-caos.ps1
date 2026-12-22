[CmdletBinding()]
param([switch]$SkipBuild)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$prior = $env:PLUSD_VK_VALIDATION
$sync = $env:VK_LAYER_VALIDATE_SYNC
Push-Location $root
try {
    if (!$SkipBuild) {
        & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if ($LASTEXITCODE) { throw 'No compiló PlusD Vulkan' }
    }
    $env:PLUSD_VK_VALIDATION = '1'
    $env:VK_LAYER_VALIDATE_SYNC = '1'
    $folder = Join-Path $root ('target/nieves-caos/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null = New-Item -ItemType Directory -Path $folder
    $base = @('--nieves','projects/Test 3D World/Labs/Nieves','--collapse-chaos','--fracture-seed','21')
    function Invoke-Validated($Name, [string[]]$Flags) {
        $run = @(& target/release/plusd-vulkan.exe @base @Flags 2>&1)
        $code = $LASTEXITCODE
        $run | Set-Content -LiteralPath (Join-Path $folder "$Name.log") -Encoding utf8
        if ($code -or $run -match 'Validation Error|VUID-|SYNC-HAZARD') {
            $run | Out-Host
            throw "Falló la validación de $Name"
        }
        $run | Where-Object { [string]$_ -match '^\{' } | ConvertFrom-Json
    }
    $samples = foreach ($g in 0..5) {
        $png = Join-Path $folder "caos-$g.png"
        $r = Invoke-Validated "caos-$g" @('--collapse-demo','--fracture-volume','--collapse-generation',[string]$g,'--fracture-frame','21','--capture',$png) |
            Where-Object type -eq nieves_impact_frame
        if (!$r -or !$r.mesh_cut -or !$r.detached -or !(Test-Path -LiteralPath $png)) { throw "No hubo corte visible en $g" }
        [pscustomobject]@{generation = $g; family = $r.wall.look.family; pattern = $r.wall.pattern;
            size = $r.wall.look.size_m; material = $r.pieces[0].material; detached = $r.detached}
    }
    for ($i=1; $i -lt $samples.Count; $i++) {
        if ($samples[$i-1].material -eq $samples[$i].material) { throw 'Dos materiales seguidos iguales' }
    }
    if (($samples.family | Sort-Object -Unique).Count -ne 6 -or
        ($samples.pattern | Sort-Object -Unique).Count -ne 6 -or
        ($samples.material | Sort-Object -Unique).Count -ne 3) {
        throw 'El catálogo de seis siluetas y tres materiales no se completó'
    }
    $save = Join-Path $folder 'ruina.json'
    $before = @(Invoke-Validated guardar @('--fracture-proximity','--collapse-generation','1','--fracture-check','--fracture-save',$save))
    $after = @(Invoke-Validated restaurar @('--fracture-proximity','--fracture-restore-check','--fracture-save',$save))
    $next = $before | Where-Object type -eq nieves_wall_rebuilt
    $written = $before | Where-Object type -eq nieves_ruins_written
    $read = $after | Where-Object type -eq nieves_ruins_restored
    $loaded = $after | Where-Object type -eq nieves_glb_wall
    if (!$written -or !$read -or $next.look.generation -ne 2 -or $loaded.look.generation -ne 1 -or
        $loaded.pattern -ne $samples[1].pattern -or $written.sector0.digest -ne $read.sector0.digest) {
        throw 'B no avanzó la receta o la reapertura cambió la variante guardada'
    }
    [ordered]@{variants = $samples; before = $written; after = $read; rebuilt = $next} |
        ConvertTo-Json -Depth 12 | Set-Content -LiteralPath (Join-Path $folder 'resumen.json') -Encoding utf8
    Write-Host 'Seis siluetas, tres materiales; B avanzó la receta y la reapertura conservó la anterior.'
    Write-Output $folder
} finally {
    Pop-Location
    $env:PLUSD_VK_VALIDATION = $prior
    $env:VK_LAYER_VALIDATE_SYNC = $sync
}
