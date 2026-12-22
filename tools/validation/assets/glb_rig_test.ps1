[CmdletBinding()]
param([switch]$UseExistingBuild)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$id = [Guid]::NewGuid().ToString('N')
$captures = Join-Path $root "No incluye/rig-regression-$id"
$log = Join-Path $root "target/glb-rig-$id.log"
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
    & $exe --visor-glb tests/fixtures/rigged-two-joint.glb --capturas $captures 2>&1 | Tee-Object -FilePath $log
    if ($LASTEXITCODE -ne 0) { throw 'Native capture failed.' }
    if (Select-String -LiteralPath $log -Pattern '^Vulkan validation|VUID-' -Quiet) { throw 'Vulkan validation diagnostic.' }
    $report = Get-Content -LiteralPath (Join-Path $captures 'informe.json') -Raw | ConvertFrom-Json
    if ($report.rig.joints -ne 2 -or $report.rig.samples -ne 31 -or
        $report.rig.backend -ne 'gpu-skinning' -or $report.triangulos -ne 4) {
        throw 'Unexpected rig data.'
    }
    Add-Type -AssemblyName System.Drawing
    $initial = [Drawing.Bitmap]::new((Join-Path $captures 'rig-inicio.png'))
    $middle = [Drawing.Bitmap]::new((Join-Path $captures 'rig-mitad.png'))
    $returned = [Drawing.Bitmap]::new((Join-Path $captures 'rig-retorno.png'))
    try {
        foreach ($frame in @($initial,$middle,$returned)) {
            if ($frame.Width -ne 1280 -or $frame.Height -ne 720) { throw 'Unexpected framebuffer size.' }
        }
        # Lower fixed root excludes the coplanar joint overlap in the fixture.
        $rootCount=0; $rootDifference=0
        for ($y=475; $y -le 610; $y+=3) {
            for ($x=700; $x -le 790; $x+=3) {
                $a=$initial.GetPixel($x,$y); $b=$middle.GetPixel($x,$y)
                if ($a.G -gt 2*[int]$a.R -and $a.G -gt 2*[int]$a.B) { $rootCount++ }
                if ($a.ToArgb() -ne $b.ToArgb()) { $rootDifference++ }
            }
        }
        function Orange-Center([Drawing.Bitmap]$frame) {
            $n=0; $sx=0; $sy=0
            for ($y=0; $y -lt 720; $y+=4) {
                for ($x=0; $x -lt 1280; $x+=4) {
                    $c=$frame.GetPixel($x,$y)
                    if ($c.R -gt 200 -and $c.G -gt 100 -and $c.G -lt 190 -and $c.B -lt 70) {
                        $n++; $sx+=$x; $sy+=$y
                    }
                }
            }
            if ($n -lt 1000) { throw 'Missing orange upper joint.' }
            @{count=$n;x=$sx/$n;y=$sy/$n}
        }
        $a=Orange-Center $initial; $b=Orange-Center $middle
        # Rotation should move the upper plate left and down in the camera.
        $dx=$b.x-$a.x; $dy=$b.y-$a.y
        $firstHash=(Get-FileHash -LiteralPath (Join-Path $captures 'rig-inicio.png')).Hash
        $returnHash=(Get-FileHash -LiteralPath (Join-Path $captures 'rig-retorno.png')).Hash
        if ($rootCount -lt 1300 -or $rootDifference -ne 0 -or $dx -gt -100 -or $dy -lt 80 -or
            $firstHash -ne $returnHash) { throw "Rig framebuffer regression: root=$rootCount diffs=$rootDifference dx=$dx dy=$dy" }
        @{root_samples=$rootCount;root_changed=$rootDifference;tip_initial=$a;tip_middle=$b;
          dx=$dx;dy=$dy;loop_png_equal=$true;sha256=$firstHash} |
          ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $captures 'pixel-regression.json') -Encoding utf8
        "PASS: stationary root $rootCount samples, tip dx=$dx dy=$dy, exact loop PNG."
    } finally { $initial.Dispose(); $middle.Dispose(); $returned.Dispose() }
    "Captures: $captures"
} finally { Pop-Location }
