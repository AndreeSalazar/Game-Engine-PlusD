param([Parameter(Mandatory=$true)][string]$Assets,[Parameter(Mandatory=$true)][string]$Output)
$ErrorActionPreference='Stop'
if(Test-Path $Output){throw 'Output must be new'}
New-Item -ItemType Directory -Path $Output | Out-Null
$abs=(Resolve-Path $Output).Path
$source=Get-Content (Join-Path $PSScriptRoot '../../../GPU/VULKAN/plusd-vulkan/src/scene/shadow_batches.rs') -Raw
$start=$source.IndexOf('impl Batch {')
$end=$source.IndexOf('pub(crate) fn vector_mode()', $start)
if($start -lt 0 -or $end -le $start){throw 'Oracle not found'}
$oracle=$source.Substring($start,$end-$start).Replace("    fn visible(&self, camera: &ShadowCameraData) -> bool {","    #[allow(dead_code)]`n    fn visible(&self, camera: &ShadowCameraData) -> bool {")
$env:PLUSD_FRUSTUM_ORACLE=Join-Path $abs 'oracle.rs'
$oracle | Set-Content -Encoding utf8 $env:PLUSD_FRUSTUM_ORACLE
$obj=Join-Path $abs 'frustum.obj'
nasm -f win64 (Join-Path $PSScriptRoot 'frustum_win64.asm') -o $obj
if($LASTEXITCODE){exit $LASTEXITCODE}
foreach($cpu in @('x86-64','native')){
  $exe=Join-Path $abs "frustum-$cpu.exe"
  rustc --edition=2024 -C opt-level=3 -C codegen-units=1 -C "target-cpu=$cpu" -C "link-arg=$obj" (Join-Path $PSScriptRoot 'frustum_bench.rs') -o $exe
  if($LASTEXITCODE){exit $LASTEXITCODE}
  & $exe $Assets | Tee-Object -FilePath (Join-Path $abs "$cpu.csv")
  if($LASTEXITCODE){exit $LASTEXITCODE}
}
