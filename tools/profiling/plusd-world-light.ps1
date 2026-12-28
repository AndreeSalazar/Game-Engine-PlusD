# Run after tools/plusd.ps1 -Offline -Run -Backend ash -Project ... in a fresh shell.
# The executable is deliberately pinned for the entire measurement.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Project)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath "$PSScriptRoot/../..").Path
$directory=(Resolve-Path -LiteralPath $Project).Path
$exe=Join-Path $root 'target/debug/plusd-vulkan.exe'
$hash=(Get-FileHash -LiteralPath $exe).Hash
$manifest=Join-Path $directory 'ProjectSettings/Project.json'
$projectHash=(Get-FileHash -LiteralPath $manifest).Hash
$stamp=Get-Date -Format 'yyyyMMdd-HHmmss-fff'
$output=Join-Path $root "No incluye/WorldLight/$stamp"
[void][IO.Directory]::CreateDirectory($output)
Write-Output $output
$rows=@()
$modeOrder='classic','raster','software','software','raster','classic'
$required=@{classic='iluminación clásica';raster='luz de mundo · raster';software='luz de mundo · software BVH'}
foreach($mode in $modeOrder){
    $info=[Diagnostics.ProcessStartInfo]::new()
    $info.WorkingDirectory=$root
    $info.FileName=$exe
    $info.UseShellExecute=$false
    $info.ArgumentList.Add('--project')
    $info.ArgumentList.Add($directory)
    $info.RedirectStandardError=$true
    $info.RedirectStandardOutput=$true
    $info.StandardErrorEncoding=[Text.Encoding]::UTF8
    $info.StandardOutputEncoding=[Text.Encoding]::UTF8
    foreach($key in @($info.Environment.Keys)){
        if($key -like 'PLUSD_*'){[void]$info.Environment.Remove($key)}
    }
    $info.Environment['PLUSD_LIGHTING']=$mode
    $info.Environment['PLUSD_VK_FRAMES']='301'
    $info.Environment['PLUSD_VK_VALIDATION']='1'
    $info.Environment['PLUSD_GPU_TIMINGS']='1'
    $info.Environment['PLUSD_VK_ENTRADA_FIJA']='1'
    $process=[Diagnostics.Process]::Start($info)
    try {
        $stderr=$process.StandardError.ReadToEndAsync()
        $stdout=$process.StandardOutput.ReadToEndAsync()
        $process.WaitForExit()
        $raw=$stderr.GetAwaiter().GetResult()+$stdout.GetAwaiter().GetResult()
        $log=Join-Path $output "$($rows.Count)-$mode.log"
        $raw|Set-Content -LiteralPath $log -Encoding utf8
        $samples=[regex]::Matches($raw,'sombras ([\d.]+) ms · escena ([\d.]+) ms · composición e historial ([\d.]+) ms')
        if($process.ExitCode -ne 0 -or $samples.Count -ne 5 -or
            !$raw.Contains($required[$mode]) -or !$raw.Contains('301 frames presentados') -or
            !$raw.Contains('ventana 1280x720 · swapchain 1280x720') -or
            $raw -match 'ventana (?!1280x720 · swapchain 1280x720)|VUID|Vulkan validation|leaked' -or
            (Get-FileHash -LiteralPath $exe).Hash -ne $hash -or
            (Get-FileHash -LiteralPath $manifest).Hash -ne $projectHash){
            throw "Medición inválida. Revisar $log"
        }
        $times=foreach($index in 1..4){
            $m=$samples[$index]
            [double]$m.Groups[1].Value+[double]$m.Groups[2].Value+[double]$m.Groups[3].Value
        }
        $rows+=[pscustomobject]@{mode=$mode;blocksMs=$times;meanMs=($times|Measure-Object -Average).Average}
    } finally {
        $process.Dispose()
    }
}
[pscustomobject]@{binary=$hash;manifest=$projectHash;resolution='1280x720';warmup=60;runs=$rows}|
    ConvertTo-Json -Depth 6|Set-Content -LiteralPath "$output/report.json" -Encoding utf8
$rows|Format-Table mode,meanMs,blocksMs
