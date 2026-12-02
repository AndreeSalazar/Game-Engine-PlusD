[CmdletBinding()]
param(
    [switch]$Run,
    [switch]$Offline,
    [ValidateSet('dx12', 'vulkan', 'wgpu-dx12', 'wgpu-vulkan', 'vulkan-native')]
    [string]$Backend = 'dx12',
    [uint32]$Seed,
    [string]$Project,
    [string]$Sector,
    [string]$Model,
    [string]$Prop,
    [ValidateSet('on', 'off')]
    [string]$TerrainCulling = 'on',
    [ValidateRange(0.0, [double]::MaxValue)]
    [double]$TerrainLodPixels
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot
$limit = 1000
if ($Run -and $Backend -eq 'vulkan-native') {
    foreach ($option in 'Project','Model','Prop','TerrainCulling','TerrainLodPixels') {
        if ($PSBoundParameters.ContainsKey($option)) {
            throw "Vulkan nativo ejecuta el visor de terreno. La opción -$option corresponde al juego en -Backend wgpu-vulkan o wgpu-dx12."
        }
    }
}
if ($Sector -and ($Backend -ne 'vulkan-native' -or !$Run -or $PSBoundParameters.ContainsKey('Seed'))) {
    throw '-Sector requiere -Run -Backend vulkan-native y selecciona la costa en lugar de la semilla.'
}
$sectorPath = if ($Sector) { (Resolve-Path -LiteralPath $Sector).Path }
$projectPath = if ($Project) { (Resolve-Path -LiteralPath $Project).Path }
$modelPath = if ($Model) { (Resolve-Path -LiteralPath $Model).Path }
$propPath = if ($Prop) { (Resolve-Path -LiteralPath $Prop).Path }

function Get-SourceFile([string]$Directory) {
    foreach ($item in Get-ChildItem -LiteralPath $Directory -Force) {
        if ($item.PSIsContainer) {
            if ($item.Name -notin '.git', 'target', 'No incluye' -and
                -not ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                Get-SourceFile $item.FullName
            }
        } elseif ($item.Extension -in '.rs', '.wgsl', '.vert', '.frag', '.comp', '.glsl', '.ps1', '.mjs') {
            $item
        }
    }
}

function Invoke-Cargo([string[]]$Arguments) {
    & cargo @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "cargo $($Arguments -join ' ') devolvió $LASTEXITCODE"
    }
}

function Assert-CrateBoundaries([string[]]$Mode) {
    $metadata = & cargo metadata --format-version 1 --no-deps @Mode
    if ($LASTEXITCODE -ne 0) {
        throw "cargo metadata devolvió $LASTEXITCODE"
    }
    $packages = ($metadata | ConvertFrom-Json).packages
    $mainManifest = Join-Path $root 'Cargo.toml'
    $workspacePaths = @($packages | ForEach-Object { Split-Path -Parent $_.manifest_path })
    $violations = @(foreach ($package in $packages) {
        if ($package.manifest_path -eq $mainManifest) { continue }
        foreach ($dependency in $package.dependencies) {
            $path = $dependency.PSObject.Properties['path']
            if ($null -ne $path -and $workspacePaths -contains $path.Value) {
                "$($package.name) -> $($dependency.name)"
            }
        }
    })
    if ($violations.Count -gt 0) {
        throw "Solo el ejecutable puede conectar los crates del workspace:`n$($violations -join "`n")"
    }
}

Push-Location -LiteralPath $root
try {
    $oversized = @(foreach ($file in Get-SourceFile $root) {
        $lines = ([IO.File]::ReadLines($file.FullName) | Measure-Object).Count
        if ($lines -gt $limit) {
            "$($file.FullName) ($lines líneas)"
        }
    })
    if ($oversized.Count -gt 0) {
        throw "Límite de $limit líneas por archivo excedido:`n$($oversized -join "`n")"
    }

    $mode = @('--locked')
    if ($Offline) { $mode += '--offline' }
    Assert-CrateBoundaries $mode
    Invoke-Cargo @('fmt', '--all', '--check')

    Invoke-Cargo (@('clippy', '--workspace', '--all-targets') + $mode + @('--', '-D', 'warnings'))
    Invoke-Cargo (@('test', '--workspace') + $mode)
    if ($Run) {
        if ($Backend -eq 'vulkan-native') {
            $native = @('--example', 'vulkan_demo', '--no-default-features', '--features', 'vulkan-preview')
            Invoke-Cargo (@('clippy') + $native + $mode + @('--', '-D', 'warnings'))
            if ($sectorPath) {
                Invoke-Cargo (@('run') + $native + $mode + @('--', '--costa', $sectorPath))
                return
            }
            $terrainSeed = if ($PSBoundParameters.ContainsKey('Seed')) { $Seed } else { 8941 }
            Invoke-Cargo (@('run') + $native + $mode + @('--', "$terrainSeed"))
            return
        }
        $game = @('--backend', ($Backend -replace '^wgpu-', ''))
        if ($PSBoundParameters.ContainsKey('Seed')) { $game += @('--seed', "$Seed") }
        if ($projectPath) { $game += @('--project', $projectPath) }
        if ($modelPath) { $game += @('--model', $modelPath) }
        if ($propPath) { $game += @('--prop', $propPath) }
        $game += @('--terrain-culling', $TerrainCulling)
        if ($PSBoundParameters.ContainsKey('TerrainLodPixels')) {
            $game += @('--terrain-lod-pixels', $TerrainLodPixels.ToString([Globalization.CultureInfo]::InvariantCulture))
        }
        Invoke-Cargo (@('run', '--bin', 'sandbox') + $mode + @('--') + $game)
    }
} finally {
    Pop-Location
}
