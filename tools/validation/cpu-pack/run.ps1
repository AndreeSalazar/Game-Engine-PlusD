param([Parameter(Mandatory=$true)][string]$Fixture,[Parameter(Mandatory=$true)][string]$Output)
$ErrorActionPreference='Stop'
if(Test-Path -LiteralPath $Output){throw 'Output must be new'}
New-Item -ItemType Directory -Path $Output | Out-Null
$abs=(Resolve-Path -LiteralPath $Output).Path
$obj=Join-Path $abs 'pack_win64.obj'
nasm -f win64 (Join-Path $PSScriptRoot '../../../GPU/VULKAN/plusd-vulkan/src/scene/pack_win64.asm') -o $obj
if($LASTEXITCODE){exit $LASTEXITCODE}
foreach($mode in @('native','x86-64')){
    $exe=Join-Path $abs "pack-$mode.exe"
    rustc --edition=2024 -C opt-level=3 -C codegen-units=1 -C "target-cpu=$mode" -C "link-arg=$obj" (Join-Path $PSScriptRoot 'pack_bench.rs') -o $exe
    if($LASTEXITCODE){exit $LASTEXITCODE}
    & $exe $Fixture | Tee-Object -FilePath (Join-Path $abs "$mode.csv")
    if($LASTEXITCODE){exit $LASTEXITCODE}
}
rustc -V | Out-File (Join-Path $abs 'toolchain.txt')
nasm -v | Out-File (Join-Path $abs 'toolchain.txt') -Append