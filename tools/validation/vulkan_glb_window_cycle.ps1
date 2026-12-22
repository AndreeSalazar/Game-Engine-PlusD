[CmdletBinding()]
param([switch]$UseExistingBuild)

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
}
"@

Push-Location -LiteralPath $root
$process = $null
$stdout = $null
$stderr = $null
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
    foreach ($arg in @('--visor-glb', $model, '--ciclo-ventana')) { $start.ArgumentList.Add($arg) }
    $process = [Diagnostics.Process]::Start($start)
    $stdout = $process.StandardOutput.ReadToEndAsync()
    $stderr = $process.StandardError.ReadToEndAsync()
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
    Start-Sleep -Milliseconds 800
    Assert-Inactive 'ready'
    foreach ($size in @(@(900, 500), @(1100, 650))) {
        # SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE.
        if (![PlusDNativeCycle]::SetWindowPos($hwnd, [IntPtr]::Zero, 0, 0, $size[0], $size[1], 0x0016)) {
            throw 'SetWindowPos failed.'
        }
        Start-Sleep -Milliseconds 800
        Assert-Inactive "resize $($size[0])x$($size[1])"
    }
    # SW_SHOWMINNOACTIVE, then SW_SHOWNOACTIVATE.
    if (![PlusDNativeCycle]::ShowWindowAsync($hwnd, 7)) { throw 'Minimize request failed.' }
    Start-Sleep -Milliseconds 800
    if (![PlusDNativeCycle]::IsIconic($hwnd)) { throw 'Minimize not observed.' }
    Assert-Inactive 'minimized'
    if (![PlusDNativeCycle]::ShowWindowAsync($hwnd, 4)) { throw 'Restore request failed.' }
    Start-Sleep -Milliseconds 800
    if ([PlusDNativeCycle]::IsIconic($hwnd)) { throw 'Restore not observed.' }
    Assert-Inactive 'restored'
    if (![PlusDNativeCycle]::PostMessage($hwnd, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)) {
        throw 'WM_CLOSE failed.'
    }
    if (!$process.WaitForExit(20000)) { throw 'Viewer did not close.' }
    $log = "$($stdout.GetAwaiter().GetResult())`n$($stderr.GetAwaiter().GetResult())"
    $log | Set-Content -LiteralPath (Join-Path $out 'native-cycle.log') -Encoding utf8
    $recorded = $true
    $log
    if ($process.ExitCode -ne 0) { throw "Viewer exited $($process.ExitCode)" }
    if ($log -match '(?im)^Vulkan validation(?: error)?:|Validation Error|VUID-') { throw 'Vulkan validation reported a diagnostic.' }
    $sizes = @([regex]::Matches($log,'GLB cycle presented (\d+x\d+)') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique)
    if ($sizes.Count -lt 3) { throw 'Fewer than three rendered physical sizes.' }
    if ($log -notmatch 'GLB cycle injected rebuild') { throw 'Injected same-size rebuild not observed.' }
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
    if (!$recorded -and $null -ne $stdout -and $null -ne $stderr) {
        "$($stdout.GetAwaiter().GetResult())`n$($stderr.GetAwaiter().GetResult())" |
            Set-Content -LiteralPath (Join-Path $out 'native-cycle.log') -Encoding utf8
    }
    Pop-Location
}
