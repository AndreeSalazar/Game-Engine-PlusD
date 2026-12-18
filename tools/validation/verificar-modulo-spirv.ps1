[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string[]]$Modulo
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$validator = Get-Command spirv-val -CommandType Application

foreach ($path in $Modulo) {
    $file = Get-Item -LiteralPath $path
    $stream = [IO.File]::OpenRead($file.FullName)
    try {
        $reader = [IO.BinaryReader]::new($stream)
        if ($stream.Length -lt 20 -or $stream.Length % 4 -ne 0 -or
            $reader.ReadUInt32() -ne 0x07230203) {
            throw "El módulo no tiene una cabecera SPIR-V válida: $($file.Name)"
        }
    } finally {
        $stream.Dispose()
    }
    & $validator.Source --target-env vulkan1.3 $file.FullName
    if ($LASTEXITCODE -ne 0) {
        throw "spirv-val rechazó $($file.Name) con código $LASTEXITCODE."
    }
    "SPIR-V válido para Vulkan 1.3: $($file.Name)"
}
