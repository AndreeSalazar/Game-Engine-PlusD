# Ciclo de ventana para la demostración Vulkan (corte GPU · B02).
#
# Compila antes el ejemplo y ejecuta este script:
#   cargo build --no-default-features --features vulkan-preview --bin plusd-vulkan
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\validation\window\vulkan_resize_test.ps1
#
# Redimensiona, minimiza, restaura y cierra la ventana con la API Win32, con
# PLUSD_VK_VALIDATION=1. Falla si el proceso termina con error o si la capa de
# validación emite cualquier mensaje o reporta objetos filtrados.

[CmdletBinding(DefaultParameterSetName = 'Preview')]
param(
    [Parameter(ParameterSetName = 'Preview')][uint32]$TerrainSeed,
    [Parameter(Mandatory, ParameterSetName = 'Sector')][string]$Sector,
    [Parameter(Mandatory, ParameterSetName = 'Project')][string]$Project
)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Win {
    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool SetWindowPos(IntPtr hWnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr hWnd, int command);
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr hWnd, uint message, IntPtr w, IntPtr l);
}
"@

$root = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$exe = Join-Path $root 'target\debug\plusd-vulkan.exe'
if (-not (Test-Path $exe)) {
    "FAIL: falta $exe; ejecuta cargo build --no-default-features --features vulkan-preview --bin plusd-vulkan"
    exit 1
}

$env:PLUSD_VK_VALIDATION = '1'
Remove-Item Env:\PLUSD_VK_FRAMES -ErrorAction SilentlyContinue

$psi = [System.Diagnostics.ProcessStartInfo]::new()
$psi.FileName = $exe
$psi.WorkingDirectory = $root
$psi.UseShellExecute = $false
$psi.RedirectStandardOutput = $true
$psi.RedirectStandardError = $true
if ($PSBoundParameters.ContainsKey('TerrainSeed')) {
    $psi.Arguments = "$TerrainSeed"
} elseif ($PSBoundParameters.ContainsKey('Project')) {
    $projectPath = (Resolve-Path -LiteralPath $Project -ErrorAction Stop).ProviderPath
    $psi.Arguments = '--project "' + $projectPath + '"'
} elseif ($PSBoundParameters.ContainsKey('Sector')) {
    $sectorPath = (Resolve-Path -LiteralPath $Sector -ErrorAction Stop).ProviderPath
    $psi.Arguments = '--costa "' + $sectorPath + '"'
}
$psi.StandardErrorEncoding = [Text.Encoding]::UTF8
$psi.StandardOutputEncoding = [Text.Encoding]::UTF8
$p = [System.Diagnostics.Process]::Start($psi)
$stderrTask = $p.StandardError.ReadToEndAsync()
$stdoutTask = $p.StandardOutput.ReadToEndAsync()

$hwnd = [IntPtr]::Zero
for ($i = 0; $i -lt 150; $i++) {
    Start-Sleep -Milliseconds 200
    $p.Refresh()
    if ($p.HasExited) { break }
    if ($p.MainWindowHandle -ne [IntPtr]::Zero) { $hwnd = $p.MainWindowHandle; break }
}
if ($hwnd -eq [IntPtr]::Zero) {
    "FAIL: no apareció la ventana"
    if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() }
    $stderrTask.GetAwaiter().GetResult() | Select-Object -First 20
    exit 1
}
"ventana hwnd=$hwnd"

Start-Sleep -Milliseconds 800
[void][Win]::SetWindowPos($hwnd, [IntPtr]::Zero, 100, 100, 900, 500, 0x0004)
"resize 900x500"
Start-Sleep -Milliseconds 900
[void][Win]::SetWindowPos($hwnd, [IntPtr]::Zero, 140, 140, 1100, 650, 0x0004)
"resize 1100x650"
Start-Sleep -Milliseconds 900
[void][Win]::ShowWindow($hwnd, 6)
"minimizada"
Start-Sleep -Milliseconds 1200
[void][Win]::ShowWindow($hwnd, 9)
"restaurada"
Start-Sleep -Milliseconds 1200
[void][Win]::PostMessage($hwnd, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
"WM_CLOSE enviado"

if (-not $p.WaitForExit(20000)) {
    "FAIL: el proceso no terminó"
    $p.Kill()
    $p.WaitForExit()
    exit 1
}
$err = $stderrTask.GetAwaiter().GetResult()
$out = $stdoutTask.GetAwaiter().GetResult()
"exit=$($p.ExitCode)"
$messages = ($err -split "`n" | Select-String -Pattern 'VUID|Vulkan validation|leaked' | Measure-Object).Count
"validation_messages=$messages"
$err -split "`n" | Where-Object { $_ -match 'plusd-vulkan:' } | Select-Object -First 8
if ($out.Trim()) { $out.Trim() }
if ($PSBoundParameters.ContainsKey('Project') -and $err -notmatch 'PlusD · proyecto ') {
    'FAIL: no se confirmó la carga del proyecto'
    exit 1
}
if ($PSBoundParameters.ContainsKey('TerrainSeed') -and $err -notlike "*terreno indexado*") { exit 1 }
if ($PSBoundParameters.ContainsKey('Sector') -and $err -notmatch '(?m)^Costa ash: .*\bPAMH\b') {
    'FAIL: el proceso no confirmó el terreno del sector Costa'
    exit 1
}
if ($p.ExitCode -ne 0 -or $messages -ne 0) { exit 1 }
