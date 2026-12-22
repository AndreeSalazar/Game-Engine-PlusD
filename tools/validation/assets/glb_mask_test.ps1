[CmdletBinding()]
param([switch]$UseExistingBuild)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$id = [Guid]::NewGuid().ToString('N')
$fixture = Join-Path $root "target/glb-mask-$id.glb"
$captures = Join-Path $root "No incluye/Visor GLB/mask-regression-$id"
$log = Join-Path $root "target/glb-mask-$id.log"
$exe = Join-Path $root 'target/debug/plusd-vulkan.exe'
$env:PLUSD_VK_VALIDATION = '1'
$env:TEMP = Join-Path $root 'target'
$env:TMP = $env:TEMP
Push-Location -LiteralPath $root
try {
    if (!$UseExistingBuild) {
        .\tools\plusd.ps1 -Offline
        if ($LASTEXITCODE -ne 0) { throw 'Native quality gate failed.' }
        cargo build --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan
        if ($LASTEXITCODE -ne 0) { throw 'Native build failed.' }
    }
    python -B tools/fixtures/make_glb_mask_fixture.py $fixture
    if ($LASTEXITCODE -ne 0) { throw 'Fixture generation failed.' }
    & $exe --visor-glb $fixture --capturas $captures 2>&1 | Tee-Object -FilePath $log
    if ($LASTEXITCODE -ne 0) { throw 'Native capture failed.' }
    if (Select-String -LiteralPath $log -Pattern '^Vulkan validation' -Quiet) { throw 'Vulkan validation diagnostic.' }
    $report = Get-Content -LiteralPath (Join-Path $captures 'informe.json') -Raw | ConvertFrom-Json
    if ($report.partes_recortadas -ne 2 -or $report.partes -ne 5 -or $report.triangulos -ne 10) { throw 'Unexpected fixture data.' }
    Add-Type -AssemblyName System.Drawing
    $image = [Drawing.Bitmap]::new((Join-Path $captures 'albedo-cerca.png'))
    try {
        if ($image.Width -ne 1280 -or $image.Height -ne 720) { throw 'Unexpected framebuffer size.' }
        function Read-Region([int]$x0,[int]$x1,[int]$y0,[int]$y1) {
            $counts = @{red=0; green=0; blue=0; yellow=0; other=0}
            for ($y=$y0; $y -le $y1; $y+=4) {
                for ($x=$x0; $x -le $x1; $x+=4) {
                    $pixel = $image.GetPixel($x,$y)
                    $r=[int]$pixel.R; $g=[int]$pixel.G; $b=[int]$pixel.B
                    $kind = if ($r -gt 2*$g -and $r -gt 2*$b) {'red'}
                    elseif ($g -gt 2*$r -and $g -gt 2*$b) {'green'}
                    elseif ($b -gt 2*$r -and $b -gt 2*$g) {'blue'}
                    elseif ($r -gt 140 -and $g -gt 100 -and $b -lt 120) {'yellow'} else {'other'}
                    $counts[$kind]++
                }
            }
            $counts
        }
        # Interior sample regions of the fixed close camera, deliberately away from outer edges.
        $opaque = Read-Region 447 552 302 411
        $mask = Read-Region 581 701 300 410
        $factor = Read-Region 731 871 300 415
        $opaqueRatio = $opaque.red / ($opaque.Values | Measure-Object -Sum).Sum
        $maskRatio = $mask.green / ($mask.Values | Measure-Object -Sum).Sum
        $factorRatio = $factor.blue / ($factor.Values | Measure-Object -Sum).Sum
        if ($opaqueRatio -lt .98 -or $maskRatio -lt .5 -or $maskRatio -gt .85 -or
            $factorRatio -lt .15 -or $factorRatio -gt .5 -or $factorRatio -ge $maskRatio -or
            $mask.yellow -lt 100 -or $factor.yellow -lt 100) {
            throw "Unexpected mask coverage: opaque=$opaqueRatio mask=$maskRatio factor=$factorRatio"
        }
        "PASS: opaque=$opaqueRatio mask=$maskRatio factor=$factorRatio; visible backing through discarded pixels"
        @{opaque=$opaque;mask=$mask;factor=$factor;opaque_ratio=$opaqueRatio;mask_ratio=$maskRatio;factor_ratio=$factorRatio} |
            ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $captures 'pixel-regression.json') -Encoding utf8
    } finally { $image.Dispose() }
    "Captures: $captures"
} finally { Pop-Location }
