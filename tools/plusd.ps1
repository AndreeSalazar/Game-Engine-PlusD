[CmdletBinding()]
param(
    [switch]$Run,
    [switch]$Offline,
    [ValidateSet('d3d12', 'wgpu', 'ash', 'dx12', 'vulkan', 'wgpu-dx12', 'wgpu-vulkan', 'vulkan-native')]
    [string]$Backend = 'd3d12',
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
$Backend = switch ($Backend) {
    { $_ -in 'd3d12', 'dx12', 'wgpu-dx12' } { 'dx12' }
    { $_ -in 'wgpu', 'vulkan', 'wgpu-vulkan' } { 'vulkan' }
    { $_ -in 'ash', 'vulkan-native' } { 'vulkan-native' }
}

function Resolve-ProjectContent([string]$Path) {
    if (Test-Path -LiteralPath $Path) {
        return (Resolve-Path -LiteralPath $Path).Path
    }
    $full = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Path)
    $relative = [IO.Path]::GetRelativePath($root, $full)
    $projectFolder = ($relative -split '[\\/]', 2)[0]
    if ($projectFolder -in 'Costa PlusD', 'Embarcadero PlusD', 'Family time test',
        'New Scenes', 'Primer Juegos de Prueba Shooter', 'Test 3D World') {
        $moved = Join-Path (Join-Path $root 'projects') $relative
        if (Test-Path -LiteralPath $moved) {
            return (Resolve-Path -LiteralPath $moved).Path
        }
    }
    return (Resolve-Path -LiteralPath $Path).Path
}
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
$sectorPath = if ($Sector) { Resolve-ProjectContent $Sector }
$projectPath = if ($Project) { Resolve-ProjectContent $Project }
$modelPath = if ($Model) { Resolve-ProjectContent $Model }
$propPath = if ($Prop) { Resolve-ProjectContent $Prop }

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

    if ($Backend -eq 'vulkan-native') {
        $features = @('--no-default-features', '--features', 'vulkan-preview')
        $native = @('--example', 'vulkan_demo') + $features
        Invoke-Cargo (@('clippy') + $native + $mode + @('--', '-D', 'warnings'))
        Invoke-Cargo (@('test', '-p', 'plusd-vulkan', '--features', 'preview') + $mode)
        if (!$Run) { return }
        if ($sectorPath) {
            Invoke-Cargo (@('run') + $native + $mode + @('--', '--costa', $sectorPath))
            return
        }
        $terrainSeed = if ($PSBoundParameters.ContainsKey('Seed')) { $Seed } else { 8941 }
        Invoke-Cargo (@('run') + $native + $mode + @('--', "$terrainSeed"))
        return
    }

    Invoke-Cargo (@('clippy', '--workspace', '--all-targets') + $mode + @('--', '-D', 'warnings'))
    Invoke-Cargo (@('test', '--workspace') + $mode)
    if ($Run) {
        $game = @('--backend', $Backend)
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
