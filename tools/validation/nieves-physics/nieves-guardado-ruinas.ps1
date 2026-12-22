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
    $folder = Join-Path $root ('target/nieves-ruinas/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null = New-Item -ItemType Directory -Path $folder
    $slot = Join-Path $folder 'ruina.json'
    $base = @('--nieves','projects/Test 3D World/Labs/Nieves','--fracture-proximity')
    function Test-Run($Name, $Pattern, $Flags) {
        $run = @(& target/release/plusd-vulkan.exe @base @Flags 2>&1)
        $code = $LASTEXITCODE
        $run | Set-Content -LiteralPath (Join-Path $folder "$Name.log") -Encoding utf8
        $rows = @($run | Where-Object { [string]$_ -match "^\{.*$Pattern" } | ConvertFrom-Json)
        if ($code -or $run -match 'Validation Error|VUID-|SYNC-HAZARD' -or $rows.Count -ne 1) {
            $run | Out-Host
            throw "Falló el proceso independiente: $Name"
        }
        return $rows[0]
    }
    $written = Test-Run guardar nieves_ruins_written @('--fracture-seed','21','--fracture-save',$slot,'--fracture-check')
    $hash = (Get-FileHash -LiteralPath $slot).Hash
    $restored = Test-Run restaurar nieves_ruins_restored @('--fracture-seed','21','--fracture-save',$slot,'--fracture-restore-check')
    if ($written.changed_sectors -ne 1 -or $written.sector0.digest -ne $restored.sector0.digest -or
        $restored.sector0.cuts -lt 1 -or $restored.sector0.sleeping -lt 1 -or
        $restored.colliders -lt 1 -or $restored.sector0.impact_pending) {
        throw 'El estado restaurado no coincide o volvió a disparar el golpe'
    }
    $badSeed = @(& target/release/plusd-vulkan.exe @base --fracture-seed 22 --fracture-save $slot --fracture-restore-check 2>&1)
    if (!$LASTEXITCODE -or !($badSeed -match 'different Nieves scene or wall recipe') -or
        $hash -ne (Get-FileHash -LiteralPath $slot).Hash) {
        throw 'El guardado cambió o no rechazó una receta distinta'
    }
    $badSeed | Set-Content -LiteralPath (Join-Path $folder 'receta-incompatible.log') -Encoding utf8
    $badFile = Join-Path $folder 'incompleto.json'
    '{' | Set-Content -LiteralPath $badFile -NoNewline
    $badHash = (Get-FileHash -LiteralPath $badFile).Hash
    $bad = @(& target/release/plusd-vulkan.exe @base --fracture-seed 21 --fracture-save $badFile --fracture-restore-check 2>&1)
    if (!$LASTEXITCODE -or !($bad -match 'EOF') -or $badHash -ne (Get-FileHash -LiteralPath $badFile).Hash) {
        throw 'El guardado incompleto no se rechazó sin tocarlo'
    }
    $bad | Set-Content -LiteralPath (Join-Path $folder 'incompleto.log') -Encoding utf8
    [ordered]@{written = $written; restored = $restored; incompatible_untouched = $true; truncated_untouched = $true} |
        ConvertTo-Json -Depth 10 | Set-Content -LiteralPath (Join-Path $folder 'resumen.json') -Encoding utf8
    Write-Host ("Mismo estado en dos procesos: {0} bytes, {1} dormidos, {2} colliders" -f $written.bytes,$restored.sector0.sleeping,$restored.colliders)
    Write-Output $folder
} finally {
    Pop-Location
    $env:PLUSD_VK_VALIDATION = $prior
    $env:VK_LAYER_VALIDATE_SYNC = $sync
}
