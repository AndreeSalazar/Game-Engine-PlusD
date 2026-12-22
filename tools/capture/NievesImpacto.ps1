[CmdletBinding()]
param(
    [ValidateRange(0,600)][int]$First = 0,
    [ValidateRange(0,600)][int]$Last = 30,
    [ValidateRange(1,600)][int]$Step = 1,
    [UInt32]$Seed,
    [ValidateSet('left','center','right','high')][string]$Hit,
    [ValidateRange(0.25,8.0)][double]$Power,
    [switch]$Baked,
    [switch]$Collapse,
    [switch]$Varied,
    [switch]$Wake,
    [switch]$Cells,
    [switch]$Volume,
    [switch]$Structural,
    [switch]$StructuralControl,
    [switch]$StructuralOverlay,
    [ValidateRange(100.0,10000000.0)][double]$StructuralStress,
    [ValidateRange(1.0,100000.0)][double]$StructuralPressure,
    [ValidateRange(0,999)][int]$Generation,
    [switch]$NoSnow,
    [ValidateSet('brick','stone','wood')][string]$Material,
    [switch]$NoParticles,
    [switch]$NoLiveCut,
    [switch]$Flat,
    [switch]$ValidateVulkan
)
$ErrorActionPreference = 'Stop'
if ($First -gt $Last) { throw 'First must be equal to or earlier than Last' }
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$project = Join-Path $repo 'projects/Test 3D World/Labs/Nieves'
$exe = Join-Path $repo 'target/release/plusd-vulkan.exe'
$out = Join-Path $repo ('target/nieves-impacto/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$null = New-Item -ItemType Directory -Path $out
$timeline = Join-Path $out 'timeline.jsonl'
$prior = $env:PLUSD_VK_VALIDATION
$sync = $env:VK_LAYER_VALIDATE_SYNC
Push-Location $repo
try {
    & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
    if ($LASTEXITCODE) { throw 'Nieves did not build' }
    if ($ValidateVulkan) {
        $env:PLUSD_VK_VALIDATION = '1'
        $env:VK_LAYER_VALIDATE_SYNC = '1'
    }
    if ($Baked -and $Collapse) { throw 'Baked and Collapse are different modes' }
    $wall = if ($Baked) { '--fracture-wall-baked' } elseif ($Collapse) { '--collapse-demo' } else { '--fracture-wall' }
    $flags = @('--nieves',$project,$wall,'--torch','--weather-at','0','--snow-off')
    if ($PSBoundParameters.ContainsKey('Seed')) { $flags += @('--fracture-seed',[string]$Seed) }
    if ($Hit) { $flags += @('--fracture-hit',$Hit) }
    if ($PSBoundParameters.ContainsKey('Power')) {
        $flags += @('--fracture-power',$Power.ToString([Globalization.CultureInfo]::InvariantCulture))
    }
    if ($NoParticles) { $flags += '--no-fracture-fx' }
    if ($Material) { $flags += @('--fracture-material',$Material) }
    if ($Varied) { $flags += '--collapse-varied' }
    if ($Wake) { $flags += '--collapse-wake' }
    if ($Cells) { $flags += '--fracture-cells' }
    if ($Volume -or $Structural) { $flags += '--fracture-volume' }
    if ($Structural) { $flags += '--structural-load' }
    if ($StructuralControl) { $flags += '--structural-control' }
    if ($StructuralOverlay) { $flags += '--structural-overlay' }
    if ($PSBoundParameters.ContainsKey('StructuralPressure')) {
        $flags += @('--structural-pressure',$StructuralPressure.ToString([Globalization.CultureInfo]::InvariantCulture))
    }
    if ($PSBoundParameters.ContainsKey('StructuralStress')) {
        $flags += @('--structural-stress',$StructuralStress.ToString([Globalization.CultureInfo]::InvariantCulture))
    }
    if ($PSBoundParameters.ContainsKey('Generation')) { $flags += @('--collapse-generation',[string]$Generation) }
    if ($NoSnow) { $flags += '--collapse-no-snow' }
    if ($NoLiveCut) { $flags += '--fracture-no-live-cut' }
    if ($Flat) { $flags += '--fracture-flat' }
    for ($frame = $First; $frame -le $Last; $frame += $Step) {
        $stem = 'impacto-{0:D3}' -f $frame
        $png = Join-Path $out "$stem.png"
        $run = @(& $exe @flags --fracture-frame $frame --capture $png 2>&1)
        $run | Set-Content -LiteralPath (Join-Path $out "$stem.log") -Encoding utf8
        $rows = @($run | Where-Object {[string]$_ -match 'nieves_impact_frame'})
        if ($LASTEXITCODE -or $run -match 'Validation Error|VUID-|SYNC-HAZARD' -or
            $rows.Count -ne 1 -or !(Test-Path -LiteralPath $png)) {
            $run | Out-Host
            throw "Could not export frame $frame"
        }
        $row = $rows[0] | ConvertFrom-Json
        if ($row.frame -ne $frame -or $row.physics_ticks -ne $frame*2) {
            throw "Wrong simulation instant: $frame"
        }
        $rows[0] | Add-Content -LiteralPath $timeline -Encoding utf8
        Write-Host "$stem | contacts: $($row.contacts_accumulated) | GPU candidates: $($row.particle_candidates)"
    }
    Write-Output $out
}
finally {
    $env:PLUSD_VK_VALIDATION = $prior
    $env:VK_LAYER_VALIDATE_SYNC = $sync
    Pop-Location
}
