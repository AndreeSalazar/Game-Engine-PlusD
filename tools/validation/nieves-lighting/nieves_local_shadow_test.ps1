[CmdletBinding()]
param([switch]$UseExistingBuild)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$captures = Join-Path $root "No incluye/Sombra local/regression-$([Guid]::NewGuid().ToString('N'))"
$exe = Join-Path $root 'target/debug/plusd-vulkan.exe'
$keys = @('PLUSD_VK_VALIDATION','PLUSD_SHADOW_VISIBILITY','PLUSD_SHADOW_STAGE','PLUSD_NO_LOCAL_SPOT_SHADOW','TEMP','TMP')
$old = @{}
foreach ($key in $keys) { $old[$key] = [Environment]::GetEnvironmentVariable($key,'Process') }
Push-Location -LiteralPath $root
try {
    if (!$UseExistingBuild) {
        $env:TEMP = Join-Path $root 'target/beta-test-temp'
        New-Item -ItemType Directory -Force -Path $env:TEMP | Out-Null
        $env:TMP = $env:TEMP
        .\tools\plusd.ps1 -Offline
        if ($LASTEXITCODE -ne 0) { throw 'Native quality gate failed.' }
        cargo build --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan
        if ($LASTEXITCODE -ne 0) { throw 'Native build failed.' }
    }
    if (!(Test-Path -LiteralPath $exe)) { throw 'Build the Vulkan preview first.' }
    New-Item -ItemType Directory -Path $captures -ErrorAction Stop | Out-Null
    $env:PLUSD_VK_VALIDATION = '1'
    $env:PLUSD_SHADOW_VISIBILITY = $null
    $env:PLUSD_SHADOW_STAGE = 'local-direct'
    foreach ($mode in @('proxy','geometry')) {
        $env:PLUSD_NO_LOCAL_SPOT_SHADOW = if ($mode -eq 'proxy') {'1'} else {$null}
        $log = Join-Path $captures "$mode.log"
        $png = Join-Path $captures "$mode.png"
        & $exe --nieves 'projects/Test 3D World/Labs/Nieves' --practical-shot porch --solar-hour 21.7 --forecast 17 --weather-dynamic --weather-at 86 --mute --capture $png 2>&1 | Tee-Object -FilePath $log
        if ($LASTEXITCODE -ne 0) { throw "$mode capture failed." }
        if (Select-String -LiteralPath $log -Pattern 'Vulkan validation|VUID-|Validation Error|Validation Warning' -Quiet) {
            throw "$mode Vulkan validation diagnostic."
        }
        $enabled = Select-String -LiteralPath $log -Pattern '^Nieves ash local shadow: light \d+ \| 1024x1024' -Quiet
        if ($enabled -ne ($mode -eq 'geometry')) { throw "Unexpected local shadow state: $mode" }
    }
    Add-Type -AssemblyName System.Drawing
    $before = [Drawing.Bitmap]::new((Join-Path $captures 'proxy.png'))
    $after = [Drawing.Bitmap]::new((Join-Path $captures 'geometry.png'))
    try {
        foreach ($im in @($before,$after)) {
            if ($im.Width -ne 1600 -or $im.Height -ne 900) {throw 'Unexpected fixed porch framebuffer.'}
        }
        function Compare-Region([int]$x,[int]$y,[int]$w,[int]$h) {
            $delta = 0.0; $base = 0.0; $dark = 0; $n = $w*$h
            for ($j=$y; $j -lt $y+$h; $j++) {
                for ($i=$x; $i -lt $x+$w; $i++) {
                    $a=$before.GetPixel($i,$j); $b=$after.GetPixel($i,$j)
                    $la=$a.R*0.2126+$a.G*0.7152+$a.B*0.0722
                    $lb=$b.R*0.2126+$b.G*0.7152+$b.B*0.0722
                    $base+=$la; $delta+=$la-$lb
                    if ($la-$lb -gt 15) { $dark++ }
                }
            }
            @{baseline=$base/$n; mean_drop=$delta/$n; dark_fraction=$dark/$n}
        }
        # The handle's projected shadow, and a control patch on the same door.
        # Fixed 1600x900 authored porch camera, not a general image metric.
        $shadow = Compare-Region 760 550 32 28
        $control = Compare-Region 650 485 55 40
        if ($shadow.baseline -lt 30 -or $shadow.mean_drop -lt 10 -or $shadow.dark_fraction -lt .4 -or
            [Math]::Abs($control.mean_drop) -gt 8) {
            throw "Unexpected shadow change. Shadow=$($shadow | ConvertTo-Json -Compress) control=$($control | ConvertTo-Json -Compress)"
        }
        @{shadow=$shadow;control=$control} | ConvertTo-Json -Depth 3 |
            Set-Content -LiteralPath (Join-Path $captures 'pixel-regression.json') -Encoding utf8
        "PASS: handle shadow mean drop=$($shadow.mean_drop), control mean drop=$($control.mean_drop)"
    } finally { $before.Dispose(); $after.Dispose() }
    "Captures: $captures"
} finally {
    foreach ($key in $keys) { [Environment]::SetEnvironmentVariable($key,$old[$key],'Process') }
    Pop-Location
}