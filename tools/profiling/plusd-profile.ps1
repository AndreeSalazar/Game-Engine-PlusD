[CmdletBinding()]
param(
    [ValidateRange(120, 3600)]
    [int]$Frames = 600,
    [ValidateSet('day', 'night', 'both')]
    [string]$Lighting = 'both',
    [switch]$Reference2x,
    [switch]$StaticHistory,
    [switch]$WithoutValidation,
    [ValidateRange(30, 1800)]
    [int]$TimeoutSeconds = 300
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

if (($Frames % 60) -ne 0) {
    throw '-Frames debe ser múltiplo de 60 para conservar bloques completos de medición GPU.'
}

$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$sector = Join-Path $root 'projects/Costa PlusD/Assets/Paseo.scene.json'
$exe = Join-Path $root 'target/debug/plusd-vulkan.exe'
$artifactRoot = Join-Path $root 'No incluye/Perfiles Vulkan'
$captureFrames = $Frames + 60
if (-not (Test-Path -LiteralPath $sector -PathType Leaf)) {
    throw "No existe la escena de referencia: $sector"
}

$stamp = [DateTime]::UtcNow.ToString('yyyyMMdd-HHmmssZ')
$runRoot = Join-Path $artifactRoot $stamp
New-Item -ItemType Directory -Force -Path $runRoot | Out-Null
$buildLog = Join-Path $runRoot 'build.log'
$buildClock = [Diagnostics.Stopwatch]::StartNew()
Push-Location $root
try {
    & cargo build --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan 2>&1 |
        Tee-Object -FilePath $buildLog
    $buildExit = $LASTEXITCODE
} finally {
    Pop-Location
    $buildClock.Stop()
}
if ($buildExit -ne 0) {
    throw "La compilación ash terminó con código $buildExit. Log: $buildLog"
}
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw "Cargo terminó sin generar el ejecutable esperado: $exe"
}

$lightingProfiles = switch ($Lighting) {
    'day' { @(@{ Name = 'day-16h-sunny'; Index = 7; Hour = 16; Weather = 'sunny' }) }
    'night' { @(@{ Name = 'night-21h-sunny'; Index = 11; Hour = 21; Weather = 'sunny' }) }
    'both' {
        @(
            @{ Name = 'day-16h-sunny'; Index = 7; Hour = 16; Weather = 'sunny' },
            @{ Name = 'night-21h-sunny'; Index = 11; Hour = 21; Weather = 'sunny' }
        )
    }
}

$gitCommit = (& git -C $root rev-parse HEAD 2>$null | Out-String).Trim()
$gitState = (& git -C $root status --porcelain --untracked-files=no 2>$null | Out-String).Trim()
$os = Get-CimInstance Win32_OperatingSystem
$gpus = @(
    Get-CimInstance Win32_VideoController | ForEach-Object {
        [ordered]@{
            name = $_.Name
            driverVersion = $_.DriverVersion
            adapterRamBytesReportedByWmi = if ($null -eq $_.AdapterRAM) { $null } else { [string]$_.AdapterRAM }
        }
    }
)
$rustVersion = (& rustc --version 2>&1 | Out-String).Trim()
$cargoVersion = (& cargo --version 2>&1 | Out-String).Trim()

$environmentNames = @(
    'PLUSD_VK_FRAMES', 'PLUSD_COMPARAR_PASEO', 'PLUSD_CICLO_LUZ',
    'PLUSD_CICLO_LUZ_INDICE', 'PLUSD_GPU_TIMINGS', 'PLUSD_VK_VALIDATION',
    'PLUSD_REFERENCIA_2X', 'PLUSD_HISTORIAL_ESTATICO'
)
$previousEnvironment = @{}
foreach ($name in $environmentNames) {
    $item = Get-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue
    $previousEnvironment[$name] = if ($null -eq $item) { $null } else { $item.Value }
}

$summaries = [System.Collections.Generic.List[object]]::new()
try {
    $env:PLUSD_VK_FRAMES = [string]$captureFrames
    $env:PLUSD_COMPARAR_PASEO = '1'
    $env:PLUSD_CICLO_LUZ = '1'
    $env:PLUSD_GPU_TIMINGS = '1'
    if ($Reference2x) { $env:PLUSD_REFERENCIA_2X = '1' } else { Remove-Item Env:PLUSD_REFERENCIA_2X -ErrorAction SilentlyContinue }
    if ($StaticHistory) { $env:PLUSD_HISTORIAL_ESTATICO = '1' } else { Remove-Item Env:PLUSD_HISTORIAL_ESTATICO -ErrorAction SilentlyContinue }
    if ($WithoutValidation) { Remove-Item Env:PLUSD_VK_VALIDATION -ErrorAction SilentlyContinue } else { $env:PLUSD_VK_VALIDATION = '1' }

    foreach ($profile in $lightingProfiles) {
        $profileRoot = Join-Path $runRoot $profile.Name
        New-Item -ItemType Directory -Force -Path $profileRoot | Out-Null
        $stdoutPath = Join-Path $profileRoot 'stdout.log'
        $stderrPath = Join-Path $profileRoot 'stderr.log'
        $summaryPath = Join-Path $profileRoot 'summary.json'
        $env:PLUSD_CICLO_LUZ_INDICE = [string]$profile.Index
        $resolution = if ($Reference2x) { '2560x1440' } else { '1280x720' }

        $clock = [Diagnostics.Stopwatch]::StartNew()
        $process = Start-Process -FilePath $exe `
            -ArgumentList @('--costa', ('"{0}"' -f $sector)) `
            -WorkingDirectory $root `
            -RedirectStandardOutput $stdoutPath `
            -RedirectStandardError $stderrPath `
            -PassThru
        $peakWorkingSet = [long]0
        $timedOut = $false
        while (-not $process.HasExited) {
            $null = $process.WaitForExit(250)
            $process.Refresh()
            $peakWorkingSet = [Math]::Max($peakWorkingSet, [long]$process.PeakWorkingSet64)
            if ($clock.Elapsed.TotalSeconds -ge $TimeoutSeconds) {
                $timedOut = $true
                Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
                break
            }
        }
        $process.WaitForExit()
        $process.Refresh()
        $cpuMilliseconds = [Math]::Round($process.TotalProcessorTime.TotalMilliseconds, 2)
        $peakWorkingSet = [Math]::Max($peakWorkingSet, [long]$process.PeakWorkingSet64)
        $clock.Stop()

        $stdout = if (Test-Path -LiteralPath $stdoutPath) { Get-Content -LiteralPath $stdoutPath } else { @() }
        $stderr = if (Test-Path -LiteralPath $stderrPath) { Get-Content -LiteralPath $stderrPath } else { @() }
        $allOutput = @($stdout) + @($stderr)
        $gpuTimings = @(
            foreach ($line in $allOutput) {
                if ($line -match 'GPU · media de 60 cuadros · sombras ([0-9]+(?:\.[0-9]+)?) ms · escena ([0-9]+(?:\.[0-9]+)?) ms · composición e historial ([0-9]+(?:\.[0-9]+)?) ms') {
                    [ordered]@{
                        shadowMs = [double]::Parse($Matches[1], [Globalization.CultureInfo]::InvariantCulture)
                        sceneMs = [double]::Parse($Matches[2], [Globalization.CultureInfo]::InvariantCulture)
                        compositionAndHistoryMs = [double]::Parse($Matches[3], [Globalization.CultureInfo]::InvariantCulture)
                    }
                }
            }
        )
        $validationMessages = @($allOutput | Where-Object { $_ -match 'Vulkan validation(?: error)?:' })
        $frameLine = @($allOutput | Where-Object { $_ -match "plusd-vulkan: $captureFrames frames presentados" } | Select-Object -Last 1)
        $exitCode = if ($timedOut) { $null } else { $process.ExitCode }
        $complete = (-not $timedOut) -and ($exitCode -eq 0) -and ($frameLine.Count -gt 0) -and
            (-not $WithoutValidation) -and ($validationMessages.Count -eq 0) -and ($gpuTimings.Count -gt 0)

        $summary = [ordered]@{
            status = if ($complete) { 'captured' } elseif ($timedOut) { 'timeout' } else { 'incomplete' }
            startedUtc = $stamp
            gitCommit = $gitCommit
            gitTrackedFilesDirty = ($gitState.Length -gt 0)
            scene = [IO.Path]::GetRelativePath($root, $sector)
            lighting = [ordered]@{ name = $profile.Name; weather = $profile.Weather; hour = $profile.Hour; cycleIndex = $profile.Index }
            replay = [ordered]@{ enabled = $true; measuredFrames = $Frames; timingDrainFrames = 60; presentedFrames = $captureFrames; resolution = $resolution; staticHistory = [bool]$StaticHistory; validation = (-not $WithoutValidation) }
            machine = [ordered]@{ os = $os.Caption; osBuild = $os.BuildNumber; rust = $rustVersion; cargo = $cargoVersion; gpus = $gpus }
            build = [ordered]@{ command = 'cargo build --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan'; elapsedSeconds = [Math]::Round($buildClock.Elapsed.TotalSeconds, 2); log = 'build.log' }
            run = [ordered]@{ exitCode = $exitCode; wallSeconds = [Math]::Round($clock.Elapsed.TotalSeconds, 2); processCpuMilliseconds = $cpuMilliseconds; peakWorkingSetMiB = [Math]::Round($peakWorkingSet / 1MB, 2); completedFrameLine = ($frameLine.Count -gt 0); timedOut = $timedOut }
            gpuTimingWindows = $gpuTimings
            vulkanValidationMessageCount = $validationMessages.Count
            logFiles = @('stdout.log', 'stderr.log')
            interpretation = 'Perfil de desarrollo local; CPU es tiempo total del proceso, GPU son medias de pase en ventanas de 60 cuadros. No incluye captura de imagen ni representa rendimiento universal.'
        }
        $summary | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $summaryPath -Encoding utf8
        $summaries.Add($summary)
        Write-Host ("{0}: {1}, exit={2}, CPU={3} ms, pico RAM={4} MiB, ventanas GPU={5}" -f $profile.Name, $summary.status, $exitCode, $cpuMilliseconds, $summary.run.peakWorkingSetMiB, $gpuTimings.Count)
        if (-not $complete) {
            Write-Warning "Perfil incompleto. Revisa $summaryPath y los logs asociados."
        }
    }
} finally {
    foreach ($name in $environmentNames) {
        if ($null -eq $previousEnvironment[$name]) {
            Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue
        } else {
            Set-Item -LiteralPath "Env:$name" -Value $previousEnvironment[$name]
        }
    }
}

$index = [ordered]@{
    createdUtc = $stamp
    buildElapsedSeconds = [Math]::Round($buildClock.Elapsed.TotalSeconds, 2)
    profiles = @($summaries | ForEach-Object { [ordered]@{ name = $_.lighting.name; status = $_.status; summary = "$($_.lighting.name)/summary.json" } })
}
$index | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $runRoot 'index.json') -Encoding utf8
Write-Host "Evidencia guardada en: $runRoot"
if (@($summaries | Where-Object { $_.status -ne 'captured' }).Count -gt 0) {
    exit 1
}
