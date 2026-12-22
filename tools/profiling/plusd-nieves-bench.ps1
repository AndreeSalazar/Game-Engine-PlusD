[CmdletBinding()]
param(
    [ValidateRange(1, 100)] [int] $Cycles = 21,
    [ValidateSet('vulkan', 'dx12', 'ash')] [string] $Backend = 'vulkan',
    [switch] $StreamedFirst,
    [switch] $GpuMemory,
    [switch] $RebuildTerrain,
    [switch] $VertexSnow,
    [switch] $VertexProps,
    [switch] $FabLocal
)

$ErrorActionPreference = 'Stop'
if ($Backend -ne 'ash' -and ($VertexProps -or $FabLocal)) {
    throw '-VertexProps and -FabLocal require -Backend ash.'
}
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$project = Join-Path $repo 'projects\Test 3D World\Labs\Nieves'
$target = Join-Path $repo 'target'
$out = Join-Path $target ('nieves-bench\' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$null = New-Item -Path $out -ItemType Directory
$bin = if ($Backend -eq 'ash') { 'plusd-vulkan' } else { 'sandbox' }
$exe = Join-Path $target ("release\$bin.exe")
$smi = if ($GpuMemory) { Get-Command nvidia-smi -CommandType Application -ErrorAction SilentlyContinue }
if ($GpuMemory -and -not $smi) { Write-Warning 'nvidia-smi was not found; collecting process RAM only.' }

Push-Location $repo
try {
    if ($Backend -eq 'ash') {
        & cargo build --release --locked --no-default-features --features vulkan-preview --bin $bin --target-dir $target
    } else {
        & cargo build --release --locked --bin $bin --target-dir $target
    }
    if ($LASTEXITCODE -ne 0) { throw 'Sandbox build failed.' }

    $modes = if ($StreamedFirst) { 'streamed', 'resident' } else { 'resident', 'streamed' }
    foreach ($mode in $modes) {
        $gpu = $null
        $gpuCsv = Join-Path $out "$mode-gpu.csv"
        $stdout = Join-Path $out "$mode.jsonl"
        $stderr = Join-Path $out "$mode.stderr.txt"
        $peakRam = 0L
        try {
            if ($smi) {
                $gpu = Start-Process -FilePath $smi.Source -ArgumentList @(
                    '--query-gpu=timestamp,index,memory.used', '--format=csv,noheader,nounits', '-lms', '200'
                ) -RedirectStandardOutput $gpuCsv -RedirectStandardError (Join-Path $out "$mode-gpu.stderr.txt") -PassThru -WindowStyle Hidden
            }
            Write-Host "Nieves $mode ($Cycles cycles). Keep the window open at its original size."
            $quotedProject = '"' + $project + '"'
            $terrain = if ($RebuildTerrain) { 'rebuild' } else { 'cache' }
            $surface = if ($VertexSnow) { 'vertex' } else { 'pbr' }
            $propMode = if ($VertexProps) { 'vertex' } else { 'pbr' }
            $launch = if ($Backend -eq 'ash') {
                '--nieves', $quotedProject, '--cycles', $Cycles.ToString(), '--assets', $mode, '--terrain', $terrain, '--surface', $surface, '--prop-material', $propMode
                if ($FabLocal) { '--fab-local' }
            } else {
                '--backend', $Backend, '--project', $quotedProject,
                '--nieves-bench', $Cycles.ToString(), '--nieves-assets', $mode
            }
            $proc = Start-Process -FilePath $exe -WorkingDirectory $repo -ArgumentList $launch -RedirectStandardOutput $stdout -RedirectStandardError $stderr -PassThru
            $null = $proc.Handle
            while (-not $proc.WaitForExit(100)) {
                try {
                    $sample = Get-Process -Id $proc.Id -ErrorAction SilentlyContinue
                    if ($sample) {
                        $peakRam = [Math]::Max($peakRam, [long] $sample.PeakWorkingSet64)
                    }
                } catch [System.InvalidOperationException] {
                    if (-not $proc.HasExited) { throw }
                }
            }
            $proc.WaitForExit()
            if ($proc.ExitCode -ne 0) {
                Get-Content -LiteralPath $stderr -Tail 12 | Out-Host
                throw "Sandbox failed in mode $mode (exit $($proc.ExitCode)). Logs: $out"
            }
        }
        finally {
            if ($gpu -and -not $gpu.HasExited) {
                Stop-Process -InputObject $gpu
                $gpu.WaitForExit()
            }
        }
        $lines = @(Get-Content -Encoding UTF8 -LiteralPath $stdout | ForEach-Object { $_ | ConvertFrom-Json })
        $config = @($lines | Where-Object type -eq 'nieves_config')
        $summary = @($lines | Where-Object type -eq 'nieves_summary')
        $jumps = @($lines | Where-Object type -eq 'nieves_jump')
        if ($config.Count -ne 1 -or $summary.Count -ne 2 -or $jumps.Count -ne (2 * $Cycles)) {
            throw "Incomplete $mode run; check $stdout and $stderr."
        }
        if ($config[0].mode -ne $mode) { throw "Unexpected asset mode in $stdout." }
        $gpuPeaks = @(
            if ($smi -and (Test-Path -LiteralPath $gpuCsv)) {
                Get-Content -LiteralPath $gpuCsv |
                    ConvertFrom-Csv -Header 'timestamp', 'gpu', 'used_mib' |
                    Where-Object { $_.used_mib -match '^\s*\d+\s*$' } |
                    Group-Object gpu |
                    ForEach-Object {
                        [pscustomobject] @{
                            gpu = $_.Name.Trim()
                            peak_adapter_mib = ($_.Group | ForEach-Object { [int] $_.used_mib } |
                                Measure-Object -Maximum).Maximum
                        }
                    }
            }
        )
        $ram = if ($peakRam -gt 0) { [Math]::Round($peakRam / 1MB, 1) } else { $null }
        [pscustomobject] @{
            mode = $mode
            config = $config[0]
            observed_peak_process_working_set_mib = $ram
            gpu_memory_total_by_adapter = $gpuPeaks
            summaries = $summary
        } | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath (Join-Path $out "$mode-summary.json") -Encoding UTF8
        $summary | Format-Table sector, first_visit_ms, repeat_p50_ms, transition_frame_p99_ms, settled_frame_p99_ms
    }
    Write-Host "Logs: $out"
}
finally {
    Pop-Location
}
