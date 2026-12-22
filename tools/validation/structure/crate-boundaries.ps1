# Verifies the production crate-boundary function without editing any Cargo manifests.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$StructureOnly = $false
Push-Location -LiteralPath $root
try {
    $raw = (& cargo metadata --format-version 1 --no-deps --locked --offline) -join "`n"
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed.' }
    $tokens = $null
    $parseErrors = $null
    $ast = [System.Management.Automation.Language.Parser]::ParseFile((Join-Path $root 'tools/plusd.ps1'), [ref]$tokens, [ref]$parseErrors)
    if ($parseErrors.Count -ne 0) { throw 'Launcher parse error.' }
    foreach ($name in 'Get-ExpectedPackageFolder', 'Assert-CrateBoundaries') {
        $func = $ast.Find({ param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $name }, $true)
        if ($null -eq $func) { throw "Missing production function: $name" }
        . ([scriptblock]::Create($func.Extent.Text))
    }

    # Scope-limited cargo double returns synthetic metadata to the actual verifier.
    function cargo { $global:LASTEXITCODE = 0; $script:payload }
    $script:payload = $raw
    Assert-CrateBoundaries @('--locked', '--offline')
    'PASS: genuine physics leaf'

    function Test-RejectedEdge([string]$source, [string]$target) {
        $data = $raw | ConvertFrom-Json
        $from = $data.packages | Where-Object name -eq $source
        $to = $data.packages | Where-Object name -eq $target
        $from.dependencies = @($from.dependencies) + @([pscustomobject]@{
            name = $target; path = (Split-Path -Parent $to.manifest_path)
        })
        $script:payload = $data | ConvertTo-Json -Depth 50 -Compress
        $rejected = $false
        try { Assert-CrateBoundaries @('--locked', '--offline') }
        catch {
            if ($_.Exception.Message -notlike '*Dependencias internas*') { throw }
            $rejected = $true
        }
        if (!$rejected) { throw "Unexpectedly accepted $source -> $target" }
        "PASS: rejected $source -> $target"
    }

    Test-RejectedEdge 'plusd-window' 'plusd-physics'
    Test-RejectedEdge 'plusd-physics' 'plusd-window'
    Test-RejectedEdge 'plusd-destruction' 'plusd-window'
} finally { Pop-Location }
