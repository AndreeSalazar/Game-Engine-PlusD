[CmdletBinding()]
param(
    [switch]$Run,
    [switch]$Release,
    [switch]$Offline,
    [switch]$StructureOnly,
    [switch]$InspectProject,
    [ValidateSet('d3d12', 'wgpu', 'ash', 'dx12', 'vulkan', 'wgpu-dx12', 'wgpu-vulkan', 'vulkan-native')]
    [string]$Backend = 'ash',
    [uint32]$Seed,
    [string]$Project,
    [string]$Sector,
    [string]$Model,
    [string]$CaptureDir,
    [string]$Prop,
    [ValidateSet('on', 'off')]
    [string]$TerrainCulling = 'on',
    [ValidateRange(0.0, [double]::MaxValue)]
    [double]$TerrainLodPixels,
    [ValidateRange(1, 100)]
    [int]$AtlasBench
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'validation/source-limits.ps1')
if ($StructureOnly -and $Run) {
    throw '-StructureOnly revisa la organización sin compilar. Para iniciar el motor usa -Run por separado.'
}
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
if ($Release -and (!$Run -or $Backend -ne 'vulkan-native')) {
    throw '-Release requiere -Run -Backend ash.'
}
if ($InspectProject -and ($Run -or $StructureOnly -or !$Project -or $Backend -ne 'vulkan-native')) {
    throw '-InspectProject requiere -Backend ash y -Project sin -Run ni -StructureOnly.'
}
if (($Run -or $InspectProject) -and $Backend -eq 'vulkan-native') {
    if ($PSBoundParameters.ContainsKey('Project') -and
        (!$Project -or $Sector -or $Model -or $PSBoundParameters.ContainsKey('Seed'))) {
        throw '-Project requiere una carpeta y es incompatible con -Sector, -Model y -Seed en ash.'
    }
    foreach ($option in 'Prop','TerrainCulling','TerrainLodPixels') {
        if ($PSBoundParameters.ContainsKey($option)) {
            throw "La opción -$option corresponde al juego en -Backend wgpu-vulkan o wgpu-dx12."
        }
    }
}
if ($PSBoundParameters.ContainsKey('AtlasBench') -and (!$Run -or !$Project -or $Backend -eq 'vulkan-native')) {
    throw '-AtlasBench requiere -Run, -Project y una ruta WGPU (wgpu-vulkan o wgpu-dx12).'
}
if ($Sector -and ($Backend -ne 'vulkan-native' -or !$Run -or $PSBoundParameters.ContainsKey('Seed'))) {
    throw '-Sector requiere -Run -Backend vulkan-native y selecciona la costa en lugar de la semilla.'
}
if ($PSBoundParameters.ContainsKey('CaptureDir') -and (!$Run -or !$Model -or $Backend -ne 'vulkan-native')) {
    throw '-CaptureDir requiere -Run -Backend ash -Model <archivo.glb>.'
}
if ($Run -and $Model -and $Backend -eq 'vulkan-native' -and
    ($Sector -or $PSBoundParameters.ContainsKey('Seed'))) {
    throw '-Model selecciona el visor GLB; no se combina con -Sector ni -Seed en Vulkan nativo.'
}
$capturePath = if ($CaptureDir) { $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($CaptureDir) }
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

function Get-ExpectedPackageFolder([string]$Name) {
    switch -CaseSensitive ($Name) {
        'game-plusd'       { return '.' }
        'plusd-vulkan'     { return 'GPU/VULKAN/plusd-vulkan' }
        'plusd-render'     { return 'GPU/WGPU/plusd-render' }
        'plusd-kernel-gpu' { return 'GPU/WGPU/Kernel-GPU' }
        default            { return "crates/$Name" }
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
    $layout = foreach ($package in $packages) {
        $folder = Split-Path -Parent $package.manifest_path
        $relative = [IO.Path]::GetRelativePath($root, $folder).Replace('\', '/')
        $expected = Get-ExpectedPackageFolder $package.name
        if ($relative -cne $expected) {
            throw "Paquete $($package.name) en '$relative'. Se esperaba '$expected'. Consulta docs/ORGANIZACION.md."
        }
        [pscustomobject]@{ Paquete = $package.name; Carpeta = $relative }
    }
    # Physics primitives are an intentional, dependency-free foundation for
    # destruction (commit 3fb1714). Additional CPU leaf edge is checked explicitly below.
    $physics = @($packages | Where-Object { $_.name -ceq 'plusd-physics' })
    $physicsPath = if ($physics.Count -eq 1 -and @($physics[0].dependencies).Count -eq 0) {
        Split-Path -Parent $physics[0].manifest_path
    } else { $null }
    # CPU math/ABI kernel leaf; no GPU/IO dependencies or reverse edge.
    $cpu = @($packages | Where-Object { $_.name -ceq 'plusd-cpu-kernels' })
    $cpuPath = if ($cpu.Count -eq 1 -and @($cpu[0].dependencies).Count -eq 0) {
        Split-Path -Parent $cpu[0].manifest_path
    } else { $null }
    $violations = @(foreach ($package in $packages) {
        if ($package.manifest_path -eq $mainManifest) { continue }
        foreach ($dependency in $package.dependencies) {
            $path = $dependency.PSObject.Properties['path']
            if ($null -ne $path -and $workspacePaths -contains $path.Value) {
                if ($package.name -ceq 'plusd-destruction' -and
                    $dependency.name -ceq 'plusd-physics' -and
                    $null -ne $physicsPath -and $path.Value -eq $physicsPath) {
                    continue
                }
                if ($package.name -ceq 'plusd-vulkan' -and
                    $dependency.name -ceq 'plusd-cpu-kernels' -and $null -ne $cpuPath -and $path.Value -eq $cpuPath) {
                    continue
                }
                # The mesh-inspector example reuses the existing CPU decoder.
                # This is DEV ONLY; animation's runtime remains an independent leaf.
                if ($package.name -ceq 'plusd-animation' -and
                    $dependency.name -ceq 'plusd-cpu-kernels' -and
                    $dependency.kind -ceq 'dev' -and $null -ne $cpuPath -and $path.Value -eq $cpuPath) {
                    continue
                }
                "$($package.name) -> $($dependency.name)"
            }
        }
    })
    if ($violations.Count -gt 0) {
        throw "Dependencias internas fuera de las fronteras documentadas:`n$($violations -join "`n")"
    }
    if ($StructureOnly) { $layout | Sort-Object Carpeta }
}

Push-Location -LiteralPath $root
try {
    $oversized = @(foreach ($file in Get-SourceFile $root) {
        $lines = ([IO.File]::ReadLines($file.FullName) | Measure-Object).Count
        $limit = Get-PlusDSourceLimit ([IO.Path]::GetRelativePath($root, $file.FullName))
        if ($lines -gt $limit) {
            "$($file.FullName) ($lines líneas, máximo $limit)"
        }
    })
    if ($oversized.Count -gt 0) {
        throw "Límite de líneas físicas por archivo excedido:`n$($oversized -join "`n")"
    }

    $mode = @('--locked')
    if ($Offline) { $mode += '--offline' }
    Assert-CrateBoundaries $mode
    if ($StructureOnly) { return }
    Invoke-Cargo @('fmt', '--all', '--check')

    if ($Backend -eq 'vulkan-native') {
        $features = @('--no-default-features', '--features', 'vulkan-preview')
        $native = @('--bin', 'plusd-vulkan') + $features
        Invoke-Cargo (@('clippy') + $native + $mode + @('--', '-D', 'warnings'))
        Invoke-Cargo (@('test', '-p', 'plusd-vulkan', '--features', 'preview') + $mode)
        Invoke-Cargo (@('test') + $native + $mode)
        Invoke-Cargo (@('test', '-p', 'plusd-physics', '-p', 'plusd-destruction', '-p', 'plusd-assets') + $mode)
        if ($InspectProject) {
            Invoke-Cargo (@('run') + $native + $mode + @('--', '--inspect-project', $projectPath))
            return
        }
        if (!$Run) { return }
        if ($Release) { $native += '--release' }
        if ($modelPath) {
            $viewer = @('--visor-glb', $modelPath)
            if ($capturePath) { $viewer += @('--capturas', $capturePath) }
            Invoke-Cargo (@('run') + $native + $mode + @('--') + $viewer)
            return
        }
        if ($projectPath) {
            Invoke-Cargo (@('run') + $native + $mode + @('--', '--project', $projectPath))
            return
        }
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
        if ($PSBoundParameters.ContainsKey('AtlasBench')) { $game += @('--atlas-bench', "$AtlasBench") }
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
