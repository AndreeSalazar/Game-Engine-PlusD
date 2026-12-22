[CmdletBinding()]
param([switch]$UseExistingBuild, [ValidateRange(0,5000)][int]$ReadyDelayMs = 0)

# Exercise the native GLB viewer only. Do not activate or interact with other windows.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$out = Join-Path $root 'target/vulkan-glb-window-cycle'
New-Item -ItemType Directory -Force -Path $out | Out-Null
$env:TEMP = $out
$env:TMP = $out
$env:PLUSD_VK_VALIDATION = '1'
$exe = Join-Path $root 'target/debug/plusd-vulkan.exe'
$model = Join-Path $root 'projects/Test 3D World/Labs/PBR/Assets/Materials/Surface chart.glb'

Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Diagnostics;
using System.Collections.Generic;
public static class PlusDNativeCycle {
    [DllImport("user32.dll", SetLastError=true)]
    public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int height, uint flags);
    [DllImport("user32.dll")]
    public static extern bool ShowWindowAsync(IntPtr h, int command);
    [DllImport("user32.dll")]
    public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll", EntryPoint="GetWindowLongPtrW", SetLastError=true)]
    public static extern IntPtr GetWindowStyle(IntPtr h, int index);
    [DllImport("user32.dll", EntryPoint="SetWindowLongPtrW", SetLastError=true)]
    public static extern IntPtr SetWindowStyle(IntPtr h, int index, IntPtr style);
    [DllImport("user32.dll", SetLastError=true)]
    public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll", SetLastError=true)]
    public static extern bool GetClientRect(IntPtr h, out Rect rect);
}
public sealed class PlusDCycleLog {
    private readonly List<string> lines = new List<string>();
    public PlusDCycleLog(Process process) {
        process.OutputDataReceived += Receive;
        process.ErrorDataReceived += Receive;
        process.BeginOutputReadLine();
        process.BeginErrorReadLine();
    }
    private void Receive(object sender, DataReceivedEventArgs e) {
        if (e.Data != null) lock(lines) lines.Add(e.Data);
    }
    public int Count { get { lock(lines) return lines.Count; } }
    public string Since(int first) {
        lock(lines) return String.Join(Environment.NewLine, lines.GetRange(first, lines.Count-first));
    }
}
"@

Push-Location -LiteralPath $root
$process = $null
$captureLog = $null
$recorded = $false
try {
    if (!$UseExistingBuild) {
        .\tools\plusd.ps1 -Offline
        if ($LASTEXITCODE -ne 0) { throw 'PlusD native verification failed.' }
        cargo build --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan
        if ($LASTEXITCODE -ne 0) { throw 'Native viewer build failed.' }
    }
    if (!(Test-Path -LiteralPath $exe) -or !(Test-Path -LiteralPath $model)) {
        throw 'Missing viewer executable or versioned material chart.'
    }
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $exe
    $start.WorkingDirectory = $root
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    # Test-only delay in the child, never in the user's environment.
    $start.Environment['PLUSD_TEST_GLBCYCLE_READY_DELAY_MS'] = [string]$ReadyDelayMs
    foreach ($arg in @('--visor-glb', $model, '--ciclo-ventana')) { $start.ArgumentList.Add($arg) }
    $process = [Diagnostics.Process]::Start($start)
    $captureLog = [PlusDCycleLog]::new($process)
    $hwnd = [IntPtr]::Zero
    for ($i = 0; $i -lt 150; $i++) {
        Start-Sleep -Milliseconds 200
        $process.Refresh()
        if ($process.HasExited) { break }
        $hwnd = $process.MainWindowHandle
        if ($hwnd -ne [IntPtr]::Zero) { break }
    }
    if ($hwnd -eq [IntPtr]::Zero) { throw 'Native viewer did not open.' }
    function Assert-Inactive([string]$stage) {
        if ([PlusDNativeCycle]::GetForegroundWindow() -eq $hwnd) {
            throw "Viewer unexpectedly activated at $stage; stopping the diagnostic."
        }
        if ($process.HasExited) { throw "Viewer closed early at ${stage}: $($process.ExitCode)" }
    }
    function Wait-Stage([string]$stage, [int]$first, [string]$pattern, [int]$timeoutMs) {
        $timer = [Diagnostics.Stopwatch]::StartNew()
        do {
            Assert-Inactive $stage
            if ($captureLog.Since($first) -match $pattern) {
                "stage ${stage}: $($timer.ElapsedMilliseconds) ms"
                return
            }
            Start-Sleep -Milliseconds 50
        } while ($timer.ElapsedMilliseconds -lt $timeoutMs)
        throw "Timed out awaiting $stage ($pattern). Last log: $($captureLog.Since($first))"
    }
    function Client-Size {
        $rect = [PlusDNativeCycle+Rect]::new()
        if (![PlusDNativeCycle]::GetClientRect($hwnd,[ref]$rect)) { throw 'GetClientRect failed.' }
        "$($rect.Right-$rect.Left)x$($rect.Bottom-$rect.Top)"
    }
    Assert-Inactive 'open'
    # The viewer starts with winit's inactive flag. Prevent subsequent OS
    # activation of this test-only HWND, including an accidental mouse click.
    $style = [PlusDNativeCycle]::GetWindowStyle($hwnd, -20).ToInt64()
    [void][PlusDNativeCycle]::SetWindowStyle($hwnd, -20, [IntPtr]($style -bor 0x08000000))
    if (([PlusDNativeCycle]::GetWindowStyle($hwnd, -20).ToInt64() -band 0x08000000) -eq 0) {
        throw 'Could not apply WS_EX_NOACTIVATE to the diagnostic window.'
    }
    if (![PlusDNativeCycle]::SetWindowPos($hwnd, [IntPtr]::Zero, 0, 0, 0, 0, 0x0037)) {
        throw 'Could not refresh diagnostic window style.'
    }
    # A created HWND is not evidence that Vulkan has presented. Await both
    # the injected same-size rebuild and a successful frame after it.
    Wait-Stage 'ready after rebuild' 0 '(?s)GLB cycle injected rebuild (\d+x\d+).*GLB cycle presented \1' 30000
    $previousSize = Client-Size
    foreach ($size in @(@(900, 500), @(1100, 650))) {
        $mark = $captureLog.Count
        # SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE.
        if (![PlusDNativeCycle]::SetWindowPos($hwnd, [IntPtr]::Zero, 0, 0, $size[0], $size[1], 0x0016)) {
            throw 'SetWindowPos failed.'
        }
        $actualSize = Client-Size
        if ($actualSize -eq $previousSize -or $actualSize -match '(^0x|x0$)') { throw "Unexpected client resize $actualSize." }
        Wait-Stage "resize $actualSize" $mark "(?s)GLB cycle size $actualSize.*GLB cycle presented $actualSize" 10000
        $previousSize = $actualSize
    }
    # SW_SHOWMINNOACTIVE, then SW_SHOWNOACTIVATE.
    $mark = $captureLog.Count
    if (![PlusDNativeCycle]::ShowWindowAsync($hwnd, 7)) { throw 'Minimize request failed.' }
    Wait-Stage 'minimized' $mark 'GLB cycle size 0x0' 10000
    if (![PlusDNativeCycle]::IsIconic($hwnd)) { throw 'Minimize not observed.' }
    $mark = $captureLog.Count
    if (![PlusDNativeCycle]::ShowWindowAsync($hwnd, 4)) { throw 'Restore request failed.' }
    Wait-Stage 'restored' $mark "(?s)GLB cycle size $previousSize.*GLB cycle presented $previousSize" 10000
    if ([PlusDNativeCycle]::IsIconic($hwnd)) { throw 'Restore not observed.' }
    if (![PlusDNativeCycle]::PostMessage($hwnd, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)) {
        throw 'WM_CLOSE failed.'
    }
    if (!$process.WaitForExit(20000)) { throw 'Viewer did not close.' }
    # The parameterless wait also drains asynchronous redirected events.
    $process.WaitForExit()
    $log = $captureLog.Since(0)
    $log | Set-Content -LiteralPath (Join-Path $out 'native-cycle.log') -Encoding utf8
    $recorded = $true
    $log
    if ($process.ExitCode -ne 0) { throw "Viewer exited $($process.ExitCode)" }
    if ($log -match '(?im)^Vulkan validation(?: error)?:|Validation Error|VUID-') { throw 'Vulkan validation reported a diagnostic.' }
    $sizes = @([regex]::Matches($log,'GLB cycle presented (\d+x\d+)') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique)
    if ($sizes.Count -lt 3) { throw 'Fewer than three rendered physical sizes.' }
    if ($log -notmatch 'GLB cycle injected rebuild') { throw 'Injected same-size rebuild not observed.' }
    if ($ReadyDelayMs -gt 0 -and $log -notmatch "GLB cycle injected delay $ReadyDelayMs ms") { throw 'Injected startup delay not observed.' }
    if ($log -notmatch '(?s)GLB cycle size 0x0.*GLB cycle presented [1-9]') { throw 'Suspension followed by restored frame not observed.' }
    if ($log -notmatch 'GLB cycle close') { throw 'Close not observed.' }
    "PASS: native cycle, sizes=$($sizes -join ', '); no activation observed; injected rebuild (not driver error)"
} finally {
    if ($null -ne $process -and !$process.HasExited) {
        $process.Refresh()
        if ($process.MainWindowHandle -ne [IntPtr]::Zero) {
            [void][PlusDNativeCycle]::PostMessage($process.MainWindowHandle, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
        }
        if (!$process.WaitForExit(3000)) {
            $process.Kill()
            $process.WaitForExit()
        }
    }
    if (!$recorded -and $null -ne $captureLog) {
        $process.WaitForExit()
        $captureLog.Since(0) |
            Set-Content -LiteralPath (Join-Path $out 'native-cycle.log') -Encoding utf8
    }
    Pop-Location
}
