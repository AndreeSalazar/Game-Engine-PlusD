[CmdletBinding()]
param(
    [switch]$Run,
    [switch]$Offline,
    [ValidateSet('dx12', 'vulkan')]
    [string]$Backend = 'dx12',
    [uint32]$Seed = 8941
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot
$limit = 1000

function Get-SourceFile([string]$Directory) {
    foreach ($item in Get-ChildItem -LiteralPath $Directory -Force) {
        if ($item.PSIsContainer) {
            if ($item.Name -notin '.git', 'target', 'No incluye' -and
                -not ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                Get-SourceFile $item.FullName
            }
        } elseif ($item.Extension -in '.rs', '.wgsl', '.ps1') {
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

    Invoke-Cargo @('fmt', '--all', '--check')
    $mode = @('--locked')
    if ($Offline) { $mode += '--offline' }

    Invoke-Cargo (@('clippy', '--workspace', '--all-targets') + $mode + @('--', '-D', 'warnings'))
    Invoke-Cargo (@('test', '--workspace') + $mode)
    if ($Run) {
        Invoke-Cargo (@('run', '--bin', 'sandbox') + $mode + @('--', '--backend', $Backend, '--seed', "$Seed"))
    }
} finally {
    Pop-Location
}
