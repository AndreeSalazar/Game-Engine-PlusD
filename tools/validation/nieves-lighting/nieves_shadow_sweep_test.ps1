[CmdletBinding()]
param([switch]$UseExistingBuild, [string]$EvidenceDir)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$exe = Join-Path $root 'target/debug/plusd-vulkan.exe'
$keys = @('PLUSD_VK_VALIDATION','PLUSD_SHADOW_VISIBILITY','PLUSD_SHADOW_STAGE','PLUSD_SHADOW_SWEEP','PLUSD_NO_LOCAL_SPOT_SHADOW','TEMP','TMP')
$old = @{}
foreach ($key in $keys) { $old[$key] = [Environment]::GetEnvironmentVariable($key,'Process') }
Push-Location -LiteralPath $root
try {
    if ($EvidenceDir) {
        $captures = (Resolve-Path -LiteralPath $EvidenceDir).Path
    } else {
        $captures = Join-Path $root "No incluye/Sombras movimiento/regression-$([Guid]::NewGuid().ToString('N'))"
        if (!$UseExistingBuild) {
            $env:TEMP = Join-Path $root 'target/beta-test-temp'
            New-Item -ItemType Directory -Force -Path $env:TEMP | Out-Null
            $env:TMP = $env:TEMP
            .\tools\plusd.ps1 -Offline
            if ($LASTEXITCODE -ne 0) {throw 'Native quality gate failed.'}
            cargo build --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan
            if ($LASTEXITCODE -ne 0) {throw 'Native build failed.'}
        }
        New-Item -ItemType Directory -Path $captures | Out-Null
        $env:PLUSD_VK_VALIDATION='1'
        $env:PLUSD_SHADOW_VISIBILITY=$null
        $env:PLUSD_SHADOW_SWEEP='1'
        $env:PLUSD_NO_LOCAL_SPOT_SHADOW=$null
        foreach ($mode in @('local-shadow','directional')) {
            $env:PLUSD_SHADOW_STAGE=$mode
            $hour=if($mode -eq 'local-shadow') {'21.7'} else {'12'}
            & $exe --nieves 'projects/Test 3D World/Labs/Nieves' --practical-shot porch --solar-hour $hour --forecast 17 --weather-dynamic --weather-at 86 --mute --capture (Join-Path $captures "$mode.png") *> (Join-Path $captures "$mode.log")
            if ($LASTEXITCODE -ne 0) {throw "Sweep failed: $mode"}
        }
    }
    Add-Type -AssemblyName System.Drawing
    $reports = @{}
    foreach ($mode in @('local-shadow','directional')) {
        $log = Get-Content -LiteralPath (Join-Path $captures "$mode.log") -Raw
        if ($log -match 'Vulkan validation|VUID-|Validation Error|Validation Warning') {throw "$mode validation diagnostic"}
        $events = @($log -split '?
' | Where-Object { $_.StartsWith('{') } | ForEach-Object { $_ | ConvertFrom-Json })
        $steps=@($events | Where-Object type -eq 'nieves_shadow_sweep_frame' | ForEach-Object step)
        if (($steps -join ',') -ne '0,15,30,45') {throw "$mode intermediate frames absent"}
        $end=$events | Where-Object type -eq 'nieves_shadow_sweep'
        if (!$end -or $end.steps -ne 60 -or $end.captures -ne 5 -or $end.end_offset_m -ne 0) {throw "$mode did not return"}
        $illum=$events | Where-Object type -eq 'nieves_night'
        if (($mode -eq 'local-shadow' -and $illum.night -lt 0.99) -or ($mode -eq 'directional' -and $illum.night -gt 0.01)) {
            throw "$mode incorrect solar phase"
        }
        $images=@()
        try {
            foreach ($step in @(0,15,30,45,60)) {
                $file=if($step -eq 60) {"$mode.png"} else {"$mode-sweep-{0:D3}.png" -f $step}
                $bitmap=[Drawing.Bitmap]::new((Join-Path $captures $file))
                $images+= $bitmap
                if ($bitmap.Width -ne 1600 -or $bitmap.Height -ne 900) {throw 'Unexpected fixed capture size'}
            }
            # Same-pose samples from the fixed facade, not animated snow/sky.
            # Sample every fourth pixel in both dimensions; report actual count.
            $region=0; $mid=0; $endDiff=0; $move15=0.0; $move45=0.0
            for($y=300;$y -lt 750;$y+=4) {
                for($x=250;$x -lt 1320;$x+=4) {
                    $a=$images[0].GetPixel($x,$y)
                    $b=$images[1].GetPixel($x,$y)
                    $c=$images[2].GetPixel($x,$y)
                    $d=$images[3].GetPixel($x,$y)
                    $e=$images[4].GetPixel($x,$y)
                    $region++
                    if($a.ToArgb() -ne $c.ToArgb()){$mid++}
                    if($a.ToArgb() -ne $e.ToArgb()){$endDiff++}
                    $move15+=([Math]::Abs([int]$a.R-[int]$b.R)+[Math]::Abs([int]$a.G-[int]$b.G)+[Math]::Abs([int]$a.B-[int]$b.B))/3.0
                    $move45+=([Math]::Abs([int]$a.R-[int]$d.R)+[Math]::Abs([int]$a.G-[int]$d.G)+[Math]::Abs([int]$a.B-[int]$d.B))/3.0
                }
            }
            $reports[$mode]=@{samples=$region;mid_difference=$mid;end_difference=$endDiff;plus_offset_mean=$move15/$region;minus_offset_mean=$move45/$region}
            if ($mid -ne 0 -or $endDiff -ne 0 -or $move15/$region -lt 5.0 -or $move45/$region -lt 5.0) {
                throw "$mode return mismatch or no motion: $($reports[$mode] | ConvertTo-Json -Compress)"
            }
            "PASS: $mode, $region facade samples identical on center returns; both displaced poses differ"
        } finally { foreach($bitmap in $images){$bitmap.Dispose()} }
    }
    $reports|ConvertTo-Json -Depth 4|Set-Content -LiteralPath (Join-Path $captures 'sweep-regression.json') -Encoding utf8
    "Captures: $captures"
} finally {
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$old[$key],'Process')}
    Pop-Location
}