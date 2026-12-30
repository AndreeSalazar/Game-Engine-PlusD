param([Parameter(Mandatory=$true)][string]$TargetDir,[Parameter(Mandatory=$true)][string]$Palette,[Parameter(Mandatory=$true)][string]$Output)
$ErrorActionPreference='Stop';if(Test-Path $Output){throw 'Output must be new'}
New-Item -ItemType Directory -Path $Output | Out-Null
$abs=(Resolve-Path $Output).Path;$obj=Join-Path $abs 'matrix.obj'
nasm -f win64 (Join-Path $PSScriptRoot 'matrix_win64.asm') -o $obj;if($LASTEXITCODE){exit $LASTEXITCODE}
$deps=Join-Path $TargetDir 'release/deps';$glam=@(Get-ChildItem -LiteralPath $deps -Filter 'libglam-*.rlib')
if($glam.Count-ne 1){throw 'exact existing glam release archive required'}
foreach($mode in @('native','x86-64')){
 $exe=Join-Path $abs "matrix-$mode.exe"
 rustc --edition=2024 -C opt-level=3 -C codegen-units=1 -C "target-cpu=$mode" -C "link-arg=$obj" -L "dependency=$deps" --extern "glam=$($glam[0].FullName)" (Join-Path $PSScriptRoot 'matrix_bench.rs') -o $exe
 if($LASTEXITCODE){exit $LASTEXITCODE}; & $exe $Palette | Tee-Object -FilePath (Join-Path $abs "$mode.csv");if($LASTEXITCODE){exit $LASTEXITCODE}
}