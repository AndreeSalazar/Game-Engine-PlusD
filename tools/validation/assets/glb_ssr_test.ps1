[CmdletBinding()]
param([switch]$UseExistingBuild)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$id = [Guid]::NewGuid().ToString('N')
$fixture = Join-Path $root "target/ssr-$id.glb"
$captures = Join-Path $root "No incluye/ssr-regression-$id"
$log = Join-Path $root "target/ssr-$id.log"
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
    python -B tools/fixtures/make_glb_ssr_fixture.py $fixture
    if ($LASTEXITCODE -ne 0) { throw 'Fixture generation failed.' }
    & $exe --visor-glb $fixture --capturas-ssr $captures 2>&1 | Tee-Object -FilePath $log
    if ($LASTEXITCODE -ne 0) { throw 'Native capture failed.' }
    if (Select-String -LiteralPath $log -Pattern '^Vulkan validation|VUID-' -Quiet) { throw 'Vulkan validation diagnostic.' }
    Add-Type -AssemblyName System.Drawing
    $base = [Drawing.Bitmap]::new((Join-Path $captures 'ssr-base.png'))
    $material = [Drawing.Bitmap]::new((Join-Path $captures 'ssr-material.png'))
    $confidence = [Drawing.Bitmap]::new((Join-Path $captures 'ssr-confidence.png'))
    $preview = [Drawing.Bitmap]::new((Join-Path $captures 'ssr-preview.png'))
    try {
        foreach ($frame in @($base,$material,$confidence,$preview)) {
            if ($frame.Width -ne 1280 -or $frame.Height -ne 720) { throw 'Unexpected framebuffer size.' }
        }
        function Measure-Region([int]$left,[int]$right,[int]$top,[int]$bottom) {
            $count=0; $eligible=0; $hits=0; $changed=0; $red=0
            for($y=$top;$y -le $bottom;$y+=3) {
                for($x=$left;$x -le $right;$x+=3) {
                    $m=$material.GetPixel($x,$y)
                    $c=$confidence.GetPixel($x,$y)
                    $a=$base.GetPixel($x,$y); $b=$preview.GetPixel($x,$y)
                    $count++
                    if($m.R -gt 200 -and $m.B -gt 200 -and $m.G -lt 160){$eligible++}
                    if($c.R -gt 15){$hits++}
                    if($a.ToArgb() -ne $b.ToArgb()){$changed++}
                    $red += [int]$b.R-[int]$a.R
                }
            }
            @{count=$count;eligible=$eligible;hits=$hits;changed=$changed;mean_red_increase=$red/$count}
        }
        # Interior regions away from silhouette and material boundaries:
        # polished hit, polished miss, and matte control facing the same red card.
        $hit = Measure-Region 510 610 380 435
        $miss = Measure-Region 500 610 485 530
        $matte = Measure-Region 670 760 380 435
        if($hit.eligible -ne $hit.count -or $hit.hits -lt .95*$hit.count -or
           $hit.mean_red_increase -lt 40 -or $hit.changed -lt .95*$hit.count -or
           $miss.eligible -ne $miss.count -or $miss.hits -ne 0 -or $miss.changed -ne 0 -or
           $matte.eligible -ne 0 -or $matte.hits -ne 0 -or $matte.changed -ne 0) {
           throw "SSR regression failed: hit=$($hit|ConvertTo-Json -Compress) miss=$($miss|ConvertTo-Json -Compress) matte=$($matte|ConvertTo-Json -Compress)"
        }
        @{hit=$hit;miss=$miss;matte=$matte} | ConvertTo-Json -Depth 3 |
            Set-Content -LiteralPath (Join-Path $captures 'pixel-regression.json') -Encoding utf8
        "PASS: $($hit.count) reflection samples, mean red rise $($hit.mean_red_increase); $($miss.count) miss and $($matte.count) matte unchanged."
    } finally { $base.Dispose(); $material.Dispose(); $confidence.Dispose(); $preview.Dispose() }
    "Captures: $captures"
} finally { Pop-Location }
