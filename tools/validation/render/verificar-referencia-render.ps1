$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$coast = Join-Path $root 'projects/Costa PlusD'
$index = Get-Content -LiteralPath (Join-Path $coast 'Reflexion-render-indice.json') -Raw | ConvertFrom-Json
$manifest = Get-Content -LiteralPath (Join-Path $coast 'Referencia de render/Correspondencias-render.json') -Raw | ConvertFrom-Json
if ($manifest.reflexion_sha256 -cne $index.sha256) {
    throw 'La referencia y el índice corresponden a distintas lecturas del paquete.'
}

$shaderRoot = Join-Path $root 'GPU/VULKAN/plusd-vulkan/shaders'
$entries = @('scene/terrain.frag', 'scene/compose.frag')
$referenced = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
foreach ($entry in $entries) {
    [void]$referenced.Add($entry)
    foreach ($line in Get-Content -LiteralPath (Join-Path $shaderRoot $entry)) {
        if ($line -match '^\s*#include\s+"([^"]+)"') {
            $include = Join-Path (Split-Path -Parent (Join-Path $shaderRoot $entry)) $Matches[1]
            $absolute = [IO.Path]::GetFullPath($include)
            $prefix = $shaderRoot + [IO.Path]::DirectorySeparatorChar
            if (!$absolute.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
                throw "Include fuera del directorio de shaders: $include"
            }
            $relative = $absolute.Substring($prefix.Length).Replace('\', '/')
            [void]$referenced.Add($relative)
        }
    }
}
$seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
foreach ($mapping in $manifest.correspondencias) {
    $effect = @($index.efectos | Where-Object efecto -CEQ $mapping.efecto)
    if (!$seen.Add($mapping.efecto) -or $effect.Count -ne 1 -or
        $effect[0].tecnicas -ne $mapping.tecnicas_declaradas -or $effect[0].pases -ne $mapping.pases_declarados) {
        throw "Referencia duplicada o incoherente para $($mapping.efecto)."
    }
    if (!$referenced.Contains($mapping.modulo_plusd) -or
        !(Test-Path -LiteralPath (Join-Path $shaderRoot $mapping.modulo_plusd) -PathType Leaf)) {
        throw "El módulo de $($mapping.efecto) no está enlazado al renderer."
    }
}
if ($seen.Count -eq 0) { throw 'El catálogo carece de correspondencias.' }
"Verificadas $($seen.Count) correspondencias de $($index.efectos.Count) efectos."
