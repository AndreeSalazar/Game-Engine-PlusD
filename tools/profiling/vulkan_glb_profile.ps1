[CmdletBinding()]
param(
    [ValidateRange(60,120000)][int]$Frames = 1200,
    [ValidateRange(250,5000)][int]$SampleIntervalMs = 500,
    [ValidateRange(30,2400)][int]$TimeoutSeconds = 240,
    [ValidateRange(15,240)][int]$LimitFps = 60,
    [switch]$Unpaced,
    [switch]$Release,
    [switch]$WithoutValidation,
    [switch]$UseExistingBuild
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$artifact = Join-Path $root "No incluye/Perfiles Vulkan/glb-$([DateTime]::UtcNow.ToString('yyyyMMdd-HHmmssZ'))-$([Guid]::NewGuid().ToString('N').Substring(0,6))"
New-Item -ItemType Directory -Path $artifact -Force | Out-Null
$env:TMP = $artifact
$env:TEMP = $artifact
$kind = if ($Release) { 'release' } else { 'debug' }
$exe = Join-Path $root "target/$kind/plusd-vulkan.exe"
$model = Join-Path $root 'projects/Test 3D World/Labs/PBR/Assets/Materials/Surface chart.glb'
$report = Join-Path $artifact 'profile.json'
$smi = Get-Command nvidia-smi -ErrorAction SilentlyContinue

# The NVIDIA samples are whole-adapter totals, not VRAM allocated by this process.
function Read-Adapter {
    if ($null -eq $smi) { return @() }
    $rows = & $smi.Source '--query-gpu=name,memory.used,utilization.gpu,temperature.gpu' '--format=csv,noheader,nounits' 2>$null
    if ($LASTEXITCODE -ne 0) { return @() }
    @($rows | ConvertFrom-Csv -Header name,usedMiB,utilizationPct,temperatureC | ForEach-Object {
        [ordered]@{ name=$_.name.Trim(); memory_used_mib=$_.usedMiB.Trim(); utilization_pct=$_.utilizationPct.Trim(); temperature_c=$_.temperatureC.Trim() }
    })
}

Push-Location -LiteralPath $root
$process = $null
$stdout = $null
$stderr = $null
$clock = [Diagnostics.Stopwatch]::new()
$samples = [System.Collections.Generic.List[object]]::new()
$baseline = @()
$completed = $false
try {
    if (!$UseExistingBuild) {
        .\tools\plusd.ps1 -Offline
        if ($LASTEXITCODE -ne 0) { throw 'Native quality gate failed.' }
        $argsBuild = @('build','--locked','--offline','--no-default-features','--features','vulkan-preview','--bin','plusd-vulkan')
        if ($Release) { $argsBuild += '--release' }
        & cargo @argsBuild
        if ($LASTEXITCODE -ne 0) { throw 'Native build failed.' }
    }
    if (!(Test-Path -LiteralPath $exe) -or !(Test-Path -LiteralPath $model)) { throw 'Missing viewer or chart.' }
    $baseline = @(Read-Adapter)
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $exe
    $start.WorkingDirectory = $root
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.Environment['PLUSD_GPU_TIMINGS'] = '1'
    if (!$WithoutValidation) { $start.Environment['PLUSD_VK_VALIDATION'] = '1' }
    else { [void]$start.Environment.Remove('PLUSD_VK_VALIDATION') }
    foreach ($arg in @('--visor-glb',$model,'--perfil',[string]$Frames,$report)) { $start.ArgumentList.Add($arg) }
    if (!$Unpaced) { $start.ArgumentList.Add('--fps'); $start.ArgumentList.Add([string]$LimitFps) }
    $clock.Start()
    $process = [Diagnostics.Process]::Start($start)
    $stdout = $process.StandardOutput.ReadToEndAsync()
    $stderr = $process.StandardError.ReadToEndAsync()
    while (!$process.HasExited -and $clock.Elapsed.TotalSeconds -lt $TimeoutSeconds) {
        $process.Refresh()
        if ($process.HasExited) { break }
        try {
            $samples.Add([ordered]@{
                elapsed_seconds=$clock.Elapsed.TotalSeconds
                process_working_set_bytes=$process.WorkingSet64
                process_private_bytes=$process.PrivateMemorySize64
                gpu_adapters=@(Read-Adapter)
            })
        } catch {
            if (!$process.HasExited) { throw }
        }
        [void]$process.WaitForExit($SampleIntervalMs)
    }
    if (!$process.HasExited) { throw 'GLB profile exceeded time limit.' }
    $clock.Stop()
    $combined = "$($stdout.GetAwaiter().GetResult())`n$($stderr.GetAwaiter().GetResult())"
    $combined | Set-Content -LiteralPath (Join-Path $artifact 'run.log') -Encoding utf8
    if ($process.ExitCode -ne 0) { throw "Native profile exited $($process.ExitCode)." }
    if (!$WithoutValidation -and $combined -match '(?im)^Vulkan validation(?: error)?:|Validation Error|VUID-') { throw 'Vulkan validation diagnostic reported.' }
    if (!(Test-Path -LiteralPath $report)) { throw 'Profile incomplete: report not written.' }
    $result = Get-Content -LiteralPath $report -Raw | ConvertFrom-Json
    if ($result.measured_frames -ne $Frames -or $null -eq $result.gpu_pass_total_ms -or $result.gpu_pass_total_ms.count -ne $Frames) {
        throw 'Incorrect CPU or GPU sample count.'
    }
    $completed = $true
    $result | Select-Object metadata,measured_frames,frame_gap_ms,draw_call_wall_ms,gpu_pass_total_ms,gpu_shadow_ms,gpu_scene_ms,gpu_compose_ms | ConvertTo-Json -Depth 8
    "Profile and resource samples: $artifact"
} finally {
    if ($null -ne $process -and !$process.HasExited) { $process.Kill(); $process.WaitForExit() }
    $clock.Stop()
    if ($null -ne $stdout -and $null -ne $stderr) {
        "$($stdout.GetAwaiter().GetResult())`n$($stderr.GetAwaiter().GetResult())" |
            Set-Content -LiteralPath (Join-Path $artifact 'run.log') -Encoding utf8
    }
    [ordered]@{
        commit=(& git rev-parse HEAD | Out-String).Trim()
        dirty=(& git status --porcelain | Out-String).Trim()
        profile=$kind; validation=(!$WithoutValidation); completed=$completed
        limit_fps=if ($Unpaced) { $null } else { $LimitFps }
        elapsed_seconds=$clock.Elapsed.TotalSeconds; adapter_before=$baseline
        adapter_after=@(Read-Adapter); samples=$samples.ToArray()
    } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $artifact 'resources.json') -Encoding utf8
    Pop-Location
}
