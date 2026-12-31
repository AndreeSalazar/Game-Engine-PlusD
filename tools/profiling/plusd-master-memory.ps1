# Dedicated memory-profiling pass; never mix with certified FPS measurement.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Project,
    [Parameter(Mandatory)][ValidateSet('discrete','integrated','unknown')][string]$DeviceType,
    [ValidateRange(361,3600)][int]$Frames=1800,
    [ValidatePattern('^[0-9]{3,4}x[0-9]{3,4}$')][string]$Resolution='1920x1080'
)
$ErrorActionPreference='Stop'
$root=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$exe=Join-Path $root 'target/release/plusd-vulkan.exe'
$admit=Join-Path $root 'target/release/plusd-memory-admission.exe'
$dir=(Resolve-Path -LiteralPath $Project).Path
$manifest=Join-Path $dir 'ProjectSettings/Project.json'
$scene=Join-Path $dir (Get-Content -Raw -LiteralPath $manifest|ConvertFrom-Json).start_scene
$inputs=@($exe,$admit,$manifest,$scene)
function Get-Inputs { @(foreach($f in $inputs){(Get-FileHash -LiteralPath $f -Algorithm SHA256).Hash}) -join '/' }
$hash=Get-Inputs
if(Get-Process PlusD*,blender,cargo,rustc -EA SilentlyContinue){throw 'Other engine/build active; defer'}
$output=Join-Path $root ('No incluye/MasterMemory/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
[void][IO.Directory]::CreateDirectory($output)
$trace=Join-Path $output 'heaps.csv'
Write-Output "Evidence=$output"
$psi=[Diagnostics.ProcessStartInfo]::new()
$psi.FileName=$exe;$psi.WorkingDirectory=$root;$psi.UseShellExecute=$false
$psi.RedirectStandardError=$true;$psi.RedirectStandardOutput=$true
$psi.StandardErrorEncoding=[Text.Encoding]::UTF8;$psi.StandardOutputEncoding=[Text.Encoding]::UTF8
foreach($arg in @('--project',$dir,'--resolution',$Resolution,'--max-fps','0')){$psi.ArgumentList.Add($arg)}
foreach($key in @($psi.Environment.Keys)){if($key -like 'PLUSD_*'){[void]$psi.Environment.Remove($key)}}
$psi.Environment['PLUSD_VK_ENTRADA_FIJA']='1'
$psi.Environment['PLUSD_VK_FRAMES']=[string]$Frames
$psi.Environment['PLUSD_LIGHTING']='raster'
if ($Resolution -eq '1920x1080') {$psi.Environment['PLUSD_BORDERLESS']=$Resolution}
$psi.Environment['PLUSD_VK_BUDGET_TRACE']=$trace
$started=[DateTimeOffset]::UtcNow
$process=[Diagnostics.Process]::Start($psi)
$epoch=[uint64]$process.Id
$rows=[Collections.Generic.List[object]]::new()
$watch=[Diagnostics.Stopwatch]::StartNew()
try{
    $err=$process.StandardError.ReadToEndAsync()
    $out=$process.StandardOutput.ReadToEndAsync()
    while(!$process.HasExited -and $watch.Elapsed.TotalSeconds -lt 180){
        $before=[DateTimeOffset]::UtcNow
        try{
            $os=Get-CimInstance Win32_OperatingSystem -Property TotalVisibleMemorySize,FreePhysicalMemory
            $process.Refresh()
            if($process.HasExited){break}
            $ws=[uint64]$process.WorkingSet64
            $private=[uint64]$process.PrivateMemorySize64
            $after=[DateTimeOffset]::UtcNow
            $duration=($after-$before).TotalMilliseconds
            if($duration -ge 0 -and $duration -le 1000){
                $rows.Add([pscustomobject]@{epoch=$epoch;utcMs=$after.ToUnixTimeMilliseconds();queryMs=[math]::Round($duration,2);elapsedMs=$watch.ElapsedMilliseconds;totalBytes=[uint64]$os.TotalVisibleMemorySize*1024;availableBytes=[uint64]$os.FreePhysicalMemory*1024;workingSetBytes=$ws;privateBytes=$private})
            }
        }catch{if(!$process.HasExited){throw}}
        if(!$process.HasExited){Start-Sleep -Milliseconds 900}
    }
    if(!$process.WaitForExit(1000)){
        # Only the child started by this diagnostic is terminated.
        $process.Kill();$process.WaitForExit();throw 'Memory candidate timeout'
    }
    $raw=$err.GetAwaiter().GetResult()+$out.GetAwaiter().GetResult()
    $raw|Set-Content -LiteralPath "$output/run.log" -Encoding utf8
    $rows|Export-Csv -LiteralPath "$output/ram.csv" -Encoding utf8
    if($process.ExitCode -ne 0 -or !$raw.Contains("$Frames frames presentados") -or !$raw.Contains("swapchain $Resolution") -or
        !(Test-Path -LiteralPath $trace) -or (Get-Inputs) -ne $hash){throw "Invalid capture; review $output"}
}finally{
    if(!$process.HasExited){$process.Kill();$process.WaitForExit()}
    $process.Dispose()
}
# Trace monotonic origin begins immediately after file creation and header flush.
# File creation UTC is an approximate anchor, not a precise per-frame OS timestamp.
$anchor=([DateTimeOffset](Get-Item -LiteralPath $trace).CreationTimeUtc).ToUnixTimeMilliseconds()
$groups=@(Import-Csv -LiteralPath $trace|Where-Object{$_.phase -eq 'after_present' -and [uint64]$_.frame -ge 120}|Group-Object sample)
if($groups.Count -eq 0){throw 'No heap trace samples after warm-up'}
$heapCount=($groups|ForEach-Object {$_.Count}|Measure-Object -Maximum).Maximum
$groups=@($groups|Where-Object{$_.Count -eq $heapCount -and @($_.Group.heap|Select-Object -Unique).Count -eq $heapCount})
$running=@($rows|Where-Object{$_.elapsedMs -ge 2000})
if($running.Count -lt 2){throw 'Not enough RAM samples after launch'}
$pairs=@()
foreach($r in $running){
    $best=$null;$delta=[double]::PositiveInfinity;$heapMs=0
    foreach($group in $groups){
        $time=$anchor+[math]::Floor([double]$group.Group[0].time_us/1000)
        $d=[math]::Abs($time-[double]$r.utcMs)
        if($d -lt $delta){$best=$group;$delta=$d;$heapMs=[uint64]$time}
    }
    # Bound the approximate time alignment and account for RAM query duration.
    if($null -ne $best -and ($delta+$r.queryMs) -le 1500){
        $pairs+= [pscustomobject]@{ram=$r;heaps=$best.Group;heapUtcMs=$heapMs;deltaMs=$delta}
    }
}
if($pairs.Count -lt 1){throw 'No reasonably close memory observations; do not infer pressure'}
$pair=$pairs[[int][math]::Floor($pairs.Count/2)]
$results=@()
$r=$pair.ram
$now=[uint64][math]::Max([double]$r.utcMs,[double]$pair.heapUtcMs)
$ramMin=($running.availableBytes|Measure-Object -Minimum).Minimum
$wsMean=($running.workingSetBytes|Measure-Object -Average).Average
$privMean=($running.privateBytes|Measure-Object -Average).Average
foreach($h in $pair.heaps){
    $kind=if($DeviceType -eq 'unknown'){'unknown'}elseif($DeviceType -eq 'integrated' -or (([uint64]$h.flags -band 1) -eq 0)){'shared'}else{'discrete'}
    $arguments=@($epoch,$now,$epoch,[uint64]$r.utcMs,[uint64]$r.totalBytes,[uint64]$r.availableBytes,[uint64]$r.privateBytes,$epoch,[uint64]$pair.heapUtcMs,$kind,[uint64]$h.size,[uint64]$h.budget,[uint64]$h.usage)
    $small=& $admit @arguments ([uint64](32MB)) ([uint64](128MB))
    if($LASTEXITCODE){throw 'Small replay failed'}
    $large=& $admit @arguments ([uint64](32MB)) ([uint64](64GB))
    if($LASTEXITCODE -or $large -match 'verdict: Admit'){throw 'Oversized replay invalid'}
    $expired=@($arguments);$expired[1]=$now+3000
    $stale=& $admit @expired ([uint64](32MB)) ([uint64](128MB))
    if($LASTEXITCODE -or $stale -notmatch 'StaleOrUnknown'){throw 'Stale observation incorrectly granted'}
    $results+=[pscustomobject]@{heap=[uint32]$h.heap;flags=[uint32]$h.flags;kind=$kind;sizeBytes=[uint64]$h.size;budgetBytes=[uint64]$h.budget;usageBytes=[uint64]$h.usage;smallHypothetical=$small;largeHypothetical=$large;expiredHypothetical=$stale}
}
$report=[pscustomobject]@{inputs=$hash;pid=$epoch;frames=$Frames;resolution=$Resolution;deviceTypeExplicit=$DeviceType;mode='offline historical replay; not live reservations or FPS test';traceSamples=$groups.Count;ramSamples=$running.Count;pairs=$pairs.Count;anchorApproxUtcMs=$anchor;selectedRam=$r;selectedHeapUtcMs=$pair.heapUtcMs;deltaMs=$pair.deltaMs;ramAvailableMinimumMiB=[math]::Round($ramMin/1MB,2);workingSetMeanMiB=[math]::Round($wsMean/1MB,2);privateMeanMiB=[math]::Round($privMean/1MB,2);heaps=$results}
$report|ConvertTo-Json -Depth 5|Set-Content -LiteralPath "$output/report.json" -Encoding utf8
$report|ConvertTo-Json -Depth 5
