[CmdletBinding()]
param(
    [ValidateSet('dx12', 'vulkan')]
    [string]$Backend = 'dx12',
    [string]$Project = 'projects/Family time test'
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$exe = Join-Path $root 'target\debug\sandbox.exe'
$tempPath = Join-Path $root 'target\render-window-cycle-temp'
New-Item -ItemType Directory -Force -Path $tempPath | Out-Null
$env:TEMP = $tempPath
$env:TMP = $tempPath

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class PlusDWindowCycle {
    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int width, int height, uint flags);
    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr window, int command);
    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
}
"@

Push-Location -LiteralPath $root
$process = $null
try {
    $projectPath = (Resolve-Path -LiteralPath $Project -ErrorAction Stop).ProviderPath
    & (Join-Path $root 'tools\plusd.ps1') -Offline -Backend "wgpu-$Backend"
    if ($LASTEXITCODE -ne 0) {
        throw "PlusD verification failed with exit code $LASTEXITCODE"
    }
    & cargo build --bin sandbox --locked --offline
    if ($LASTEXITCODE -ne 0) {
        throw "Sandbox build failed with exit code $LASTEXITCODE"
    }
    if (-not (Test-Path -LiteralPath $exe)) {
        throw "Missing $exe after PlusD verification"
    }

    $start = [System.Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $exe
    $start.WorkingDirectory = $root
    $start.UseShellExecute = $false
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($argument in @('--backend', $Backend, '--project', $projectPath)) {
        $start.ArgumentList.Add($argument)
    }
    $process = [System.Diagnostics.Process]::Start($start)
    $stdoutTask = $process.StandardOutput.ReadToEndAsync()
    $stderrTask = $process.StandardError.ReadToEndAsync()

    $window = [IntPtr]::Zero
    for ($attempt = 0; $attempt -lt 150; $attempt++) {
        Start-Sleep -Milliseconds 200
        $process.Refresh()
        if ($process.HasExited) { break }
        if ($process.MainWindowHandle -ne [IntPtr]::Zero) {
            $window = $process.MainWindowHandle
            break
        }
    }
    if ($window -eq [IntPtr]::Zero) {
        if (-not $process.HasExited) {
            $process.Kill()
            $process.WaitForExit()
        }
        $stdout = $stdoutTask.GetAwaiter().GetResult()
        $stderr = $stderrTask.GetAwaiter().GetResult()
        throw "The renderer window did not open.`n$stdout`n$stderr"
    }

    "window hwnd=$window backend=$Backend"
    Start-Sleep -Milliseconds 800
    foreach ($size in @(@(900, 500), @(1100, 650))) {
        $resized = [PlusDWindowCycle]::SetWindowPos(
            $window, [IntPtr]::Zero, 100, 100, $size[0], $size[1], 0x0004
        )
        if (-not $resized) {
            throw "SetWindowPos failed: $([Runtime.InteropServices.Marshal]::GetLastWin32Error())"
        }
        "resize $($size[0])x$($size[1])"
        Start-Sleep -Milliseconds 900
    }

    [void][PlusDWindowCycle]::ShowWindow($window, 6)
    'minimized'
    Start-Sleep -Milliseconds 1200
    [void][PlusDWindowCycle]::ShowWindow($window, 9)
    'restored'
    Start-Sleep -Milliseconds 1200
    if (-not [PlusDWindowCycle]::PostMessage($window, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)) {
        throw "WM_CLOSE failed: $([Runtime.InteropServices.Marshal]::GetLastWin32Error())"
    }
    'WM_CLOSE sent'
    if (-not $process.WaitForExit(20000)) {
        throw 'The sandbox did not close after WM_CLOSE'
    }

    $stdout = $stdoutTask.GetAwaiter().GetResult()
    $stderr = $stderrTask.GetAwaiter().GetResult()
    $combined = "$stdout`n$stderr"
    $sceneFormat = [regex]::Match($combined, 'linear scene target (Rgba16Float|Rgba8Unorm)')
    $presented = [regex]::Matches($combined, '(?:Game PlusD|PlusD explore) presented: (\d+)x(\d+) ([A-Za-z0-9]+)')
    $sizes = @($presented | ForEach-Object { "$($_.Groups[1].Value)x$($_.Groups[2].Value)" } | Sort-Object -Unique)
    if ($process.ExitCode -ne 0) { throw "sandbox exited $($process.ExitCode)`n$combined" }
    if (-not $sceneFormat.Success) { throw "Linear HDR format was not reported`n$combined" }
    if ($sizes.Count -lt 2) { throw "The renderer did not report multiple surface sizes`n$combined" }

    "exit=$($process.ExitCode)"
    "scene_target=$($sceneFormat.Groups[1].Value)"
    "surface_sizes=$($sizes -join ', ')"
    "surface_formats=$(($presented | ForEach-Object { $_.Groups[3].Value } | Sort-Object -Unique) -join ', ')"
    if ($stdout.Trim()) { $stdout.Trim() }
    if ($stderr.Trim()) { $stderr.Trim() }
} finally {
    if ($null -ne $process -and -not $process.HasExited) {
        $process.Kill()
        $process.WaitForExit()
    }
    Pop-Location
}
