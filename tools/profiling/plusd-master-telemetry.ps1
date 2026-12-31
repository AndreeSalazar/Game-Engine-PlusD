# P02.3 diagnostic. Run a Release candidate, never the installed game.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Project,
    [ValidatePattern('^[0-9]{3,4}x[0-9]{3,4}$')][string]$Resolution='1280x720',
    [ValidateRange(30,240)][int]$TargetHz=60
)
$ErrorActionPreference='Stop'
$root=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$exe=Join-Path $root 'target/release/plusd-vulkan.exe'
$dir=(Resolve-Path -LiteralPath $Project).Path
$manifest=Join-Path $dir 'ProjectSettings/Project.json'
$scene=Join-Path $dir (Get-Content -Raw -LiteralPath $manifest|ConvertFrom-Json).start_scene
$inputs=@($exe,$manifest,$scene)
function Get-InputHashes {
    @(foreach($f in $inputs){(Get-FileHash -LiteralPath $f -Algorithm SHA256).Hash}) -join '/'
}
$hash=Get-InputHashes
$output=Join-Path $root ('No incluye/MasterTelemetry/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
[void][IO.Directory]::CreateDirectory($output)
Write-Output "Evidence=$output inputs=$hash"
$frames=361
$rows=@()
foreach($mode in @('A1','B','A2')){
    # Respect the user and other development lanes. Never stop their processes.
    if(Get-Process PlusD*,blender,cargo,rustc -ErrorAction SilentlyContinue){throw "Other engine/build process active before $mode"}
    $psi=[Diagnostics.ProcessStartInfo]::new()
    $psi.FileName=$exe
    $psi.WorkingDirectory=$root
    $psi.UseShellExecute=$false
    $psi.RedirectStandardError=$true
    $psi.RedirectStandardOutput=$true
    $psi.StandardErrorEncoding=[Text.Encoding]::UTF8
    $psi.StandardOutputEncoding=[Text.Encoding]::UTF8
    foreach($arg in @('--project',$dir,'--resolution',$Resolution,'--max-fps','0')){$psi.ArgumentList.Add($arg)}
    foreach($key in @($psi.Environment.Keys)){if($key -like 'PLUSD_*'){[void]$psi.Environment.Remove($key)}}
    $psi.Environment['PLUSD_VK_ENTRADA_FIJA']='1'
    $psi.Environment['PLUSD_LIGHTING']='raster'
    $psi.Environment['PLUSD_FRAME_PACING']='1'
    $psi.Environment['PLUSD_GPU_TIMINGS']='1'
    $psi.Environment['PLUSD_UNCAPPED_EXAM']='profile'
    $psi.Environment['PLUSD_VK_FRAMES']=[string]$frames
    if($mode -eq 'B'){
        $psi.Environment['PLUSD_MASTER_TELEMETRY']='1'
        $psi.Environment['PLUSD_MASTER_TARGET_HZ']=[string]$TargetHz
    }
    $process=[Diagnostics.Process]::Start($psi)
    try{
        $err=$process.StandardError.ReadToEndAsync()
        $out=$process.StandardOutput.ReadToEndAsync()
        if(!$process.WaitForExit(120000)){
            # The only process stopped is this script's own bounded candidate.
            $process.Kill()
            $process.WaitForExit()
            throw "Candidate timeout in $mode"
        }
        $raw=$err.GetAwaiter().GetResult()+$out.GetAwaiter().GetResult()
        $log=Join-Path $output "$mode.log"
        $raw|Set-Content -LiteralPath $log -Encoding utf8
        $pacing=[regex]::Match($raw,'PlusD pacing: warmup=120 samples=(\d+) fps=([\d.]+) p50_ms=([\d.]+) p95_ms=([\d.]+) p99_ms=([\d.]+) max_ms=([\d.]+) over_60hz=(\d+)')
        $wins=[regex]::Matches($raw,'PlusD MASTER window Summary \{ first: (\d+), last: (\d+), interval: Quantiles \{ p50: (\d+), p95: (\d+), p99: (\d+), max: (\d+) \}, cpu: Some\(Quantiles \{ p50: (\d+), p95: (\d+), p99: (\d+), max: (\d+) \}\), gpu: Some\(Quantiles \{ p50: (\d+), p95: (\d+), p99: (\d+), max: (\d+) \}\), late: (\d+), cause: Unknown \}')
        $allWindows=[regex]::Matches($raw,'PlusD MASTER window Summary').Count
        $wanted=if($mode -eq 'B'){2}else{0}
        if($process.ExitCode -ne 0 -or !$pacing.Success -or [int]$pacing.Groups[1].Value -ne 240 -or
            $wins.Count -ne $wanted -or $allWindows -ne $wanted -or
            !$raw.Contains("$frames frames presentados") -or !$raw.Contains("swapchain $Resolution") -or
            !$raw.Contains('max_fps=0') -or $raw -match 'VUID-|Validation Error' -or (Get-InputHashes) -ne $hash){
            throw "Invalid $mode; review $log (windows=$allWindows complete=$($wins.Count))"
        }
        $windows=@(foreach($m in $wins){
            [pscustomobject]@{first=[int]$m.Groups[1].Value;last=[int]$m.Groups[2].Value;frameP50Us=[int]$m.Groups[3].Value;frameP95Us=[int]$m.Groups[4].Value;frameP99Us=[int]$m.Groups[5].Value;cpuPrepareP95Us=[int]$m.Groups[8].Value;gpuPassP95Us=[int]$m.Groups[12].Value;late=[int]$m.Groups[15].Value}
        })
        if($mode -eq 'B' -and ($windows[0].first -ne 120 -or $windows[0].last -ne 239 -or $windows[1].first -ne 240 -or $windows[1].last -ne 359)){throw "Nonconsecutive B windows: $log"}
        $row=[pscustomobject]@{mode=$mode;frames=$frames;fps=[double]$pacing.Groups[2].Value;p50Ms=[double]$pacing.Groups[3].Value;p95Ms=[double]$pacing.Groups[4].Value;p99Ms=[double]$pacing.Groups[5].Value;late60=[int]$pacing.Groups[7].Value;windows=$windows}
        $rows+=$row
        [pscustomobject]@{inputs=$hash;resolution=$Resolution;targetHz=$TargetHz;instrumentation='profile (not certified FPS)';runs=$rows}|ConvertTo-Json -Depth 5|Set-Content -LiteralPath "$output/report.json" -Encoding utf8
        $row|ConvertTo-Json -Depth 4
    }finally{$process.Dispose()}
}
